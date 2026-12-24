//! App updates: how this copy was installed, and how it updates: by replacing itself, or through the package manager
//! for Flatpak and Homebrew copies.
//!
//! Every copy that checks asks GitHub's `latest.json` (scripts/make-latest-json.ts) for the newest version. A copy that
//! replaces itself (`replace.rs`) only takes a package signed with Encore's key. Flatpak copies install through the
//! Flatpak portal (`flatpak.rs`), Homebrew copies with `brew upgrade` (`homebrew.rs`), so the package manager keeps
//! knowing what is installed.
//!
//! Debug builds never check, so tests never touch the network. `ENCORE_TRY_UPDATE=<address of a latest.json>` is for the
//! pipeline's test: the copy takes itself for an old one, and installs what is offered there and restarts without
//! asking. The package has to be signed all the same.

use crate::backend::about::{is_newer, releases_between, Release};
use crate::backend::events::{AppEvent, AppEvents, EmitEvent, ToastKind};
use parking_lot::Mutex;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

#[cfg(target_os = "linux")]
mod flatpak;
#[cfg(target_os = "macos")]
mod homebrew;
mod replace;

const LATEST: &str = "https://github.com/lagmoellertim/encore/releases/latest/download/latest.json";
/// Where the release page of a version lives, for copies that can't update themselves.
const RELEASES_URL: &str = "https://github.com/lagmoellertim/encore/releases";
/// The first check waits a little, so the start isn't slowed by it.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(2);
/// A party runs for hours: look again every hour.
const CHECK_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// How this copy was installed, as far as updates are concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallKind {
    /// A debug build: no checks.
    Development,
    /// A package manager installed this copy. The app checks, and asks it to install the update.
    Managed(PackageManager),
    /// The DMG's `.app`, the Windows installer or the AppImage: Encore replaces it.
    SelfUpdate,
    /// The Linux tarball, or a copy that can't be replaced where it is: the app says a new version is out and opens
    /// its release page.
    NotifyOnly,
}

impl InstallKind {
    pub fn checks(self) -> bool {
        self != InstallKind::Development
    }

    /// Whether Encore can install an update itself (or have its package manager install it).
    pub fn installs(self) -> bool {
        self.manager().is_some() || self == InstallKind::SelfUpdate
    }

    pub fn manager(self) -> Option<PackageManager> {
        match self {
            InstallKind::Managed(m) => Some(m),
            _ => None,
        }
    }

    fn current() -> Self {
        if cfg!(debug_assertions) && try_update().is_none() {
            return InstallKind::Development;
        }
        #[cfg(target_os = "linux")]
        if std::env::var_os("FLATPAK_ID").is_some_and(|v| !v.is_empty())
            || std::path::Path::new("/.flatpak-info").exists()
        {
            return InstallKind::Managed(PackageManager::Flatpak);
        }
        // The cask installs the same DMG as the download: only Homebrew's own folder tells them apart
        #[cfg(target_os = "macos")]
        if homebrew::prefix().is_some() {
            return InstallKind::Managed(PackageManager::Homebrew);
        }
        if replace::own_package().is_some() {
            InstallKind::SelfUpdate
        } else {
            InstallKind::NotifyOnly
        }
    }
}

/// The package managers Encore can ask to install an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // each lives on one system
pub enum PackageManager {
    Flatpak,
    Homebrew,
}

impl PackageManager {
    pub const fn name(self) -> &'static str {
        match self {
            PackageManager::Flatpak => "Flatpak",
            PackageManager::Homebrew => "Homebrew",
        }
    }
}

/// What a package manager did when asked to install the update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(any(target_os = "linux", target_os = "macos")), allow(dead_code))]
enum ManagerOutcome {
    /// The new version is installed and runs after a restart.
    Installed,
    /// The package manager doesn't have the new version yet: its repository is updated a little after the release.
    NotThereYet,
}

