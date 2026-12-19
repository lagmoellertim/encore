//! Plugin protocol message types and OpenRPC document generation.
//!
//! Implements plugin JSON-RPC message types and OpenRPC document publishing.
//! Every message between Encore and plugins has a strong Rust type with schemars JsonSchema derivation.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::manifest::SUPPORTED_API_VERSION;

/// Request identifier in JSON-RPC 2.0 (number or string).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RequestId {
    Number(i64),
    String(String),
}

impl From<i64> for RequestId {
    fn from(n: i64) -> Self {
        RequestId::Number(n)
    }
}

impl From<&str> for RequestId {
    fn from(s: &str) -> Self {
        RequestId::String(s.to_string())
    }
}

impl From<String> for RequestId {
    fn from(s: String) -> Self {
        RequestId::String(s)
    }
}

impl From<crate::codec::Id> for RequestId {
    fn from(id: crate::codec::Id) -> Self {
        match id {
            crate::codec::Id::Number(n) => RequestId::Number(n),
            crate::codec::Id::String(s) => RequestId::String(s),
        }
    }
}

impl From<RequestId> for crate::codec::Id {
    fn from(id: RequestId) -> Self {
        match id {
            RequestId::Number(n) => crate::codec::Id::Number(n),
            RequestId::String(s) => crate::codec::Id::String(s),
        }
    }
}

/// Host application information sent in `initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

/// Host platform information sent in `initialize`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: String,
    pub arch: String,
}

/// Host-provided external tools available to the plugin (e.g. ffmpeg path).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PluginTools {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ffmpeg: Option<PathBuf>,
}

/// Parameters for the `initialize` request (host -> plugin).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InitializeParams {
    pub api: u32,
    pub app: AppInfo,
    pub platform: PlatformInfo,
    pub locale: String,
    pub plugin_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<PluginTools>,
    pub options: Value,
}

/// Plugin readiness reported in `initialize` response or `readiness/changed` notification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PluginReadiness {
    pub ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

/// Result returned by plugin for `initialize` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InitializeResult {
    pub api: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readiness: Option<PluginReadiness>,
}

/// Parameters for `options/apply` request (host -> plugin).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct OptionsApplyParams {
    pub options: Value,
}

/// Parameters for `log` notification (plugin -> host).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct LogParams {
    pub level: String,
    pub message: String,
}

/// Parameters for `$/cancel` notification (host -> plugin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CancelParams {
    pub id: RequestId,
}

/// Parameters for `shutdown` request (host -> plugin).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShutdownParams {}

/// Parameters for `search` request (host -> plugin).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchParams {
    /// Language requested before pagination when `source.metadata_filters` is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Genre requested before pagination when `source.metadata_filters` is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    /// First year of a decade, e.g. 2020 for 2020–2029. Sources declaring
    /// `source.decade_filter` apply this before sorting and pagination.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decade: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<String>,
    pub limit: u32,
}

/// A song result returned by a song source plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SourceResult {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub golden_notes: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duet: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_video: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<String>,
}

/// Result returned by plugin for `search` request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub results: Vec<SourceResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
}

/// Parameters for `download` request (host -> plugin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DownloadParams {
    pub result_id: String,
    pub staging_dir: PathBuf,
}

/// Result returned by plugin for `download` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DownloadResult {
    pub notes: String,
}

/// Individual step reported in `download/progress`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStep {
    pub id: String,
    pub name: String,
}

/// Parameters for `download/progress` notification (plugin -> host).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressParams {
    pub request_id: RequestId,
    pub step: DownloadStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fraction: Option<f64>,
    /// The plugin's whole part of the download so far, 0 to 1. Never goes down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overall: Option<f64>,
}

