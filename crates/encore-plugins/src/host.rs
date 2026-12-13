//! High-level PluginHost API coordinating registry, storage, and processes.

use parking_lot::Mutex;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

use crate::install::{InstallError, ZipInfo};
use crate::manifest::{resolve_command, Manifest, OptionType};
use crate::options::OptionsError;
use crate::plugin_log::PluginLog;
use crate::process::{
    extract_passwords, redact_passwords, Notification, PluginError, PluginProcess, ProcessConfig,
    ProcessState,
};
use crate::registry::{PluginInfo, PluginPaths, PluginRegistry, PluginStatus, RegistryError};

#[derive(Debug, Clone, PartialEq)]
enum SetupStatus {
    Running,
    Failed(String),
}

#[derive(Clone)]
pub struct PluginHost {
    registry: PluginRegistry,
    processes: Arc<Mutex<HashMap<String, PluginProcess>>>,
    setup_states: Arc<Mutex<HashMap<String, SetupStatus>>>,
    /// The last folder scan: the host scans at start and on rescan; install, enable and remove refresh it.
    /// Scanning reads every manifest and hashes every plugin program, so requests never trigger it.
    scanned: Arc<Mutex<Option<Vec<PluginInfo>>>>,
    /// A plugin's id whenever its process state changes, for `plugins_changed`.
    changes: broadcast::Sender<String>,
    /// Overrides the default request timeout of every plugin process (set by tests); None keeps 30 s.
    default_request_timeout: Arc<Mutex<Option<Duration>>>,
}

impl PluginHost {
    pub fn new(paths: PluginPaths, store: encore_store::Store) -> Self {
        Self::from_registry(PluginRegistry::new(paths, store))
    }

    pub fn from_registry(registry: PluginRegistry) -> Self {
        let (changes, _) = broadcast::channel(64);
        Self {
            registry,
            processes: Arc::new(Mutex::new(HashMap::new())),
            setup_states: Arc::new(Mutex::new(HashMap::new())),
            scanned: Arc::new(Mutex::new(None)),
            changes,
            default_request_timeout: Arc::new(Mutex::new(None)),
        }
    }

    /// Gets a plugin's id each time its process starts, crashes or stops, so the app can send `plugins_changed`.
    pub fn subscribe_changes(&self) -> broadcast::Receiver<String> {
        self.changes.subscribe()
    }

    /// Changes the default request timeout of every plugin process, running ones included (tests lower it to stay fast).
    pub fn set_default_request_timeout(&self, timeout: Duration) {
        *self.default_request_timeout.lock() = Some(timeout);
        for proc in self.processes.lock().values() {
            proc.set_default_request_timeout(timeout);
        }
    }

    /// The cached scan, scanning first if there is none.
    fn scanned(&self) -> Vec<PluginInfo> {
        let mut cache = self.scanned.lock();
        if cache.is_none() {
            *cache = Some(self.registry.scan());
        }
        cache.as_ref().cloned().unwrap_or_default()
    }

    /// Scans the folder again (after install, enable, remove and rescan).
    fn refresh(&self) {
        let fresh = self.registry.scan();
        *self.scanned.lock() = Some(fresh);
    }

    pub fn registry(&self) -> &PluginRegistry {
        &self.registry
    }

