//! Flatpak copies: the Flatpak portal (`org.freedesktop.portal.Flatpak`) installs the update and
//! starts the new version. Every Flatpak app may talk to it, so the manifest needs no extra
//! permission, and it works in SteamOS Game Mode, which has no software centre.
//!
//! - `CreateUpdateMonitor` gives a monitor for this app; its `Update` pulls this app's newest
//!   commit from its remote (Encore's own repository) and reports `Progress` signals.
//! - `Spawn` with `LATEST_VERSION` starts the newest installed version in a new sandbox. A
//!   restart in place would run the old version again: a running sandbox keeps its commit.
//!
//! Reference: flatpak's `data/org.freedesktop.portal.Flatpak.xml`.

use super::ManagerOutcome;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::time::Duration;
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};

/// Pulling a new version over a slow line can take a while; a stalled one shouldn't hang forever.
const TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// The command that gives Encore the permission once, from a terminal.
const ALLOW_UPDATES: &str = "flatpak permission-set flatpak updates de.lagmoellertim.encore yes";

/// `FLATPAK_SPAWN_FLAGS_LATEST_VERSION`: run the newest installed version, not this one.
const SPAWN_LATEST_VERSION: u32 = 1 << 1;

/// `Progress`'s `status`.
const STATUS_RUNNING: u32 = 0;
const STATUS_EMPTY: u32 = 1;
const STATUS_DONE: u32 = 2;
const STATUS_ERROR: u32 = 3;

#[zbus::proxy(
    interface = "org.freedesktop.portal.Flatpak",
    default_service = "org.freedesktop.portal.Flatpak",
    default_path = "/org/freedesktop/portal/Flatpak"
)]
trait Portal {
    fn create_update_monitor(
        &self,
        options: HashMap<&str, Value<'_>>,
    ) -> zbus::Result<OwnedObjectPath>;

    #[allow(clippy::too_many_arguments)]
    fn spawn(
        &self,
        cwd_path: &[u8],
        argv: &[&[u8]],
        fds: HashMap<u32, Fd<'_>>,
        envs: HashMap<&str, &str>,
        flags: u32,
        options: HashMap<&str, Value<'_>>,
    ) -> zbus::Result<u32>;
}

