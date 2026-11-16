use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use encore_plugins::{Id as RpcId, PluginError, PluginProcess, PluginTools, ProcessConfig, ProcessState};
use serde_json::json;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

fn echo_plugin_path() -> PathBuf {
    let find_binary = || -> Option<PathBuf> {
        // 1. CARGO_BIN_EXE
        if let Ok(path) = std::env::var("CARGO_BIN_EXE_encore-echo-plugin") {
            let p = PathBuf::from(path);
            if p.is_file() {
                return Some(p);
            }
        }

        let exe_name = if cfg!(windows) {
            "encore-echo-plugin.exe"
        } else {
            "encore-echo-plugin"
        };

        // 2. Next to current test executable or in parent of deps/
        if let Ok(mut path) = std::env::current_exe() {
            path.pop();
            let candidate = path.join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            if path.file_name().and_then(|f| f.to_str()) == Some("deps") {
                path.pop();
                let candidate = path.join(exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }

        // 3. Search target/debug walking up from CARGO_MANIFEST_DIR or current_dir
        let start_dir = std::env::var("CARGO_MANIFEST_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        let mut dir = start_dir;
        for _ in 0..6 {
            let candidate = dir.join("target").join("debug").join(exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
            if !dir.pop() {
                break;
            }
        }

        None
    };

    if let Some(path) = find_binary() {
        return path;
    }

    // Build encore-echo-plugin on demand if missing
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let start_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let mut workspace_manifest = None;
    let mut dir = start_dir;
    for _ in 0..6 {
        let manifest = dir.join("Cargo.toml");
        if manifest.is_file() && dir.join("plugins").join("echo").is_dir() {
            workspace_manifest = Some(manifest);
            break;
        }
        if !dir.pop() {
            break;
        }
    }

    let mut cmd = std::process::Command::new(cargo);
    cmd.args(["build", "-p", "encore-echo-plugin"]);
    if let Some(manifest) = workspace_manifest {
        cmd.arg("--manifest-path").arg(manifest);
    }
    let output = cmd.output();

    if let Some(path) = find_binary() {
        return path;
    }

    let stderr = output
        .map(|o| String::from_utf8_lossy(&o.stderr).to_string())
        .unwrap_or_else(|e| format!("failed to invoke cargo: {e}"));

    panic!("Could not find or build encore-echo-plugin binary. Cargo output:\n{stderr}");
}

fn echo_plugin_cmd_and_args() -> (PathBuf, Vec<String>) {
    (echo_plugin_path(), Vec::new())
}

fn make_echo_config(dir: &Path) -> ProcessConfig {
    let (cmd, args) = echo_plugin_cmd_and_args();
    let plugin_dir = dir.join("plugin");
    let data_dir = dir.join("data");
    let cache_dir = dir.join("cache");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&cache_dir).unwrap();

    let mut config = ProcessConfig::new("echo", cmd, &plugin_dir, &data_dir, &cache_dir);
    config.args = args;
    config.options = json!({
        "greeting": "Hello",
        "password": "super_secret_xyz123",
        "format": "json"
    });
    config.password_keys = vec!["password".to_string()];
    config
}

#[derive(Clone, Default)]
struct CaptureSubscriber {
    logs: Arc<Mutex<Vec<(tracing::Level, String)>>>,
}

impl Subscriber for CaptureSubscriber {
    fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _span: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }
    fn record(&self, _span: &Id, _values: &Record<'_>) {}
    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}
    fn event(&self, event: &Event<'_>) {
        struct MessageVisitor(String);
        impl tracing::field::Visit for MessageVisitor {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                if !self.0.is_empty() {
                    self.0.push(' ');
                }
                self.0.push_str(&format!("{field}={value:?}"));
            }
        }
        let mut visitor = MessageVisitor(String::new());
        event.record(&mut visitor);
        self.logs.lock().unwrap().push((*event.metadata().level(), visitor.0));
    }
    fn enter(&self, _span: &Id) {}
    fn exit(&self, _span: &Id) {}
}

#[tokio::test]
async fn test_starts_on_first_request_and_initializes() {
    let tmp = tempfile::tempdir().unwrap();
    let config = make_echo_config(tmp.path());
    let process = PluginProcess::new(config);

    // Plugin is not started before first request
    assert!(!process.is_running());
    assert_eq!(process.state(), ProcessState::Ready);

    // On first request, starts and initializes
    let res = process.request("options", json!(null), None).await.expect("options request ok");
    assert_eq!(res["greeting"], "Hello");
    assert_eq!(res["password"], "super_secret_xyz123");

    assert!(process.is_running());
    assert_eq!(process.state(), ProcessState::Running);

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_wrong_api_stopped_unavailable() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = make_echo_config(tmp.path());
    // Simulate answering another api version
    config.options = json!({
        "simulate_api_version": 2
    });
    let process = PluginProcess::new(config);

    let err = process.request("echo", json!({}), None).await.unwrap_err();
    assert_eq!(
        err,
        PluginError::Unavailable("Made for a different version of the app".to_string())
    );
    assert!(!process.is_running());
    assert_eq!(
        process.state(),
        ProcessState::Unavailable("Made for a different version of the app".to_string())
    );
}

#[tokio::test]
async fn test_init_timeout_did_not_start() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = make_echo_config(tmp.path());
    config.options = json!({
        "simulate_init_timeout": true
    });
    config.timeouts.init_timeout = Duration::from_millis(50);
    let process = PluginProcess::new(config);

    let err = process.request("echo", json!({}), None).await.unwrap_err();
    assert_eq!(
        err,
        PluginError::Unavailable("Didn't start".to_string())
    );
    assert!(!process.is_running());
    assert_eq!(
        process.state(),
        ProcessState::Unavailable("Didn't start".to_string())
    );
}

