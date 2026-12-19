pub mod covers;
pub mod merge;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use crate::host::PluginHost;
use crate::process::PluginError;
use crate::registry::PluginStatus;
pub use covers::{CoverManager, StoreCover};
pub use merge::{
    every_result_has_added_at, group_versions, interleave_turns, match_in_library,
    merge_by_added_at, normalize_string, StoreSong, StoreVersion,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: String,
    pub name: String,
    pub sorts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreShelfData {
    pub sort: String,
    pub songs: Vec<StoreSong>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    pub more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    pub loading: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreSearchResult {
    pub songs: Vec<StoreSong>,
    pub more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

#[derive(Clone)]
pub struct SourceManager {
    host: PluginHost,
    store: encore_store::Store,
    covers: CoverManager,
    sample_urls:
        std::sync::Arc<parking_lot::Mutex<std::collections::HashMap<(String, String), String>>>,
}

impl SourceManager {
    pub fn new(host: PluginHost, store: encore_store::Store, cache_root: &Path) -> Self {
        Self {
            host,
            store,
            covers: CoverManager::new(cache_root),
            sample_urls: std::sync::Arc::new(parking_lot::Mutex::new(
                std::collections::HashMap::new(),
            )),
        }
    }

    pub fn host(&self) -> &PluginHost {
        &self.host
    }

    pub fn store(&self) -> &encore_store::Store {
        &self.store
    }

    pub fn covers(&self) -> &CoverManager {
        &self.covers
    }

    pub fn get_sample_url(&self, source_id: &str, result_id: &str) -> Option<String> {
        self.sample_urls
            .lock()
            .get(&(source_id.to_string(), result_id.to_string()))
            .cloned()
    }

    pub fn record_sample_url(&self, source_id: &str, result_id: &str, url: &str) {
        self.sample_urls.lock().insert(
            (source_id.to_string(), result_id.to_string()),
            url.to_string(),
        );
    }

    /// List all currently ready song source plugins with their sorts.
    pub fn ready_sources(&self) -> Vec<SourceInfo> {
        self.host
            .list()
            .into_iter()
            .filter(|p| {
                p.source.is_some()
                    && matches!(p.state, PluginStatus::Ready | PluginStatus::Running)
                    && p.readiness.as_ref().is_none_or(|r| r.ready)
            })
            .map(|p| SourceInfo {
                id: p.id,
                name: p.name,
                sorts: p.source.unwrap().sorts,
            })
            .collect()
    }

    /// Perform a search across every ready source that can answer.
    ///
    /// - If a sort is specified, queries only sources declaring that sort.
    /// - Answers when all have answered or after 15 s without late ones.
    /// - Groups versions per source by normalized title and artist (best-rated first).
    /// - Merges New songs by addedAt when all sources give it; otherwise takes turns between sources.
    /// - Matches against library songs to populate inLibrary.
    /// - If cover_callback is provided, initiates concurrent prefetching of page covers.
    pub async fn search<F>(
        &self,
        query: Option<&str>,
        sort: Option<&str>,
        cursor: Option<&str>,
        limit: Option<u32>,
        cover_callback: Option<F>,
    ) -> Result<StoreSearchResult, PluginError>
    where
        F: Fn(Vec<StoreCover>) + Send + Sync + 'static,
    {
        let ready = self.ready_sources();
        let target_sources: Vec<SourceInfo> = if let Some(s) = sort {
            ready
                .into_iter()
                .filter(|src| src.sorts.iter().any(|st| st == s))
                .collect()
        } else {
            ready
        };

        // A merged page can contain different numbers of songs from each source.
        // Only send each plugin its own opaque cursor, skipping exhausted sources.
        let cursors = cursor
            .and_then(|c| c.strip_prefix("sources:"))
            .map(serde_json::from_str::<BTreeMap<String, String>>)
            .transpose()
            .map_err(|_| PluginError::Internal("Invalid source cursor".into()))?;
        let target_sources: Vec<_> = target_sources
            .into_iter()
            .filter(|s| cursors.as_ref().is_none_or(|map| map.contains_key(&s.id)))
            .collect();
        if target_sources.is_empty() {
            return Ok(StoreSearchResult {
                songs: Vec::new(),
                more: false,
                next_cursor: None,
                total: None,
            });
        }

        let mut search_params = crate::protocol::SearchParams {
            query: query.map(|q| q.to_string()),
            sort: sort.map(|s| s.to_string()),
            cursor: cursor.map(|c| c.to_string()),
            limit: limit.unwrap_or(30),
        };

        let count = target_sources.len();
        let mut set = tokio::task::JoinSet::new();
        for source in target_sources {
            let host = self.host.clone();
            let src_id = source.id.clone();
            let src_name = source.name.clone();
            if let Some(map) = &cursors {
                search_params.cursor = map.get(&src_id).cloned();
            }
            let params_val = serde_json::to_value(&search_params).unwrap_or(Value::Null);

            set.spawn(async move {
                let res = tokio::time::timeout(
                    Duration::from_secs(15),
                    host.request(&src_id, "search", params_val, Some(Duration::from_secs(15))),
                )
                .await;

                match res {
                    Ok(Ok(val)) => {
                        let parsed: Result<crate::protocol::SearchResult, _> =
                            serde_json::from_value(val);
                        parsed.ok().map(|sr| (src_id, src_name, sr))
                    }
                    _ => None,
                }
            });
        }

        let mut successful = Vec::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(15);

        while !set.is_empty() {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match tokio::time::timeout(remaining, set.join_next()).await {
                Ok(Some(Ok(Some(item)))) => successful.push(item),
                Ok(Some(Ok(None))) => {}
                Ok(Some(Err(_))) => {}
                Ok(None) => break,
                Err(_) => break, // 15 s deadline reached
            }
        }

        if successful.is_empty() {
            return Ok(StoreSearchResult {
                songs: Vec::new(),
                more: false,
                next_cursor: None,
                total: None,
            });
        }

        let total = if cursor.is_none() && successful.len() == count {
            successful
                .iter()
                .try_fold(0_u64, |sum, (_, _, page)| sum.checked_add(page.total?))
        } else {
            None
        };
        let mut next = BTreeMap::new();

        let mut raw_per_source = Vec::new();
        let mut per_source_songs = Vec::new();

        for (src_id, src_name, sr) in &successful {
            for r in &sr.results {
                if let Some(ref p) = r.preview {
                    self.sample_urls
                        .lock()
                        .insert((src_id.clone(), r.id.clone()), p.clone());
                }
            }
            if let Some(token) = &sr.next_cursor {
                next.insert(src_id, token);
            }
            raw_per_source.push((src_id.clone(), sr.results.clone()));
            let grouped = group_versions(src_id, src_name, sr.results.clone());
            per_source_songs.push(grouped);
        }

        // Merge results:
        // New songs shelf merges by addedAt when every source gives it, otherwise takes turns
        let mut merged_songs = if sort == Some("newest")
            && query.is_none()
            && every_result_has_added_at(&raw_per_source)
        {
            let flattened: Vec<StoreSong> = per_source_songs.into_iter().flatten().collect();
            merge_by_added_at(flattened)
        } else {
            interleave_turns(per_source_songs)
        };

        // Match against existing library songs
        let library_songs = self.store.get_all_songs().unwrap_or_default();
        let song_sources = self.store.get_all_song_sources().unwrap_or_default();
        match_in_library(&mut merged_songs, &library_songs, &song_sources);

        // Pre-fetch covers concurrently in background if callback provided
        if let Some(cb) = cover_callback {
            let items: Vec<(String, String)> = merged_songs
                .iter()
                .filter_map(|s| s.cover.as_ref().map(|c| (s.key.clone(), c.clone())))
                .collect();
            let covers = self.covers.clone();
            tokio::spawn(async move {
                covers.fetch_covers_for_page(items, cb).await;
            });
        }

        let next_cursor =
            (!next.is_empty()).then(|| format!("sources:{}", serde_json::json!(next)));

        Ok(StoreSearchResult {
            songs: merged_songs,
            more: next_cursor.is_some(),
            next_cursor,
            total,
        })
    }

    /// A search page for Get Songs. With `exclude_in_library` the songs already in the library
    /// are left out of the page; the cursor still moves on by the whole page, so paging goes on.
    pub async fn search_excluding<F>(
        &self,
        query: Option<&str>,
        cursor: Option<&str>,
        limit: Option<u32>,
        exclude_in_library: bool,
        cover_callback: Option<F>,
    ) -> Result<StoreSearchResult, PluginError>
    where
        F: Fn(Vec<StoreCover>) + Send + Sync + 'static,
    {
        let mut res = self
            .search(query, None, cursor, limit, cover_callback)
            .await?;
        if exclude_in_library {
            res.songs.retain(|s| s.in_library.is_none());
        }
        Ok(res)
    }

    /// Retrieve shelf page data.
    pub async fn shelf<F>(
        &self,
        sort: &str,
        cursor: Option<&str>,
        cover_callback: Option<F>,
    ) -> Result<StoreShelfData, PluginError>
    where
        F: Fn(Vec<StoreCover>) + Send + Sync + 'static,
    {
        let search_res = self
            .search(None, Some(sort), cursor, Some(30), cover_callback)
            .await?;
        Ok(StoreShelfData {
            sort: sort.to_string(),
            songs: search_res.songs,
            total: search_res.total,
            next_cursor: search_res.next_cursor,
            more: search_res.more,
            loading: false,
        })
    }
}
