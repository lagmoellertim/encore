use encore_plugins::install::{inspect_zip, install_zip, InstallError};
use encore_plugins::registry::{PluginPaths, PluginRegistry, PluginStatus};
use encore_store::Store;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::Path;
use tempfile::tempdir;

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

const VALID_MANIFEST_TOP: &str = r#"
api = 1

[plugin]
id = "demo-plugin"
name = "Demo Plugin"
version = "1.0.0"
icon = "icon.svg"

[run.default]
command = "bin/run.sh"
"#;

const VALID_SVG_ICON: &str = r#"<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg"><rect width="100" height="100" fill="red"/></svg>"#;

#[test]
fn test_inspect_zip_top_level_and_subfolder_and_invalid() {
    let temp = tempdir().expect("tempdir");
    let cache_dir = temp.path().join("cache");

    // 1. Top level plugin.toml
    let zip_top = temp.path().join("top.zip");
    create_test_zip(
        &zip_top,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("icon.svg", VALID_SVG_ICON.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho hi\n"),
        ],
    );

    let info_top = inspect_zip(&zip_top, &cache_dir).expect("inspect top zip");
    assert_eq!(info_top.manifest.plugin.id, "demo-plugin");
    assert!(info_top.icon_path.is_some());
    let icon_path = info_top.icon_path.unwrap();
    assert!(icon_path.exists());
    assert!(icon_path.starts_with(cache_dir.join("plugins").join(".zips")));

    // 2. Inside one top-level folder
    let zip_sub = temp.path().join("sub.zip");
    create_test_zip(
        &zip_sub,
        &[
            ("demo-folder/plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("demo-folder/icon.svg", VALID_SVG_ICON.as_bytes()),
            ("demo-folder/bin/run.sh", b"#!/bin/sh\necho hi\n"),
        ],
    );

    let info_sub = inspect_zip(&zip_sub, &cache_dir).expect("inspect subfolder zip");
    assert_eq!(info_sub.manifest.plugin.id, "demo-plugin");
    assert!(info_sub.icon_path.is_some());

    // 3. Missing plugin.toml
    let zip_none = temp.path().join("none.zip");
    create_test_zip(&zip_none, &[("readme.txt", b"hello")]);
    let err = inspect_zip(&zip_none, &cache_dir).unwrap_err();
    assert_eq!(err.to_string(), "This zip isn't a plugin");

    // 4. Nested too deep (two levels)
    let zip_deep = temp.path().join("deep.zip");
    create_test_zip(
        &zip_deep,
        &[("a/b/plugin.toml", VALID_MANIFEST_TOP.as_bytes())],
    );
    let err_deep = inspect_zip(&zip_deep, &cache_dir).unwrap_err();
    assert_eq!(err_deep.to_string(), "This zip isn't a plugin");
}

#[test]
fn test_install_zip_refuses_insecure_paths_and_writes_nothing() {
    let temp = tempdir().expect("tempdir");
    let plugins_root = temp.path().join("plugins");
    let cache_root = temp.path().join("cache");
    let store = Store::open_in_memory().expect("open store");

    // Zip with directory traversal
    let zip_traversal = temp.path().join("traversal.zip");
    create_test_zip(
        &zip_traversal,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("../escape.txt", b"evil content"),
        ],
    );

    let err = install_zip(&zip_traversal, &plugins_root, &cache_root, &store).unwrap_err();
    match err {
        InstallError::InsecurePath(msg) => assert!(msg.contains("Traversal") || msg.contains("..")),
        other => panic!("expected InsecurePath error, got: {:?}", other),
    }

    // Assert nothing was written
    assert!(!plugins_root.join("demo-plugin").exists());
    assert!(!plugins_root
        .join(".installing")
        .join("demo-plugin")
        .exists());
}

