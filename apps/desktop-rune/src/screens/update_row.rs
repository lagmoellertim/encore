//! Settings › About's Updates row (`updateRow.ts`), what A on it does, and the toast when a new version is out.

use crate::app::EncoreApp;
use crate::backend::updates::{InstallKind, UpdateState, UpdateStatus};
use crate::screens::about_cards;
use crate::shell::ToastKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateAction {
    Check,
    Install,
    Restart,
    OpenRelease,
}

impl UpdateAction {
    pub fn icon(self) -> &'static str {
        match self {
            UpdateAction::Check | UpdateAction::Restart => "rotate",
            UpdateAction::Install => "download",
            UpdateAction::OpenRelease => "forward",
        }
    }
}

pub struct UpdateRow {
    pub label: String,
    pub detail: String,
    /// The help panel's text while the row is focused.
    pub help: String,
    /// None: the row is only text.
    pub action: Option<UpdateAction>,
    /// Something runs: A does nothing then.
    pub busy: bool,
}

const CHECK_HELP: &str =
    "Ask for the newest version now. Encore also looks when it starts and every hour.";

pub fn of(app: &EncoreApp) -> UpdateRow {
    let development = UpdateStatus {
        install: InstallKind::Development,
        state: UpdateState::Idle,
        notes: vec![],
    };
    row(app.update_status.as_ref().unwrap_or(&development))
}

fn row(status: &UpdateStatus) -> UpdateRow {
    let make = |label: &str, detail: &str, help: &str, action, busy| UpdateRow {
        label: label.into(),
        detail: detail.into(),
        help: help.into(),
        action,
        busy,
    };
    if status.install == InstallKind::Development {
        return make("Updates", "Development build: no updates", "", None, false);
    }
    let manager = status.install.manager().map(|m| m.name());
    let install_help = match manager {
        Some(m) => format!(
            "See what's in the new version, then {m} installs it. Restart Encore when it is done."
        ),
        None => "See what's in the new version, then install it. Encore restarts when it is done."
            .into(),
    };
    let check = |detail, busy| {
        make(
            "Check for updates",
            detail,
            CHECK_HELP,
            Some(UpdateAction::Check),
            busy,
        )
    };
    let install = |version: &str, detail: &str, help: &str, busy| {
        make(
            &format!("Update to {version}"),
            detail,
            help,
            Some(UpdateAction::Install),
            busy,
        )
    };
    match &status.state {
        UpdateState::Idle => check("", false),
        UpdateState::UpToDate => check("You have the newest version", false),
        UpdateState::Checking => check("Checking…", true),
        UpdateState::Available { version } if status.install.installs() => install(version, "", &install_help, false),
        UpdateState::Available { version } => make(
            &format!("Encore {version} is out"),
            "",
            "Open the download page in your browser, then install the new version the way you installed this one.",
            Some(UpdateAction::OpenRelease),
            false,
        ),
        UpdateState::Downloading { version, percent } => {
            let mut doing = manager.map_or("Downloading…".to_string(), |m| format!("Updating with {m}…"));
            if let Some(p) = percent {
                doing = format!("{doing} {p}%");
            }
            let help = manager.map_or("Downloading the new version.".to_string(), |m| format!("{m} is installing the new version."));
            install(version, &doing, &help, true)
        }
        UpdateState::ReadyToRestart { version } => make(
            "Restart to finish",
            &format!("{version} is installed"),
            "Restart Encore to use the new version.",
            Some(UpdateAction::Restart),
            false,
        ),
        UpdateState::Failed { version: Some(version), message } if status.install.installs() => {
            // A package manager's reason says what to do (a permission to give, a repository not updated yet)
            install(version, "Didn't install. Try again.", if manager.is_some() { message } else { &install_help }, false)
        }
        UpdateState::Failed { .. } => check("Couldn't check. Try again.", false),
    }
}

/// A on the row. Installing shows what the update brings first.
pub fn press(app: &mut EncoreApp) {
    let row = of(app);
    match row.action {
        Some(UpdateAction::Install) if !row.busy => about_cards::open_install(app),
        Some(action) if !row.busy => run(app, action),
        _ => {}
    }
}

