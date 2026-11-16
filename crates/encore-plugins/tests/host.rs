use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use serde_json::json;
use tempfile::tempdir;
use encore_store::Store;
use encore_plugins::{PluginHost, PluginPaths, PluginStatus};

fn create_test_zip(zip_path: &Path, entries: &[(&str, &[u8])]) {
    let file = fs::File::create(zip_path).expect("create zip file");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for (name, content) in entries {
        zip.start_file(*name, options).expect("start zip file entry");
        zip.write_all(content).expect("write zip file entry");
    }
    zip.finish().expect("finish zip file");
}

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

#[tokio::test]
async fn test_host_echo_request_options_and_lifecycle() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    // Package a zip with encore-echo-plugin
    let echo_bin = echo_plugin_path();
    let echo_bin_bytes = fs::read(&echo_bin).expect("read echo binary");

    let manifest_toml = r#"
api = 1

[plugin]
id = "test-echo"
name = "Test Echo"
version = "1.0.0"

[run.default]
command = "bin/echo"

[[options]]
key = "greeting"
type = "text"
label = "Greeting"
default = "Hi"

[[options]]
key = "password"
type = "password"
label = "Password"
default = ""
"#;

    let zip_path = temp.path().join("echo.zip");
    create_test_zip(
        &zip_path,
        &[
            ("plugin.toml", manifest_toml.as_bytes()),
            ("bin/echo", &echo_bin_bytes),
        ],
    );

    let host = PluginHost::new(paths, store);

    // 1. Inspect zip
    let inspect = host.inspect_zip(&zip_path).expect("inspect_zip");
    assert_eq!(inspect.manifest.plugin.id, "test-echo");

    // 2. Install zip
    let installed = host.install_zip(&zip_path).await.expect("install_zip");
    assert_eq!(installed.id, "test-echo");
    assert_eq!(installed.state, PluginStatus::Off);

    // Initial list has it as Off
    let list = host.list();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].state, PluginStatus::Off);

    // Request while Off should fail with PluginError::Off
    let err = host.request("test-echo", "echo", json!({"msg": "hello"}), None).await;
    assert_eq!(err, Err(encore_plugins::PluginError::Off));

    // 3. Enable plugin
    let enabled = host.set_enabled("test-echo", true).await.expect("set_enabled");
    assert_eq!(enabled.state, PluginStatus::Ready);

    // 4. Request starts the process
    let res = host.request("test-echo", "echo", json!({"msg": "hello"}), None).await.expect("request");
    assert_eq!(res, json!({"msg": "hello"}));

    // List now reports Running
    let list_running = host.list();
    assert_eq!(list_running[0].state, PluginStatus::Running);

    // 5. Options get (passwords masked)
    let opts = host.options("test-echo").expect("options");
    assert_eq!(opts.get("greeting"), Some(&json!("Hi")));
    assert_eq!(opts.get("password"), Some(&json!({"set": false})));

    // 6. Set options with correct password
    let mut new_opts = HashMap::new();
    new_opts.insert("greeting".to_string(), json!("Howdy"));
    new_opts.insert("password".to_string(), json!("valid_pass"));
    host.set_options("test-echo", &new_opts).await.expect("set_options success");

    let opts_after = host.options("test-echo").expect("options");
    assert_eq!(opts_after.get("greeting"), Some(&json!("Howdy")));
    assert_eq!(opts_after.get("password"), Some(&json!({"set": true})));

    // 7. Set options with wrong password -> options/apply fails with "Wrong password"
    let mut wrong_opts = HashMap::new();
    wrong_opts.insert("password".to_string(), json!("wrong"));
    let opt_err = host.set_options("test-echo", &wrong_opts).await.unwrap_err();
    assert_eq!(opt_err.message, "Wrong password");

    // 8. Turn off stops process
    host.set_enabled("test-echo", false).await.expect("disable");
    let list_off = host.list();
    assert_eq!(list_off[0].state, PluginStatus::Off);

    // 9. Update plugin (re-install zip) keeps it off and stops process if running
    host.set_enabled("test-echo", true).await.expect("enable again");
    let _ = host.request("test-echo", "echo", json!({"again": true}), None).await.expect("request again");
    assert_eq!(host.list()[0].state, PluginStatus::Running);

    let updated = host.install_zip(&zip_path).await.expect("update zip");
    assert_eq!(updated.state, PluginStatus::Off);
    assert_eq!(host.list()[0].state, PluginStatus::Off);

    // 10. Remove plugin
    host.remove("test-echo").await.expect("remove");
    assert_eq!(host.list().len(), 0);
}

/// Options changed while a plugin's process is down (crashed or stopped idle) reach it when it starts again;
/// process state changes reach `subscribe_changes`; the folder is only scanned again on rescan, install, enable
/// and remove, not on every request.
#[tokio::test]
async fn test_host_stopped_process_gets_new_options_and_scan_is_cached() {
    let temp = tempdir().unwrap();
    let store = Store::open(temp.path().join("encore.db")).unwrap();
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();
    let plugins_root = paths.plugins_root.clone();

    let echo_bin_bytes = fs::read(echo_plugin_path()).expect("read echo binary");
    let manifest_toml = r#"
api = 1

[plugin]
id = "test-echo"
name = "Test Echo"
version = "1.0.0"

[run.default]
command = "bin/echo"

[[options]]
key = "greeting"
type = "text"
label = "Greeting"
default = "Hi"
"#;
    let zip_path = temp.path().join("echo.zip");
    create_test_zip(&zip_path, &[("plugin.toml", manifest_toml.as_bytes()), ("bin/echo", &echo_bin_bytes)]);

    let host = PluginHost::new(paths, store);
    let mut changes = host.subscribe_changes();
    host.install_zip(&zip_path).await.expect("install_zip");
    host.set_enabled("test-echo", true).await.expect("enable");

    // Starting the process is a state change.
    host.request("test-echo", "echo", json!({}), None).await.expect("start");
    let changed = tokio::time::timeout(std::time::Duration::from_secs(5), changes.recv()).await;
    assert_eq!(changed.expect("a change within 5 s").expect("recv"), "test-echo");

    // Crash it: the process is down but still known to the host.
    let _ = host.request("test-echo", "crash", json!({}), None).await;
    assert_ne!(host.list()[0].state, PluginStatus::Running);

    // Change an option while it's down, then start it again: initialize must carry the new value.
    let mut new_opts = HashMap::new();
    new_opts.insert("greeting".to_string(), json!("Howdy"));
    host.set_options("test-echo", &new_opts).await.expect("set_options while stopped");
    let got = host.request("test-echo", "options", json!({}), None).await.expect("options after restart");
    assert_eq!(got.get("greeting"), Some(&json!("Howdy")), "restarted plugin got {got}");

    // A hand edit of plugin.toml isn't seen until a rescan (no scan per request)...
    let manifest_path = plugins_root.join("test-echo").join("plugin.toml");
    let edited = fs::read_to_string(&manifest_path).unwrap().replace("Test Echo", "Test Echo Edited");
    fs::write(&manifest_path, edited).unwrap();
    assert_eq!(host.list()[0].name, "Test Echo");
    // ...and after one, the changed plugin is off again.
    host.rescan().await.expect("rescan");
    let after = &host.list()[0];
    assert_eq!(after.name, "Test Echo Edited");
    assert_eq!(after.state, PluginStatus::Off);

    host.stop_all().await;
}
