//! Automated tests are silent: a test renders with `AudioEngine::new_offline`, which
//! opens no output device. `AudioEngine::new` opens the speakers unless the process is muted, so a
//! test may only call it where that is known: `null_output.rs` (sets `ENCORE_MUTE`) and the
//! real-device tests in `engine.rs`, which run only with `ENCORE_AUDIO_DEVICE_TESTS=1`.

use std::path::{Path, PathBuf};

/// Files allowed to call `AudioEngine::new(` in tests, and why.
const ALLOWED: &[(&str, &str)] = &[
    (
        "tests/null_output.rs",
        "sets ENCORE_MUTE before creating the engine",
    ),
    (
        "src/engine.rs",
        "real-device tests, opt-in through ENCORE_AUDIO_DEVICE_TESTS",
    ),
    (
        "tests/silent_tests.rs",
        "this check, which only names the call",
    ),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn audio_tests_never_open_the_speakers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rust_files(&root.join("tests"), &mut files);
    rust_files(&root.join("src"), &mut files);

    let needle = ["AudioEngine", "::new("].concat();
    let mut offenders = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .to_string_lossy()
            .replace('\\', "/");
        if ALLOWED.iter().any(|(allowed, _)| *allowed == rel) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        // In src, only the test modules count: production code creates the real engine.
        let test_part = if rel.starts_with("src/") {
            text.find("#[cfg(test)]").map_or("", |at| &text[at..])
        } else {
            &text[..]
        };
        if test_part.contains(&needle) {
            offenders.push(rel);
        }
    }
    assert!(
        offenders.is_empty(),
        "these tests open the real output device and play sound; use AudioEngine::new_offline: {offenders:?}"
    );
}
