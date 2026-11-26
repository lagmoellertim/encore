use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static BUILD_LOCK: Mutex<()> = Mutex::new(());

struct DirLock {
    path: PathBuf,
}

impl Drop for DirLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.path);
    }
}

fn find_workspace_root() -> Option<PathBuf> {
    let start_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let mut dir = start_dir;
    for _ in 0..6 {
        let manifest = dir.join("Cargo.toml");
        if manifest.is_file() && dir.join("plugins").is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

fn find_binary(bin_name: &str) -> Option<PathBuf> {
    let exe_name = if cfg!(windows) {
        format!("{bin_name}.exe")
    } else {
        bin_name.to_string()
    };

    // 1. CARGO_BIN_EXE_<bin_name>
    let env_key = format!("CARGO_BIN_EXE_{bin_name}");
    if let Ok(path) = std::env::var(&env_key) {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }

    // 2. Next to current test executable or parent of deps/
    if let Ok(mut path) = std::env::current_exe() {
        path.pop();
        let candidate = path.join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if path.file_name().and_then(|f| f.to_str()) == Some("deps") {
            path.pop();
            let candidate = path.join(&exe_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // 3. CARGO_TARGET_DIR
    if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
        let candidate = PathBuf::from(target_dir).join("debug").join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    // 4. Search target/debug walking up from CARGO_MANIFEST_DIR or current_dir
    let start_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let mut dir = start_dir;
    for _ in 0..6 {
        let candidate = dir.join("target").join("debug").join(&exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
        }
    }

    None
}

pub fn plugin_binary_path(package: &str, bin_name: &str) -> PathBuf {
    // 1. Fast path: check if binary is already built and available
    if let Some(path) = find_binary(bin_name) {
        return path;
    }

    // 2. In-process synchronization: only one thread builds at a time
    let _thread_guard = BUILD_LOCK.lock().unwrap();

    // Check again after acquiring thread lock
    if let Some(path) = find_binary(bin_name) {
        return path;
    }

    // 3. Cross-process synchronization: file lock in target directory
    let workspace_root = find_workspace_root();
    let lock_dir = workspace_root
        .as_ref()
        .map(|r| r.join("target"))
        .unwrap_or_else(std::env::temp_dir);
    let _ = std::fs::create_dir_all(&lock_dir);

    let lock_path = lock_dir.join(format!(".{bin_name}-build.lock"));
    let start = Instant::now();
    let timeout = Duration::from_secs(120);
    let mut acquired = false;

    while start.elapsed() < timeout {
        if let Some(path) = find_binary(bin_name) {
            return path;
        }

        match std::fs::create_dir(&lock_path) {
            Ok(_) => {
                acquired = true;
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                // Check for stale lock (> 60s)
                if let Ok(meta) = std::fs::metadata(&lock_path) {
                    if let Ok(modified) = meta.modified() {
                        if modified.elapsed().unwrap_or_default() > Duration::from_secs(60) {
                            let _ = std::fs::remove_dir(&lock_path);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(_) => {
                // If locking fails (e.g. permission or unsupported), proceed anyway
                break;
            }
        }
    }

    let _dir_guard = if acquired {
        Some(DirLock { path: lock_path })
    } else {
        None
    };

    // Check one more time now that cross-process lock is acquired
    if let Some(path) = find_binary(bin_name) {
        return path;
    }

    // 4. Build the binary using cargo
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut cmd = std::process::Command::new(cargo);
    cmd.args(["build", "-p", package]);
    if let Some(root) = &workspace_root {
        cmd.arg("--manifest-path").arg(root.join("Cargo.toml"));
        cmd.current_dir(root);
    }
    let output = cmd.output();

    if let Some(path) = find_binary(bin_name) {
        return path;
    }

    let stderr = output
        .map(|o| {
            format!(
                "exit={:?}\nstdout:\n{}\nstderr:\n{}",
                o.status.code(),
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            )
        })
        .unwrap_or_else(|e| format!("failed to invoke cargo: {e}"));

    panic!("Could not find or build {bin_name} binary ({package}). Details:\n{stderr}");
}

#[allow(dead_code)] // Shared across integration test binaries; not every binary uses both.
pub fn echo_plugin_path() -> PathBuf {
    plugin_binary_path("encore-echo-plugin", "encore-echo-plugin")
}

#[allow(dead_code)] // Shared across integration test binaries; not every binary uses both.
pub fn fake_source_plugin_path() -> PathBuf {
    plugin_binary_path("encore-fake-source-plugin", "encore-fake-source-plugin")
}
