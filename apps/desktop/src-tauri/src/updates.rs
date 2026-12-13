//! App updates: how this copy was installed, and Tauri's updater for the copies that may update
//! themselves.
//!
//! Three signals decide it (Platforms doc, "Updates"):
//! - the bundle type Tauri's bundler writes into each package's copy of the binary
//!   (`tauri::utils::platform::bundle_type`); copies taken from `target/release` (tarball,
//!   Flatpak) have none, and a macOS `.app` always reports `App`;
//! - Flatpak's `FLATPAK_ID`, set for every app it runs;
//! - Homebrew's `Caskroom/encore` folder, kept while the cask is installed (the cask installs the
//!   same DMG as the download, so nothing inside the app tells them apart).
//!
//! Debug builds never check, so tests and the dev harness never touch the network.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

/// Where the release page of a version lives, for copies that can't update themselves.
const RELEASES_URL: &str = "https://github.com/lagmoellertim/encore/releases";
/// The first check waits a little, so launch isn't slowed by it.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(2);
/// A party runs for hours: look again every hour.
const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// How this copy was installed, as far as updates are concerned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InstallKind {
    /// A debug build: no checks.
    Development,
    /// A package manager updates this copy; the app never checks.
    Managed { manager: String },
    /// The DMG's `.app`, the NSIS installer or the AppImage: the updater replaces it.
    SelfUpdate,
    /// The Linux tarball (or an earlier release's deb, rpm, Arch package or Windows portable zip):
    /// the app says a new version is out and opens its release page.
    NotifyOnly,
}

impl InstallKind {
    pub fn checks(&self) -> bool {
        matches!(self, InstallKind::SelfUpdate | InstallKind::NotifyOnly)
    }
}

/// What the detection looks at, so it can be tested without the machine.
#[derive(Debug, Clone)]
pub struct InstallSignals {
    pub debug_build: bool,
    pub flatpak: bool,
    pub homebrew_cask: bool,
    pub bundle: Option<BundleType>,
}

impl InstallSignals {
    /// The signals of the running copy.
    pub fn current() -> Self {
        Self {
            debug_build: cfg!(debug_assertions),
            flatpak: is_flatpak(),
            homebrew_cask: is_homebrew_cask(),
            bundle: tauri::utils::platform::bundle_type(),
        }
    }
}

pub fn detect_install_kind(s: &InstallSignals) -> InstallKind {
    if s.debug_build {
        return InstallKind::Development;
    }
    if s.flatpak {
        return InstallKind::Managed {
            manager: "Flatpak".into(),
        };
    }
    if s.homebrew_cask {
        return InstallKind::Managed {
            manager: "Homebrew".into(),
        };
    }
    match s.bundle {
        Some(BundleType::App | BundleType::Dmg | BundleType::Nsis | BundleType::AppImage) => {
            InstallKind::SelfUpdate
        }
        _ => InstallKind::NotifyOnly,
    }
}

#[cfg(target_os = "linux")]
fn is_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some_and(|v| !v.is_empty())
        || std::path::Path::new("/.flatpak-info").exists()
}

#[cfg(not(target_os = "linux"))]
fn is_flatpak() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn is_homebrew_cask() -> bool {
    // The cask token is `encore`; Homebrew lives in /opt/homebrew on Apple silicon and /usr/local
    // on Intel, or wherever HOMEBREW_PREFIX says when the app was opened from a shell.
    let mut prefixes = vec![
        std::path::PathBuf::from("/opt/homebrew"),
        std::path::PathBuf::from("/usr/local"),
    ];
    if let Some(p) = std::env::var_os("HOMEBREW_PREFIX") {
        prefixes.push(std::path::PathBuf::from(p));
    }
    prefixes
        .iter()
        .any(|p| p.join("Caskroom").join("encore").is_dir())
}

#[cfg(not(target_os = "macos"))]
fn is_homebrew_cask() -> bool {
    false
}

/// Where the updater is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateState {
    /// Not checked yet (or never: development and managed copies).
    Idle,
    Checking,
    UpToDate,
    Available {
        version: String,
    },
    /// `percent` is missing while the size isn't known.
    Downloading {
        version: String,
        percent: Option<u8>,
    },
    /// Installed; it runs after a restart.
    ReadyToRestart {
        version: String,
    },
    /// The last check or install failed. `version` is the update that was found, if any.
    Failed {
        message: String,
        version: Option<String>,
    },
}