#[test]
fn test_install_unpack_rename_executable_bit_and_new_is_off() {
    let temp = tempdir().expect("tempdir");
    let plugins_root = temp.path().join("plugins");
    let cache_root = temp.path().join("cache");
    let store = Store::open_in_memory().expect("open store");

    let zip_file = temp.path().join("demo.zip");
    create_test_zip(
        &zip_file,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho hi\n"),
        ],
    );

    let installed =
        install_zip(&zip_file, &plugins_root, &cache_root, &store).expect("install zip");
    assert_eq!(installed.id, "demo-plugin");
    assert_eq!(installed.state, PluginStatus::Off, "new plugin must be off");

    let installed_dir = plugins_root.join("demo-plugin");
    assert!(installed_dir.join("plugin.toml").exists());
    let script_path = installed_dir.join("bin/run.sh");
    assert!(script_path.exists());

    // Check executable bit on Unix
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::metadata(&script_path).expect("metadata").permissions();
        assert_eq!(perms.mode() & 0o111, 0o111, "executable bit must be set");
    }

    // Verify stored state in DB has enabled = 0
    let state = store
        .get_plugin_state("demo-plugin")
        .expect("get state")
        .expect("found");
    assert!(!state.enabled);
}

#[test]
fn test_install_existing_id_keeps_data_folder_and_options() {
    let temp = tempdir().expect("tempdir");
    let plugins_root = temp.path().join("plugins");
    let data_root = temp.path().join("data");
    let cache_root = temp.path().join("cache");
    let store = Store::open_in_memory().expect("open store");

    let v1_zip = temp.path().join("v1.zip");
    create_test_zip(
        &v1_zip,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho v1\n"),
        ],
    );

    install_zip(&v1_zip, &plugins_root, &cache_root, &store).expect("install v1");

    // Create user data file in plugin-data
    let plugin_data_dir = data_root.join("plugin-data").join("demo-plugin");
    fs::create_dir_all(&plugin_data_dir).expect("create data dir");
    fs::write(
        plugin_data_dir.join("saved_data.json"),
        b"{\"user\":\"data\"}",
    )
    .expect("write data");

    // Set an option in store
    store
        .set_plugin_option("demo-plugin", "custom_key", &json!("saved_val"))
        .expect("set option");

    // Update with v2
    const V2_MANIFEST: &str = r#"
api = 1

[plugin]
id = "demo-plugin"
name = "Demo Plugin"
version = "1.1.0"

[run.default]
command = "bin/run.sh"
"#;

    let v2_zip = temp.path().join("v2.zip");
    create_test_zip(
        &v2_zip,
        &[
            ("plugin.toml", V2_MANIFEST.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho v2\n"),
        ],
    );

    let updated = install_zip(&v2_zip, &plugins_root, &cache_root, &store).expect("install v2");
    assert_eq!(updated.version, "1.1.0");
    assert_eq!(
        updated.state,
        PluginStatus::Off,
        "updated plugin must be off"
    );

    // Verify data folder was preserved
    assert!(
        plugin_data_dir.join("saved_data.json").exists(),
        "data folder preserved"
    );

    // Verify options in store were preserved
    let opts = store
        .get_plugin_options("demo-plugin")
        .expect("get options");
    assert_eq!(
        opts.get("custom_key"),
        Some(&json!("saved_val")),
        "options preserved"
    );
}

