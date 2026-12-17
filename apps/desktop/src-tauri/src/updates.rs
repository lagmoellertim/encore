//! App updates: how this copy was installed, and how it updates: Tauri's updater for the copies
//! that replace themselves, and the package manager for Flatpak and Homebrew copies.
//!
//! Three signals decide it (Platforms doc, "Updates"):
//! - the bundle type Tauri's bundler writes into each package's copy of the binary
//!   (`tauri::utils::platform::bundle_type`); copies taken from `target/release` (tarball,
//!   Flatpak) have none, and a macOS `.app` always reports `App`;
//! - Flatpak's `FLATPAK_ID`, set for every app it runs;
//! - Homebrew's `Caskroom/encore` folder, kept while the cask is installed (the cask installs the
//!   same DMG as the download, so nothing inside the app tells them apart).
//!
//! Every copy that checks asks GitHub's `latest.json` for the newest version. Flatpak copies then
//! install it through the Flatpak portal (`flatpak.rs`), Homebrew copies with `brew upgrade`
//! (`homebrew.rs`), so the package manager keeps knowing what is installed.
//!
//! Debug builds never check, so tests and the dev harness never touch the network.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tauri::utils::config::BundleType;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

#[cfg(target_os = "linux")]
mod flatpak;
#[cfg(target_os = "macos")]
mod homebrew;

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
    /// A package manager installed this copy (Flatpak, Homebrew). The app checks, and asks that
    /// package manager to install the update, so it keeps knowing what is installed.
    Managed { manager: String },
    /// The DMG's `.app`, the NSIS installer or the AppImage: the updater replaces it.
    SelfUpdate,
    /// The Linux tarball (or an earlier release's deb, rpm, Arch package or Windows portable zip):
    /// the app says a new version is out and opens its release page.
    NotifyOnly,
}

impl InstallKind {
    pub fn checks(&self) -> bool {
        !matches!(self, InstallKind::Development)
    }

    /// Whether Encore can install an update itself (or have its package manager install it).
    pub fn installs(&self) -> bool {
        matches!(self, InstallKind::SelfUpdate | InstallKind::Managed { .. })
    }
}

/// The package managers Encore can ask to install an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PackageManager {
    Flatpak,
    Homebrew,
}

impl PackageManager {
    const fn name(self) -> &'static str {
        match self {
            PackageManager::Flatpak => "Flatpak",
            PackageManager::Homebrew => "Homebrew",
        }
    }

    fn of(install: &InstallKind) -> Option<Self> {
        match install {
            InstallKind::Managed { manager } if manager == PackageManager::Flatpak.name() => {
                Some(PackageManager::Flatpak)
            }
            InstallKind::Managed { manager } if manager == PackageManager::Homebrew.name() => {
                Some(PackageManager::Homebrew)
            }
            _ => None,
        }
    }
}