pub fn run(app: &EncoreApp, action: UpdateAction) {
    let (Some(updates), Some(rt)) = (app.backend.updates.clone(), &app.backend.runtime) else {
        return;
    };
    rt.spawn(async move {
        match action {
            UpdateAction::Check => updates.check_now().await,
            UpdateAction::Install => updates.install().await,
            UpdateAction::Restart => updates.restart().await,
            UpdateAction::OpenRelease => {
                let _ = tokio::task::spawn_blocking(move || updates.open_release_page()).await;
            }
        }
    });
}

/// News from the updater. A new version gets one toast per launch; a click on it opens the row.
pub fn changed(app: &mut EncoreApp, status: UpdateStatus) {
    if let UpdateState::Available { version } = &status.state {
        if app.announced_update.as_ref() != Some(version) {
            app.announced_update = Some(version.clone());
            let message = if status.install.installs() {
                format!("Encore {version} is ready to install in Settings")
            } else {
                format!("Encore {version} is out. Details in Settings")
            };
            app.update_toast = Some(app.push_toast_for(message, ToastKind::Info, 8000));
        }
    }
    app.update_status = Some(status);
}

/// A found update, for the previews.
pub fn example() -> UpdateStatus {
    use crate::backend::about::{ChangeGroup, ChangeKind, Release};
    let release = |version: &str, date: &str, items: &[&str]| Release {
        version: version.into(),
        date: Some(date.into()),
        groups: vec![ChangeGroup {
            kind: ChangeKind::New,
            items: items.iter().map(|i| i.to_string()).collect(),
        }],
    };
    UpdateStatus {
        install: InstallKind::SelfUpdate,
        state: UpdateState::Available {
            version: "9.1.0".into(),
        },
        notes: vec![
            release(
                "9.1.0",
                "2027-02-01",
                &["Duets for four", "A louder finale"],
            ),
            release("9.0.0", "2027-01-15", &["Encore runs without a web view"]),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::updates::PackageManager;

    fn at(install: InstallKind, state: UpdateState) -> UpdateRow {
        row(&UpdateStatus {
            install,
            state,
            notes: vec![],
        })
    }

    #[test]
    fn a_development_build_only_has_text() {
        let r = at(InstallKind::Development, UpdateState::Idle);
        assert_eq!((r.label.as_str(), r.action), ("Updates", None));
    }

    #[test]
    fn a_found_version_is_installed_or_downloaded_by_hand() {
        let found = || UpdateState::Available {
            version: "0.6.0".into(),
        };
        let r = at(InstallKind::SelfUpdate, found());
        assert_eq!(
            (r.label.as_str(), r.action),
            ("Update to 0.6.0", Some(UpdateAction::Install))
        );
        let r = at(InstallKind::NotifyOnly, found());
        assert_eq!(
            (r.label.as_str(), r.action),
            ("Encore 0.6.0 is out", Some(UpdateAction::OpenRelease))
        );
    }

    #[test]
    fn progress_is_shown_and_takes_no_press() {
        let state = |percent| UpdateState::Downloading {
            version: "0.6.0".into(),
            percent,
        };
        let r = at(InstallKind::SelfUpdate, state(Some(40)));
        assert_eq!((r.detail.as_str(), r.busy), ("Downloading… 40%", true));
        assert_eq!(
            at(InstallKind::Managed(PackageManager::Homebrew), state(None)).detail,
            "Updating with Homebrew…"
        );
    }

    #[test]
    fn a_failure_can_be_tried_again() {
        let failed = |version: Option<&str>| UpdateState::Failed {
            message: "why".into(),
            version: version.map(Into::into),
        };
        let r = at(
            InstallKind::Managed(PackageManager::Flatpak),
            failed(Some("0.6.0")),
        );
        assert_eq!(
            (r.help.as_str(), r.action),
            ("why", Some(UpdateAction::Install))
        );
        assert_eq!(
            at(InstallKind::SelfUpdate, failed(None)).action,
            Some(UpdateAction::Check)
        );
        assert_eq!(
            at(InstallKind::NotifyOnly, failed(Some("0.6.0"))).action,
            Some(UpdateAction::Check)
        );
    }
}