#[zbus::proxy(
    interface = "org.freedesktop.portal.Flatpak.UpdateMonitor",
    default_service = "org.freedesktop.portal.Flatpak"
)]
trait UpdateMonitor {
    fn update(&self, parent_window: &str, options: HashMap<&str, Value<'_>>) -> zbus::Result<()>;

    fn close(&self) -> zbus::Result<()>;

    #[zbus(signal)]
    fn progress(&self, info: HashMap<String, OwnedValue>) -> zbus::Result<()>;
}

/// One `Progress` signal, read.
#[derive(Debug, Clone, PartialEq)]
struct ProgressInfo {
    status: u32,
    /// Overall percentage over all operations, when the portal reports one.
    percent: Option<u8>,
    error: Option<String>,
    /// The error's D-Bus name, such as `org.freedesktop.DBus.Error.AccessDenied`: unlike the
    /// message, it isn't translated.
    error_name: Option<String>,
}

fn read_progress(info: &HashMap<String, OwnedValue>) -> ProgressInfo {
    let u = |k: &str| info.get(k).and_then(|v| u32::try_from(v).ok());
    let s = |k: &str| {
        info.get(k)
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
    };
    let percent = match (u("n_ops"), u("op"), u("progress")) {
        (Some(n), Some(op), Some(p)) if n > 0 => {
            Some(((op.min(n - 1) * 100 + p.min(100)) / n).min(100) as u8)
        }
        (_, _, Some(p)) => Some(p.min(100) as u8),
        _ => None,
    };
    ProgressInfo {
        status: u("status").unwrap_or(STATUS_RUNNING),
        percent,
        error: s("error_message")
            .filter(|m| !m.is_empty())
            .or_else(|| s("error")),
        error_name: s("error").filter(|n| !n.is_empty()),
    }
}

/// Asks the portal to install this app's newest version, reporting progress as it goes.
pub async fn update(
    progress: impl Fn(Option<u8>) + Send + 'static,
) -> Result<ManagerOutcome, String> {
    let run = async {
        let conn = zbus::Connection::session().await.map_err(text)?;
        let portal = PortalProxy::new(&conn).await.map_err(text)?;
        let path = portal
            .create_update_monitor(HashMap::new())
            .await
            .map_err(text)?;
        let monitor = UpdateMonitorProxy::builder(&conn)
            .path(path)
            .map_err(text)?
            .build()
            .await
            .map_err(text)?;
        // Listen before asking, so no signal is missed.
        let mut signals = monitor.receive_progress().await.map_err(text)?;
        monitor
            .update("", HashMap::new())
            .await
            .map_err(update_error)?;

        let mut last = None;
        let outcome = loop {
            let Some(signal) = signals.next().await else {
                break Err("The Flatpak portal stopped answering.".to_string());
            };
            let args = signal.args().map_err(text)?;
            let p = read_progress(&args.info);
            match p.status {
                STATUS_RUNNING => {
                    if p.percent != last {
                        last = p.percent;
                        progress(p.percent);
                    }
                }
                STATUS_EMPTY => break Ok(ManagerOutcome::NotThereYet),
                STATUS_DONE => break Ok(ManagerOutcome::Installed),
                STATUS_ERROR => {
                    tracing::warn!("Flatpak update failed: {:?}: {:?}", p.error_name, p.error);
                    break Err(
                        if p.error_name.as_deref().is_some_and(is_permission_error) {
                            allow_message()
                        } else {
                            p.error
                                .map(|e| permission_message(&e))
                                .unwrap_or_else(|| "Flatpak couldn't install the update.".into())
                        },
                    );
                }
                other => tracing::debug!("Flatpak update progress with status {other}"),
            }
        };
        let _ = monitor.close().await;
        outcome
    };
    tokio::time::timeout(TIMEOUT, run)
        .await
        .unwrap_or_else(|_| Err("Flatpak took too long to install the update.".into()))
}

/// Starts the newest installed version of Encore in a new sandbox, with this copy's display and
/// session variables, and returns once the portal has started it.
pub async fn spawn_latest() -> Result<(), String> {
    let conn = zbus::Connection::session().await.map_err(text)?;
    let portal = PortalProxy::new(&conn).await.map_err(text)?;

    let cwd = bytestring(&std::env::var("HOME").unwrap_or_else(|_| "/".into()));
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "/app/bin/encore".into());
    let argv0 = bytestring(&exe);

    // The portal runs the command with its own environment, which may lack the display.
    let vars: Vec<(String, String)> = [
        "DISPLAY",
        "WAYLAND_DISPLAY",
        "XDG_SESSION_TYPE",
        "XDG_CURRENT_DESKTOP",
        "GDK_BACKEND",
        "GDK_SCALE",
        "LANG",
        "LC_ALL",
    ]
    .iter()
    .filter_map(|k| Some((k.to_string(), std::env::var(k).ok()?)))
    .collect();
    let envs: HashMap<&str, &str> = vars.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();

    portal
        .spawn(
            &cwd,
            &[&argv0],
            HashMap::new(),
            envs,
            SPAWN_LATEST_VERSION,
            HashMap::new(),
        )
        .await
        .map(|_| ())
        .map_err(|e| format!("Couldn't start the new version: {e}"))
}

/// Flatpak asks once whether an app may update itself, through the Access portal. SteamOS
/// Game Mode has none, so there the update ends in an error `Progress` ("No portal support
/// found") until the person
/// has allowed it: in Desktop Mode, where the dialog shows, or with one command.
fn permission_message(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("portal support") || lower.contains("not allowed") || lower.contains("access")
    {
        return allow_message();
    }
    error.to_string()
}