/// Where the updater is.
#[derive(Debug, Clone, PartialEq)]
pub enum UpdateState {
    /// Not checked yet (or never: development copies).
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

impl UpdateState {
    /// The version found, whatever became of it.
    pub fn version(&self) -> Option<&str> {
        match self {
            UpdateState::Available { version }
            | UpdateState::Downloading { version, .. }
            | UpdateState::ReadyToRestart { version } => Some(version),
            UpdateState::Failed { version, .. } => version.as_deref(),
            _ => None,
        }
    }
}

/// Everything Settings › About shows about updates. Also the event sent on every change.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateStatus {
    pub install: InstallKind,
    pub state: UpdateState,
    /// What the update found brings, newest first: every release after the current version up to it.
    pub notes: Vec<Release>,
}

/// `latest.json`.
#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    platforms: HashMap<String, Package>,
}

/// One system's package in `latest.json`.
#[derive(Debug, Clone, Deserialize)]
struct Package {
    url: String,
    signature: String,
}

/// This system's name in `latest.json`.
fn platform() -> String {
    let os = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        std::env::consts::OS
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

fn try_update() -> Option<String> {
    std::env::var("ENCORE_TRY_UPDATE")
        .ok()
        .filter(|v| !v.is_empty())
}

/// The app's updater.
pub struct UpdateService {
    install: InstallKind,
    current: String,
    events: AppEvents,
    state: Mutex<UpdateState>,
    notes: Mutex<Vec<Release>>,
    /// The package of the version found. Copies that don't replace themselves have none.
    package: Mutex<Option<Package>>,
    /// Only one check or install at a time.
    busy: tokio::sync::Mutex<()>,
}

impl UpdateService {
    pub fn new(events: AppEvents) -> Arc<Self> {
        let install = InstallKind::current();
        tracing::info!(?install, "updates");
        Arc::new(Self {
            install,
            current: if try_update().is_some() {
                "0.0.0"
            } else {
                env!("CARGO_PKG_VERSION")
            }
            .into(),
            events,
            state: Mutex::new(UpdateState::Idle),
            notes: Mutex::default(),
            package: Mutex::default(),
            busy: tokio::sync::Mutex::default(),
        })
    }

    pub fn status(&self) -> UpdateStatus {
        UpdateStatus {
            install: self.install,
            state: self.state.lock().clone(),
            notes: self.notes.lock().clone(),
        }
    }

    fn set(&self, state: UpdateState) {
        *self.state.lock() = state;
        let _ = self.status().emit(&self.events);
    }

    fn toast(&self, message: impl Into<String>, kind: ToastKind) {
        self.events.emit(AppEvent::Toast {
            message: message.into(),
            kind,
        });
    }

    fn is_installing(&self) -> bool {
        matches!(
            &*self.state.lock(),
            UpdateState::Downloading { .. } | UpdateState::ReadyToRestart { .. }
        )
    }

    /// Asks GitHub for the newest release. Sends nothing but the request.
    pub async fn check(&self) {
        let _busy = self.busy.lock().await;
        if !self.install.checks() || self.is_installing() {
            return;
        }
        let known = self.state.lock().version().map(str::to_string);
        self.set(UpdateState::Checking);
        match self.look().await {
            Ok(Some((version, notes, package))) => {
                *self.notes.lock() = notes;
                *self.package.lock() = package;
                self.set(UpdateState::Available { version });
            }
            Ok(None) => {
                self.notes.lock().clear();
                *self.package.lock() = None;
                self.set(UpdateState::UpToDate);
            }
            Err(message) => {
                // An offline party is normal
                tracing::warn!("checking for updates failed: {message}");
                self.set(UpdateState::Failed {
                    message,
                    version: known,
                });
            }
        }
    }

    async fn look(&self) -> Result<Option<(String, Vec<Release>, Option<Package>)>, String> {
        let url = try_update().unwrap_or_else(|| LATEST.into());
        let answer = async {
            let answer = replace::client()?
                .get(url)
                .timeout(Duration::from_secs(30))
                .send()
                .await?
                .error_for_status()?;
            answer.bytes().await
        };
        let body = answer.await.map_err(replace::text)?;
        let manifest: Manifest =
            serde_json::from_slice(&body).map_err(|e| format!("latest.json can't be read: {e}"))?;
        self.offer(manifest)
    }

    /// What a manifest offers this copy: nothing when it isn't newer.
    fn offer(
        &self,
        mut m: Manifest,
    ) -> Result<Option<(String, Vec<Release>, Option<Package>)>, String> {
        let version = m.version.trim_start_matches('v').to_string();
        if !is_newer(&version, &self.current) {
            return Ok(None);
        }
        let package = m.platforms.remove(&platform());
        if self.install == InstallKind::SelfUpdate && package.is_none() {
            return Err(format!(
                "Encore {version} has no package for {}",
                platform()
            ));
        }
        Ok(Some((
            version.clone(),
            releases_between(&m.notes, &self.current, &version),
            package,
        )))
    }

    /// The person asked for a check: it answers even when nothing is new, as the row may already have said so.
    pub async fn check_now(&self) {
        self.check().await;
        if *self.state.lock() == UpdateState::UpToDate {
            self.toast(
                format!("Encore {} is the newest version", self.current),
                ToastKind::Info,
            );
        }
    }

    /// Installs the update the last check found. On Windows its installer takes over and Encore ends here; elsewhere
    /// the new version runs after [`Self::restart`].
    pub async fn install(self: &Arc<Self>) {
        let _busy = self.busy.lock().await;
        if !self.install.installs() || self.is_installing() {
            return;
        }
        let Some(version) = self.state.lock().version().map(str::to_string) else {
            return;
        };
        let manager = self.install.manager();
        self.set(UpdateState::Downloading {
            version: version.clone(),
            percent: manager.is_none().then_some(0),
        });

        let progress = {
            let (this, version) = (Arc::clone(self), version.clone());
            let last = Mutex::new(None);
            move |percent: Option<u8>| {
                if last.lock().replace(percent) != Some(percent) {
                    this.set(UpdateState::Downloading {
                        version: version.clone(),
                        percent,
                    });
                }
            }
        };
        let result = match manager {
            Some(manager) => match run_manager(manager, &version, progress).await {
                Ok(ManagerOutcome::Installed) => Ok(()),
                Ok(ManagerOutcome::NotThereYet) => Err(format!(
                    "{} doesn't have Encore {version} yet. Try again in a few minutes.",
                    manager.name()
                )),
                Err(message) => Err(message),
            },
            None => {
                let package = self.package.lock().clone();
                match package {
                    Some(package) => replace::install(&package, &version, progress).await,
                    None => Err("There is no package to install.".into()),
                }
            }
        };
        match result {
            // Its installer waits for this copy to end
            Ok(()) if cfg!(windows) => self.events.then(|app| app.quit()),
            Ok(()) => {
                tracing::info!("Encore {version} is installed");
                self.set(UpdateState::ReadyToRestart { version });
            }
            Err(message) => {
                tracing::warn!("installing Encore {version} failed: {message}");
                // Flatpak and Homebrew say what to do (a permission to give, a repository behind)
                if manager.is_some() {
                    self.toast(message.clone(), ToastKind::Error);
                }
                self.set(UpdateState::Failed {
                    message,
                    version: Some(version),
                });
            }
        }
    }

    /// Starts the installed update and ends this copy. A Flatpak copy has Flatpak start its newest version in a new
    /// sandbox: restarting in place would run the old one again.
    pub async fn restart(&self) {
        let started = match self.install {
            #[cfg(target_os = "linux")]
            InstallKind::Managed(PackageManager::Flatpak) => flatpak::spawn_latest().await,
            _ => replace::start_again(),
        };
        match started {
            Ok(()) => self.events.then(|app| app.quit()),
            Err(e) => {
                tracing::warn!("restarting failed: {e}");
                self.toast(
                    "Quit Encore and open it again to use the new version.",
                    ToastKind::Error,
                );
            }
        }
    }

    /// Opens the release page of the version found in the browser.
    pub fn open_release_page(&self) {
        let url = match self.state.lock().version() {
            Some(v) => format!("{RELEASES_URL}/tag/v{v}"),
            None => format!("{RELEASES_URL}/latest"),
        };
        if let Err(e) = open_path(std::path::Path::new(&url)) {
            tracing::warn!("opening {url} failed: {e}");
            self.toast("Couldn't open the download page.", ToastKind::Error);
        }
    }

    /// Checks a little after the start, then every hour, until an update is being installed.
    pub async fn watch(self: Arc<Self>) {
        if !self.install.checks() {
            return;
        }
        tokio::time::sleep(FIRST_CHECK_DELAY).await;
        replace::clean_up();
        while !self.is_installing() {
            self.check().await;
            if try_update().is_some() {
                self.install().await;
                if matches!(*self.state.lock(), UpdateState::ReadyToRestart { .. }) {
                    self.restart().await;
                }
                return;
            }
            tokio::time::sleep(CHECK_INTERVAL).await;
        }
    }
}

/// Asks the package manager to install `version`.
#[allow(unused_variables)]
async fn run_manager(
    manager: PackageManager,
    version: &str,
    progress: impl Fn(Option<u8>) + Send + 'static,
) -> Result<ManagerOutcome, String> {
    match manager {
        #[cfg(target_os = "linux")]
        PackageManager::Flatpak => flatpak::update(progress).await,
        // brew reports no percentage
        #[cfg(target_os = "macos")]
        PackageManager::Homebrew => homebrew::upgrade(version).await,
        #[allow(unreachable_patterns)]
        _ => Err(format!("{} isn't on this system.", manager.name())),
    }
}

/// Opens a folder in the file manager, or an address in the browser.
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
    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(s.to_string()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn service(install: InstallKind, current: &str) -> UpdateService {
        UpdateService {
            install,
            current: current.into(),
            events: AppEvents::new(),
            state: Mutex::new(UpdateState::Idle),
            notes: Mutex::default(),
            package: Mutex::default(),
            busy: tokio::sync::Mutex::default(),
        }
    }

    fn manifest(version: &str, platform: &str) -> Manifest {
        serde_json::from_value(serde_json::json!({
            "version": version,
            "notes": "## [0.6.0](x) (2027-01-02)\n\n### Features\n\n* a new thing\n\n## [0.5.0](x) (2026-12-01)\n\n### Bug Fixes\n\n* an old thing\n",
            "pub_date": "2027-01-02T00:00:00Z",
            "platforms": { platform: { "url": "https://example.org/encore", "signature": "c2ln" } },
        }))
        .unwrap()
    }

    #[test]
    fn only_a_newer_version_is_offered_with_what_it_brings() {
        let s = service(InstallKind::SelfUpdate, "0.5.0");
        let (version, notes, package) = s.offer(manifest("0.6.0", &platform())).unwrap().unwrap();
        assert_eq!(version, "0.6.0");
        assert_eq!(
            notes.iter().map(|r| r.version.as_str()).collect::<Vec<_>>(),
            ["0.6.0"]
        );
        assert!(package.is_some());
        assert!(s.offer(manifest("0.5.0", &platform())).unwrap().is_none());
        assert!(s.offer(manifest("0.4.9", &platform())).unwrap().is_none());
    }

    #[test]
    fn a_release_without_this_systems_package_only_matters_to_copies_that_need_it() {
        let other = || manifest("0.6.0", "plan9-mips");
        assert!(service(InstallKind::SelfUpdate, "0.5.0")
            .offer(other())
            .is_err());
        assert!(service(InstallKind::NotifyOnly, "0.5.0")
            .offer(other())
            .unwrap()
            .is_some());
        assert!(
            service(InstallKind::Managed(PackageManager::Flatpak), "0.5.0")
                .offer(other())
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn a_debug_build_never_checks() {
        assert_eq!(InstallKind::current(), InstallKind::Development);
        assert!(!InstallKind::Development.checks() && !InstallKind::Development.installs());
    }

    #[test]
    fn who_installs() {
        assert!(InstallKind::Managed(PackageManager::Homebrew).installs());
        assert!(InstallKind::SelfUpdate.installs());
        assert!(InstallKind::NotifyOnly.checks() && !InstallKind::NotifyOnly.installs());
    }
}
