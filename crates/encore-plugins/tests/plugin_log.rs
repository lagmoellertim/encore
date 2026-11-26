//! Plugin log files: setup output, stderr, log messages and host lines.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use encore_plugins::plugin_log::{
    plugin_log_path, remove_logs, rolled_path, PluginLog, MAX_LOG_BYTES,
};
use encore_plugins::{PluginHost, PluginPaths, PluginStatus};
use encore_store::Store;
use serde_json::{json, Value};
use tempfile::tempdir;

mod common;
use common::echo_plugin_path;

fn create_test_zip(zip_path: &Path, entries: &[(&str, &[u8])]) {
    let file = fs::File::create(zip_path).expect("create zip file");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        zip.start_file(*name, options)
            .expect("start zip file entry");
        zip.write_all(content).expect("write zip file entry");
    }
    zip.finish().expect("finish zip file");
}

fn host_in(temp: &Path) -> PluginHost {
    let store = Store::open(temp.join("encore.db")).unwrap();
    let paths = PluginPaths {
        plugins_root: temp.join("plugins"),
        data_root: temp.join("data"),
        cache_root: temp.join("cache"),
        logs_root: temp.join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();
    PluginHost::new(paths, store)
}

fn log_file(temp: &Path, id: &str) -> PathBuf {
    plugin_log_path(&temp.join("logs"), id)
}

fn read_log(temp: &Path, id: &str) -> String {
    fs::read_to_string(log_file(temp, id)).unwrap_or_default()
}

/// Waits (up to 5 s) until the plugin's log contains `needle`, since stderr is read on its own task.
async fn wait_for_log(temp: &Path, id: &str, needle: &str) -> String {
    let start = Instant::now();
    loop {
        let text = read_log(temp, id);
        if text.contains(needle) || start.elapsed() > Duration::from_secs(5) {
            return text;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The kind of each log line that contains `needle`.
fn kinds_of(text: &str, needle: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.contains(needle))
        .map(|l| l.split_whitespace().nth(2).unwrap_or("").to_string())
        .collect()
}

fn echo_manifest(id: &str, extra: &str) -> String {
    format!(
        r#"
api = 1

[plugin]
id = "{id}"
name = "Log Test"
version = "1.0.0"

[run.default]
command = "bin/echo"
{extra}
"#
    )
}

fn echo_zip(temp: &Path, id: &str, manifest: &str) -> PathBuf {
    let bin = fs::read(echo_plugin_path()).expect("read echo binary");
    let zip = temp.join(format!("{id}.zip"));
    create_test_zip(
        &zip,
        &[("plugin.toml", manifest.as_bytes()), ("bin/echo", &bin)],
    );
    zip
}

#[test]
fn lines_have_time_and_kind() {
    let temp = tempdir().unwrap();
    let log = PluginLog::new(&temp.path().join("logs"), "demo");
    log.write("info", "hello");
    log.write("setup", "two\nlines");
    let text = read_log(temp.path(), "demo");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].ends_with(" info hello"), "{}", lines[0]);
    // "YYYY-MM-DD HH:MM:SS.mmm"
    assert_eq!(lines[0].len(), "2026-11-16 12:00:00.000 info hello".len());
    assert!(lines[1].ends_with(" setup two") && lines[2].ends_with(" setup lines"));
}

#[test]
fn full_file_rolls_to_rolled_name_and_restarts() {
    let temp = tempdir().unwrap();
    let logs = temp.path().join("logs");
    let log = PluginLog::new(&logs, "roller");
    let line = "x".repeat(1000);
    // Past 1 MB: the file rolls on the write after it reached the limit.
    for _ in 0..1100 {
        log.write("stderr", &line);
    }
    let current = fs::metadata(plugin_log_path(&logs, "roller"))
        .unwrap()
        .len();
    let rolled = fs::metadata(rolled_path(&plugin_log_path(&logs, "roller")))
        .unwrap()
        .len();
    assert!(
        rolled >= MAX_LOG_BYTES,
        "rolled file holds the first megabyte, got {rolled}"
    );
    assert!(current < MAX_LOG_BYTES, "a new file started, got {current}");

    // A second roll replaces the older .1 file.
    for _ in 0..1100 {
        log.write("stderr", &line);
    }
    assert!(rolled_path(&plugin_log_path(&logs, "roller")).exists());
}

#[test]
fn unwritable_logs_folder_is_ignored() {
    let temp = tempdir().unwrap();
    // The logs "folder" is a file, so nothing can be created under it.
    let blocked = temp.path().join("logs");
    fs::write(&blocked, b"not a folder").unwrap();
    let log = PluginLog::new(&blocked, "stuck");
    log.write("host", "this goes nowhere");
    log.write("host", "and so does this");
    assert!(fs::read_to_string(&blocked).unwrap() == "not a folder");
}

#[test]
fn remove_logs_deletes_both_files() {
    let temp = tempdir().unwrap();
    let logs = temp.path().join("logs");
    let log = PluginLog::new(&logs, "gone");
    log.write("host", "one");
    fs::write(rolled_path(log.path()), b"older").unwrap();
    remove_logs(&logs, "gone");
    assert!(!log.path().exists());
    assert!(!rolled_path(log.path()).exists());
}

#[tokio::test]
async fn setup_output_and_failure_are_in_the_log() {
    let temp = tempdir().unwrap();
    let host = host_in(temp.path());
    let manifest = format!(
        "{}\n[setup.default]\ncommand = \"bin/setup.sh\"\n",
        echo_manifest("setup-log", "")
    );
    let bin = fs::read(echo_plugin_path()).unwrap();
    let zip = temp.path().join("setup-log.zip");
    let failing = b"#!/bin/sh\necho 'setup out line'\necho 'setup err line' >&2\nexit 1\n";
    create_test_zip(
        &zip,
        &[
            ("plugin.toml", manifest.as_bytes()),
            ("bin/setup.sh", failing),
            ("bin/echo", &bin),
        ],
    );
    host.install_zip(&zip).await.expect("install");

    let err = host.set_enabled("setup-log", true).await.unwrap_err();
    assert_eq!(err.to_string(), "Cannot enable plugin: Setup failed");

    let text = read_log(temp.path(), "setup-log");
    assert_eq!(kinds_of(&text, "setup out line"), vec!["setup"], "{text}");
    assert_eq!(kinds_of(&text, "setup err line"), vec!["setup"], "{text}");
    assert_eq!(kinds_of(&text, "Setup failed"), vec!["host"], "{text}");
    assert_eq!(
        kinds_of(&text, "exited with code 1"),
        vec!["host"],
        "{text}"
    );
    let info = host
        .list()
        .into_iter()
        .find(|p| p.id == "setup-log")
        .unwrap();
    assert_eq!(info.state, PluginStatus::Error);
}

#[tokio::test]
async fn stderr_and_log_levels_all_land_in_the_log() {
    let temp = tempdir().unwrap();
    let host = host_in(temp.path());
    host.install_zip(&echo_zip(
        temp.path(),
        "levels",
        &echo_manifest("levels", ""),
    ))
    .await
    .unwrap();
    host.set_enabled("levels", true).await.unwrap();

    host.request(
        "levels",
        "stderr",
        json!({ "text": "plain stderr line" }),
        None,
    )
    .await
    .unwrap();
    for level in ["info", "warn", "error"] {
        host.request(
            "levels",
            "notify",
            json!({ "method": "log", "params": { "level": level, "message": format!("{level} message") } }),
            None,
        )
        .await
        .unwrap();
    }
    let text = wait_for_log(temp.path(), "levels", "plain stderr line").await;
    assert_eq!(
        kinds_of(&text, "plain stderr line"),
        vec!["stderr"],
        "{text}"
    );
    assert_eq!(kinds_of(&text, "info message"), vec!["info"], "{text}");
    assert_eq!(kinds_of(&text, "warn message"), vec!["warn"], "{text}");
    assert_eq!(kinds_of(&text, "error message"), vec!["error"], "{text}");
    assert_eq!(kinds_of(&text, "started:"), vec!["host"], "{text}");
    host.stop_all().await;
}

#[tokio::test]
async fn passwords_are_redacted_in_the_log() {
    let temp = tempdir().unwrap();
    let host = host_in(temp.path());
    let manifest = format!(
        "{}\n[[options]]\nkey = \"password\"\ntype = \"password\"\nlabel = \"Password\"\n",
        echo_manifest("secret", "")
    );
    host.install_zip(&echo_zip(temp.path(), "secret", &manifest))
        .await
        .unwrap();
    host.set_enabled("secret", true).await.unwrap();

    let mut values = std::collections::HashMap::new();
    values.insert("password".to_string(), json!("hunter2-pw"));
    host.set_options("secret", &values).await.unwrap();

    host.request(
        "secret",
        "notify",
        json!({ "method": "log", "params": { "level": "warn", "message": "password is hunter2-pw" } }),
        None,
    )
    .await
    .unwrap();
    host.request(
        "secret",
        "stderr",
        json!({ "text": "stderr has hunter2-pw too" }),
        None,
    )
    .await
    .unwrap();
    let text = wait_for_log(temp.path(), "secret", "stderr has").await;
    assert!(text.contains("password is ***"), "{text}");
    assert!(text.contains("stderr has *** too"), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    host.stop_all().await;
}

#[tokio::test]
async fn crashes_leave_host_lines_until_stopped_working() {
    let temp = tempdir().unwrap();
    let host = host_in(temp.path());
    host.install_zip(&echo_zip(
        temp.path(),
        "crashy",
        &echo_manifest("crashy", ""),
    ))
    .await
    .unwrap();
    host.set_enabled("crashy", true).await.unwrap();

    // Each crash exits the process; the next request starts it again, until the third crash.
    for _ in 0..10 {
        let _ = host.request("crashy", "crash", json!({}), None).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        if host
            .list()
            .iter()
            .any(|p| p.id == "crashy" && p.state == PluginStatus::Error)
        {
            break;
        }
    }
    let text = wait_for_log(temp.path(), "crashy", "Stopped working").await;
    assert!(text.contains("exited with code 1"), "{text}");
    assert_eq!(kinds_of(&text, "crashed").len(), 3, "three crashes: {text}");
    assert_eq!(kinds_of(&text, "Stopped working"), vec!["host"], "{text}");
    assert!(kinds_of(&text, "started:").len() >= 3, "{text}");
    host.stop_all().await;
}

#[tokio::test]
async fn update_keeps_the_log_and_remove_deletes_it() {
    let temp = tempdir().unwrap();
    let host = host_in(temp.path());
    let zip = echo_zip(temp.path(), "keeper", &echo_manifest("keeper", ""));
    host.install_zip(&zip).await.unwrap();
    host.set_enabled("keeper", true).await.unwrap();
    host.request("keeper", "echo", json!({ "a": 1 }), None)
        .await
        .unwrap();
    let before = read_log(temp.path(), "keeper");
    assert!(before.contains("started:"), "{before}");

    host.install_zip(&zip).await.unwrap();
    assert_eq!(
        read_log(temp.path(), "keeper"),
        before,
        "an update keeps the log"
    );

    host.remove("keeper").await.unwrap();
    assert!(
        !log_file(temp.path(), "keeper").exists(),
        "remove deletes the log"
    );
}

#[tokio::test]
async fn an_unwritable_logs_folder_does_not_stop_the_plugin() {
    let temp = tempdir().unwrap();
    let store = Store::open(temp.path().join("encore.db")).unwrap();
    let blocked = temp.path().join("logs");
    fs::write(&blocked, b"not a folder").unwrap();
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: blocked,
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();
    let host = PluginHost::new(paths, store);
    host.install_zip(&echo_zip(
        temp.path(),
        "blocked",
        &echo_manifest("blocked", ""),
    ))
    .await
    .unwrap();
    host.set_enabled("blocked", true).await.unwrap();

    let got: Value = host
        .request("blocked", "echo", json!({ "hi": "there" }), None)
        .await
        .unwrap();
    assert_eq!(got.get("hi"), Some(&json!("there")));
    host.stop_all().await;
}
