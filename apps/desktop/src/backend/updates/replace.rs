//! Copies that replace themselves: download the package of `latest.json`, check that Encore's key signed it, and put it
//! where this copy is.
//!
//! - macOS: the new `.app` takes the old one's place in one step.
//! - Windows: the new version's installer runs (packaging/windows/installer) and starts Encore again.
//! - Linux: the new AppImage takes the old file's place in one step.

use super::Package;
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// Only updates signed with this key's private half are installed.
const KEY: &str = include_str!("../../../../../packaging/update-key.pub");
/// The start of every working folder's name.
const WORK: &str = "encore-update-";

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent("encore-updater")
        .connect_timeout(Duration::from_secs(20))
        // A stalled download ends, a slow one doesn't
        .read_timeout(Duration::from_secs(60))
        .build()
}

/// What an update replaces: the `.app`, the AppImage, or on Windows the folder the installer made. None for a copy that
/// can't be replaced where it is.
pub fn own_package() -> Option<PathBuf> {
    package_of(&std::env::current_exe().ok()?)
}

/// The `.app` around a program. None when it lies on something read-only: in the opened DMG, or where macOS runs an app
/// from that was never moved out of the downloads.
#[cfg(target_os = "macos")]
fn package_of(program: &Path) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let app = program
        .parent()
        .filter(|p| p.ends_with("Contents/MacOS"))?
        .ancestors()
        .nth(2)?;
    if app.extension()? != "app" {
        return None;
    }
    let path = std::ffi::CString::new(app.as_os_str().as_bytes()).ok()?;
    // SAFETY: a null-terminated path and a struct to fill, both alive for the call.
    let read_only = unsafe {
        let mut fs: libc::statfs = std::mem::zeroed();
        libc::statfs(path.as_ptr(), &mut fs) != 0 || fs.f_flags & libc::MNT_RDONLY as u32 != 0
    };
    (!read_only).then(|| app.to_path_buf())
}

#[cfg(windows)]
fn package_of(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?;
    folder
        .join("unins000.exe")
        .is_file()
        .then(|| folder.to_path_buf())
}

/// The AppImage this program runs from. The variables alone don't tell: an Encore started by another AppImage has that
/// one's.
#[cfg(target_os = "linux")]
fn package_of(program: &Path) -> Option<PathBuf> {
    let mounted = PathBuf::from(std::env::var_os("APPDIR")?);
    let file = PathBuf::from(std::env::var_os("APPIMAGE")?);
    (program.starts_with(mounted.canonicalize().ok()?) && file.is_file()).then_some(file)
}

/// Downloads the package and installs it. On Windows its installer waits for this copy to end.
pub(super) async fn install(
    package: &Package,
    version: &str,
    progress: impl Fn(Option<u8>),
) -> Result<(), String> {
    let own = own_package().ok_or("This copy of Encore can't be replaced.")?;
    let work = work_dir(&own)?;
    let file = work.join(if cfg!(windows) {
        "encore-setup.exe"
    } else {
        "encore-update"
    });
    let done = async {
        download(package, version, &file, progress).await?;
        let (file, work) = (file.clone(), work.clone());
        tokio::task::spawn_blocking(move || put_in_place(&file, &work, &own))
            .await
            .map_err(text)?
    }
    .await;
    // On Windows the installer runs in there: `clean_up` removes it at the next start
    if done.is_err() || !cfg!(windows) {
        let _ = std::fs::remove_dir_all(&work);
    }
    done
}

/// A new folder on the disk of what is replaced, so the new one can take its place in one step.
fn work_dir(own: &Path) -> Result<PathBuf, String> {
    let name = format!("{WORK}{}", uuid::Uuid::new_v4().simple());
    let temp = std::env::temp_dir();
    #[cfg(unix)]
    let roots = {
        use std::os::unix::fs::MetadataExt;
        let disk = |p: &Path| std::fs::metadata(p).map(|m| m.dev()).ok();
        [
            Some(temp).filter(|t| disk(t) == disk(own)),
            own.parent().map(Path::to_path_buf),
        ]
    };
    #[cfg(not(unix))]
    let roots = {
        let _ = own;
        [Some(temp)]
    };
    let mut failed = String::from("no folder to download to");
    for root in roots.into_iter().flatten() {
        let mut new = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
        match new.create(root.join(&name)) {
            Ok(()) => return Ok(root.join(&name)),
            Err(e) => failed = format!("{}: {e}", root.display()),
        }
    }
    Err(failed)
}

