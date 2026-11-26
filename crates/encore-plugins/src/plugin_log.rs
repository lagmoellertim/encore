//! Per-plugin log files.
//!
//! `<logs root>/plugins/<id>.log` holds everything about one plugin, whatever the app log's level: setup output,
//! stderr, `log` messages and the host's own lines. Each line starts with the local time and its kind.
//! Nothing in the app reads these files. Writing never fails the plugin: an error is logged once and ignored.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Past this size the file becomes `<id>.log.1` and a new one starts.
pub const MAX_LOG_BYTES: u64 = 1024 * 1024;

#[derive(Debug)]
pub struct PluginLog {
    path: PathBuf,
    lock: Mutex<()>,
    warned: AtomicBool,
}

impl PluginLog {
    /// The log of one plugin under `logs_root`. Nothing is created until the first line is written.
    pub fn new(logs_root: &Path, plugin_id: &str) -> Self {
        Self {
            path: plugin_log_path(logs_root, plugin_id),
            lock: Mutex::new(()),
            warned: AtomicBool::new(false),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends `text` as one line per line of it, each `<local time> <kind> <line>`.
    /// Callers redact passwords first.
    pub fn write(&self, kind: &str, text: &str) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(e) = self.append(kind, text) {
            if !self.warned.swap(true, Ordering::SeqCst) {
                tracing::warn!(
                    "Can't write the log of a plugin ({}): {e}",
                    self.path.display()
                );
            }
        }
    }

    fn append(&self, kind: &str, text: &str) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        if let Ok(meta) = fs::metadata(&self.path) {
            if meta.len() >= MAX_LOG_BYTES {
                let rolled = rolled_path(&self.path);
                let _ = fs::remove_file(&rolled);
                fs::rename(&self.path, &rolled)?;
            }
        }

        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let mut out = String::new();
        if text.is_empty() {
            out.push_str(&format!("{time} {kind} \n"));
        }
        for line in text.lines() {
            out.push_str(&format!("{time} {kind} {line}\n"));
        }

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        file.write_all(out.as_bytes())
    }
}

/// `<logs root>/plugins/<id>.log`.
pub fn plugin_log_path(logs_root: &Path, plugin_id: &str) -> PathBuf {
    logs_root.join("plugins").join(format!("{plugin_id}.log"))
}

/// `<id>.log.1`, the file a full log rolls into.
pub fn rolled_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".1");
    PathBuf::from(name)
}

/// Deletes a removed plugin's log and its rolled file. Missing files are fine.
pub fn remove_logs(logs_root: &Path, plugin_id: &str) {
    let path = plugin_log_path(logs_root, plugin_id);
    let _ = fs::remove_file(rolled_path(&path));
    let _ = fs::remove_file(&path);
}