#[test]
fn test_trust_hash_verification_and_tamper_detection() {
    let temp = tempdir().expect("tempdir");
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    let store = Store::open_in_memory().expect("open store");
    let registry = PluginRegistry::new(paths.clone(), store.clone());

    let zip_file = temp.path().join("demo.zip");
    create_test_zip(
        &zip_file,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho hi\n"),
        ],
    );

    registry.install_zip(&zip_file).expect("install");

    // Turn plugin on
    let enabled_info = registry.set_enabled("demo-plugin", true).expect("turn on");
    assert_eq!(enabled_info.state, PluginStatus::Ready);

    let db_state = store.get_plugin_state("demo-plugin").unwrap().unwrap();
    assert!(db_state.enabled);
    assert!(!db_state.manifest_sha256.is_empty());
    assert!(!db_state.command_sha256.is_empty());

    // Tamper with plugin.toml
    let toml_path = paths.plugins_root.join("demo-plugin").join("plugin.toml");
    let mut content = fs::read_to_string(&toml_path).expect("read");
    content.push_str("\n# tampered\n");
    fs::write(&toml_path, content).expect("write tampered");

    // Scanning should turn plugin off and set reason message
    let list = registry.scan();
    let tampered = list.iter().find(|p| p.id == "demo-plugin").expect("found");
    assert_eq!(tampered.state, PluginStatus::Off);
    assert_eq!(
        tampered.message.as_deref(),
        Some("Demo Plugin changed. Turn it on again to use it.")
    );

    // Verify DB row was also updated to enabled = false
    let db_state_after = store.get_plugin_state("demo-plugin").unwrap().unwrap();
    assert!(!db_state_after.enabled);
}

