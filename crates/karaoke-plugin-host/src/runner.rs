use crate::manifest::*;
use crate::protocol::*;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

#[derive(Error, Debug)]
pub enum PluginError {
    #[error("Plugin directory not found: {0}")]
    DirectoryNotFound(PathBuf),
    #[error("Manifest error: {0}")]
    ManifestError(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Plugin execution failed: {0}")]
    ExecutionFailed(String),
    #[error("Plugin timed out")]
    Timeout,
    #[error("Plugin returned RPC error ({code}): {message}")]
    RpcError { code: i64, message: String },
}

pub struct PluginHost {
    plugins_dir: PathBuf,
}

impl PluginHost {
    pub fn new(plugins_dir: impl Into<PathBuf>) -> Self {
        Self {
            plugins_dir: plugins_dir.into(),
        }
    }

    /// Discover all valid plugins inside plugins_dir
    pub async fn discover_plugins(&self) -> Result<Vec<PluginManifest>, PluginError> {
        let mut plugins = Vec::new();
        if !self.plugins_dir.exists() {
            tokio::fs::create_dir_all(&self.plugins_dir).await?;
            return Ok(plugins);
        }

        let mut entries = tokio::fs::read_dir(&self.plugins_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("manifest.json");
                if manifest_path.exists() {
                    match tokio::fs::read_to_string(&manifest_path).await {
                        Ok(content) => match serde_json::from_str::<PluginManifest>(&content) {
                            Ok(mut manifest) => {
                                manifest.root_dir = path;
                                plugins.push(manifest);
                            }
                            Err(e) => {
                                eprintln!("Failed to parse {}: {}", manifest_path.display(), e);
                            }
                        },
                        Err(e) => {
                            eprintln!("Failed to read {}: {}", manifest_path.display(), e);
                        }
                    }
                }
            }
        }

        Ok(plugins)
    }

    /// Execute a search request against a specific plugin
    pub async fn search_songs(
        &self,
        manifest: &PluginManifest,
        query: &str,
    ) -> Result<Vec<SongSearchResult>, PluginError> {
        let req = JsonRpcRequest::new(1, "search", SongSearchParams { query: query.to_string() });
        let resp: JsonRpcResponse<Vec<SongSearchResult>> =
            self.run_rpc_request(manifest, &req).await?;

        if let Some(err) = resp.error {
            return Err(PluginError::RpcError {
                code: err.code,
                message: err.message,
            });
        }

        Ok(resp.result.unwrap_or_default())
    }

    /// Execute a download request against a specific plugin
    pub async fn download_song(
        &self,
        manifest: &PluginManifest,
        song_id: &str,
        target_directory: &str,
    ) -> Result<SongDownloadResult, PluginError> {
        let req = JsonRpcRequest::new(
            2,
            "download",
            SongDownloadParams {
                song_id: song_id.to_string(),
                target_directory: target_directory.to_string(),
            },
        );
        let resp: JsonRpcResponse<SongDownloadResult> =
            self.run_rpc_request(manifest, &req).await?;

        if let Some(err) = resp.error {
            return Err(PluginError::RpcError {
                code: err.code,
                message: err.message,
            });
        }

        resp.result.ok_or_else(|| {
            PluginError::ExecutionFailed("Missing result in plugin response".to_string())
        })
    }

    async fn run_rpc_request<Req: serde::Serialize, Resp: serde::de::DeserializeOwned>(
        &self,
        manifest: &PluginManifest,
        request: &Req,
    ) -> Result<Resp, PluginError> {
        let entrypoint_path = manifest.root_dir.join(&manifest.entrypoint);
        if !entrypoint_path.exists() {
            return Err(PluginError::ExecutionFailed(format!(
                "Plugin entrypoint not found: {}",
                entrypoint_path.display()
            )));
        }

        let serialized_request = serde_json::to_string(request)?;

        // Choose runner based on file extension
        let ext = entrypoint_path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");

        let mut cmd = match ext {
            "py" => {
                let mut c = Command::new("python3");
                c.arg(&entrypoint_path);
                c
            }
            "sh" => {
                let mut c = Command::new("sh");
                c.arg(&entrypoint_path);
                c
            }
            "js" => {
                let mut c = Command::new("node");
                c.arg(&entrypoint_path);
                c
            }
            _ => Command::new(&entrypoint_path),
        };

        cmd.current_dir(&manifest.root_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(PluginError::Io)?;

        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(serialized_request.as_bytes()).await?;
            stdin.write_all(b"\n").await?;
            stdin.flush().await?;
        }

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| PluginError::ExecutionFailed("Failed to capture stdout".into()))?;

        let mut reader = BufReader::new(stdout).lines();

        // 30 second timeout for external plugin responses
        let line = tokio::time::timeout(Duration::from_secs(30), reader.next_line())
            .await
            .map_err(|_| PluginError::Timeout)?
            .map_err(PluginError::Io)?
            .ok_or_else(|| PluginError::ExecutionFailed("Plugin returned empty output".into()))?;

        let parsed: Resp = serde_json::from_str(&line)?;
        Ok(parsed)
    }
}