/// What a package manager did when asked to install the update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
enum ManagerOutcome {
    /// The new version is installed and runs after a restart.
    Installed,
    /// The package manager doesn't have the new version yet: its repository is updated a little
    /// after the GitHub release.
    NotThereYet,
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
            manager: PackageManager::Flatpak.name().into(),
        };
    }
    if s.homebrew_cask {
        return InstallKind::Managed {
            manager: PackageManager::Homebrew.name().into(),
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
    homebrew::prefix().is_some()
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
    /// Installed; it runs after a restart. `relaunch` false: Encore can only quit, and is opened
    /// again by hand (a Flatpak copy started by Steam, which would lose track of a relaunched one).
    ReadyToRestart {
        version: String,
        relaunch: bool,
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
    manager: Option<PackageManager>,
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
            manager: PackageManager::of(&install),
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
            | UpdateState::ReadyToRestart { version, .. } => Some(version.clone()),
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
        if !self.install.installs() {
            return Err("This copy can't update itself.".into());
        }
        let _busy = self.busy.lock().await;
        if let Some(manager) = self.manager {
            return self.install_with(manager, app).await;
        }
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
                self.set_state(
                    app,
                    UpdateState::ReadyToRestart {
                        version,
                        relaunch: true,
                    },
                );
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

    /// Asks the package manager to install the update the last check found. Its progress shows as
    /// `Downloading` (without a percentage for Homebrew, which doesn't report one).
    async fn install_with(
        &self,
        manager: PackageManager,
        app: &AppHandle,
    ) -> Result<UpdateStatus, String> {
        let Some(version) = self.pending.lock().as_ref().map(|u| u.version.clone()) else {
            return Err("No update to install. Check for updates first.".into());
        };
        self.set_state(
            app,
            UpdateState::Downloading {
                version: version.clone(),
                percent: None,
            },
        );
        let progress_app = app.clone();
        let progress_version = version.clone();
        let progress = move |percent: Option<u8>| {
            if let Some(svc) = progress_app.try_state::<Arc<UpdateService>>() {
                svc.set_state(
                    &progress_app,
                    UpdateState::Downloading {
                        version: progress_version.clone(),
                        percent,
                    },
                );
            }
        };
        let result = run_manager(manager, &version, progress).await;
        match result {
            Ok(ManagerOutcome::Installed) => {
                *self.pending.lock() = None;
                self.set_state(
                    app,
                    UpdateState::ReadyToRestart {
                        version,
                        relaunch: can_relaunch(manager),
                    },
                );
            }
            Ok(ManagerOutcome::NotThereYet) => {
                let message = format!(
                    "{} doesn't have Encore {version} yet. Try again in a few minutes.",
                    manager.name()
                );
                tracing::info!("{message}");
                self.set_state(
                    app,
                    UpdateState::Failed {
                        message,
                        version: Some(version),
                    },
                );
            }
            Err(message) => {
                tracing::warn!("{} update failed: {message}", manager.name());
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

    /// Starts the installed update. A Flatpak copy asks Flatpak to start its newest version in a
    /// new sandbox (restarting in place would run the old one again) and quits; when Steam
    /// started it, it only quits. Everything else restarts in place: the updater or Homebrew
    /// replaced the files this copy runs from.
    pub async fn restart(&self, app: &AppHandle) -> Result<(), String> {
        if self.manager == Some(PackageManager::Flatpak) {
            #[cfg(target_os = "linux")]
            {
                if can_relaunch(PackageManager::Flatpak) {
                    flatpak::spawn_latest().await?;
                }
                app.exit(0);
                return Ok(());
            }
        }
        app.restart();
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

/// Asks the package manager to install `version`.
#[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
async fn run_manager(
    manager: PackageManager,
    version: &str,
    progress: impl Fn(Option<u8>) + Send + 'static,
) -> Result<ManagerOutcome, String> {
    match manager {
        #[cfg(target_os = "linux")]
        PackageManager::Flatpak => flatpak::update(progress).await,
        #[cfg(target_os = "macos")]
        PackageManager::Homebrew => {
            drop(progress); // brew reports no percentage
            homebrew::upgrade(version).await
        }
        #[allow(unreachable_patterns)]
        _ => Err(format!("{} isn't on this system.", manager.name())),
    }
}

/// Whether Encore can start the installed update itself. A Flatpak copy that Steam started
/// can't: Steam would see Encore quit, and Game Mode would hide the new window.
fn can_relaunch(manager: PackageManager) -> bool {
    manager != PackageManager::Flatpak || !started_by_steam()
}

fn started_by_steam() -> bool {
    ["SteamGameId", "SteamAppId"]
        .iter()
        .any(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty() && v != "0"))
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
        let kind = detect_install_kind(&s);
        assert_eq!(
            kind,
            InstallKind::Managed {
                manager: "Flatpak".into()
            }
        );
        assert!(kind.checks() && kind.installs());
        assert_eq!(PackageManager::of(&kind), Some(PackageManager::Flatpak));
    }

    #[test]
    fn homebrew_cask_is_managed_though_it_is_the_same_app() {
        let s = InstallSignals {
            homebrew_cask: true,
            ..signals(Some(BundleType::App))
        };
        let kind = detect_install_kind(&s);
        assert_eq!(
            kind,
            InstallKind::Managed {
                manager: "Homebrew".into()
            }
        );
        assert!(kind.checks() && kind.installs());
        assert_eq!(PackageManager::of(&kind), Some(PackageManager::Homebrew));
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
            assert!(kind.checks() && !kind.installs());
        }
    }
}