/// Generates the OpenRPC 1.3 document for the Encore plugin protocol.
pub fn generate_openrpc_document() -> Value {
    let settings = schemars::gen::SchemaSettings::draft07().with(|s| {
        s.option_nullable = false;
        s.option_add_null_type = false;
        s.definitions_path = "#/components/schemas/".to_string();
    });
    let mut gen = settings.into_generator();

    // Register all types in schemas
    let _ = gen.subschema_for::<InitializeParams>();
    let _ = gen.subschema_for::<InitializeResult>();
    let _ = gen.subschema_for::<PluginReadiness>();
    let _ = gen.subschema_for::<OptionsApplyParams>();
    let _ = gen.subschema_for::<LogParams>();
    let _ = gen.subschema_for::<CancelParams>();
    let _ = gen.subschema_for::<ShutdownParams>();
    let _ = gen.subschema_for::<SearchParams>();
    let _ = gen.subschema_for::<SearchResult>();
    let _ = gen.subschema_for::<SourceResult>();
    let _ = gen.subschema_for::<DownloadParams>();
    let _ = gen.subschema_for::<DownloadResult>();
    let _ = gen.subschema_for::<DownloadProgressParams>();

    let raw_schemas = gen.take_definitions();
    let mut schemas_map = BTreeMap::new();
    for (name, schema) in raw_schemas {
        schemas_map.insert(name, serde_json::to_value(schema).unwrap_or(Value::Null));
    }

    json!({
        "openrpc": "1.3.2",
        "info": {
            "title": "Encore Plugin Protocol",
            "version": SUPPORTED_API_VERSION.to_string(),
            "description": "JSON-RPC 2.0 protocol for Encore plugins and song sources."
        },
        "methods": [
            {
                "name": "initialize",
                "summary": "Initialize plugin (host -> plugin)",
                "description": "Host to plugin. Always the first request sent when starting a plugin process. Answered by the plugin.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Initialization parameters",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/InitializeParams"
                        }
                    }
                ],
                "result": {
                    "name": "result",
                    "description": "Initialization result with API version and optional readiness",
                    "schema": {
                        "$ref": "#/components/schemas/InitializeResult"
                    }
                }
            },
            {
                "name": "readiness/changed",
                "summary": "Plugin readiness changed (plugin -> host)",
                "description": "Plugin to host notification whenever readiness changes.",
                "tags": [{ "name": "plugin-to-host" }],
                "x-direction": "plugin-to-host",
                "params": [
                    {
                        "name": "params",
                        "description": "Current readiness state",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/PluginReadiness"
                        }
                    }
                ]
            },
            {
                "name": "options/apply",
                "summary": "Apply plugin options (host -> plugin)",
                "description": "Host to plugin. Sent when options are changed in Settings. Answered by the plugin.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Option key-value map",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/OptionsApplyParams"
                        }
                    }
                ],
                "result": {
                    "name": "result",
                    "description": "Empty response acknowledging options applied",
                    "schema": {
                        "type": "null"
                    }
                }
            },
            {
                "name": "log",
                "summary": "Log notification (plugin -> host)",
                "description": "Plugin to host notification for messages that should reach the app log at a given level.",
                "tags": [{ "name": "plugin-to-host" }],
                "x-direction": "plugin-to-host",
                "params": [
                    {
                        "name": "params",
                        "description": "Log message parameters",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/LogParams"
                        }
                    }
                ]
            },
            {
                "name": "$/cancel",
                "summary": "Cancel request notification (host -> plugin)",
                "description": "Host to plugin notification when the host no longer needs a request's answer.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Cancellation parameters naming the request id",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/CancelParams"
                        }
                    }
                ]
            },
            {
                "name": "shutdown",
                "summary": "Shutdown plugin (host -> plugin)",
                "description": "Host to plugin. Tells the plugin process to shut down cleanly. Answered by the plugin.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Shutdown parameters",
                        "schema": {
                            "$ref": "#/components/schemas/ShutdownParams"
                        }
                    }
                ],
                "result": {
                    "name": "result",
                    "description": "Empty response acknowledging shutdown",
                    "schema": {
                        "type": "null"
                    }
                }
            },
            {
                "name": "search",
                "summary": "Search or browse songs (host -> plugin)",
                "description": "Host to plugin. Query text, sort order, or both. Answered by the plugin.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Search and pagination parameters",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/SearchParams"
                        }
                    }
                ],
                "result": {
                    "name": "result",
                    "description": "Matching song results and pagination cursor",
                    "schema": {
                        "$ref": "#/components/schemas/SearchResult"
                    }
                }
            },
            {
                "name": "download",
                "summary": "Download song into staging folder (host -> plugin)",
                "description": "Host to plugin. Leaves a ready song folder in stagingDir. Answered by the plugin.",
                "tags": [{ "name": "host-to-plugin" }],
                "x-direction": "host-to-plugin",
                "params": [
                    {
                        "name": "params",
                        "description": "Download parameters naming the resultId and stagingDir",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/DownloadParams"
                        }
                    }
                ],
                "result": {
                    "name": "result",
                    "description": "Result naming the relative txt file path",
                    "schema": {
                        "$ref": "#/components/schemas/DownloadResult"
                    }
                }
            },
            {
                "name": "download/progress",
                "summary": "Download progress notification (plugin -> host)",
                "description": "Plugin to host notification reporting current download step and fraction.",
                "tags": [{ "name": "plugin-to-host" }],
                "x-direction": "plugin-to-host",
                "params": [
                    {
                        "name": "params",
                        "description": "Download progress parameters",
                        "required": true,
                        "schema": {
                            "$ref": "#/components/schemas/DownloadProgressParams"
                        }
                    }
                ]
            }
        ],
        "components": {
            "schemas": schemas_map
        }
    })
}