    /// List all detected plugins, reflecting current process states.
    pub fn list(&self) -> Vec<PluginInfo> {
        let mut plugins = self.scanned();
        let procs = self.processes.lock().clone();
        let setup_states = self.setup_states.lock().clone();

        for plugin in &mut plugins {
            if let Some(status) = setup_states.get(&plugin.id) {
                match status {
                    SetupStatus::Running => {
                        plugin.readiness = Some(crate::protocol::PluginReadiness {
                            ready: false,
                            message: Some("Installing what it needs".to_string()),
                            progress: None,
                            action: None,
                        });
                    }
                    SetupStatus::Failed(err) => {
                        plugin.state = PluginStatus::Error;
                        plugin.message = Some(err.clone());
                        plugin.readiness = None;
                        // Turning it on again runs setup again.
                        plugin.can_turn_on = true;
                    }
                }
            } else if let Some(proc) = procs.get(&plugin.id) {
                match proc.state() {
                    ProcessState::Running => {
                        plugin.state = PluginStatus::Running;
                        plugin.readiness = proc.readiness();
                    }
                    ProcessState::Error(err) => {
                        plugin.state = PluginStatus::Error;
                        plugin.message = Some(err);
                        plugin.readiness = None;
                        // Turning it on again starts it afresh.
                        plugin.can_turn_on = true;
                    }
                    ProcessState::Unavailable(err) => {
                        plugin.state = PluginStatus::Unavailable;
                        plugin.message = Some(err);
                        plugin.readiness = None;
                        plugin.can_turn_on = false;
                    }
                    ProcessState::Ready => {
                        plugin.readiness = proc.readiness();
                    }
                }
            }
        }
        plugins
    }

    /// Rescan plugins folder and clean up any stopped processes that no longer exist.
    pub async fn rescan(&self) -> Result<(), RegistryError> {
        self.refresh();
        // A plugin that is no longer ready (changed by hand, its folder gone, now invalid) stops.
        let ready: std::collections::HashSet<String> = self
            .scanned()
            .into_iter()
            .filter(|p| matches!(p.state, PluginStatus::Ready | PluginStatus::Running))
            .map(|p| p.id)
            .collect();
        let stopped: Vec<PluginProcess> = {
            let mut procs = self.processes.lock();
            let gone: Vec<String> = procs
                .keys()
                .filter(|id| !ready.contains(*id))
                .cloned()
                .collect();
            gone.into_iter()
                .filter_map(|id| procs.remove(&id))
                .collect()
        };
        for p in stopped {
            let _ = p.stop().await;
        }
        Ok(())
    }

    /// Inspect a zip file without installing it.
    pub fn inspect_zip(&self, path: &Path) -> Result<ZipInfo, InstallError> {
        self.registry.inspect_zip(path)
    }

    /// Install or update a plugin from a zip file.
    /// If a process for this plugin is running, stops it first.
    pub async fn install_zip(&self, path: &Path) -> Result<PluginInfo, InstallError> {
        let inspect = self.registry.inspect_zip(path)?;
        let id = inspect.manifest.plugin.id;

        // Clear any previous setup state
        {
            let mut states = self.setup_states.lock();
            states.remove(&id);
        }

        // Stop existing process if running
        let proc = {
            let mut procs = self.processes.lock();
            procs.remove(&id)
        };
        if let Some(p) = proc {
            let _ = p.stop().await;
        }

        let result = self.registry.install_zip(path);
        self.refresh();
        result
    }

    /// Remove a plugin, stopping its process first and deleting all its files & state.
    pub async fn remove(&self, id: &str) -> Result<(), InstallError> {
        {
            let mut states = self.setup_states.lock();
            states.remove(id);
        }
        let proc = {
            let mut procs = self.processes.lock();
            procs.remove(id)
        };
        if let Some(p) = proc {
            let _ = p.stop().await;
        }

        let result = self.registry.remove(id);
        self.refresh();
        result
    }

