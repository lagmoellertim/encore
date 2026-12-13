//! How a plugin command naming a bundled tool (uv) resolves: the override variable,
//! then the copy next to the app executable, then `PATH` (Platforms doc §3.2).

use encore_plugins::manifest::{
    bundled_tool_candidate, bundled_tool_dirs, bundled_tool_env, resolve_command,
};
use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).expect("create parent");
    fs::write(path, b"binary").expect("write file");
}

#[test]
fn next_to_the_app_executable() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    touch(&app.join("uv"));
    touch(&app.join("uv.exe"));

    assert_eq!(
        bundled_tool_candidate("uv", false, None, std::slice::from_ref(&app)),
        Some(app.join("uv"))
    );
    assert_eq!(
        bundled_tool_candidate("uv", true, None, std::slice::from_ref(&app)),
        Some(app.join("uv.exe"))
    );
}

#[test]
fn windows_needs_the_exe_name() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    touch(&app.join("uv"));

    assert_eq!(
        bundled_tool_candidate("uv", true, None, std::slice::from_ref(&app)),
        None
    );
}

#[test]
fn override_comes_before_the_app_folder() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    let custom = dir.path().join("custom").join("my-uv");
    touch(&app.join("uv"));
    touch(&custom);

    assert_eq!(
        bundled_tool_candidate(
            "uv",
            false,
            Some(custom.as_os_str()),
            std::slice::from_ref(&app)
        ),
        Some(custom)
    );
}

#[test]
fn override_that_isnt_a_file_falls_back_to_the_app_folder() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    touch(&app.join("uv"));
    let missing = dir.path().join("missing-uv");

    assert_eq!(
        bundled_tool_candidate(
            "uv",
            false,
            Some(missing.as_os_str()),
            std::slice::from_ref(&app)
        ),
        Some(app.join("uv"))
    );
    // A folder isn't a program either.
    assert_eq!(
        bundled_tool_candidate(
            "uv",
            false,
            Some(dir.path().as_os_str()),
            std::slice::from_ref(&app)
        ),
        Some(app.join("uv"))
    );
    assert_eq!(
        bundled_tool_candidate(
            "uv",
            false,
            Some(OsStr::new("")),
            std::slice::from_ref(&app)
        ),
        Some(app.join("uv"))
    );
}

#[test]
fn nothing_bundled_leaves_it_to_path() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    fs::create_dir_all(&app).unwrap();

    assert_eq!(
        bundled_tool_candidate("uv", false, None, std::slice::from_ref(&app)),
        None
    );
    assert_eq!(bundled_tool_candidate("uv", false, None, &[]), None);
}

#[test]
fn only_bundled_tools_are_looked_up_next_to_the_app() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("app");
    touch(&app.join("python3"));
    let custom = dir.path().join("python3-custom");
    touch(&custom);

    assert_eq!(
        bundled_tool_candidate(
            "python3",
            false,
            Some(custom.as_os_str()),
            std::slice::from_ref(&app)
        ),
        None
    );
}

#[test]
fn folders_are_tried_in_order() {
    let dir = tempdir().unwrap();
    let first = dir.path().join("first");
    let second = dir.path().join("second");
    fs::create_dir_all(&first).unwrap();
    touch(&second.join("uv"));

    assert_eq!(
        bundled_tool_candidate("uv", false, None, &[first.clone(), second.clone()]),
        Some(second.join("uv"))
    );
    touch(&first.join("uv"));
    assert_eq!(
        bundled_tool_candidate("uv", false, None, &[first.clone(), second]),
        Some(first.join("uv"))
    );
}

#[test]
fn the_app_folder_comes_first() {
    let dir = tempdir().unwrap();
    let bin = dir.path().join("usr").join("bin");
    let dirs = bundled_tool_dirs(&bin);
    assert_eq!(dirs.first(), Some(&bin));

    // The .deb: encore in /usr/bin, uv in /usr/lib/encore.
    let lib = dir.path().join("usr").join("lib").join("encore");
    if cfg!(target_os = "linux") {
        assert_eq!(dirs, vec![bin.clone(), lib.clone()]);
        touch(&lib.join("uv"));
        assert_eq!(
            bundled_tool_candidate("uv", false, None, &dirs),
            Some(lib.join("uv"))
        );
    } else {
        assert_eq!(dirs, vec![bin]);
    }
}

#[test]
fn resolve_command_prefers_the_bundled_uv() {
    let dir = tempdir().unwrap();
    let plugin_dir = dir.path().join("plugin");
    fs::create_dir_all(&plugin_dir).unwrap();
    let uv = dir.path().join("bundled").join("uv");
    touch(&uv);

    // This test file is its own process, so the variable reaches no other test.
    std::env::set_var("ENCORE_UV", &uv);
    let resolved = resolve_command("uv", &plugin_dir, false);
    std::env::remove_var("ENCORE_UV");

    assert_eq!(resolved, Ok(uv));
}

#[test]
fn plugins_get_the_bundled_uv_in_their_environment() {
    let dir = tempdir().unwrap();
    let app = dir.path().join("Encore.app").join("Contents").join("MacOS");
    let uv = app.join("uv");
    let system = std::env::join_paths([Path::new("/usr/bin"), Path::new("/bin")]).unwrap();

    let env = bundled_tool_env(&[("ENCORE_UV", uv.clone())], Some(&system));
    let get = |key: &str| {
        env.iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
            .unwrap()
    };

    // The plugin can run the app's uv by name or by ENCORE_UV, as a Finder-opened app
    // has only the system folders on PATH.
    assert_eq!(get("ENCORE_UV"), uv.as_os_str());
    let path: Vec<_> = std::env::split_paths(&get("PATH")).collect();
    assert_eq!(
        path,
        vec![
            app.clone(),
            Path::new("/usr/bin").into(),
            Path::new("/bin").into()
        ]
    );

    // The app folder isn't listed twice when PATH already has it.
    let again = bundled_tool_env(&[("ENCORE_UV", uv)], Some(&get("PATH")));
    let path: Vec<_> = std::env::split_paths(&again.last().unwrap().1).collect();
    assert_eq!(path.iter().filter(|p| **p == app).count(), 1);

    // No bundled tool found: the plugin keeps the app's environment as it is.
    assert!(bundled_tool_env(&[], Some(OsStr::new("/usr/bin"))).is_empty());
}