fn allow_message() -> String {
    format!(
        "Flatpak needs your OK once. Update Encore in Desktop Mode and allow it, or run `{ALLOW_UPDATES}`."
    )
}

/// The portal refuses an update it isn't allowed with a D-Bus error whose name says so, and a
/// message in the system's language ("Application update not allowed", "Anwendungsaktualisierung
/// nicht erlaubt"), so the name is what tells a missing permission apart.
fn is_permission_error(name: &str) -> bool {
    ["AccessDenied", "NotAllowed", "PermissionDenied"]
        .iter()
        .any(|n| name.ends_with(n))
}

/// What to tell the person when the portal refuses `Update` outright.
fn update_error(e: zbus::Error) -> String {
    if let zbus::Error::MethodError(name, message, _) = &e {
        tracing::warn!("Flatpak portal refused the update: {name}: {message:?}");
        if is_permission_error(name.as_str()) {
            return allow_message();
        }
    }
    permission_message(&e.to_string())
}

/// The portal reads paths as NUL-terminated byte strings.
fn bytestring(s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    b
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(pairs: &[(&str, Value<'static>)]) -> HashMap<String, OwnedValue> {
        pairs
            .iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    OwnedValue::try_from(v.try_clone().unwrap()).unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn progress_spans_all_operations() {
        let p = read_progress(&info(&[
            ("n_ops", Value::U32(2)),
            ("op", Value::U32(1)),
            ("progress", Value::U32(50)),
            ("status", Value::U32(STATUS_RUNNING)),
        ]));
        assert_eq!(p.percent, Some(75));
        assert_eq!(p.status, STATUS_RUNNING);
    }

    #[test]
    fn done_and_empty_are_told_apart() {
        assert_eq!(
            read_progress(&info(&[("status", Value::U32(STATUS_DONE))])).status,
            STATUS_DONE
        );
        assert_eq!(
            read_progress(&info(&[("status", Value::U32(STATUS_EMPTY))])).status,
            STATUS_EMPTY
        );
    }

    #[test]
    fn errors_keep_the_portals_message() {
        let p = read_progress(&info(&[
            ("status", Value::U32(STATUS_ERROR)),
            (
                "error",
                Value::from("org.freedesktop.Flatpak.Error.NotInstalled"),
            ),
            ("error_message", Value::from("Remote not found")),
        ]));
        assert_eq!(p.error.as_deref(), Some("Remote not found"));
    }

    #[test]
    fn a_missing_permission_says_how_to_give_it() {
        let m = permission_message("org.freedesktop.DBus.Error.Failed: No portal support found");
        assert!(
            m.contains("Desktop Mode") && m.contains(ALLOW_UPDATES),
            "{m}"
        );
        assert_eq!(permission_message("Network down"), "Network down");
    }

    #[test]
    fn a_refused_update_is_told_by_its_name_in_any_language() {
        assert!(is_permission_error(
            "org.freedesktop.DBus.Error.AccessDenied"
        ));
        assert!(is_permission_error(
            "org.freedesktop.portal.Error.NotAllowed"
        ));
        assert!(!is_permission_error(
            "org.freedesktop.Flatpak.Error.NotInstalled"
        ));
        let p = read_progress(&info(&[
            ("status", Value::U32(STATUS_ERROR)),
            (
                "error",
                Value::from("org.freedesktop.DBus.Error.AccessDenied"),
            ),
            (
                "error_message",
                Value::from("Anwendungsaktualisierung nicht erlaubt"),
            ),
        ]));
        assert_eq!(
            p.error_name.as_deref(),
            Some("org.freedesktop.DBus.Error.AccessDenied")
        );
    }

    #[test]
    fn paths_end_in_nul() {
        assert_eq!(bytestring("/app/bin/encore").last(), Some(&0));
    }
}