    /// Turn a plugin on or off. Turning off stops its process.
    pub async fn set_enabled(&self, id: &str, on: bool) -> Result<PluginInfo, RegistryError> {
        if !on {
            {
                let mut states = self.setup_states.lock();
                states.remove(id);
            }
            let proc = {
                let mut procs = self.processes.lock();
                procs.remove(id)
            };
            if let Some(p) = proc {
                let _ = p.stop().await;
            }

            let result = self.registry.set_enabled(id, on);
            self.refresh();
            return result;
        }

        // On turning on: a crashed process is forgotten, with its crash count, and a failed setup is run again.
        // `retry` starts the plugin at once even without a [source] table.
        let stale = self.processes.lock().remove(id);
        let stale_error = stale
            .as_ref()
            .is_some_and(|p| matches!(p.state(), ProcessState::Error(_)));
        let setup_failed = matches!(
            self.setup_states.lock().get(id),
            Some(SetupStatus::Failed(_))
        );
        let retry = stale_error || setup_failed;
        if let Some(p) = stale {
            let _ = p.stop().await;
        }

        // Clear any previous failed setup state
        {
            let mut states = self.setup_states.lock();
            states.remove(id);
        }

        // Check if plugin has a setup entry for this computer
        let manifest = self.registry.load_manifest(id)?;
        let setup_info = manifest.setup_for_target(std::env::consts::OS, std::env::consts::ARCH);

        if let Some((_, setup_entry)) = setup_info {
            let is_windows = cfg!(target_os = "windows");
            let plugin_dir = self.registry.paths().plugins_root.join(id);
            let resolved_cmd = match resolve_command(&setup_entry.command, &plugin_dir, is_windows)
            {
                Ok(p) => p,
                Err(e) => {
                    return Err(RegistryError::CannotEnable(e.to_string()));
                }
            };

            // The setup step's output goes to the plugin's log file as it arrives.
            let log = Arc::new(PluginLog::new(&self.registry.paths().logs_root, id));
            let password_keys: Vec<String> = manifest
                .options
                .iter()
                .filter(|o| o.r#type == OptionType::Password)
                .map(|o| o.key.clone())
                .collect();
            let stored =
                serde_json::to_value(self.registry.get_options_for_plugin(id).unwrap_or_default())
                    .unwrap_or_default();
            let passwords = extract_passwords(&stored, &password_keys);

            // Report readiness "Installing what it needs" while setup runs
            {
                let mut states = self.setup_states.lock();
                states.insert(id.to_string(), SetupStatus::Running);
            }
            let _ = self.changes.send(id.to_string());

            let mut cmd = tokio::process::Command::new(&resolved_cmd);
            #[cfg(windows)]
            cmd.creation_flags(crate::process::CREATE_NO_WINDOW);
            cmd.current_dir(&plugin_dir);
            cmd.args(&setup_entry.args);
            cmd.envs(crate::manifest::bundled_tools_env());
            for (k, v) in &setup_entry.env {
                cmd.env(k, v);
            }
            cmd.stdin(std::process::Stdio::null());
            cmd.stdout(std::process::Stdio::piped());
            cmd.stderr(std::process::Stdio::piped());
            cmd.kill_on_drop(true);

            let mut child = match cmd.spawn() {
                Ok(child) => child,
                Err(e) => {
                    tracing::error!(plugin_id = %id, "Setup failed: {e}");
                    log.write("host", &format!("Setup didn't start: {e}"));
                    log.write("host", "Setup failed");
                    {
                        let mut states = self.setup_states.lock();
                        states.insert(
                            id.to_string(),
                            SetupStatus::Failed("Setup failed".to_string()),
                        );
                    }
                    self.refresh();
                    let _ = self.changes.send(id.to_string());
                    return Err(RegistryError::CannotEnable("Setup failed".to_string()));
                }
            };
            let readers: Vec<_> = [
                child
                    .stdout
                    .take()
                    .map(|out| spawn_setup_reader(out, Arc::clone(&log), passwords.clone())),
                child
                    .stderr
                    .take()
                    .map(|err| spawn_setup_reader(err, Arc::clone(&log), passwords.clone())),
            ]
            .into_iter()
            .flatten()
            .collect();
            let status = child.wait().await;
            for reader in readers {
                let _ = reader.await;
            }

            let succeeded = matches!(&status, Ok(s) if s.success());
            if !succeeded {
                match &status {
                    Ok(s) => match s.code() {
                        Some(code) => log.write("host", &format!("setup exited with code {code}")),
                        None => log.write("host", "setup exited without a code"),
                    },
                    Err(e) => log.write("host", &format!("setup didn't finish: {e}")),
                }
                log.write("host", "Setup failed");
                tracing::error!(plugin_id = %id, "Setup failed");
                {
                    let mut states = self.setup_states.lock();
                    states.insert(
                        id.to_string(),
                        SetupStatus::Failed("Setup failed".to_string()),
                    );
                }
                self.refresh();
                let _ = self.changes.send(id.to_string());
                return Err(RegistryError::CannotEnable("Setup failed".to_string()));
            }

            {
                let mut states = self.setup_states.lock();
                states.remove(id);
            }
        }

        let result = self.registry.set_enabled(id, on);
        self.refresh();
        // A song source starts as soon as it's turned on, so it can get ready before anyone opens Get Songs.
        if result.is_ok() && (manifest.source.is_some() || retry) {
            let _ = self.ensure_started(id).await;
        }
        let _ = self.changes.send(id.to_string());
        result
    }

    /// Retrieve frontend-formatted options (passwords masked to `{ set: bool }`).
    pub fn options(&self, id: &str) -> Result<HashMap<String, Value>, OptionsError> {
        self.registry.get_options_for_frontend(id)
    }

    /// Set options for a plugin:
    /// - Validates and saves options in SQLite database.
    /// - If the plugin process is running, sends `options/apply` with new unmasked values.
    /// - If `options/apply` fails, returns the plugin error message (options remain saved in DB).
    pub async fn set_options(
        &self,
        id: &str,
        values: &HashMap<String, Value>,
    ) -> Result<(), OptionsError> {
        // 1. Validate and save to SQLite
        self.registry.set_options(id, values)?;

        // 2. If running, notify via options/apply
        let proc = {
            let procs = self.processes.lock();
            procs.get(id).cloned()
        };

        if let Some(p) = proc {
            let plugin_opts = self.registry.get_options_for_plugin(id)?;
            let opts_val = serde_json::to_value(plugin_opts).unwrap_or_default();
            if !p.is_running() {
                // Stopped (idle or crashed) but kept: its next start must send the new values in `initialize`.
                p.set_options(opts_val);
            } else if let Err(e) = p.apply_options(opts_val).await {
                let msg = match e {
                    PluginError::Remote { message, .. } => message,
                    other => other.to_string(),
                };
                return Err(OptionsError::general(msg));
            }
        }

        Ok(())
    }

    /// Ensure a plugin process is started and has finished initialization.
    pub async fn ensure_started(&self, id: &str) -> Result<(), PluginError> {
        let proc = self.get_or_create_process(id)?;
        proc.ensure_started().await?;
        Ok(())
    }

    /// Dispatch a JSON-RPC request to a plugin. Spawns the child process if not already running.
    pub async fn request(
        &self,
        id: &str,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, PluginError> {
        let plugins = self.list();
        let info = plugins
            .iter()
            .find(|p| p.id == id)
            .ok_or(PluginError::NotFound)?;

        match info.state {
            PluginStatus::Off => return Err(PluginError::Off),
            PluginStatus::Unavailable => {
                return Err(PluginError::Unavailable(
                    info.message
                        .clone()
                        .unwrap_or_else(|| "Plugin is unavailable".to_string()),
                ));
            }
            PluginStatus::Error => {
                return Err(PluginError::Unavailable(
                    info.message
                        .clone()
                        .unwrap_or_else(|| "Plugin is in error state".to_string()),
                ));
            }
            PluginStatus::Ready | PluginStatus::Running => {}
        }

        let proc = self.get_or_create_process(id)?;
        proc.request(method, params, timeout).await
    }

    /// Dispatch a JSON-RPC request with a specific Request ID.
    pub async fn request_with_id(
        &self,
        id: &str,
        req_id: impl Into<crate::codec::Id>,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, PluginError> {
        let plugins = self.list();
        let info = plugins
            .iter()
            .find(|p| p.id == id)
            .ok_or(PluginError::NotFound)?;

        match info.state {
            PluginStatus::Off => return Err(PluginError::Off),
            PluginStatus::Unavailable => {
                return Err(PluginError::Unavailable(
                    info.message
                        .clone()
                        .unwrap_or_else(|| "Plugin is unavailable".to_string()),
                ));
            }
            PluginStatus::Error => {
                return Err(PluginError::Unavailable(
                    info.message
                        .clone()
                        .unwrap_or_else(|| "Plugin is in error state".to_string()),
                ));
            }
            PluginStatus::Ready | PluginStatus::Running => {}
        }

        let proc = self.get_or_create_process(id)?;
        proc.request_with_id(req_id, method, params, timeout).await
    }

    /// Cancel an in-flight request via $/cancel notification.
    pub async fn cancel_request(
        &self,
        id: &str,
        req_id: impl Into<crate::codec::Id>,
    ) -> Result<(), PluginError> {
        let proc = {
            let procs = self.processes.lock();
            procs.get(id).cloned()
        };
        if let Some(p) = proc {
            p.cancel_request(req_id).await?;
        }
        Ok(())
    }

    /// Subscribe to notifications from a plugin.
    pub fn notifications(
        &self,
        id: &str,
    ) -> Result<broadcast::Receiver<Notification>, PluginError> {
        let proc = self.get_or_create_process(id)?;
        Ok(proc.notifications())
    }

    /// Stop a single plugin's child process.
    pub async fn stop(&self, id: &str) -> Result<(), PluginError> {
        let proc = {
            let mut procs = self.processes.lock();
            procs.remove(id)
        };
        if let Some(p) = proc {
            p.stop().await?;
        }
        Ok(())
    }

    /// Stop all running plugin child processes (e.g. on application exit).
    pub async fn stop_all(&self) {
        let procs: Vec<PluginProcess> = {
            let mut map = self.processes.lock();
            map.drain().map(|(_, p)| p).collect()
        };
        // Each stop waits out its own shutdown grace period, so run them side by side.
        let stops: Vec<_> = procs
            .into_iter()
            .map(|p| {
                tokio::spawn(async move {
                    let _ = p.stop().await;
                })
            })
            .collect();
        for s in stops {
            let _ = s.await;
        }
    }

    fn get_or_create_process(&self, id: &str) -> Result<PluginProcess, PluginError> {
        let mut procs = self.processes.lock();
        if let Some(p) = procs.get(id) {
            return Ok(p.clone());
        }

        let mut config = self.create_process_config(id)?;
        config.log = Some(Arc::new(PluginLog::new(
            &self.registry.paths().logs_root,
            id,
        )));
        if let Some(timeout) = *self.default_request_timeout.lock() {
            config.timeouts.default_request_timeout = timeout;
        }
        let proc = PluginProcess::new(config);
        procs.insert(id.to_string(), proc.clone());
        Ok(proc)
    }

    fn create_process_config(&self, id: &str) -> Result<ProcessConfig, PluginError> {
        let ffmpeg = encore_audio::ffmpeg_path();
        let tools = ffmpeg.map(|p| crate::protocol::PluginTools { ffmpeg: Some(p) });

        #[cfg(debug_assertions)]
        if id == "echo" && std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1") {
            let manifest = Manifest::parse(crate::ECHO_MANIFEST_TOML)
                .map_err(|e| PluginError::Unavailable(e.to_string()))?;
            let plugin_dir = self.registry.paths().plugins_root.join(id);
            let data_dir = self.registry.paths().data_root.join(id);
            let cache_dir = self.registry.paths().cache_root.join("plugins").join(id);
            let _ = std::fs::create_dir_all(&plugin_dir);
            let _ = std::fs::create_dir_all(&data_dir);
            let _ = std::fs::create_dir_all(&cache_dir);

            let is_windows = cfg!(target_os = "windows");
            let cmd = resolve_command("encore-echo-plugin", &plugin_dir, is_windows)
                .map_err(|e| PluginError::Unavailable(e.to_string()))?;

            let mut config = ProcessConfig::new(id, cmd, plugin_dir, data_dir, cache_dir);
            config.tools = tools;
            let stored_opts = self.registry.get_options_for_plugin(id).unwrap_or_default();
            config.options = serde_json::to_value(stored_opts).unwrap_or_default();
            config.state_changed = Some(self.changes.clone());
            config.password_keys = manifest
                .options
                .iter()
                .filter(|o| o.r#type == OptionType::Password)
                .map(|o| o.key.clone())
                .collect();
            return Ok(config);
        }

        #[cfg(debug_assertions)]
        if id.starts_with("fake-source")
            && (std::env::var("ENCORE_FAKE_PLUGINS").as_deref() == Ok("1")
                || std::env::var("ENCORE_FAKE_SOURCES").as_deref() == Ok("1"))
        {
            let manifest = Manifest::parse(crate::FAKE_SOURCE_MANIFEST_TOML)
                .map_err(|e| PluginError::Unavailable(e.to_string()))?;
            let plugin_dir = self.registry.paths().plugins_root.join(id);
            let data_dir = self.registry.paths().data_root.join(id);
            let cache_dir = self.registry.paths().cache_root.join("plugins").join(id);
            let _ = std::fs::create_dir_all(&plugin_dir);
            let _ = std::fs::create_dir_all(&data_dir);
            let _ = std::fs::create_dir_all(&cache_dir);

            let is_windows = cfg!(target_os = "windows");
            let cmd = resolve_command("encore-fake-source-plugin", &plugin_dir, is_windows)
                .map_err(|e| PluginError::Unavailable(e.to_string()))?;

            let mut config = ProcessConfig::new(id, cmd, plugin_dir, data_dir, cache_dir);
            config.tools = tools;
            let stored_opts = self.registry.get_options_for_plugin(id).unwrap_or_default();
            config.options = serde_json::to_value(stored_opts).unwrap_or_default();
            config.state_changed = Some(self.changes.clone());
            config.password_keys = manifest
                .options
                .iter()
                .filter(|o| o.r#type == OptionType::Password)
                .map(|o| o.key.clone())
                .collect();
            return Ok(config);
        }

        let plugin_dir = self.registry.paths().plugins_root.join(id);
        if !plugin_dir.exists() {
            return Err(PluginError::NotFound);
        }

        let manifest = Manifest::load_from_dir(&plugin_dir)
            .map_err(|e| PluginError::Unavailable(e.to_string()))?;

        let (_, run_entry) = manifest
            .run_for_target(std::env::consts::OS, std::env::consts::ARCH)
            .ok_or_else(|| {
                PluginError::Unavailable("Not available on this computer".to_string())
            })?;

        let is_windows = cfg!(target_os = "windows");
        let cmd = resolve_command(&run_entry.command, &plugin_dir, is_windows)
            .map_err(|e| PluginError::Unavailable(e.to_string()))?;

        let data_dir = self.registry.paths().data_root.join(id);
        let cache_dir = self.registry.paths().cache_root.join("plugins").join(id);
        let _ = std::fs::create_dir_all(&data_dir);
        let _ = std::fs::create_dir_all(&cache_dir);

        let mut config = ProcessConfig::new(id, cmd, plugin_dir, data_dir, cache_dir);
        config.tools = tools;
        config.args = run_entry.args.clone();
        config.env = run_entry.env.clone();

        let stored_opts = self.registry.get_options_for_plugin(id).unwrap_or_default();
        config.options = serde_json::to_value(stored_opts).unwrap_or_default();
        config.password_keys = manifest
            .options
            .iter()
            .filter(|o| o.r#type == OptionType::Password)
            .map(|o| o.key.clone())
            .collect();
        config.state_changed = Some(self.changes.clone());

        Ok(config)
    }
}

/// Copies a setup command's output to the plugin's log, line by line, with passwords redacted.
fn spawn_setup_reader<R>(
    reader: R,
    log: Arc<PluginLog>,
    passwords: Vec<String>,
) -> tokio::task::JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    use tokio::io::AsyncBufReadExt;
    tokio::spawn(async move {
        let mut lines = tokio::io::BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            log.write("setup", &redact_passwords(&line, &passwords));
        }
    })
}