#[test]
fn test_trust_hash_verification_setup_command_tamper_detection() {
    let temp = tempdir().expect("tempdir");
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    let store = Store::open_in_memory().expect("open store");
    let registry = PluginRegistry::new(paths.clone(), store.clone());

    let manifest = r#"
api = 1
[plugin]
id = "setup-tamper-plugin"
name = "Setup Tamper Plugin"
version = "1.0.0"

[run.default]
command = "bin/run.sh"

[setup.default]
command = "bin/setup.sh"
"#;

    let zip_file = temp.path().join("setup_tamper.zip");
    create_test_zip(
        &zip_file,
        &[
            ("plugin.toml", manifest.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho running\n"),
            ("bin/setup.sh", b"#!/bin/sh\necho setup\n"),
        ],
    );

    registry.install_zip(&zip_file).expect("install");

    // Turn plugin on
    let enabled_info = registry
        .set_enabled("setup-tamper-plugin", true)
        .expect("turn on");
    assert_eq!(enabled_info.state, PluginStatus::Ready);

    let db_state = store
        .get_plugin_state("setup-tamper-plugin")
        .unwrap()
        .unwrap();
    assert!(db_state.enabled);
    assert!(!db_state.command_sha256.is_empty());

    // Tamper with setup.sh
    let setup_path = paths
        .plugins_root
        .join("setup-tamper-plugin")
        .join("bin")
        .join("setup.sh");
    fs::write(&setup_path, b"#!/bin/sh\necho tampered setup\n").expect("write tampered setup");

    // Scanning should turn plugin off and set reason message
    let list = registry.scan();
    let tampered = list
        .iter()
        .find(|p| p.id == "setup-tamper-plugin")
        .expect("found");
    assert_eq!(tampered.state, PluginStatus::Off);
    assert_eq!(
        tampered.message.as_deref(),
        Some("Setup Tamper Plugin changed. Turn it on again to use it.")
    );

    // Verify DB row was also updated to enabled = false
    let db_state_after = store
        .get_plugin_state("setup-tamper-plugin")
        .unwrap()
        .unwrap();
    assert!(!db_state_after.enabled);
}

#[test]
fn test_remove_deletes_all_folders_state_and_options() {
    let temp = tempdir().expect("tempdir");
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    let store = Store::open_in_memory().expect("open store");
    let registry = PluginRegistry::new(paths.clone(), store.clone());

    let zip_file = temp.path().join("demo.zip");
    create_test_zip(
        &zip_file,
        &[
            ("plugin.toml", VALID_MANIFEST_TOP.as_bytes()),
            ("bin/run.sh", b"#!/bin/sh\necho hi\n"),
        ],
    );

    registry.install_zip(&zip_file).expect("install");

    // Create data and cache folders
    let data_dir = paths.data_root.join("plugin-data").join("demo-plugin");
    fs::create_dir_all(&data_dir).expect("create data dir");
    fs::write(data_dir.join("data.txt"), b"data").expect("write data");

    let cache_dir = paths.cache_root.join("plugins").join("demo-plugin");
    fs::create_dir_all(&cache_dir).expect("create cache dir");
    fs::write(cache_dir.join("cache.tmp"), b"cache").expect("write cache");

    store
        .set_plugin_option("demo-plugin", "opt", &json!("val"))
        .expect("set opt");

    // Remove plugin
    registry.remove("demo-plugin").expect("remove plugin");

    // Check all removed
    assert!(
        !paths.plugins_root.join("demo-plugin").exists(),
        "plugin folder removed"
    );
    assert!(!data_dir.exists(), "data folder removed");
    assert!(!cache_dir.exists(), "cache folder removed");
    assert!(
        store.get_plugin_state("demo-plugin").unwrap().is_none(),
        "state removed"
    );
    let opts = store.get_plugin_options("demo-plugin").unwrap();
    assert!(opts.is_empty(), "options removed");
}

#[test]
fn test_scanning_manifests_duplicates_and_dot_folders() {
    let temp = tempdir().expect("tempdir");
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    let store = Store::open_in_memory().expect("open store");
    let registry = PluginRegistry::new(paths.clone(), store);

    // 1. Folder starting with . (should be skipped)
    let dot_dir = paths.plugins_root.join(".installing");
    fs::create_dir_all(&dot_dir).expect("create dot dir");
    fs::write(dot_dir.join("plugin.toml"), VALID_MANIFEST_TOP).expect("write dot manifest");

    // 2. Folder with invalid manifest
    let bad_dir = paths.plugins_root.join("bad-plugin");
    fs::create_dir_all(&bad_dir).expect("create bad dir");
    fs::write(bad_dir.join("plugin.toml"), "api = 99\n").expect("write bad manifest");

    // 3. Two folders with same ID
    let dup1_dir = paths.plugins_root.join("dup1");
    fs::create_dir_all(&dup1_dir).expect("create dup1 dir");
    const DUP_MANIFEST: &str = r#"
api = 1
[plugin]
id = "shared-id"
name = "Shared Plugin"
version = "1.0.0"
[run.default]
command = "echo"
"#;
    fs::write(dup1_dir.join("plugin.toml"), DUP_MANIFEST).expect("write dup1");

    let dup2_dir = paths.plugins_root.join("dup2");
    fs::create_dir_all(&dup2_dir).expect("create dup2 dir");
    fs::write(dup2_dir.join("plugin.toml"), DUP_MANIFEST).expect("write dup2");

    // Scan
    let list = registry.scan();

    // Check .installing is skipped
    assert!(!list.iter().any(|p| p.id == ".installing"));

    // Check bad-plugin is listed as Error
    let bad = list
        .iter()
        .find(|p| p.id == "bad-plugin")
        .expect("found bad-plugin");
    assert_eq!(bad.state, PluginStatus::Error);
    assert_eq!(
        bad.message.as_deref(),
        Some("Made for a different version of the app")
    );

    // Check duplicate IDs are both Error with "Two plugins use the id <id>"
    let dups: Vec<_> = list.iter().filter(|p| p.id == "shared-id").collect();
    assert_eq!(dups.len(), 2, "both duplicate folders returned");
    for d in dups {
        assert_eq!(d.state, PluginStatus::Error);
        assert_eq!(
            d.message.as_deref(),
            Some("Two plugins use the id shared-id")
        );
    }
}

#[test]
fn test_fake_plugins_echo_manifest_in_debug() {
    let temp = tempdir().expect("tempdir");
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    let store = Store::open_in_memory().expect("open store");
    let registry = PluginRegistry::new(paths, store);

    // Set ENCORE_FAKE_PLUGINS=1
    std::env::set_var("ENCORE_FAKE_PLUGINS", "1");
    let list = registry.scan();
    std::env::remove_var("ENCORE_FAKE_PLUGINS");

    let echo = list
        .iter()
        .find(|p| p.id == "echo")
        .expect("echo plugin listed");
    assert_eq!(echo.name, "Echo");
    assert_eq!(
        echo.state,
        PluginStatus::Ready,
        "echo plugin is trusted and on"
    );
}