/// Everything Settings › About shows about updates. Also the event sent on every change.
#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "update_status_changed")]
pub struct UpdateStatus {
    pub install: InstallKind,
    pub current_version: String,
    pub state: UpdateState,
    /// What the update found brings, newest first: every release after the current version up to it,
    /// from the notes that come with the update (latest.json's `notes`, the changelog). Empty when
    /// no update is found or it came without notes.
    pub notes: Vec<crate::about::Release>,
}

/// The app's updater, managed as Tauri state.
pub struct UpdateService {
    install: InstallKind,
    current_version: String,
    state: Mutex<UpdateState>,
    pending: Mutex<Option<tauri_plugin_updater::Update>>,
    notes: Mutex<Vec<crate::about::Release>>,
    /// Only one check or install at a time.
    busy: tokio::sync::Mutex<()>,
}

impl UpdateService {
    pub fn new(install: InstallKind, current_version: String) -> Arc<Self> {
        Arc::new(Self {
            install,
            current_version,
            state: Mutex::new(UpdateState::Idle),
            pending: Mutex::new(None),
            notes: Mutex::new(Vec::new()),
            busy: tokio::sync::Mutex::new(()),
        })
    }

    pub fn install_kind(&self) -> &InstallKind {
        &self.install
    }

    pub fn status(&self) -> UpdateStatus {
        UpdateStatus {
            install: self.install.clone(),
            current_version: self.current_version.clone(),
            state: self.state.lock().clone(),
            notes: self.notes.lock().clone(),
        }
    }

    fn set_state(&self, app: &AppHandle, state: UpdateState) {
        *self.state.lock() = state;
        let _ = self.status().emit(app);
    }

    /// The version found by the last check, if one is waiting or failed to install.
    fn found_version(&self) -> Option<String> {
        match &*self.state.lock() {
            UpdateState::Available { version }
            | UpdateState::Downloading { version, .. }
            | UpdateState::ReadyToRestart { version } => Some(version.clone()),
            UpdateState::Failed { version, .. } => version.clone(),
            _ => None,
        }
    }

    fn is_installing(&self) -> bool {
        matches!(
            &*self.state.lock(),
            UpdateState::Downloading { .. } | UpdateState::ReadyToRestart { .. }
        )
    }

    /// Asks GitHub for the latest release. Sends nothing but the request.
    pub async fn check(&self, app: &AppHandle) -> Result<UpdateStatus, String> {
        if !self.install.checks() {
            return Err("This copy doesn't check for updates.".into());
        }
        let _busy = self.busy.lock().await;
        if self.is_installing() {
            return Ok(self.status());
        }
        self.set_state(app, UpdateState::Checking);
        let result = async {
            use tauri_plugin_updater::UpdaterExt;
            app.updater()
                .map_err(|e| e.to_string())?
                .check()
                .await
                .map_err(|e| e.to_string())
        }
        .await;
        match result {
            Ok(Some(update)) => {
                let version = update.version.clone();
                *self.notes.lock() = crate::about::releases_between(
                    update.body.as_deref().unwrap_or_default(),
                    &self.current_version,
                    &version,
                );
                *self.pending.lock() = Some(update);
                self.set_state(app, UpdateState::Available { version });
            }
            Ok(None) => {
                *self.pending.lock() = None;
                self.notes.lock().clear();
                self.set_state(app, UpdateState::UpToDate);
            }
            Err(message) => {
                tracing::warn!("Update check failed: {message}");
                let version = self.pending.lock().as_ref().map(|u| u.version.clone());
                self.set_state(app, UpdateState::Failed { message, version });
            }
        }
        Ok(self.status())
    }

