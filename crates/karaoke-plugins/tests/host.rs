use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use serde_json::json;
use tempfile::tempdir;
use karaoke_store::Store;
use karaoke_plugins::{PluginHost, PluginPaths, PluginStatus};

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
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_aura-echo-plugin") {
        let p = PathBuf::from(path);
        if p.exists() {
            return p;
        }
    }
    if let Ok(mut path) = std::env::current_exe() {
        path.pop();
        if path.file_name().and_then(|f| f.to_str()) == Some("deps") {
            path.pop();
        }
        let exe = if cfg!(windows) { path.join("aura-echo-plugin.exe") } else { path.join("aura-echo-plugin") };
        if exe.exists() {
            return exe;
        }
    }
    let mut dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    for _ in 0..5 {
        let exe = if cfg!(windows) {
            dir.join("target/debug/aura-echo-plugin.exe")
        } else {
            dir.join("target/debug/aura-echo-plugin")
        };
        if exe.exists() {
            return exe;
        }
        if !dir.pop() {
            break;
        }
    }
    panic!("Could not find aura-echo-plugin binary");
}

#[tokio::test]
async fn test_host_echo_request_options_and_lifecycle() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("aura.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    // Package a zip with aura-echo-plugin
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
    assert_eq!(err, Err(karaoke_plugins::PluginError::Off));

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
