//! Plugin child process management, lifecycle, and communication.
//!
//! Implements the plugin process model:
//! - Spawns on first request
//! - Sends `initialize` with api 1, app info, platform, directories, options
//! - Shows readiness "Starting" until `initialize` is answered; stop() cancels a start in progress
//! - Validates api response (stops & sets Unavailable if mismatch; a start that fails or times out
//!   sets Error, so turning the plugin on again retries it), logging why to the plugin's log
//! - Dispatches concurrent JSON-RPC requests via RequestMatcher
//! - Handles caller & default timeouts without killing child
//! - Handles crashes (fails in-flight, restarts on next request, sets error after 3 in 5 min)
//! - Handles explicit stop(), and an idle stop only when one is configured (off by default)
//! - Windows process tree termination
//! - Logs stderr at debug and log notifications at level with password redaction
//! - Broadcasts other notifications to caller

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{broadcast, mpsc};

use crate::codec::{encode_request, HandledMessage, Id, RequestMatcher, RpcError};
use crate::plugin_log::PluginLog;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found")]
    NotFound,
    #[error("Plugin is off")]
    Off,
    #[error("Plugin unavailable: {0}")]
    Unavailable(String),
    #[error("Plugin crashed")]
    Crashed,
    #[error("Request timed out")]
    Timeout,
    #[error("Cancelled")]
    Cancelled,
    #[error("Remote error ({code}): {message}")]
    Remote {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    #[error("Internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notification {
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// Passed as a request's timeout to wait with no timeout at all. Only the caller's own watchdog, a cancel
/// or a crash ends such a request (download has no overall timeout).
pub const NO_TIMEOUT: Duration = Duration::MAX;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcessState {
    Ready,
    Running,
    Unavailable(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct ProcessTimeouts {
    pub init_timeout: Duration,
    pub default_request_timeout: Duration,
    /// Stop the process after this long with no request in flight. None (the default) keeps it running until
    /// the app quits or the plugin is turned off, removed or updated: a restart can take seconds (a Python
    /// plugin), which the next search would wait for, and an idle plugin costs next to nothing.
    pub idle_timeout: Option<Duration>,
    pub shutdown_grace_period: Duration,
    pub crash_window: Duration,
    pub crash_limit: usize,
}

impl Default for ProcessTimeouts {
    fn default() -> Self {
        Self {
            // Only a backstop for a plugin that never answers: a first start can take long (a Python plugin
            // compiles its packages, antivirus scans them), and the user can cancel it by turning it off.
            init_timeout: Duration::from_secs(300),
            default_request_timeout: Duration::from_secs(30),
            idle_timeout: None,
            shutdown_grace_period: Duration::from_secs(2),
            crash_window: Duration::from_secs(300), // 5 minutes
            crash_limit: 3,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessConfig {
    pub plugin_id: String,
    pub command: PathBuf,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub plugin_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
    pub options: Value,
    pub password_keys: Vec<String>,
    pub app_name: String,
    pub app_version: String,
    pub platform_os: String,
    pub platform_arch: String,
    pub locale: String,
    pub tools: Option<crate::protocol::PluginTools>,
    pub timeouts: ProcessTimeouts,
    /// Gets this plugin's id whenever its process state changes (started, crashed, stopped), so the app can
    /// tell the frontend (`plugins_changed`). None in tests that don't listen.
    pub state_changed: Option<broadcast::Sender<String>>,
    /// The plugin's log file. None in tests that don't keep one.
    pub log: Option<Arc<PluginLog>>,
}

impl ProcessConfig {
    pub fn new(
        plugin_id: impl Into<String>,
        command: impl Into<PathBuf>,
        plugin_dir: impl Into<PathBuf>,
        data_dir: impl Into<PathBuf>,
        cache_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            command: command.into(),
            args: Vec::new(),
            env: HashMap::new(),
            plugin_dir: plugin_dir.into(),
            data_dir: data_dir.into(),
            cache_dir: cache_dir.into(),
            options: Value::Object(Default::default()),
            password_keys: Vec::new(),
            app_name: "AuraKaraoke".to_string(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            platform_os: std::env::consts::OS.to_string(),
            platform_arch: std::env::consts::ARCH.to_string(),
            locale: "en-US".to_string(),
            tools: None,
            timeouts: ProcessTimeouts::default(),
            state_changed: None,
            log: None,
        }
    }
}

/// Writes one line to a plugin's log, if it has one.
fn log_line(log: Option<&Arc<PluginLog>>, kind: &str, text: &str) {
    if let Some(log) = log {
        log.write(kind, text);
    }
}

pub fn extract_passwords(options: &Value, password_keys: &[String]) -> Vec<String> {
    let mut list = Vec::new();
    if let Value::Object(map) = options {
        for (k, v) in map {
            if password_keys.iter().any(|pk| pk == k) || k.to_lowercase().contains("password") {
                if let Some(s) = v.as_str() {
                    if !s.is_empty() {
                        list.push(s.to_string());
                    }
                }
            }
        }
    }
    list
}

pub fn redact_passwords(text: &str, passwords: &[String]) -> String {
    let mut result = text.to_string();
    for pwd in passwords {
        if !pwd.is_empty() {
            result = result.replace(pwd, "***");
        }
    }
    result
}

/// Windows: start console programs (plugins, taskkill, ffmpeg) without opening a console window of their own.
#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub async fn kill_child(child: &mut tokio::process::Child) {
    #[cfg(windows)]
    {
        if let Some(pid) = child.id() {
            let _ = tokio::process::Command::new("taskkill")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/F", "/T", "/PID", &pid.to_string()])
                .output()
                .await;
        }
    }
    let _ = child.kill().await;
}

struct InFlightGuard {
    in_flight: Arc<AtomicUsize>,
    last_activity: Arc<Mutex<Instant>>,
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        let prev = self.in_flight.fetch_sub(1, Ordering::SeqCst);
        if prev == 1 {
            *self.last_activity.lock().unwrap() = Instant::now();
        }
    }
}

struct ActiveHandle {
    stdin_tx: Mutex<Option<mpsc::Sender<String>>>,
    matcher: RequestMatcher,
    in_flight: Arc<AtomicUsize>,
    last_activity: Arc<Mutex<Instant>>,
    shutdown_flag: Arc<AtomicBool>,
    child_killer: Arc<tokio::sync::Mutex<Option<tokio::process::Child>>>,
}

impl ActiveHandle {
    async fn send_line(&self, line: String) -> Result<(), ()> {
        let sender = {
            let guard = self.stdin_tx.lock().unwrap();
            guard.clone()
        };
        if let Some(tx) = sender {
            tx.send(line).await.map_err(|_| ())
        } else {
            Err(())
        }
    }

    fn close_stdin(&self) {
        let mut guard = self.stdin_tx.lock().unwrap();
        guard.take();
    }
}

/// Sets the process state and, when it changed, tells whoever listens to `config.state_changed`.
fn set_state(inner: &mut Inner, state: ProcessState) {
    if inner.state != state {
        inner.state = state;
        if let Some(tx) = &inner.config.state_changed {
            let _ = tx.send(inner.config.plugin_id.clone());
        }
    }
}

struct Inner {
    config: ProcessConfig,
    state: ProcessState,
    readiness: Option<crate::protocol::PluginReadiness>,
    crash_history: Vec<Instant>,
    active: Option<Arc<ActiveHandle>>,
    passwords: Vec<String>,
    /// Set while a started process waits for its `initialize` answer; stop() wakes it to cancel the start.
    start_cancel: Option<Arc<tokio::sync::Notify>>,
}

/// Tells whoever listens to `config.state_changed` that this plugin changed (state or readiness).
fn notify_changed(inner: &Inner) {
    if let Some(tx) = &inner.config.state_changed {
        let _ = tx.send(inner.config.plugin_id.clone());
    }
}

/// The readiness a plugin shows while its process starts.
fn starting_readiness() -> crate::protocol::PluginReadiness {
    crate::protocol::PluginReadiness {
        ready: false,
        message: Some("Starting".to_string()),
        progress: None,
        action: None,
    }
}

#[derive(Clone)]
pub struct PluginProcess {
    inner: Arc<Mutex<Inner>>,
    start_lock: Arc<tokio::sync::Mutex<()>>,
    notification_tx: broadcast::Sender<Notification>,
    next_request_id: Arc<AtomicI64>,
}

impl PluginProcess {
    pub fn new(config: ProcessConfig) -> Self {
        let passwords = extract_passwords(&config.options, &config.password_keys);
        let (notification_tx, _) = broadcast::channel(128);
        Self {
            inner: Arc::new(Mutex::new(Inner {
                config,
                state: ProcessState::Ready,
                readiness: None,
                crash_history: Vec::new(),
                active: None,
                passwords,
                start_cancel: None,
            })),
            start_lock: Arc::new(tokio::sync::Mutex::new(())),
            notification_tx,
            next_request_id: Arc::new(AtomicI64::new(1)),
        }
    }

    pub fn state(&self) -> ProcessState {
        self.inner.lock().unwrap().state.clone()
    }

    pub fn readiness(&self) -> Option<crate::protocol::PluginReadiness> {
        self.inner.lock().unwrap().readiness.clone()
    }

    pub fn set_readiness(&self, readiness: Option<crate::protocol::PluginReadiness>) {
        self.inner.lock().unwrap().readiness = readiness;
    }

    pub fn is_running(&self) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.active.is_some() && inner.state == ProcessState::Running
    }

    pub fn notifications(&self) -> broadcast::Receiver<Notification> {
        self.notification_tx.subscribe()
    }

    pub fn config(&self) -> ProcessConfig {
        self.inner.lock().unwrap().config.clone()
    }

    pub fn set_timeouts(&self, timeouts: ProcessTimeouts) {
        let mut inner = self.inner.lock().unwrap();
        inner.config.timeouts = timeouts;
    }

    /// Changes the timeout that requests without their own timeout get (tests lower it to stay fast).
    pub fn set_default_request_timeout(&self, timeout: Duration) {
        let mut inner = self.inner.lock().unwrap();
        inner.config.timeouts.default_request_timeout = timeout;
    }

    pub fn set_options(&self, options: Value) {
        let mut inner = self.inner.lock().unwrap();
        inner.passwords = extract_passwords(&options, &inner.config.password_keys);
        inner.config.options = options;
    }

    pub async fn apply_options(&self, options: Value) -> Result<(), PluginError> {
        self.set_options(options.clone());
        if self.is_running() {
            let params = serde_json::json!({ "options": options });
            self.request("options/apply", params, None).await?;
        }
        Ok(())
    }

    pub fn reset(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.crash_history.clear();
        inner.readiness = None;
        set_state(&mut inner, ProcessState::Ready);
    }

    pub async fn stop(&self) -> Result<(), PluginError> {
        let handle = {
            let mut inner = self.inner.lock().unwrap();
            // A start still waiting for its `initialize` answer is cancelled (`notify_one` keeps the wake-up
            // if the start isn't waiting yet).
            if let Some(cancel) = inner.start_cancel.take() {
                cancel.notify_one();
            }
            inner.readiness = None;
            inner.active.take()
        };

        if let Some(h) = handle {
            h.shutdown_flag.store(true, Ordering::SeqCst);
            let shutdown_msg =
                encode_request(Id::Number(999_998), "shutdown", None).unwrap_or_default();
            let _ = h.send_line(shutdown_msg).await;
            h.close_stdin();

            let grace_period = self
                .inner
                .lock()
                .unwrap()
                .config
                .timeouts
                .shutdown_grace_period;
            // Wait for the plugin to exit on its own, up to the grace period, then kill it.
            let mut k = h.child_killer.lock().await;
            if let Some(mut child) = k.take() {
                if tokio::time::timeout(grace_period, child.wait())
                    .await
                    .is_err()
                {
                    kill_child(&mut child).await;
                }
            }

            let mut inner = self.inner.lock().unwrap();
            inner.readiness = None;
            if inner.state == ProcessState::Running {
                set_state(&mut inner, ProcessState::Ready);
            }
        }
        Ok(())
    }

    pub async fn cancel_request(&self, id: impl Into<Id>) -> Result<(), PluginError> {
        let id = id.into();
        let handle = {
            let inner = self.inner.lock().unwrap();
            inner.active.clone()
        };
        if let Some(h) = handle {
            h.matcher.cancel(&id);
            let cancel_params = serde_json::json!({ "id": match &id {
                Id::Number(n) => serde_json::json!(n),
                Id::String(s) => serde_json::json!(s),
            }});
            let notif_line = crate::codec::encode_notification("$/cancel", Some(cancel_params))
                .map_err(|e| PluginError::Internal(e.to_string()))?;
            let _ = h.send_line(notif_line).await;
        }
        Ok(())
    }

    /// Ends a start that didn't get its process going: no "Starting" readiness any more, the state set to
    /// `state` (Ready for a cancelled start, Error so turning it on again retries, Unavailable when it can
    /// never work) and listeners told. Returns the error the start fails with.
    fn end_failed_start(&self, state: ProcessState) -> PluginError {
        let mut inner = self.inner.lock().unwrap();
        inner.start_cancel = None;
        inner.readiness = None;
        let error = match &state {
            ProcessState::Unavailable(msg) | ProcessState::Error(msg) => {
                PluginError::Unavailable(msg.clone())
            }
            ProcessState::Ready | ProcessState::Running => PluginError::Cancelled,
        };
        set_state(&mut inner, state);
        // The readiness changed even when the state didn't.
        notify_changed(&inner);
        error
    }

    /// Writes a host line (`host` kind) to this plugin's log file.
    fn host_line(&self, text: &str) {
        let log = self.inner.lock().unwrap().config.log.clone();
        log_line(log.as_ref(), "host", text);
    }

    pub async fn request_with_id(
        &self,
        id: impl Into<Id>,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, PluginError> {
        let id = id.into();
        let handle = self.ensure_active().await?;

        let effective_timeout = timeout.unwrap_or_else(|| {
            self.inner
                .lock()
                .unwrap()
                .config
                .timeouts
                .default_request_timeout
        });

        let rx = handle.matcher.register(id.clone());

        let req_line = encode_request(id, method, Some(params))
            .map_err(|e| PluginError::Internal(e.to_string()))?;

        handle.in_flight.fetch_add(1, Ordering::SeqCst);
        let guard = InFlightGuard {
            in_flight: Arc::clone(&handle.in_flight),
            last_activity: Arc::clone(&handle.last_activity),
        };

        if handle.send_line(req_line).await.is_err() {
            return Err(PluginError::Crashed);
        }

        // NO_TIMEOUT waits for the answer with no deadline (`Duration::MAX` would overflow tokio's clock).
        let outcome = if effective_timeout == NO_TIMEOUT {
            Ok(rx.await)
        } else {
            tokio::time::timeout(effective_timeout, rx).await
        };

        match outcome {
            Ok(Ok(Ok(val))) => {
                drop(guard);
                Ok(val)
            }
            Ok(Ok(Err(rpc_err))) => {
                drop(guard);
                if rpc_err.code == -32800 || rpc_err.message == "Cancelled" {
                    Err(PluginError::Cancelled)
                } else if rpc_err.code == -32000 && rpc_err.message == "Plugin crashed" {
                    Err(PluginError::Crashed)
                } else {
                    Err(PluginError::Remote {
                        code: rpc_err.code,
                        message: rpc_err.message,
                        data: rpc_err.data,
                    })
                }
            }
            Ok(Err(_closed)) => {
                drop(guard);
                Err(PluginError::Crashed)
            }
            Err(_elapsed) => {
                drop(guard);
                self.host_line(&format!("request {method} timed out"));
                Err(PluginError::Timeout)
            }
        }
    }

    pub async fn request(
        &self,
        method: &str,
        params: Value,
        timeout: Option<Duration>,
    ) -> Result<Value, PluginError> {
        let id = Id::Number(self.next_request_id.fetch_add(1, Ordering::SeqCst));
        self.request_with_id(id, method, params, timeout).await
    }

    pub async fn ensure_started(&self) -> Result<(), PluginError> {
        self.ensure_active().await?;
        Ok(())
    }

    async fn ensure_active(&self) -> Result<Arc<ActiveHandle>, PluginError> {
        // Fast path: already active
        {
            let inner = self.inner.lock().unwrap();
            if let Some(active) = &inner.active {
                return Ok(Arc::clone(active));
            }
            match &inner.state {
                ProcessState::Unavailable(msg) => {
                    return Err(PluginError::Unavailable(msg.clone()))
                }
                ProcessState::Error(msg) => return Err(PluginError::Unavailable(msg.clone())),
                _ => {}
            }
        }

        let _lock = self.start_lock.lock().await;

        let (config, passwords) = {
            let mut inner = self.inner.lock().unwrap();
            if let Some(active) = &inner.active {
                return Ok(Arc::clone(active));
            }
            match &inner.state {
                ProcessState::Unavailable(msg) => {
                    return Err(PluginError::Unavailable(msg.clone()))
                }
                ProcessState::Error(msg) => return Err(PluginError::Unavailable(msg.clone())),
                _ => {}
            }

            let now = Instant::now();
            let crash_window = inner.config.timeouts.crash_window;
            inner
                .crash_history
                .retain(|ts| now.duration_since(*ts) <= crash_window);
            if inner.crash_history.len() >= inner.config.timeouts.crash_limit {
                log_line(inner.config.log.as_ref(), "host", "Stopped working");
                set_state(
                    &mut inner,
                    ProcessState::Error("Stopped working".to_string()),
                );
                return Err(PluginError::Unavailable("Stopped working".to_string()));
            }

            inner.readiness = Some(starting_readiness());
            inner.start_cancel = Some(Arc::new(tokio::sync::Notify::new()));
            notify_changed(&inner);

            (inner.config.clone(), inner.passwords.clone())
        };
        let started_at = Instant::now();

        let mut cmd = Command::new(&config.command);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.current_dir(&config.plugin_dir);
        cmd.args(&config.args);
        // Before the manifest's env, so a plugin can still set its own.
        cmd.envs(crate::manifest::bundled_tools_env());
        for (k, v) in &config.env {
            cmd.env(k, v);
        }
        cmd.stdin(std::process::Stdio::piped());
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());
        cmd.kill_on_drop(true);

        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("Failed to spawn plugin '{}': {e}", config.plugin_id);
                log_line(config.log.as_ref(), "host", &format!("Didn't start: {e}"));
                return Err(self.end_failed_start(ProcessState::Error("Didn't start".to_string())));
            }
        };

        let child_stdin = child.stdin.take().expect("piped stdin");
        let child_stdout = child.stdout.take().expect("piped stdout");
        let child_stderr = child.stderr.take().expect("piped stderr");

        let child_killer = Arc::new(tokio::sync::Mutex::new(Some(child)));
        let shutdown_flag = Arc::new(AtomicBool::new(false));
        let matcher = RequestMatcher::new();
        let in_flight = Arc::new(AtomicUsize::new(0));
        let last_activity = Arc::new(Mutex::new(Instant::now()));

        let (stdin_tx, mut stdin_rx) = mpsc::channel::<String>(128);
        tokio::spawn(async move {
            let mut writer = child_stdin;
            while let Some(line) = stdin_rx.recv().await {
                if writer.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if writer.flush().await.is_err() {
                    break;
                }
            }
            let _ = writer.shutdown().await;
        });

        let plugin_id_stderr = config.plugin_id.clone();
        let passwords_stderr = passwords.clone();
        let log_stderr = config.log.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(child_stderr).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                let sanitized = redact_passwords(&line, &passwords_stderr);
                tracing::debug!(plugin_id = %plugin_id_stderr, "{sanitized}");
                log_line(log_stderr.as_ref(), "stderr", &sanitized);
            }
        });

        let plugin_id_stdout = config.plugin_id.clone();
        let passwords_stdout = passwords.clone();
        let matcher_stdout = matcher.clone();
        let notif_tx_outer = self.notification_tx.clone();
        let shutdown_flag_stdout = Arc::clone(&shutdown_flag);
        let inner_weak = Arc::downgrade(&self.inner);
        let killer_stdout = Arc::clone(&child_killer);
        let log_stdout = config.log.clone();

        tokio::spawn(async move {
            let mut reader = BufReader::new(child_stdout).lines();
            while let Ok(Some(line)) = reader.next_line().await {
                if let Some(msg) = matcher_stdout.handle_line(&line) {
                    match msg {
                        HandledMessage::Response(_) => {}
                        HandledMessage::Notification(notif) => {
                            if notif.method == "log" {
                                let level = notif
                                    .params
                                    .as_ref()
                                    .and_then(|p| p.get("level"))
                                    .and_then(|l| l.as_str())
                                    .unwrap_or("info");
                                let message = notif
                                    .params
                                    .as_ref()
                                    .and_then(|p| p.get("message"))
                                    .and_then(|m| m.as_str())
                                    .unwrap_or("");
                                let sanitized = redact_passwords(message, &passwords_stdout);
                                let kind = match level {
                                    "error" => "error",
                                    "warn" => "warn",
                                    _ => "info",
                                };
                                log_line(log_stdout.as_ref(), kind, &sanitized);
                                match level {
                                    "error" => {
                                        tracing::error!(plugin_id = %plugin_id_stdout, "{sanitized}")
                                    }
                                    "warn" => {
                                        tracing::warn!(plugin_id = %plugin_id_stdout, "{sanitized}")
                                    }
                                    _ => {
                                        tracing::info!(plugin_id = %plugin_id_stdout, "{sanitized}")
                                    }
                                }
                            } else {
                                if notif.method == "readiness/changed" {
                                    if let Some(params) = notif.params.as_ref() {
                                        if let Ok(r) = serde_json::from_value::<
                                            crate::protocol::PluginReadiness,
                                        >(
                                            params.clone()
                                        ) {
                                            if let Some(inner_arc) = inner_weak.upgrade() {
                                                let (notify, pid) = {
                                                    let mut inner = inner_arc.lock().unwrap();
                                                    inner.readiness = Some(r);
                                                    (
                                                        inner.config.state_changed.clone(),
                                                        inner.config.plugin_id.clone(),
                                                    )
                                                };
                                                if let Some(tx) = notify {
                                                    let _ = tx.send(pid);
                                                }
                                            }
                                        }
                                    }
                                }
                                let _ = notif_tx_outer.send(Notification {
                                    method: notif.method,
                                    params: notif.params,
                                });
                            }
                        }
                        HandledMessage::Request(_) => {}
                    }
                }
            }

            let is_shutdown = shutdown_flag_stdout.load(Ordering::SeqCst);
            if !is_shutdown {
                // The crash is counted and the dead process let go of before the waiting requests fail, so a
                // request sent as soon as they do starts a new process (or meets "Stopped working") instead of
                // waiting out its timeout on this one.
                let stopped_working = if let Some(inner_arc) = inner_weak.upgrade() {
                    let mut inner = inner_arc.lock().unwrap();
                    // Only this process's own handle: a newer process may already be running.
                    if inner
                        .active
                        .as_ref()
                        .is_some_and(|a| Arc::ptr_eq(&a.child_killer, &killer_stdout))
                    {
                        inner.active = None;
                        inner.readiness = None;
                    }
                    let now = Instant::now();
                    let crash_window = inner.config.timeouts.crash_window;
                    inner
                        .crash_history
                        .retain(|ts| now.duration_since(*ts) <= crash_window);
                    inner.crash_history.push(now);

                    if inner.crash_history.len() >= inner.config.timeouts.crash_limit {
                        set_state(
                            &mut inner,
                            ProcessState::Error("Stopped working".to_string()),
                        );
                        true
                    } else {
                        set_state(&mut inner, ProcessState::Ready);
                        false
                    }
                } else {
                    false
                };
                matcher_stdout.fail_all(&RpcError {
                    code: -32000,
                    message: "Plugin crashed".to_string(),
                    data: None,
                });

                // Its exit code, if it has exited by now (its output has closed, so it's about to).
                let exit = {
                    let mut k = killer_stdout.lock().await;
                    match k.as_mut() {
                        Some(child) => tokio::time::timeout(Duration::from_secs(2), child.wait())
                            .await
                            .ok()
                            .and_then(|r| r.ok()),
                        None => None,
                    }
                };
                match exit.map(|status| status.code()) {
                    Some(Some(code)) => log_line(
                        log_stdout.as_ref(),
                        "host",
                        &format!("exited with code {code}"),
                    ),
                    Some(None) => log_line(log_stdout.as_ref(), "host", "exited"),
                    None => {}
                }
                log_line(log_stdout.as_ref(), "host", "crashed");

                if stopped_working {
                    log_line(log_stdout.as_ref(), "host", "Stopped working");
                }

                let mut k = killer_stdout.lock().await;
                if let Some(mut child) = k.take() {
                    kill_child(&mut child).await;
                }
            }
        });

        // Initialize request
        let init_params = crate::protocol::InitializeParams {
            api: crate::manifest::SUPPORTED_API_VERSION,
            app: crate::protocol::AppInfo {
                name: config.app_name.clone(),
                version: config.app_version.clone(),
            },
            platform: crate::protocol::PlatformInfo {
                os: config.platform_os.clone(),
                arch: config.platform_arch.clone(),
            },
            locale: config.locale.clone(),
            plugin_dir: config.plugin_dir.clone(),
            data_dir: config.data_dir.clone(),
            cache_dir: config.cache_dir.clone(),
            tools: config.tools.clone(),
            options: config.options.clone(),
        };

        // Stops the process of a start that won't go on, logs why, and ends the start in `state`.
        let abandon = |why: String, state: ProcessState| {
            let shutdown_flag = Arc::clone(&shutdown_flag);
            let child_killer = Arc::clone(&child_killer);
            let log = config.log.clone();
            async move {
                shutdown_flag.store(true, Ordering::SeqCst);
                if let Some(mut c) = child_killer.lock().await.take() {
                    kill_child(&mut c).await;
                }
                tracing::warn!(plugin_id = %config.plugin_id, "{why}");
                log_line(log.as_ref(), "host", &why);
                Err(self.end_failed_start(state))
            }
        };
        let didnt_start = || ProcessState::Error("Didn't start".to_string());

        let init_params_value = match serde_json::to_value(&init_params) {
            Ok(value) => value,
            Err(e) => {
                return abandon(
                    format!("Didn't start: couldn't write initialize: {e}"),
                    didnt_start(),
                )
                .await
            }
        };

        let init_id = Id::Number(0);
        let init_rx = matcher.register(init_id.clone());
        let init_msg = match encode_request(init_id, "initialize", Some(init_params_value)) {
            Ok(msg) => msg,
            Err(e) => {
                return abandon(
                    format!("Didn't start: couldn't write initialize: {e}"),
                    didnt_start(),
                )
                .await
            }
        };

        if stdin_tx.send(init_msg).await.is_err() {
            return abandon(
                "Didn't start: couldn't send initialize".to_string(),
                didnt_start(),
            )
            .await;
        }

        // Waits for the `initialize` answer, or for stop() to cancel the start (None).
        let cancel = self.inner.lock().unwrap().start_cancel.clone();
        let init_timeout = config.timeouts.init_timeout;
        let outcome = match cancel {
            Some(cancel) => tokio::select! {
                answer = tokio::time::timeout(init_timeout, init_rx) => Some(answer),
                _ = cancel.notified() => None,
            },
            // stop() already took it: the start was cancelled before it got here.
            None => None,
        };
        let Some(outcome) = outcome else {
            return abandon(
                "start cancelled (turned off while starting)".to_string(),
                ProcessState::Ready,
            )
            .await;
        };

        match outcome {
            Ok(Ok(Ok(val))) => {
                let init_res: Result<crate::protocol::InitializeResult, _> =
                    serde_json::from_value(val);
                match init_res {
                    Ok(res) if res.api == crate::manifest::SUPPORTED_API_VERSION => {
                        // Successfully initialized
                        let r = res.readiness.unwrap_or(crate::protocol::PluginReadiness {
                            ready: true,
                            message: None,
                            progress: None,
                            action: None,
                        });
                        let mut inner = self.inner.lock().unwrap();
                        inner.readiness = Some(r);
                        drop(inner);
                        log_line(
                            config.log.as_ref(),
                            "host",
                            &format!(
                                "started: {} ({} {}) in {:.1} s",
                                config.command.display(),
                                config.platform_os,
                                config.platform_arch,
                                started_at.elapsed().as_secs_f64()
                            ),
                        );
                    }
                    Ok(res) => {
                        return abandon(
                            format!(
                                "Didn't start: it speaks plugin api {}, this app speaks {}",
                                res.api,
                                crate::manifest::SUPPORTED_API_VERSION
                            ),
                            ProcessState::Unavailable(
                                "Made for a different version of the app".to_string(),
                            ),
                        )
                        .await;
                    }
                    Err(e) => {
                        return abandon(
                            format!("Didn't start: its initialize answer isn't valid: {e}"),
                            ProcessState::Unavailable(
                                "Made for a different version of the app".to_string(),
                            ),
                        )
                        .await;
                    }
                }
            }
            // The process exiting while it starts fails initialize as "Plugin crashed" (its log has the exit).
            Ok(Ok(Err(rpc_err))) => {
                return abandon(
                    format!("Didn't start: initialize failed: {}", rpc_err.message),
                    didnt_start(),
                )
                .await;
            }
            Ok(Err(_oneshot_closed)) => {
                return abandon(
                    "Didn't start: initialize got no answer".to_string(),
                    didnt_start(),
                )
                .await;
            }
            Err(_timeout) => {
                return abandon(
                    format!(
                        "Didn't start: no answer to initialize within {} s",
                        init_timeout.as_secs()
                    ),
                    didnt_start(),
                )
                .await;
            }
        }

        let handle = Arc::new(ActiveHandle {
            stdin_tx: Mutex::new(Some(stdin_tx.clone())),
            matcher,
            in_flight: Arc::clone(&in_flight),
            last_activity: Arc::clone(&last_activity),
            shutdown_flag: Arc::clone(&shutdown_flag),
            child_killer: Arc::clone(&child_killer),
        });

        let cancelled = {
            let mut inner = self.inner.lock().unwrap();
            // stop() takes `start_cancel`: when it's gone, the plugin was turned off just as it answered.
            let cancelled = inner.start_cancel.take().is_none();
            if !cancelled {
                inner.active = Some(Arc::clone(&handle));
                set_state(&mut inner, ProcessState::Running);
            }
            cancelled
        };
        if cancelled {
            return abandon(
                "start cancelled (turned off while starting)".to_string(),
                ProcessState::Ready,
            )
            .await;
        }

        let Some(idle_timeout) = config.timeouts.idle_timeout else {
            return Ok(handle);
        };
        let grace_period = config.timeouts.shutdown_grace_period;
        let idle_shutdown_flag = Arc::clone(&shutdown_flag);
        let idle_in_flight = Arc::clone(&in_flight);
        let idle_last_activity = Arc::clone(&last_activity);
        let idle_killer = Arc::clone(&child_killer);
        let idle_stdin_tx = stdin_tx.clone();
        let inner_idle_weak = Arc::downgrade(&self.inner);

        tokio::spawn(async move {
            let check_interval = std::cmp::min(idle_timeout / 4, Duration::from_millis(50));
            loop {
                tokio::time::sleep(check_interval).await;
                if idle_shutdown_flag.load(Ordering::SeqCst) {
                    break;
                }
                if idle_in_flight.load(Ordering::SeqCst) == 0 {
                    let elapsed = idle_last_activity.lock().unwrap().elapsed();
                    if elapsed >= idle_timeout {
                        idle_shutdown_flag.store(true, Ordering::SeqCst);

                        let shutdown_msg = encode_request(Id::Number(999_999), "shutdown", None)
                            .unwrap_or_default();
                        let _ = idle_stdin_tx.send(shutdown_msg).await;
                        drop(idle_stdin_tx);

                        tokio::time::sleep(grace_period).await;

                        let mut k = idle_killer.lock().await;
                        if let Some(mut child) = k.take() {
                            kill_child(&mut child).await;
                        }

                        if let Some(inner_arc) = inner_idle_weak.upgrade() {
                            let mut inner = inner_arc.lock().unwrap();
                            inner.active = None;
                            inner.readiness = None;
                            if inner.state == ProcessState::Running {
                                set_state(&mut inner, ProcessState::Ready);
                            }
                        }
                        break;
                    }
                }
            }
        });

        Ok(handle)
    }
}
