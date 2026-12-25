//! Homebrew copies: `brew upgrade` installs the update, so Homebrew keeps knowing which version
//! is installed (the updater replacing the app would leave Homebrew's record behind).
//!
//! An app opened from the Dock has no shell `PATH`, so brew is run by its full path under the
//! prefix whose `Caskroom/encore` holds this copy.

use super::ManagerOutcome;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

/// The cask's full name: the token `encore` in the tap `lagmoellertim/tap`.
const CASK: &str = "lagmoellertim/tap/encore";
/// The cask's token. `brew list` knows installed casks only by it: given the full name it lists
/// nothing and fails.
const TOKEN: &str = "encore";
/// `brew upgrade` refreshes every tap first; on a slow line that and the DMG take a while.
const TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// The Homebrew prefix whose Caskroom holds Encore: /opt/homebrew on Apple silicon, /usr/local
/// on Intel, or wherever HOMEBREW_PREFIX says when the app was opened from a shell.
pub fn prefix() -> Option<PathBuf> {
    let mut prefixes = Vec::new();
    if let Some(p) = std::env::var_os("HOMEBREW_PREFIX") {
        prefixes.push(PathBuf::from(p));
    }
    prefixes.push(PathBuf::from("/opt/homebrew"));
    prefixes.push(PathBuf::from("/usr/local"));
    prefixes.into_iter().find(|p| {
        p.join("Caskroom").join("encore").is_dir() && p.join("bin").join("brew").is_file()
    })
}

/// Runs `brew upgrade --cask lagmoellertim/tap/encore`, then asks brew which version is installed.
pub async fn upgrade(version: &str) -> Result<ManagerOutcome, String> {
    let prefix = prefix().ok_or("Homebrew isn't installed where Encore expects it.")?;
    let out = brew(&prefix, &["upgrade", "--cask", CASK]).await?;
    if !out.status.success() {
        return Err(failure_message(&String::from_utf8_lossy(&out.stderr)));
    }
    let listed = brew(&prefix, &["list", "--cask", "--versions", TOKEN]).await?;
    let installed = String::from_utf8_lossy(&listed.stdout);
    Ok(outcome(&installed, version))
}

async fn brew(prefix: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    let bin = prefix.join("bin");
    let path = format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin.display());
    let child = tokio::process::Command::new(bin.join("brew"))
        .args(args)
        .env("PATH", path)
        // Refresh the taps before every upgrade, whatever HOMEBREW_AUTO_UPDATE_SECS or
        // HOMEBREW_NO_AUTO_UPDATE the shell that opened Encore set: a skipped refresh would miss
        // the new cask and look like "the tap is behind".
        .env("HOMEBREW_AUTO_UPDATE_SECS", "0")
        .env_remove("HOMEBREW_NO_AUTO_UPDATE")
        .env("HOMEBREW_NO_ENV_HINTS", "1")
        .env("HOMEBREW_NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(TIMEOUT, child).await {
        Ok(Ok(out)) => Ok(out),
        Ok(Err(e)) => Err(format!("Couldn't run Homebrew: {e}")),
        Err(_) => Err("Homebrew took too long. Run `brew upgrade` in Terminal.".into()),
    }
}

/// `brew list --versions` prints `encore 0.3.0`: the new version is installed when it is listed.
fn outcome(listed: &str, version: &str) -> ManagerOutcome {
    let installed = listed.split_whitespace().skip(1).any(|v| v == version);
    if installed {
        ManagerOutcome::Installed
    } else {
        ManagerOutcome::NotThereYet
    }
}

/// What to tell the person when brew fails. Homebrew can't ask for a password here, so a copy in a
/// folder this account can't write needs Terminal.
fn failure_message(stderr: &str) -> String {
    let lower = stderr.to_lowercase();
    if lower.contains("permission denied") || lower.contains("sudo") || lower.contains("password") {
        return "Homebrew needs permission it can't ask for here. Run `brew upgrade` in Terminal."
            .into();
    }
    let last = stderr
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty())
        .unwrap_or("Homebrew failed.");
    format!("Homebrew failed: {last}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_version_listed_means_installed() {
        assert_eq!(
            outcome("encore 0.3.0\n", "0.3.0"),
            ManagerOutcome::Installed
        );
    }

    #[test]
    fn the_old_version_listed_means_the_tap_is_behind() {
        assert_eq!(
            outcome("encore 0.2.0\n", "0.3.0"),
            ManagerOutcome::NotThereYet
        );
        assert_eq!(outcome("", "0.3.0"), ManagerOutcome::NotThereYet);
    }

    #[test]
    fn the_cask_name_is_not_taken_for_a_version() {
        assert_eq!(
            outcome("encore 0.2.0", "encore"),
            ManagerOutcome::NotThereYet
        );
    }

    #[test]
    fn permission_problems_point_to_terminal() {
        let m = failure_message("Error: Permission denied @ rb_sysopen - /Applications/Encore.app");
        assert!(m.contains("Terminal"), "{m}");
    }

    #[test]
    fn other_failures_keep_brews_last_line() {
        let m = failure_message("==> Downloading\nError: Download failed\n");
        assert_eq!(m, "Homebrew failed: Error: Download failed");
    }
}