/// Removes what an update left behind: on Windows its installer, which runs on when Encore ends.
pub fn clean_up() {
    for entry in std::fs::read_dir(std::env::temp_dir())
        .into_iter()
        .flatten()
        .flatten()
    {
        if entry.file_name().to_string_lossy().starts_with(WORK)
            && entry.file_type().is_ok_and(|t| t.is_dir())
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Downloads into `file`, checking the signature along the way: when this fails, `file` must not be used.
async fn download(
    package: &Package,
    version: &str,
    file: &Path,
    progress: impl Fn(Option<u8>),
) -> Result<(), String> {
    let key = decoded(KEY).and_then(|k| PublicKey::decode(&k).map_err(text))?;
    let signature =
        decoded(&package.signature).and_then(|s| Signature::decode(&s).map_err(text))?;
    let mut check = key.verify_stream(&signature).map_err(text)?;

    let mut answer = client()
        .map_err(text)?
        .get(&package.url)
        .send()
        .await
        .map_err(text)?
        .error_for_status()
        .map_err(text)?;
    let total = answer.content_length().filter(|t| *t > 0);
    let mut received = 0u64;
    let mut out = std::fs::File::create(file).map_err(text)?;
    while let Some(chunk) = answer.chunk().await.map_err(text)? {
        check.update(&chunk);
        out.write_all(&chunk).map_err(text)?;
        received += chunk.len() as u64;
        progress(total.map(|t| (received * 100 / t).min(100) as u8));
    }
    out.sync_all().map_err(text)?;
    check
        .finalize()
        .map_err(|e| format!("the package isn't signed by Encore: {e}"))?;
    if !signed_for(signature.trusted_comment(), version) {
        return Err(format!(
            "the package is signed for another version than {version}"
        ));
    }
    Ok(())
}

fn decoded(base64: &str) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64.trim())
        .map_err(text)?;
    String::from_utf8(bytes).map_err(text)
}

/// `latest.json` itself isn't signed, but the package's file name is (packaging/sign-updates.sh), with the version in it:
/// nobody can pass an old package off as a new version.
fn signed_for(comment: &str, version: &str) -> bool {
    comment
        .split('\t')
        .filter_map(|p| p.strip_prefix("file:"))
        .any(|name| name.starts_with(&format!("encore-{version}-")))
}

#[cfg(target_os = "macos")]
fn put_in_place(file: &Path, work: &Path, own: &Path) -> Result<(), String> {
    // macOS' own tar: it keeps modes and links, and the signature with them
    let out = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(file)
        .arg("-C")
        .arg(work)
        .output()
        .map_err(text)?;
    if !out.status.success() {
        return Err(format!(
            "unpacking failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let new = work.join("Encore.app");
    if !new.join("Contents/MacOS/encore").is_file() {
        return Err("the package has no Encore.app".into());
    }
    let old = work.join("before.app");
    match swap(&new, own, &old) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            swap_as_admin(&new, own, &old)
        }
        other => other.map_err(text),
    }
}

/// `new` takes `own`'s place: both change places at once, or where the disk can't do that, one after the other.
#[cfg(target_os = "macos")]
fn swap(new: &Path, own: &Path, old: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let (a, b) = (
        std::ffi::CString::new(new.as_os_str().as_bytes())?,
        std::ffi::CString::new(own.as_os_str().as_bytes())?,
    );
    // SAFETY: two null-terminated paths that outlive the call.
    if unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        return Err(e);
    }
    std::fs::rename(own, old)?;
    std::fs::rename(new, own).inspect_err(|_| {
        let _ = std::fs::rename(old, own);
    })
}

/// The same for an account that may not change the folder: macOS asks for an administrator.
#[cfg(target_os = "macos")]
fn swap_as_admin(new: &Path, own: &Path, old: &Path) -> Result<(), String> {
    let script = format!(
        "do shell script {} with administrator privileges",
        in_quotes(&swap_command(new, own, old))
    );
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(script)
        .output()
        .map_err(text)?;
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
}

#[cfg(target_os = "macos")]
fn swap_command(new: &Path, own: &Path, old: &Path) -> String {
    let sh = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
    let (new, own, old) = (sh(new), sh(own), sh(old));
    format!("/bin/mv -f {own} {old} && {{ /bin/mv -f {new} {own} || {{ /bin/mv -f {old} {own}; exit 1; }}; }}")
}

/// As AppleScript writes a text.
#[cfg(target_os = "macos")]
fn in_quotes(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', r"\\").replace('"', "\\\""))
}