    /// Downloads and installs the update the last check found. On Windows the installer closes
    /// the app itself; elsewhere the new version runs after `restart`.
    pub async fn install(&self, app: &AppHandle) -> Result<UpdateStatus, String> {
        if self.install != InstallKind::SelfUpdate {
            return Err("This copy can't update itself.".into());
        }
        let _busy = self.busy.lock().await;
        let Some(update) = self.pending.lock().clone() else {
            return Err("No update to install. Check for updates first.".into());
        };
        let version = update.version.clone();
        self.set_state(
            app,
            UpdateState::Downloading {
                version: version.clone(),
                percent: Some(0),
            },
        );

        let mut received: u64 = 0;
        let mut last_percent: Option<u8> = Some(0);
        let progress_app = app.clone();
        let progress_version = version.clone();
        let result = update
            .download_and_install(
                |chunk, total| {
                    received += chunk as u64;
                    let percent = total
                        .filter(|t| *t > 0)
                        .map(|t| ((received.saturating_mul(100)) / t).min(100) as u8);
                    if percent != last_percent {
                        last_percent = percent;
                        if let Some(svc) = progress_app.try_state::<Arc<UpdateService>>() {
                            svc.set_state(
                                &progress_app,
                                UpdateState::Downloading {
                                    version: progress_version.clone(),
                                    percent,
                                },
                            );
                        }
                    }
                },
                || {},
            )
            .await;

        match result {
            Ok(()) => {
                *self.pending.lock() = None;
                self.set_state(app, UpdateState::ReadyToRestart { version });
            }
            Err(e) => {
                let message = e.to_string();
                tracing::warn!("Update install failed: {message}");
                self.set_state(
                    app,
                    UpdateState::Failed {
                        message,
                        version: Some(version),
                    },
                );
            }
        }
        Ok(self.status())
    }

    /// The release page of the version found, or of all releases.
    pub fn release_page_url(&self) -> String {
        match self.found_version() {
            Some(v) => format!("{RELEASES_URL}/tag/v{v}"),
            None => format!("{RELEASES_URL}/latest"),
        }
    }

    /// Checks a little after launch, then every hour, until an update is being installed.
    /// Failures only log: an offline party is normal.
    pub fn start_background_checks(self: &Arc<Self>, app: AppHandle) {
        if !self.install.checks() {
            return;
        }
        let svc = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(FIRST_CHECK_DELAY).await;
            loop {
                if svc.is_installing() {
                    break;
                }
                let _ = svc.check(&app).await;
                tokio::time::sleep(CHECK_INTERVAL).await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signals(bundle: Option<BundleType>) -> InstallSignals {
        InstallSignals {
            debug_build: false,
            flatpak: false,
            homebrew_cask: false,
            bundle,
        }
    }

    #[test]
    fn debug_builds_never_check() {
        let s = InstallSignals {
            debug_build: true,
            ..signals(Some(BundleType::Nsis))
        };
        assert_eq!(detect_install_kind(&s), InstallKind::Development);
        assert!(!detect_install_kind(&s).checks());
    }

    #[test]
    fn flatpak_is_managed_even_without_a_bundle_type() {
        let s = InstallSignals {
            flatpak: true,
            ..signals(None)
        };
        assert_eq!(
            detect_install_kind(&s),
            InstallKind::Managed {
                manager: "Flatpak".into()
            }
        );
        assert!(!detect_install_kind(&s).checks());
    }

    #[test]
    fn homebrew_cask_is_managed_though_it_is_the_same_app() {
        let s = InstallSignals {
            homebrew_cask: true,
            ..signals(Some(BundleType::App))
        };
        assert_eq!(
            detect_install_kind(&s),
            InstallKind::Managed {
                manager: "Homebrew".into()
            }
        );
    }

    #[test]
    fn installers_and_appimage_update_themselves() {
        for b in [BundleType::App, BundleType::Nsis, BundleType::AppImage] {
            assert_eq!(
                detect_install_kind(&signals(Some(b.clone()))),
                InstallKind::SelfUpdate,
                "{b:?}"
            );
        }
    }

    #[test]
    fn packages_and_plain_copies_only_get_the_notice() {
        for b in [Some(BundleType::Deb), Some(BundleType::Rpm), None] {
            let kind = detect_install_kind(&signals(b.clone()));
            assert_eq!(kind, InstallKind::NotifyOnly, "{b:?}");
            assert!(kind.checks());
        }
    }
}
