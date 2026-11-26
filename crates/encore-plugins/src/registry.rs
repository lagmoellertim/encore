use crate::install::{
    compute_file_sha256, inspect_zip, install_zip, remove_plugin, InstallError, ZipInfo,
};
use crate::manifest::{resolve_command, Manifest, OptionSpec};
use crate::options::{
    load_options_for_frontend, load_options_for_plugin, save_plugin_options, OptionsError,
};
use encore_store::{PluginStateRecord, Store, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PluginStatus {
    Off,
    Ready,
    Running,
    Unavailable,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub state: PluginStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Whether Settings can turn the plugin on: false when it is unavailable or two plugins share its id.
    pub can_turn_on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readiness: Option<crate::protocol::PluginReadiness>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::manifest::SourceSpec>,
    pub options: Vec<OptionSpec>,
}

#[derive(Debug, Clone)]
pub struct PluginPaths {
    pub plugins_root: PathBuf,
    pub data_root: PathBuf,
    pub cache_root: PathBuf,
    /// The app's logs folder (`<app data>/logs`): `encore.log` and `plugins/<id>.log`.
    pub logs_root: PathBuf,
}

pub fn compute_command_hash(manifest: &Manifest, plugin_dir: &Path, is_windows: bool) -> String {
    let run_cmd_hash = if let Some((_, run_entry)) =
        manifest.run_for_target(std::env::consts::OS, std::env::consts::ARCH)
    {
        if run_entry.command.contains('/') || (is_windows && run_entry.command.contains('\\')) {
            if let Ok(resolved) = resolve_command(&run_entry.command, plugin_dir, is_windows) {
                compute_file_sha256(&resolved).unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    let setup_cmd_hash = if let Some((_, setup_entry)) =
        manifest.setup_for_target(std::env::consts::OS, std::env::consts::ARCH)
    {
        if setup_entry.command.contains('/') || (is_windows && setup_entry.command.contains('\\')) {
            if let Ok(resolved) = resolve_command(&setup_entry.command, plugin_dir, is_windows) {
                compute_file_sha256(&resolved).unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    if setup_cmd_hash.is_empty() {
        run_cmd_hash
    } else {
        format!("{run_cmd_hash}:{setup_cmd_hash}")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("Plugin '{0}' not found")]
    NotFound(String),
    #[error("Cannot enable plugin: {0}")]
    CannotEnable(String),
    #[error("Store error: {0}")]
    Store(#[from] StoreError),
    #[error("Install error: {0}")]
    Install(#[from] InstallError),
    #[error("Options error: {0}")]
    Options(#[from] OptionsError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Clone)]
pub struct PluginRegistry {
    paths: PluginPaths,
    store: Store,
}

impl PluginRegistry {
    pub fn new(paths: PluginPaths, store: Store) -> Self {
        Self { paths, store }
    }

    pub fn paths(&self) -> &PluginPaths {
        &self.paths
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    /// Scan plugins_root and return all detected plugins with their evaluated state.
    pub fn scan(&self) -> Vec<PluginInfo> {
        let mut results = Vec::new();
        let plugins_root = &self.paths.plugins_root;

        if !plugins_root.exists() {
            let _ = fs::create_dir_all(plugins_root);
        }

        let entries = match fs::read_dir(plugins_root) {
            Ok(iter) => iter,
            Err(e) => {
                tracing::warn!(
                    "Failed to read plugins directory {}: {e}",
                    plugins_root.display()
                );
                return results;
            }
        };

        // 1. Collect candidate plugin directories (skip folders starting with .)
        let mut candidates = Vec::new();
        for entry in entries.flatten() {
            let file_type = match entry.file_type() {
                Ok(ft) => ft,
                Err(_) => continue,
            };
            if !file_type.is_dir() {
                continue;
            }

            let file_name = entry.file_name().to_string_lossy().to_string();
            if file_name.starts_with('.') {
                continue;
            }

            candidates.push((file_name, entry.path()));
        }

        // Sort candidates by folder name for deterministic order
        candidates.sort_by(|a, b| a.0.cmp(&b.0));

        // 2. Parse manifests and detect invalid manifests
        #[allow(clippy::large_enum_variant)] // Short-lived local enum over a single folder scan.
        enum ParsedFolder {
            Valid(Manifest, PathBuf),
            Invalid {
                folder_name: String,
                error_msg: String,
            },
        }

        let mut parsed_folders = Vec::new();
        let mut id_counts: HashMap<String, usize> = HashMap::new();

        for (folder_name, folder_path) in candidates {
            let toml_path = folder_path.join("plugin.toml");
            if !toml_path.is_file() {
                parsed_folders.push(ParsedFolder::Invalid {
                    folder_name,
                    error_msg: "Missing plugin.toml".to_string(),
                });
                continue;
            }

            match Manifest::load_from_dir(&folder_path) {
                Ok(manifest) => {
                    *id_counts.entry(manifest.plugin.id.clone()).or_insert(0) += 1;
                    parsed_folders.push(ParsedFolder::Valid(manifest, folder_path));
                }
                Err(err) => {
                    parsed_folders.push(ParsedFolder::Invalid {
                        folder_name,
                        error_msg: err.to_string(),
                    });
                }
            }
        }

        // 3. Process parsed folders into PluginInfo items
        for item in parsed_folders {
            match item {
                ParsedFolder::Invalid {
                    folder_name,
                    error_msg,
                } => {
                    results.push(PluginInfo {
                        id: folder_name.clone(),
                        name: folder_name,
                        version: "0.0.0".to_string(),
                        description: None,
                        homepage: None,
                        icon: None,
                        state: PluginStatus::Error,
                        can_turn_on: false,
                        message: Some(error_msg),
                        readiness: None,
                        target: None,
                        source: None,
                        options: Vec::new(),
                    });
                }
                ParsedFolder::Valid(manifest, folder_path) => {
                    let id = &manifest.plugin.id;
                    // Check duplicate ID
                    if id_counts.get(id).copied().unwrap_or(0) > 1 {
                        results.push(PluginInfo {
                            id: id.clone(),
                            name: manifest.plugin.name.clone(),
                            version: manifest.plugin.version.to_string(),
                            description: manifest.plugin.description.clone(),
                            homepage: manifest.plugin.homepage.clone(),
                            icon: None,
                            state: PluginStatus::Error,
                            can_turn_on: false,
                            message: Some(format!("Two plugins use the id {id}")),
                            readiness: None,
                            target: None,
                            source: manifest.source.clone(),
                            options: manifest.options.clone(),
                        });
                        continue;
                    }

                    // Check run target
                    let target_info =
                        manifest.run_for_target(std::env::consts::OS, std::env::consts::ARCH);
                    let (target_key, run_entry) = match target_info {
                        Some((k, e)) => (k.to_string(), e),
                        None => {
                            results.push(PluginInfo {
                                id: id.clone(),
                                name: manifest.plugin.name.clone(),
                                version: manifest.plugin.version.to_string(),
                                description: manifest.plugin.description.clone(),
                                homepage: manifest.plugin.homepage.clone(),
                                icon: manifest
                                    .plugin
                                    .icon
                                    .as_ref()
                                    .map(|i| folder_path.join(i).to_string_lossy().to_string()),
                                state: PluginStatus::Unavailable,
                                can_turn_on: false,
                                message: Some("Not available on this computer".to_string()),
                                readiness: None,
                                target: None,
                                source: manifest.source.clone(),
                                options: manifest.options.clone(),
                            });
                            continue;
                        }
                    };

                    // Check command resolution
                    let is_windows = cfg!(target_os = "windows");
                    let _resolved_cmd =
                        match resolve_command(&run_entry.command, &folder_path, is_windows) {
                            Ok(p) => p,
                            Err(_) => {
                                results.push(PluginInfo {
                                    id: id.clone(),
                                    name: manifest.plugin.name.clone(),
                                    version: manifest.plugin.version.to_string(),
                                    description: manifest.plugin.description.clone(),
                                    homepage: manifest.plugin.homepage.clone(),
                                    icon: manifest
                                        .plugin
                                        .icon
                                        .as_ref()
                                        .map(|i| folder_path.join(i).to_string_lossy().to_string()),
                                    state: PluginStatus::Unavailable,
                                    can_turn_on: false,
                                    message: Some(format!("Needs {}", run_entry.command)),
                                    readiness: None,
                                    target: Some(target_key),
                                    source: manifest.source.clone(),
                                    options: manifest.options.clone(),
                                });
                                continue;
                            }
                        };

                    // Trust & hash verification
                    let manifest_file = folder_path.join("plugin.toml");
                    let current_manifest_hash =
                        compute_file_sha256(&manifest_file).unwrap_or_default();
                    let current_cmd_hash =
                        compute_command_hash(&manifest, &folder_path, is_windows);

                    let stored_state = self.store.get_plugin_state(id).unwrap_or(None);

                    let (state, message) = match stored_state {
                        None => (PluginStatus::Off, None),
                        Some(rec) => {
                            if !rec.enabled {
                                (PluginStatus::Off, None)
                            } else if rec.manifest_sha256 != current_manifest_hash
                                || rec.command_sha256 != current_cmd_hash
                            {
                                // Hashes changed: turn it off and notify
                                let _ = self.store.set_plugin_state(&PluginStateRecord {
                                    id: id.clone(),
                                    enabled: false,
                                    manifest_sha256: rec.manifest_sha256,
                                    command_sha256: rec.command_sha256,
                                });
                                (
                                    PluginStatus::Off,
                                    Some(format!(
                                        "{} changed. Turn it on again to use it.",
                                        manifest.plugin.name
                                    )),
                                )
                            } else {
                                (PluginStatus::Ready, None)
                            }
                        }
                    };

                    let icon_url = manifest
                        .plugin
                        .icon
                        .as_ref()
                        .map(|i| folder_path.join(i).to_string_lossy().to_string());

                    results.push(PluginInfo {
                        id: id.clone(),
                        name: manifest.plugin.name.clone(),
                        version: manifest.plugin.version.to_string(),
                        description: manifest.plugin.description.clone(),
                        homepage: manifest.plugin.homepage.clone(),
                        icon: icon_url,
                        state,
                        can_turn_on: true,
                        message,
                        readiness: None,
                        target: Some(target_key),
                        source: manifest.source.clone(),
                        options: manifest.options.clone(),
                    });
                }
            }
        }

        // 4. In debug builds, include echo and fake-source plugins if ENCORE_FAKE_PLUGINS=1
        //    or ONLY fake-source if ENCORE_FAKE_SOURCES=1
        #[cfg(debug_assertions)]
        {
            if std::env::var("ENCORE_FAKE_SOURCES").as_deref() == Ok("1") {
                results.clear();
                if let Ok(fake_manifest) = Manifest::parse(crate::FAKE_SOURCE_MANIFEST_TOML) {
                    let fake_info = PluginInfo {
                        id: fake_manifest.plugin.id.clone(),
                        name: fake_manifest.plugin.name.clone(),
                        version: fake_manifest.plugin.version.to_string(),
                        description: fake_manifest.plugin.description.clone(),
                        homepage: fake_manifest.plugin.homepage.clone(),
                        icon: None,
                        state: PluginStatus::Ready,
                        can_turn_on: true,
                        message: None,
                        readiness: Some(crate::protocol::PluginReadiness {
                            ready: false,
                            message: Some("Starting fake source".to_string()),
                            progress: None,
                            action: None,
                        }),
                        target: Some("default".to_string()),
                        source: fake_manifest.source.clone(),
                        options: fake_manifest.options.clone(),
                    };
                    results.push(fake_info);
                }
            } else if std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1") {
                if let Ok(echo_manifest) = Manifest::parse(crate::ECHO_MANIFEST_TOML) {
                    let echo_info = PluginInfo {
                        id: echo_manifest.plugin.id.clone(),
                        name: echo_manifest.plugin.name.clone(),
                        version: echo_manifest.plugin.version.to_string(),
                        description: echo_manifest.plugin.description.clone(),
                        homepage: echo_manifest.plugin.homepage.clone(),
                        icon: None,
                        state: PluginStatus::Ready,
                        can_turn_on: true,
                        message: None,
                        readiness: None,
                        target: Some("default".to_string()),
                        source: None,
                        options: echo_manifest.options.clone(),
                    };
                    results.push(echo_info);
                }
                if let Ok(fake_manifest) = Manifest::parse(crate::FAKE_SOURCE_MANIFEST_TOML) {
                    let fake_info = PluginInfo {
                        id: fake_manifest.plugin.id.clone(),
                        name: fake_manifest.plugin.name.clone(),
                        version: fake_manifest.plugin.version.to_string(),
                        description: fake_manifest.plugin.description.clone(),
                        homepage: fake_manifest.plugin.homepage.clone(),
                        icon: None,
                        state: PluginStatus::Ready,
                        can_turn_on: true,
                        message: None,
                        readiness: None,
                        target: Some("default".to_string()),
                        source: fake_manifest.source.clone(),
                        options: fake_manifest.options.clone(),
                    };
                    results.push(fake_info);
                }
            }
        }

        results
    }

    /// Turn a plugin on or off.
    /// When turning on: calculates and saves SHA-256 of plugin.toml and chosen command.
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<PluginInfo, RegistryError> {
        let plugins = self.scan();
        let plugin = plugins
            .iter()
            .find(|p| p.id == id)
            .cloned()
            .ok_or_else(|| RegistryError::NotFound(id.to_string()))?;

        // Debug-only test plugins have no folder and are always ready (scan), so there's nothing to trust or store.
        #[cfg(debug_assertions)]
        if on && self.is_synthetic(id) {
            let mut updated = plugin;
            updated.state = PluginStatus::Ready;
            updated.message = None;
            updated.readiness = None;
            return Ok(updated);
        }

        if on {
            if plugin.state == PluginStatus::Unavailable
                || (plugin.state == PluginStatus::Error
                    && plugin.message.as_deref() != Some("Setup failed"))
            {
                return Err(RegistryError::CannotEnable(
                    plugin
                        .message
                        .clone()
                        .unwrap_or_else(|| "Plugin is not runnable".to_string()),
                ));
            }

            let plugin_dir = self.paths.plugins_root.join(id);
            let manifest_path = plugin_dir.join("plugin.toml");
            let manifest_hash = compute_file_sha256(&manifest_path)?;

            let manifest = Manifest::load_from_dir(&plugin_dir)
                .map_err(|e| RegistryError::CannotEnable(e.to_string()))?;

            let _ = manifest
                .run_for_target(std::env::consts::OS, std::env::consts::ARCH)
                .ok_or_else(|| {
                    RegistryError::CannotEnable("Not available on this computer".to_string())
                })?;

            let is_windows = cfg!(target_os = "windows");
            let cmd_hash = compute_command_hash(&manifest, &plugin_dir, is_windows);

            self.store.set_plugin_state(&PluginStateRecord {
                id: id.to_string(),
                enabled: true,
                manifest_sha256: manifest_hash,
                command_sha256: cmd_hash,
            })?;

            let mut updated = plugin;
            updated.state = PluginStatus::Ready;
            updated.message = None;
            updated.readiness = None;
            Ok(updated)
        } else {
            let existing = self
                .store
                .get_plugin_state(id)?
                .unwrap_or_else(|| PluginStateRecord {
                    id: id.to_string(),
                    enabled: false,
                    manifest_sha256: String::new(),
                    command_sha256: String::new(),
                });

            self.store.set_plugin_state(&PluginStateRecord {
                id: id.to_string(),
                enabled: false,
                manifest_sha256: existing.manifest_sha256,
                command_sha256: existing.command_sha256,
            })?;

            let mut updated = plugin;
            updated.state = PluginStatus::Off;
            updated.message = None;
            updated.readiness = None;
            Ok(updated)
        }
    }

    pub fn inspect_zip(&self, zip_path: &Path) -> Result<ZipInfo, InstallError> {
        inspect_zip(zip_path, &self.paths.cache_root)
    }

    pub fn install_zip(&self, zip_path: &Path) -> Result<PluginInfo, InstallError> {
        install_zip(
            zip_path,
            &self.paths.plugins_root,
            &self.paths.cache_root,
            &self.store,
        )
    }

    pub fn remove(&self, id: &str) -> Result<(), InstallError> {
        let result = remove_plugin(
            id,
            &self.paths.plugins_root,
            &self.paths.data_root,
            &self.paths.cache_root,
            &self.store,
        );
        if result.is_ok() {
            crate::plugin_log::remove_logs(&self.paths.logs_root, id);
        }
        result
    }

    pub fn get_options_for_frontend(
        &self,
        id: &str,
    ) -> Result<HashMap<String, Value>, OptionsError> {
        let manifest = self.load_manifest(id)?;
        let stored = self.store.get_plugin_options(id)?;
        Ok(load_options_for_frontend(&manifest, &stored))
    }

    pub fn get_options_for_plugin(&self, id: &str) -> Result<HashMap<String, Value>, OptionsError> {
        let manifest = self.load_manifest(id)?;
        let stored = self.store.get_plugin_options(id)?;
        Ok(load_options_for_plugin(&manifest, &stored))
    }

    pub fn set_options(
        &self,
        id: &str,
        values: &HashMap<String, Value>,
    ) -> Result<HashMap<String, Value>, OptionsError> {
        let manifest = self.load_manifest(id)?;
        save_plugin_options(&self.store, &manifest, values)
    }

    /// The debug-only echo and fake source plugins, which are served without a folder in `plugins_root`.
    #[cfg(debug_assertions)]
    fn is_synthetic(&self, id: &str) -> bool {
        (id == "echo" && std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1"))
            || (id == "fake-source"
                && (std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1")
                    || std::env::var("ENCORE_FAKE_SOURCES").as_deref() == Ok("1")))
    }

    pub fn load_manifest(&self, id: &str) -> Result<Manifest, OptionsError> {
        #[cfg(debug_assertions)]
        {
            if id == "echo" && std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1") {
                return Manifest::parse(crate::ECHO_MANIFEST_TOML)
                    .map_err(|e| OptionsError::general(e.to_string()));
            }
            if id == "fake-source"
                && (std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1")
                    || std::env::var("ENCORE_FAKE_SOURCES").as_deref() == Ok("1"))
            {
                return Manifest::parse(crate::FAKE_SOURCE_MANIFEST_TOML)
                    .map_err(|e| OptionsError::general(e.to_string()));
            }
        }

        let dir = self.paths.plugins_root.join(id);
        Manifest::load_from_dir(&dir).map_err(|e| OptionsError::general(e.to_string()))
    }
}