/// Exports the OpenRPC document to the specified file path.
pub fn export_openrpc_document(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let doc = generate_openrpc_document();
    let json = serde_json::to_string_pretty(&doc).map_err(std::io::Error::other)?;
    std::fs::write(path, format!("{json}\n"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openrpc_document_structure() {
        let doc = generate_openrpc_document();
        assert_eq!(doc["openrpc"], "1.3.2");
        assert_eq!(doc["info"]["version"], "1");

        let methods = doc["methods"].as_array().expect("methods array");
        assert_eq!(methods.len(), 9, "must have exactly 9 methods");

        let method_names: Vec<&str> = methods
            .iter()
            .map(|m| m["name"].as_str().expect("method name"))
            .collect();

        assert_eq!(
            method_names,
            vec![
                "initialize",
                "readiness/changed",
                "options/apply",
                "log",
                "$/cancel",
                "shutdown",
                "search",
                "download",
                "download/progress",
            ]
        );

        // Verify notifications have no result
        for notif_name in ["readiness/changed", "log", "$/cancel", "download/progress"] {
            let m = methods.iter().find(|m| m["name"] == notif_name).unwrap();
            assert!(
                m.get("result").is_none(),
                "notification {notif_name} must not have a result"
            );
            assert!(
                m.get("x-direction").is_some(),
                "{notif_name} must have x-direction"
            );
        }

        // Verify request-response methods have result
        for req_name in [
            "initialize",
            "options/apply",
            "shutdown",
            "search",
            "download",
        ] {
            let m = methods.iter().find(|m| m["name"] == req_name).unwrap();
            assert!(
                m.get("result").is_some(),
                "request {req_name} must have a result"
            );
            assert!(
                m.get("x-direction").is_some(),
                "{req_name} must have x-direction"
            );
        }

        let schemas = doc["components"]["schemas"]
            .as_object()
            .expect("schemas object");
        for required_type in [
            "InitializeParams",
            "InitializeResult",
            "PluginReadiness",
            "OptionsApplyParams",
            "LogParams",
            "CancelParams",
            "SearchParams",
            "SearchResult",
            "SourceResult",
            "DownloadParams",
            "DownloadResult",
            "DownloadProgressParams",
        ] {
            assert!(
                schemas.contains_key(required_type),
                "components.schemas must contain {required_type}"
            );
        }
    }

    #[test]
    fn test_source_result_minimal_validation() {
        let minimal_json = json!({
            "id": "11873",
            "title": "Bohemian Rhapsody",
            "artist": "Queen"
        });

        let parsed: Result<SourceResult, _> = serde_json::from_value(minimal_json.clone());
        assert!(
            parsed.is_ok(),
            "SourceResult with only id, title, artist must deserialize"
        );
        let res = parsed.unwrap();
        assert_eq!(res.id, "11873");
        assert_eq!(res.title, "Bohemian Rhapsody");
        assert_eq!(res.artist, "Queen");
        assert!(res.cover.is_none());
        assert!(res.rating.is_none());

        // Validate required fields in schema
        let doc = generate_openrpc_document();
        let source_schema = &doc["components"]["schemas"]["SourceResult"];
        let required = source_schema["required"]
            .as_array()
            .expect("required array");
        let required_keys: Vec<&str> = required.iter().map(|k| k.as_str().unwrap()).collect();
        assert_eq!(required_keys, vec!["artist", "id", "title"]);
    }
}
