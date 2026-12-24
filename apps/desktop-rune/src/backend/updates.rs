use crate::backend::events::{AppEvents, EmitEvent};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, notes: Option<String> },
    Downloading { version: String, percent: f32 },
    ReadyToRestart { version: String },
    ManagedExternally { manager: String, latest: Option<String> },
    Unavailable,
    Error { message: String },
}

pub fn open_path(path: &std::path::Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(path).status();
    #[cfg(target_os = "linux")]
    let status = std::process::Command::new("xdg-open").arg(path).status();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .status();
    status.map_err(|e| e.to_string())?;
    Ok(())
}

pub fn check_updates_noop(app: &AppEvents) -> UpdateStatus {
    let status = UpdateStatus::UpToDate;
    let _ = status.emit(app);
    status
}
