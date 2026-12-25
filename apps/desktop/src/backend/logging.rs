//! What Encore logs, to stderr and to `<app data>/logs/encore.log`.

use std::fs::File;
use std::io::IsTerminal;
use std::path::Path;
use std::sync::Mutex;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer};

/// What is logged when RUST_LOG is unset. symphonia logs every junk byte of a file it misreads at warn or info, so
/// it's held to errors: one bad sample can't flood the log. The graphics libraries tell about themselves at info.
fn default_filter() -> &'static str {
    if cfg!(debug_assertions) {
        "info,encore=debug,symphonia=error,wgpu=warn,naga=warn,ort=warn"
    } else {
        "info,symphonia=error,wgpu=warn,naga=warn,ort=warn"
    }
}

/// Starts logging. With a folder also to its `encore.log`; the last run's becomes `encore.log.1`, so two are kept.
pub fn start(folder: Option<&Path>) {
    let filter =
        || EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter()));
    let stderr = fmt::layer()
        .with_ansi(std::io::stderr().is_terminal())
        .with_writer(std::io::stderr)
        .with_filter(filter());
    let file = folder.and_then(open).map(|file| {
        fmt::layer()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .with_filter(filter())
    });
    // Fails when something logs already, as in the tests
    let _ = tracing_subscriber::registry()
        .with(stderr)
        .with(file)
        .try_init();
}

fn open(folder: &Path) -> Option<File> {
    std::fs::create_dir_all(folder).ok()?;
    let log = folder.join("encore.log");
    if log.exists() {
        let _ = std::fs::rename(&log, folder.join("encore.log.1"));
    }
    File::create(log).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn default_filter_keeps_symphonia_warnings_out_of_the_log() {
        let folder = tempfile::tempdir().unwrap();
        let file = open(folder.path()).unwrap();
        let subscriber = fmt()
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .with_env_filter(EnvFilter::new(default_filter()))
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(target: "symphonia_bundle_mp3::demuxer", "skipping junk at 3116 bytes");
            tracing::info!(target: "symphonia_core::probe", "found the format marker");
            tracing::error!(target: "symphonia_format_isomp4", "a real error");
            tracing::info!(target: "encore_audio::playback", "kept line");
        });
        let text = std::fs::read_to_string(folder.path().join("encore.log")).unwrap();
        assert!(!text.contains("skipping junk"), "{text}");
        assert!(!text.contains("found the format marker"), "{text}");
        assert!(text.contains("a real error"), "{text}");
        assert!(text.contains("kept line"), "{text}");
    }

    #[test]
    fn the_last_two_runs_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        for run in ["one", "two", "three"] {
            open(folder.path())
                .unwrap()
                .write_all(run.as_bytes())
                .unwrap();
        }
        let read = |name: &str| std::fs::read_to_string(folder.path().join(name)).unwrap();
        assert_eq!(read("encore.log"), "three");
        assert_eq!(read("encore.log.1"), "two");
    }
}
