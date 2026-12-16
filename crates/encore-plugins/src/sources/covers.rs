use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreCover {
    pub key: String,
    pub cover: String,
    pub color: String,
}

#[derive(Clone)]
pub struct CoverManager {
    cache_dir: PathBuf,
    sample_dir: PathBuf,
    /// `None` when the HTTP client could not be built (TLS or network setup failed).
    /// Remote covers and samples are then unavailable; local files still work.
    client: Option<reqwest::Client>,
    memory_cache: Arc<Mutex<HashMap<String, (String, String)>>>,
    fetch_count: Arc<AtomicUsize>,
}

static CLIENT_WARNED: AtomicBool = AtomicBool::new(false);

/// Keeps a failed client build from taking the app down: `reqwest::Client::new()` panics
/// on any build error (TLS backend, certificates, system proxy config), so the error is
/// logged once and remote fetches are disabled instead. Fetch errors are never fatal either:
/// every request failure turns into `None`.
fn client_or_warn<E: std::fmt::Display>(
    result: Result<reqwest::Client, E>,
) -> Option<reqwest::Client> {
    match result {
        Ok(client) => Some(client),
        Err(e) => {
            if !CLIENT_WARNED.swap(true, Ordering::SeqCst) {
                tracing::warn!(
                    "HTTP client unavailable, remote covers and samples are disabled: {e}"
                );
            }
            None
        }
    }
}

/// Where a cover's image is cached under `covers/`, by the hash of its URL or path.
fn cache_file_for(cache_dir: &Path, url_or_path: &str) -> PathBuf {
    let hash = format!("{:x}", Sha256::digest(url_or_path.as_bytes()));
    let ext = if url_or_path.to_lowercase().ends_with(".png") {
        "png"
    } else {
        "jpg"
    };
    cache_dir.join(format!("{hash}.{ext}"))
}

/// The local file of a store cover: the cached copy under `<cache_root>/covers`, or the cover
/// itself when it is already a local file. `None` when it isn't cached yet.
pub fn cached_cover_file(cache_root: &Path, url_or_path: &str) -> Option<PathBuf> {
    let cached = cache_file_for(&cache_root.join("covers"), url_or_path);
    if cached.is_file() {
        return Some(cached);
    }
    let local = PathBuf::from(url_or_path.strip_prefix("file://").unwrap_or(url_or_path));
    local.is_file().then_some(local)
}