#[tokio::test]
async fn test_concurrent_10_echo_requests() {
    let tmp = tempfile::tempdir().unwrap();
    let config = make_echo_config(tmp.path());
    let process = PluginProcess::new(config);

    let mut handles = Vec::new();
    for i in 0..10 {
        let p = process.clone();
        handles.push(tokio::spawn(async move {
            let res = p.request("echo", json!({ "req_id": i }), None).await;
            (i, res)
        }));
    }

    for h in handles {
        let (i, res) = h.await.unwrap();
        let val = res.expect("concurrent request succeeded");
        assert_eq!(val["req_id"], i);
    }

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_request_timeout_fails_with_timeout_and_process_keeps_running() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = make_echo_config(tmp.path());
    config.timeouts.default_request_timeout = Duration::from_millis(50);
    let process = PluginProcess::new(config);

    // 1. Caller passes custom timeout that expires
    let err = process
        .request("sleep", json!({ "ms": 100 }), Some(Duration::from_millis(30)))
        .await
        .unwrap_err();
    assert_eq!(err, PluginError::Timeout);

    // Process is still running!
    assert!(process.is_running());

    // Allow echo plugin to finish its sleep
    tokio::time::sleep(Duration::from_millis(100)).await;

    // 2. Default timeout expires
    let err2 = process
        .request("sleep", json!({ "ms": 120 }), None)
        .await
        .unwrap_err();
    assert_eq!(err2, PluginError::Timeout);
    assert!(process.is_running());

    tokio::time::sleep(Duration::from_millis(120)).await;

    // Subsequent normal request succeeds immediately
    let res = process
        .request("echo", json!({ "ping": "pong" }), Some(Duration::from_secs(2)))
        .await
        .expect("normal request after timeout");
    assert_eq!(res["ping"], "pong");

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_crash_recovery_and_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = make_echo_config(tmp.path());
    config.timeouts.crash_window = Duration::from_secs(300);
    config.timeouts.crash_limit = 3;
    let process = PluginProcess::new(config);

    // Start plugin with initial request
    let res = process.request("echo", json!("ready"), None).await.unwrap();
    assert_eq!(res, "ready");

    // Crash #1: request fails with Crashed
    let err1 = process.request("crash", json!(null), None).await.unwrap_err();
    assert_eq!(err1, PluginError::Crashed);
    assert!(!process.is_running());
    assert_eq!(process.state(), ProcessState::Ready);

    // Next request starts it again
    let res2 = process.request("echo", json!("after crash 1"), None).await.unwrap();
    assert_eq!(res2, "after crash 1");
    assert!(process.is_running());

    // Crash #2
    let err2 = process.request("crash", json!(null), None).await.unwrap_err();
    assert_eq!(err2, PluginError::Crashed);
    let res3 = process.request("echo", json!("after crash 2"), None).await.unwrap();
    assert_eq!(res3, "after crash 2");

    // Crash #3: third crash within 5 min sets error "Stopped working"
    let err3 = process.request("crash", json!(null), None).await.unwrap_err();
    assert_eq!(err3, PluginError::Crashed);
    assert_eq!(process.state(), ProcessState::Error("Stopped working".to_string()));

    // Next request fails without starting
    let err_after = process.request("echo", json!("should fail"), None).await.unwrap_err();
    assert_eq!(
        err_after,
        PluginError::Unavailable("Stopped working".to_string())
    );
    assert!(!process.is_running());

    // Reset clears error state
    process.reset();
    assert_eq!(process.state(), ProcessState::Ready);

    // After reset, plugin starts again on next request
    let res4 = process.request("echo", json!("revived"), None).await.unwrap();
    assert_eq!(res4, "revived");

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_idle_stop_and_stop_shutdown() {
    let tmp = tempfile::tempdir().unwrap();
    let mut config = make_echo_config(tmp.path());
    config.timeouts.idle_timeout = Duration::from_millis(50);
    config.timeouts.shutdown_grace_period = Duration::from_millis(50);
    let process = PluginProcess::new(config);

    // Start with request
    let res = process.request("echo", json!("hello"), None).await.unwrap();
    assert_eq!(res, "hello");
    assert!(process.is_running());

    // Wait for idle timeout + grace period
    tokio::time::sleep(Duration::from_millis(150)).await;

    // Process is stopped due to idle timeout
    assert!(!process.is_running());
    assert_eq!(process.state(), ProcessState::Ready);

    // Next request starts it again
    let res2 = process.request("echo", json!("resumed"), None).await.unwrap();
    assert_eq!(res2, "resumed");
    assert!(process.is_running());

    // Explicit stop()
    process.stop().await.unwrap();
    assert!(!process.is_running());
    assert_eq!(process.state(), ProcessState::Ready);
}

#[tokio::test]
async fn test_stderr_lines_and_log_notifications_and_password_redaction() {
    let subscriber = CaptureSubscriber::default();
    let logs = subscriber.logs.clone();
    let _guard = tracing::subscriber::set_default(subscriber);

    let tmp = tempfile::tempdir().unwrap();
    let config = make_echo_config(tmp.path());
    let secret = "super_secret_xyz123";
    let process = PluginProcess::new(config);

    // 1. Send stderr line containing the secret password
    process
        .request(
            "stderr",
            json!({ "text": format!("Error occurred with password {secret} in stderr") }),
            None,
        )
        .await
        .unwrap();

    // 2. Send log notifications at warn, error, info containing secret password
    process
        .request(
            "notify",
            json!({
                "method": "log",
                "params": {
                    "level": "warn",
                    "message": format!("Warning notice with {secret}")
                }
            }),
            None,
        )
        .await
        .unwrap();

    process
        .request(
            "notify",
            json!({
                "method": "log",
                "params": {
                    "level": "error",
                    "message": format!("Critical failure with {secret}")
                }
            }),
            None,
        )
        .await
        .unwrap();

    process
        .request(
            "notify",
            json!({
                "method": "log",
                "params": {
                    "level": "info",
                    "message": format!("Info note with {secret}")
                }
            }),
            None,
        )
        .await
        .unwrap();

    // Settle log processing
    tokio::time::sleep(Duration::from_millis(100)).await;
    process.stop().await.unwrap();

    let captured = logs.lock().unwrap().clone();
    assert!(!captured.is_empty(), "Logs must have been captured");

    let has_debug_stderr = captured.iter().any(|(lvl, msg)| {
        *lvl == tracing::Level::DEBUG
            && msg.contains("plugin_id=echo")
            && msg.contains("Error occurred with password *** in stderr")
    });
    assert!(has_debug_stderr, "stderr lines must be logged at DEBUG with plugin id: {:?}", captured);

    let has_warn_log = captured.iter().any(|(lvl, msg)| {
        *lvl == tracing::Level::WARN
            && msg.contains("plugin_id=echo")
            && msg.contains("Warning notice with ***")
    });
    assert!(has_warn_log, "log notification at WARN must be captured: {:?}", captured);

    let has_error_log = captured.iter().any(|(lvl, msg)| {
        *lvl == tracing::Level::ERROR
            && msg.contains("plugin_id=echo")
            && msg.contains("Critical failure with ***")
    });
    assert!(has_error_log, "log notification at ERROR must be captured: {:?}", captured);

    let has_info_log = captured.iter().any(|(lvl, msg)| {
        *lvl == tracing::Level::INFO
            && msg.contains("plugin_id=echo")
            && msg.contains("Info note with ***")
    });
    assert!(has_info_log, "log notification at INFO must be captured: {:?}", captured);

    // CRITICAL TEST REQUIREMENT:
    // "a test shows a password option value never appears in a log line"
    for (lvl, msg) in &captured {
        assert!(
            !msg.contains(secret),
            "Password value '{}' leaked in {:?} log line: '{}'",
            secret,
            lvl,
            msg
        );
    }
}

#[tokio::test]
async fn test_other_notifications_and_remote_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let config = make_echo_config(tmp.path());
    let process = PluginProcess::new(config);

    let mut notif_rx = process.notifications();

    // 1. Other notification reaches caller via broadcast channel
    process
        .request(
            "notify",
            json!({
                "method": "download/progress",
                "params": { "percentage": 75 }
            }),
            None,
        )
        .await
        .unwrap();

    let notif = tokio::time::timeout(Duration::from_millis(500), notif_rx.recv())
        .await
        .expect("notification received within timeout")
        .expect("broadcast ok");

    assert_eq!(notif.method, "download/progress");
    assert_eq!(notif.params.unwrap()["percentage"], 75);

    // 2. JSON-RPC errors from plugin become Remote { code, message, data }
    let err = process
        .request("options/apply", json!({ "options": { "password": "wrong" } }), None)
        .await
        .unwrap_err();

    match err {
        PluginError::Remote { code, message, data: _ } => {
            assert_eq!(code, -32000);
            assert_eq!(message, "Wrong password");
        }
        other => panic!("expected Remote error, got: {:?}", other),
    }

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_cancel_request_fails_at_once_with_cancelled_and_ignores_late_answer() {
    let temp = tempfile::tempdir().unwrap();
    let echo_bin = echo_plugin_path();

    let plugin_dir = temp.path().join("plugin");
    let data_dir = temp.path().join("data");
    let cache_dir = temp.path().join("cache");
    std::fs::create_dir_all(&plugin_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    std::fs::create_dir_all(&cache_dir).unwrap();

    let config = ProcessConfig::new(
        "test-cancel-plugin",
        echo_bin,
        plugin_dir,
        data_dir,
        cache_dir,
    );
    let process = PluginProcess::new(config);

    // Send a long sleep request with specific ID 42
    let req_proc = process.clone();
    let start = std::time::Instant::now();
    let req_handle = tokio::spawn(async move {
        req_proc
            .request_with_id(RpcId::Number(42), "sleep", json!({ "ms": 3000 }), None)
            .await
    });

    // Wait slightly so request is in-flight
    tokio::time::sleep(Duration::from_millis(50)).await;

    // Cancel request 42
    process.cancel_request(RpcId::Number(42)).await.expect("cancel_request succeeds");

    // Must fail at once with Cancelled
    let result = req_handle.await.expect("join handle");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_millis(500),
        "cancelled request must fail at once, took {:?}",
        elapsed
    );
    assert_eq!(result, Err(PluginError::Cancelled));

    // Wait for the plugin's sleep to finish in background to verify late answer is dropped without error
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Next request on same process works normally
    let echo_res = process.request("echo", json!({ "test": "ok" }), None).await.unwrap();
    assert_eq!(echo_res["test"], "ok");

    process.stop().await.unwrap();
}

#[tokio::test]
async fn test_initialize_carries_tools_ffmpeg_and_omits_when_none() {
    let temp = tempfile::tempdir().unwrap();
    let echo_bin = echo_plugin_path();

    // 1. With tools.ffmpeg present
    let p1 = temp.path().join("plugin1");
    let d1 = temp.path().join("data1");
    let c1 = temp.path().join("cache1");
    std::fs::create_dir_all(&p1).unwrap();
    std::fs::create_dir_all(&d1).unwrap();
    std::fs::create_dir_all(&c1).unwrap();

    let mut config_with_tool = ProcessConfig::new(
        "test-tool-present",
        echo_bin.clone(),
        p1,
        d1,
        c1,
    );
    let dummy_ffmpeg = temp.path().join("dummy_ffmpeg");
    config_with_tool.tools = Some(PluginTools {
        ffmpeg: Some(dummy_ffmpeg.clone()),
    });
    let process_with_tool = PluginProcess::new(config_with_tool);
    let init_params = process_with_tool.request("init_params", json!({}), None).await.unwrap();
    assert_eq!(
        init_params["tools"]["ffmpeg"].as_str(),
        Some(dummy_ffmpeg.to_str().unwrap())
    );
    process_with_tool.stop().await.unwrap();

    // 2. With tools = None (no tools.ffmpeg)
    let p2 = temp.path().join("plugin2");
    let d2 = temp.path().join("data2");
    let c2 = temp.path().join("cache2");
    std::fs::create_dir_all(&p2).unwrap();
    std::fs::create_dir_all(&d2).unwrap();
    std::fs::create_dir_all(&c2).unwrap();

    let mut config_without_tool = ProcessConfig::new(
        "test-tool-absent",
        echo_bin,
        p2,
        d2,
        c2,
    );
    config_without_tool.tools = None;
    let process_without_tool = PluginProcess::new(config_without_tool);
    let init_params_none = process_without_tool.request("init_params", json!({}), None).await.unwrap();
    assert!(
        init_params_none.get("tools").is_none() || init_params_none["tools"].is_null(),
        "tools must be omitted when none: {init_params_none:?}"
    );
    process_without_tool.stop().await.unwrap();
}