/// Starts the installer. It waits until Encore has ended, installs without asking, and starts the new version.
#[cfg(windows)]
fn put_in_place(file: &Path, _work: &Path, _own: &Path) -> Result<(), String> {
    Command::new(file)
        .args(["/P", "/UPDATE", "/R", "/ARGS"])
        .args(std::env::args_os().skip(1))
        // Else the new version would update again
        .env_remove("ENCORE_TRY_UPDATE")
        .spawn()
        .map(|_| ())
        .map_err(text)
}

#[cfg(target_os = "linux")]
fn put_in_place(file: &Path, _work: &Path, own: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(own).map_err(text)?.permissions().mode() | 0o100;
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode)).map_err(text)?;
    std::fs::rename(file, own).map_err(text)
}

/// Starts what is now in this copy's place.
pub fn start_again() -> Result<(), String> {
    #[cfg(target_os = "macos")]
    if let Some(app) = own_package() {
        // Through the system, like a click in the Dock: the new version asks for the mic in its own name
        let out = Command::new("/usr/bin/open")
            .arg("-n")
            .arg(app)
            .output()
            .map_err(text)?;
        return if out.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
        };
    }
    let mut next = match own_package().filter(|_| cfg!(target_os = "linux")) {
        Some(appimage) => {
            let mut next = Command::new(appimage);
            // Without FUSE it was unpacked to run: the new one has to be too
            if std::env::var("APPDIR").is_ok_and(|d| d.contains("appimage_extracted_")) {
                next.env("APPIMAGE_EXTRACT_AND_RUN", "1");
            }
            for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD"] {
                next.env_remove(name);
            }
            next
        }
        None => Command::new(std::env::current_exe().map_err(text)?),
    };
    next.args(std::env::args_os().skip(1))
        .env_remove("ENCORE_TRY_UPDATE")
        .spawn()
        .map_err(text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encores_key_can_be_read() {
        PublicKey::decode(&decoded(KEY).unwrap()).unwrap();
    }

    #[test]
    fn the_signed_file_name_has_to_be_of_the_version() {
        let comment = "timestamp:1766534400\tfile:encore-0.6.0-macos-arm64.app.tar.gz";
        assert!(signed_for(comment, "0.6.0"));
        assert!(!signed_for(comment, "0.6.1"));
        assert!(!signed_for(comment, "0.6"));
        assert!(!signed_for("timestamp:1766534400", "0.6.0"));
    }

    /// Serves `body` once and returns its address.
    fn serve(body: &'static [u8]) -> String {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/encore", server.local_addr().unwrap());
        std::thread::spawn(move || {
            use std::io::Read;
            let (mut s, _) = server.accept().unwrap();
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(body);
        });
        url
    }

    #[tokio::test]
    async fn a_package_signed_by_someone_else_is_refused() {
        // minisign's own example: a real signature, by another key
        let theirs = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1556193335\tfile:test\ny/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";
        let package = Package {
            url: serve(b"test"),
            signature: base64::engine::general_purpose::STANDARD.encode(theirs),
        };
        let dir = tempfile::tempdir().unwrap();
        assert!(download(&package, "0.6.0", &dir.path().join("p"), |_| {})
            .await
            .is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_new_app_takes_the_old_ones_place() {
        let dir = tempfile::tempdir().unwrap();
        let (new, own, old) = (
            dir.path().join("new.app"),
            dir.path().join("It's Encore.app"),
            dir.path().join("old.app"),
        );
        let make = || {
            for (app, what) in [(&new, "new"), (&own, "old")] {
                std::fs::create_dir_all(app).unwrap();
                std::fs::write(app.join("is"), what).unwrap();
            }
        };
        let is = || std::fs::read_to_string(own.join("is")).unwrap();
        make();
        swap(&new, &own, &old).unwrap();
        assert_eq!(is(), "new");
        // The command for an administrator does the same
        make();
        assert!(Command::new("/bin/sh")
            .arg("-c")
            .arg(swap_command(&new, &own, &old))
            .status()
            .unwrap()
            .success());
        assert_eq!(is(), "new");
        // and gives the old one back when there is no new one
        std::fs::remove_dir_all(&old).unwrap();
        assert!(!Command::new("/bin/sh")
            .arg("-c")
            .arg(swap_command(&new, &own, &old))
            .status()
            .unwrap()
            .success());
        assert_eq!(is(), "new");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_program_outside_an_app_is_no_package() {
        assert_eq!(package_of(Path::new("/tmp/target/debug/encore")), None);
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("Encore.app/Contents/MacOS/encore");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        assert_eq!(package_of(&program), Some(dir.path().join("Encore.app")));
    }
}