impl CoverManager {
    pub fn new(cache_root: &Path) -> Self {
        let cache_dir = cache_root.join("covers");
        let sample_dir = cache_root.join("samples");
        let _ = std::fs::create_dir_all(&cache_dir);
        let _ = std::fs::create_dir_all(&sample_dir);

        Self {
            cache_dir,
            sample_dir,
            client: client_or_warn(
                reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(12))
                    .build(),
            ),
            memory_cache: Arc::new(Mutex::new(HashMap::new())),
            fetch_count: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn fetch_count(&self) -> usize {
        self.fetch_count.load(Ordering::SeqCst)
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn sample_dir(&self) -> &Path {
        &self.sample_dir
    }

    /// Fetches a single cover and returns its StoreCover representation with screen color.
    /// If already cached on disk or in memory, reads without fetching.
    pub async fn get_or_fetch_cover(&self, key: &str, url_or_path: &str) -> Option<StoreCover> {
        // 1. Check in-memory cache
        if let Some((path, color)) = self.memory_cache.lock().get(url_or_path).cloned() {
            return Some(StoreCover {
                key: key.to_string(),
                cover: path,
                color,
            });
        }

        let cache_file = cache_file_for(&self.cache_dir, url_or_path);

        // 2. Check disk cache
        if cache_file.is_file() {
            let color = encore_store::color::extract_screen_color_from_file(&cache_file)
                .unwrap_or_else(|| "#3a3430".to_string());
            let path_str = cache_file.to_string_lossy().to_string();
            self.memory_cache
                .lock()
                .insert(url_or_path.to_string(), (path_str.clone(), color.clone()));
            return Some(StoreCover {
                key: key.to_string(),
                cover: path_str,
                color,
            });
        }

        // 3. Not in cache: perform fetch
        self.fetch_count.fetch_add(1, Ordering::SeqCst);
        let bytes = if url_or_path.starts_with("http://") || url_or_path.starts_with("https://") {
            let resp = self.client.as_ref()?.get(url_or_path).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.bytes().await.ok()?.to_vec()
        } else if let Some(stripped) = url_or_path.strip_prefix("file://") {
            let file_path = if cfg!(windows)
                && stripped.starts_with('/')
                && stripped.chars().nth(2) == Some(':')
            {
                &stripped[1..]
            } else {
                stripped
            };
            std::fs::read(file_path).ok()?
        } else {
            std::fs::read(url_or_path).ok()?
        };

        std::fs::write(&cache_file, &bytes).ok()?;

        let color = encore_store::color::extract_screen_color_from_file(&cache_file)
            .unwrap_or_else(|| "#3a3430".to_string());
        let path_str = cache_file.to_string_lossy().to_string();
        self.memory_cache
            .lock()
            .insert(url_or_path.to_string(), (path_str.clone(), color.clone()));

        Some(StoreCover {
            key: key.to_string(),
            cover: path_str,
            color,
        })
    }

    /// Fetches all covers for a page concurrently, then reports them through the callback.
    pub async fn fetch_covers_for_page<F>(&self, items: Vec<(String, String)>, callback: F)
    where
        F: Fn(Vec<StoreCover>) + Send + Sync + 'static,
    {
        if items.is_empty() {
            return;
        }

        let mut set = tokio::task::JoinSet::new();
        for (key, url) in items {
            let this = self.clone();
            set.spawn(async move { this.get_or_fetch_cover(&key, &url).await });
        }

        // Flush completed covers together, without waiting for the slowest URL on the page.
        while let Some(res) = set.join_next().await {
            let mut covers = Vec::new();
            let mut next = Some(res);
            while let Some(result) = next {
                if let Ok(Some(cover)) = result {
                    covers.push(cover);
                }
                next = set.try_join_next();
            }
            if !covers.is_empty() {
                callback(covers);
            }
        }
    }

    /// Fetches an audio sample to the cache on request.
    pub async fn fetch_sample(&self, url_or_path: &str) -> Option<PathBuf> {
        let hash = format!("{:x}", Sha256::digest(url_or_path.as_bytes()));
        let ext = if url_or_path.to_lowercase().ends_with(".ogg") {
            "ogg"
        } else if url_or_path.to_lowercase().ends_with(".mp3") {
            "mp3"
        } else if url_or_path.to_lowercase().ends_with(".flac") {
            "flac"
        } else {
            "wav"
        };
        let cache_file = self.sample_dir.join(format!("{hash}.{ext}"));

        if cache_file.is_file() {
            return Some(cache_file);
        }

        let bytes = if url_or_path.starts_with("http://") || url_or_path.starts_with("https://") {
            let resp = self.client.as_ref()?.get(url_or_path).send().await.ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.bytes().await.ok()?.to_vec()
        } else if let Some(stripped) = url_or_path.strip_prefix("file://") {
            let file_path = if cfg!(windows)
                && stripped.starts_with('/')
                && stripped.chars().nth(2) == Some(':')
            {
                &stripped[1..]
            } else {
                stripped
            };
            std::fs::read(file_path).ok()?
        } else {
            std::fs::read(url_or_path).ok()?
        };

        std::fs::write(&cache_file, &bytes).ok()?;
        Some(cache_file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manager_without_client(root: &Path) -> CoverManager {
        let mut manager = CoverManager::new(root);
        manager.client = client_or_warn::<&str>(Err("client build failed"));
        manager
    }

    #[test]
    fn failed_client_build_yields_none() {
        assert!(client_or_warn::<&str>(Err("client build failed")).is_none());
    }

    #[tokio::test]
    async fn without_client_remote_fetches_fail_and_local_files_work() {
        let root = tempfile::tempdir().unwrap();
        let manager = manager_without_client(root.path());

        assert!(manager
            .get_or_fetch_cover("k", "https://example.invalid/c.jpg")
            .await
            .is_none());
        assert!(manager
            .fetch_sample("https://example.invalid/s.ogg")
            .await
            .is_none());

        let local = root.path().join("sample.ogg");
        std::fs::write(&local, b"ogg").unwrap();
        assert!(manager
            .fetch_sample(local.to_str().unwrap())
            .await
            .is_some());
    }
}
