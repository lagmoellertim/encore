//! The data the in-app file picker draws (doc-39 "Data from Rust"): the places and drives down the
//! side, and one folder's entries. The naming, ordering, sorting and filtering are plain functions
//! that take what was read, so they are tested without a real disk; the parts that read the system
//! sit behind `cfg(target_os)` (doc-9 §4).

use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PickerPlaceKind {
    Home,
    Music,
    Downloads,
    System,
    Drive,
}

/// A drive's size in bytes, for the usage bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PickerSpace {
    pub total: u64,
    pub free: u64,
}

/// One entry of the picker's side list: a folder (Home, Music, Downloads) or a drive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PickerPlace {
    pub id: String,
    pub label: String,
    pub path: String,
    pub kind: PickerPlaceKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<PickerSpace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PickerEntryKind {
    Folder,
    File,
}

/// One row of the open folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct PickerEntry {
    pub name: String,
    pub kind: PickerEntryKind,
    /// Folders: the non-hidden entries directly inside; none when the folder can't be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<u32>,
    /// Files: the size in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub enum PickerError {
    #[serde(rename = "not-found")]
    NotFound,
    #[serde(rename = "no-access")]
    NoAccess,
    #[serde(rename = "other")]
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum PickerListing {
    Entries { entries: Vec<PickerEntry> },
    Failed { error: PickerError },
}

// ---------------------------------------------------------------------------------------------
// Naming, sorting: plain functions
// ---------------------------------------------------------------------------------------------

/// "512 GB", "1 TB", "1.5 TB": GB under 1 TB, TB with one decimal and no ".0" (decimal units, as
/// disks are sold).
pub fn size_label(bytes: u64) -> String {
    let gb = (bytes as f64 / 1e9).round();
    if gb < 1000.0 {
        return format!("{} GB", gb.max(1.0) as u64);
    }
    let tb = (bytes as f64 / 1e11).round() / 10.0;
    if tb.fract() == 0.0 {
        format!("{} TB", tb as u64)
    } else {
        format!("{tb:.1} TB")
    }
}

/// A Windows drive: "<label> (D:)", or "Local Disk (C:)" without a label.
#[allow(dead_code)]
pub fn windows_drive_name(label: Option<&str>, letter: char) -> String {
    let letter = letter.to_ascii_uppercase();
    match label.map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => format!("{l} ({letter}:)"),
        None => format!("Local Disk ({letter}:)"),
    }
}

/// A Linux or macOS drive: its volume label; else "System" for the system drive, "SD card" for an
/// `mmcblk*` device, or "<size> drive".
#[allow(dead_code)]
pub fn unix_drive_name(
    label: Option<&str>,
    device: Option<&str>,
    is_system: bool,
    total: u64,
) -> String {
    if let Some(l) = label.map(str::trim).filter(|l| !l.is_empty()) {
        return l.to_string();
    }
    if is_system {
        return "System".to_string();
    }
    let is_sd = device
        .and_then(|d| d.rsplit('/').next())
        .is_some_and(|d| d.starts_with("mmcblk"));
    if is_sd {
        "SD card".to_string()
    } else {
        format!("{} drive", size_label(total))
    }
}

fn digit_run(it: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut s = String::new();
    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
        s.push(c);
        it.next();
    }
    s.trim_start_matches('0').to_string()
}

/// Case-insensitive, natural order: "Song 2" before "Song 10".
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut ai, mut bi) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (ai.peek().copied(), bi.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (da, db) = (digit_run(&mut ai), digit_run(&mut bi));
                let ord = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(x), Some(y)) => {
                let ord = x.to_lowercase().cmp(y.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
                ai.next();
                bi.next();
            }
        }
    }
}

/// Folders first, then files, each group by name in natural order.
pub fn sort_entries(entries: &mut [PickerEntry]) {
    entries.sort_by(|a, b| {
        let group = |e: &PickerEntry| u8::from(e.kind == PickerEntryKind::File);
        group(a)
            .cmp(&group(b))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
}

// ---------------------------------------------------------------------------------------------
// Listing a folder
// ---------------------------------------------------------------------------------------------

fn is_hidden(entry: &std::fs::DirEntry) -> bool {
    entry.file_name().to_string_lossy().starts_with('.') || has_hidden_attribute(entry)
}

/// Windows marks hidden and system files with attributes rather than a leading dot.
#[cfg(windows)]
fn has_hidden_attribute(entry: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;
    entry
        .metadata()
        .is_ok_and(|meta| meta.file_attributes() & (HIDDEN | SYSTEM) != 0)
}

#[cfg(not(windows))]
fn has_hidden_attribute(_entry: &std::fs::DirEntry) -> bool {
    false
}

fn count_items(dir: &Path) -> Option<u32> {
    let read = std::fs::read_dir(dir).ok()?;
    let n = read
        .filter_map(Result::ok)
        .filter(|e| !is_hidden(e))
        .count();
    Some(n.min(u32::MAX as usize) as u32)
}

fn error_kind(e: &std::io::Error) -> PickerError {
    match e.kind() {
        std::io::ErrorKind::NotFound => PickerError::NotFound,
        std::io::ErrorKind::PermissionDenied => PickerError::NoAccess,
        _ => PickerError::Other,
    }
}

/// The folder's visible entries, folders first. Every file is returned: what is usable is the
/// View's business (doc-39 decision 6).
pub fn list_dir(path: &Path) -> PickerListing {
    let read = match std::fs::read_dir(path) {
        Ok(r) => r,
        Err(e) => {
            return PickerListing::Failed {
                error: error_kind(&e),
            }
        }
    };
    let mut entries = Vec::new();
    for entry in read.filter_map(Result::ok) {
        if is_hidden(&entry) {
            continue;
        }
        // Follow links: a link to a folder is a folder; a broken one is skipped.
        let Ok(meta) = std::fs::metadata(entry.path()) else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().into_owned();
        if meta.is_dir() {
            entries.push(PickerEntry {
                name,
                kind: PickerEntryKind::Folder,
                items: count_items(&entry.path()),
                size: None,
            });
        } else {
            entries.push(PickerEntry {
                name,
                kind: PickerEntryKind::File,
                items: None,
                size: Some(meta.len()),
            });
        }
    }
    sort_entries(&mut entries);
    PickerListing::Entries { entries }
}

// ---------------------------------------------------------------------------------------------
// Places and drives
// ---------------------------------------------------------------------------------------------

fn folder_place(
    id: &str,
    label: &str,
    kind: PickerPlaceKind,
    dir: Option<PathBuf>,
) -> Option<PickerPlace> {
    let dir = dir.filter(|d| d.is_dir())?;
    Some(PickerPlace {
        id: id.to_string(),
        label: label.to_string(),
        path: dir.to_string_lossy().into_owned(),
        kind,
        space: None,
    })
}

/// Home, Music and Downloads (each left out when missing), then the drives, system drive first.
pub fn assemble_places(
    home: Option<PathBuf>,
    music: Option<PathBuf>,
    downloads: Option<PathBuf>,
    drives: Vec<PickerPlace>,
) -> Vec<PickerPlace> {
    let mut places: Vec<PickerPlace> = [
        folder_place("home", "Home", PickerPlaceKind::Home, home),
        folder_place("music", "Music", PickerPlaceKind::Music, music),
        folder_place(
            "downloads",
            "Downloads",
            PickerPlaceKind::Downloads,
            downloads,
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    let (system, rest): (Vec<_>, Vec<_>) = drives
        .into_iter()
        .partition(|d| d.kind == PickerPlaceKind::System);
    places.extend(system);
    places.extend(rest);
    places
}

fn drive_place(
    path: &str,
    label: String,
    is_system: bool,
    space: Option<PickerSpace>,
) -> PickerPlace {
    PickerPlace {
        id: if is_system {
            "system".to_string()
        } else {
            format!("drive:{path}")
        },
        label,
        path: path.to_string(),
        kind: if is_system {
            PickerPlaceKind::System
        } else {
            PickerPlaceKind::Drive
        },
        space,
    }
}

/// One line of `/proc/self/mounts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountEntry {
    pub device: String,
    pub mount_point: String,
}

/// `/proc/self/mounts` writes space, tab, newline and backslash as `\040`, `\011`, `\012`, `\134`.
fn unescape_mount(s: &str) -> String {
    let b = s.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let octal = i + 3 < b.len()
            && b[i] == b'\\'
            && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c));
        if octal {
            bytes.push(u8::from_str_radix(&s[i + 1..i + 4], 8).unwrap_or(b'?'));
            i += 4;
        } else {
            bytes.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

pub fn parse_mounts(text: &str) -> Vec<MountEntry> {
    text.lines()
        .filter_map(|line| {
            let mut f = line.split_whitespace();
            let device = f.next()?;
            let mount_point = f.next()?;
            Some(MountEntry {
                device: unescape_mount(device),
                mount_point: unescape_mount(mount_point),
            })
        })
        .collect()
}

/// A `/dev/disk/by-label` name escapes odd characters as `\xNN` ("My\x20Disk").
pub fn decode_label_escapes(s: &str) -> String {
    let b = s.as_bytes();
    let mut bytes = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() && b[i + 1] == b'x' {
            if let Ok(v) = u8::from_str_radix(&s[i + 2..i + 4], 16) {
                bytes.push(v);
                i += 4;
                continue;
            }
        }
        bytes.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The mounts that count as drives: a folder directly under `/run/media/<user>`, `/media/<user>`
/// or `/mnt` (decision 10), in the order they are listed.
pub fn linux_drive_mounts(mounts: &[MountEntry], user: &str) -> Vec<MountEntry> {
    let roots = [
        format!("/run/media/{user}"),
        format!("/media/{user}"),
        "/mnt".to_string(),
    ];
    let mut seen = HashSet::new();
    mounts
        .iter()
        .filter(|m| {
            roots.iter().any(|r| {
                m.mount_point
                    .strip_prefix(r.as_str())
                    .and_then(|rest| rest.strip_prefix('/'))
                    .is_some_and(|name| !name.is_empty() && !name.contains('/'))
            })
        })
        .filter(|m| seen.insert(m.mount_point.clone()))
        .cloned()
        .collect()
}

/// A mount's volume label: the filesystem label (by device), else the mount folder's name when
/// udisks made it under `/run/media/<user>` or `/media/<user>`, which names it after the label.
pub fn linux_label(
    mount: &MountEntry,
    user: &str,
    by_label: &HashMap<String, String>,
) -> Option<String> {
    if let Some(l) = by_label.get(&mount.device) {
        return Some(l.clone());
    }
    [format!("/run/media/{user}/"), format!("/media/{user}/")]
        .iter()
        .find_map(|root| mount.mount_point.strip_prefix(root.as_str()))
        .map(str::to_string)
}

/// The Linux drives: `/` first, then the other mounts in mount order. `space` measures a path;
/// the system drive is measured at `system_space_path` (the partition Home is on, since that is
/// where songs go), its path stays `/`.
#[allow(dead_code)]
pub fn linux_drive_list(
    mounts_text: &str,
    user: &str,
    by_label: &HashMap<String, String>,
    system_space_path: &str,
    space: &dyn Fn(&str) -> Option<PickerSpace>,
) -> Vec<PickerPlace> {
    let mounts = parse_mounts(mounts_text);
    let sys_space = space(system_space_path).or_else(|| space("/"));
    let mut out = vec![drive_place(
        "/",
        unix_drive_name(None, None, true, sys_space.map_or(0, |s| s.total)),
        true,
        sys_space,
    )];
    for m in linux_drive_mounts(&mounts, user) {
        let sp = space(&m.mount_point);
        let label = linux_label(&m, user, by_label);
        let name = unix_drive_name(
            label.as_deref(),
            Some(&m.device),
            false,
            sp.map_or(0, |s| s.total),
        );
        out.push(drive_place(&m.mount_point, name, false, sp));
    }
    out
}

/// The macOS drives: the startup volume at `/` (named as the system shows it), then `/Volumes/*`
/// but the startup volume. `volumes` is each `/Volumes` folder's name and whether it is the
/// startup volume (a link to `/`).
#[allow(dead_code)]
pub fn mac_drive_list(
    volumes: &[(String, bool)],
    space: &dyn Fn(&str) -> Option<PickerSpace>,
) -> Vec<PickerPlace> {
    let startup = volumes.iter().find(|(_, s)| *s).map(|(n, _)| n.as_str());
    let sys_space = space("/");
    let mut out = vec![drive_place(
        "/",
        unix_drive_name(startup, None, true, sys_space.map_or(0, |s| s.total)),
        true,
        sys_space,
    )];
    for (name, _) in volumes.iter().filter(|(_, s)| !*s) {
        let path = format!("/Volumes/{name}");
        let sp = space(&path);
        out.push(drive_place(
            &path,
            unix_drive_name(Some(name), None, false, sp.map_or(0, |s| s.total)),
            false,
            sp,
        ));
    }
    out
}

/// The Windows drives: the system drive first, then the other drive letters in order. `letters`
/// is each fixed or removable drive's letter and volume label.
#[allow(dead_code)]
pub fn windows_drive_list(
    system_letter: char,
    letters: &[(char, Option<String>)],
    space: &dyn Fn(&str) -> Option<PickerSpace>,
) -> Vec<PickerPlace> {
    let system = system_letter.to_ascii_uppercase();
    let mut ordered: Vec<&(char, Option<String>)> = letters
        .iter()
        .filter(|(l, _)| l.to_ascii_uppercase() == system)
        .collect();
    ordered.extend(
        letters
            .iter()
            .filter(|(l, _)| l.to_ascii_uppercase() != system),
    );
    ordered
        .into_iter()
        .map(|(l, label)| {
            let l = l.to_ascii_uppercase();
            let path = format!("{l}:\\");
            drive_place(
                &path,
                windows_drive_name(label.as_deref(), l),
                l == system,
                space(&path),
            )
        })
        .collect()
}

// --- reading the system ------------------------------------------------------------------------

#[cfg(unix)]
fn statvfs_space(path: &str) -> Option<PickerSpace> {
    let c = std::ffi::CString::new(path).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    #[allow(clippy::unnecessary_cast)]
    let frsize = st.f_frsize as u64;
    #[allow(clippy::unnecessary_cast)]
    Some(PickerSpace {
        total: st.f_blocks as u64 * frsize,
        free: st.f_bavail as u64 * frsize,
    })
}

#[cfg(target_os = "linux")]
fn read_drives() -> Vec<PickerPlace> {
    let user = std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .or_else(|| {
            dirs::home_dir().and_then(|h| h.file_name().map(|n| n.to_string_lossy().into_owned()))
        })
        .unwrap_or_default();
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    let mut by_label = HashMap::new();
    if let Ok(dir) = std::fs::read_dir("/dev/disk/by-label") {
        for e in dir.filter_map(Result::ok) {
            if let Ok(target) = std::fs::canonicalize(e.path()) {
                by_label.insert(
                    target.to_string_lossy().into_owned(),
                    decode_label_escapes(&e.file_name().to_string_lossy()),
                );
            }
        }
    }
    let home = dirs::home_dir()
        .map(|h| h.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/".to_string());
    linux_drive_list(&mounts, &user, &by_label, &home, &statvfs_space)
}

#[cfg(target_os = "macos")]
fn read_drives() -> Vec<PickerPlace> {
    let mut volumes: Vec<(String, bool)> = std::fs::read_dir("/Volumes")
        .map(|d| {
            d.filter_map(Result::ok)
                .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                .map(|e| {
                    let startup =
                        std::fs::canonicalize(e.path()).is_ok_and(|p| p == Path::new("/"));
                    (e.file_name().to_string_lossy().into_owned(), startup)
                })
                .collect()
        })
        .unwrap_or_default();
    volumes.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    mac_drive_list(&volumes, &statvfs_space)
}

#[cfg(windows)]
fn read_drives() -> Vec<PickerPlace> {
    use windows_sys::Win32::Storage::FileSystem::{
        GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    };
    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let mask = unsafe { GetLogicalDrives() };
    let mut letters = Vec::new();
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i) as char;
        let root = wide(&format!("{letter}:\\"));
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if kind != DRIVE_FIXED && kind != DRIVE_REMOVABLE {
            continue;
        }
        let mut buf = [0u16; 261];
        let ok = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            )
        };
        let label = (ok != 0).then(|| {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            String::from_utf16_lossy(&buf[..end])
        });
        letters.push((letter, label));
    }
    let system = std::env::var("SystemDrive")
        .ok()
        .and_then(|s| s.chars().next())
        .unwrap_or('C');
    let space = |path: &str| {
        let root = wide(path);
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        let ok =
            unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, &mut total_free) };
        (ok != 0).then_some(PickerSpace { total, free })
    };
    windows_drive_list(system, &letters, &space)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn read_drives() -> Vec<PickerPlace> {
    Vec::new()
}

pub fn read_places() -> Vec<PickerPlace> {
    assemble_places(
        dirs::home_dir(),
        dirs::audio_dir(),
        dirs::download_dir(),
        read_drives(),
    )
}

// ---------------------------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------------------------

/// The picker's side list: Home, Music, Downloads, then the drives (doc-39).
#[tauri::command]
#[specta::specta]
pub async fn picker_places() -> Result<Vec<PickerPlace>, AppError> {
    tokio::task::spawn_blocking(read_places)
        .await
        .map_err(|e| AppError::internal(e.to_string()))
}

/// One folder's entries, off the main thread so a slow drive doesn't stall the UI.
#[tauri::command]
#[specta::specta]
pub async fn picker_list(path: String) -> Result<PickerListing, AppError> {
    tokio::task::spawn_blocking(move || list_dir(Path::new(&path)))
        .await
        .map_err(|e| AppError::internal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: PickerEntryKind) -> PickerEntry {
        PickerEntry {
            name: name.into(),
            kind,
            items: None,
            size: None,
        }
    }

    #[test]
    fn size_labels() {
        assert_eq!(size_label(512_000_000_000), "512 GB");
        assert_eq!(size_label(1_000_000_000_000), "1 TB");
        assert_eq!(size_label(1_500_000_000_000), "1.5 TB");
        assert_eq!(size_label(2_000_000_000_000), "2 TB");
        assert_eq!(size_label(999_700_000_000), "1 TB");
    }

    #[test]
    fn names() {
        assert_eq!(windows_drive_name(Some("Games"), 'd'), "Games (D:)");
        assert_eq!(windows_drive_name(None, 'C'), "Local Disk (C:)");
        assert_eq!(windows_drive_name(Some(""), 'C'), "Local Disk (C:)");
        assert_eq!(
            unix_drive_name(Some("SanDisk Extreme"), Some("/dev/sda1"), false, 1),
            "SanDisk Extreme"
        );
        assert_eq!(
            unix_drive_name(None, Some("/dev/nvme0n1p5"), true, 1),
            "System"
        );
        assert_eq!(
            unix_drive_name(None, Some("/dev/mmcblk0p1"), false, 512_000_000_000),
            "SD card"
        );
        assert_eq!(
            unix_drive_name(None, Some("/dev/sdb1"), false, 1_000_000_000_000),
            "1 TB drive"
        );
        assert_eq!(
            unix_drive_name(None, Some("/dev/sdb1"), false, 512_000_000_000),
            "512 GB drive"
        );
    }

    #[test]
    fn natural_order_and_folders_first() {
        let mut v = vec![
            entry("Song 10", PickerEntryKind::Folder),
            entry("b.zip", PickerEntryKind::File),
            entry("song 2", PickerEntryKind::Folder),
            entry("A.zip", PickerEntryKind::File),
            entry("Song 1", PickerEntryKind::Folder),
        ];
        sort_entries(&mut v);
        let names: Vec<_> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Song 1", "song 2", "Song 10", "A.zip", "b.zip"]);
    }

    #[test]
    fn mounts_and_labels() {
        let text = "/dev/nvme0n1p5 / ext4 rw 0 0\n\
            /dev/sda1 /run/media/deck/My\\040Disk exfat rw 0 0\n\
            /dev/mmcblk0p1 /run/media/deck/abc ext4 rw 0 0\n\
            /dev/sdb1 /mnt/data ext4 rw 0 0\n\
            /dev/sdb2 /mnt/data/deep ext4 rw 0 0\n\
            tmpfs /run/user/1000 tmpfs rw 0 0\n";
        let by_label = HashMap::from([("/dev/sdb1".to_string(), "Backup".to_string())]);
        let space = |p: &str| {
            Some(PickerSpace {
                total: if p == "/home/deck" {
                    400_000_000_000
                } else {
                    64_000_000_000
                },
                free: 1,
            })
        };
        let drives = linux_drive_list(text, "deck", &by_label, "/home/deck", &space);
        let labels: Vec<_> = drives
            .iter()
            .map(|d| (d.label.as_str(), d.path.as_str()))
            .collect();
        assert_eq!(
            labels,
            [
                ("System", "/"),
                ("My Disk", "/run/media/deck/My Disk"),
                ("abc", "/run/media/deck/abc"),
                ("Backup", "/mnt/data"),
            ]
        );
        assert_eq!(drives[0].kind, PickerPlaceKind::System);
        assert_eq!(drives[0].space.unwrap().total, 400_000_000_000);
        assert_eq!(decode_label_escapes("My\\x20Disk"), "My Disk");
    }

    #[test]
    fn drive_order_system_first() {
        let space = |_: &str| {
            Some(PickerSpace {
                total: 500_000_000_000,
                free: 1,
            })
        };
        let win = windows_drive_list(
            'C',
            &[('D', Some("Games".into())), ('C', None), ('E', None)],
            &space,
        );
        let names: Vec<_> = win.iter().map(|d| d.label.as_str()).collect();
        assert_eq!(names, ["Local Disk (C:)", "Games (D:)", "Local Disk (E:)"]);
        assert_eq!(win[0].kind, PickerPlaceKind::System);

        let mac = mac_drive_list(
            &[
                ("Macintosh HD".into(), true),
                ("Backup".into(), false),
                ("Untitled".into(), false),
            ],
            &space,
        );
        let names: Vec<_> = mac
            .iter()
            .map(|d| (d.label.as_str(), d.path.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("Macintosh HD", "/"),
                ("Backup", "/Volumes/Backup"),
                ("Untitled", "/Volumes/Untitled")
            ]
        );

        let places = assemble_places(None, None, None, vec![mac[1].clone(), mac[0].clone()]);
        assert_eq!(places[0].kind, PickerPlaceKind::System);
    }

    #[test]
    fn missing_folders_are_left_out() {
        let tmp = tempfile::tempdir().unwrap();
        let places = assemble_places(
            Some(tmp.path().to_path_buf()),
            Some(tmp.path().join("nope")),
            None,
            vec![],
        );
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].label, "Home");
    }

    #[test]
    fn lists_hidden_out_with_counts_and_sizes() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        std::fs::create_dir(root.join("Song 10")).unwrap();
        std::fs::create_dir(root.join("Song 2")).unwrap();
        std::fs::create_dir(root.join(".hidden")).unwrap();
        std::fs::write(root.join("Song 2/a.txt"), "x").unwrap();
        std::fs::write(root.join("Song 2/b.txt"), "x").unwrap();
        std::fs::write(root.join("Song 2/.secret"), "x").unwrap();
        std::fs::write(root.join("plugin.zip"), vec![0u8; 1234]).unwrap();
        std::fs::write(root.join(".DS_Store"), "x").unwrap();
        let PickerListing::Entries { entries } = list_dir(root) else {
            panic!("listing failed")
        };
        let got: Vec<_> = entries
            .iter()
            .map(|e| (e.name.as_str(), e.kind, e.items, e.size))
            .collect();
        assert_eq!(
            got,
            [
                ("Song 2", PickerEntryKind::Folder, Some(2), None),
                ("Song 10", PickerEntryKind::Folder, Some(0), None),
                ("plugin.zip", PickerEntryKind::File, None, Some(1234)),
            ]
        );
    }

    #[test]
    fn error_kinds() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(
            list_dir(&tmp.path().join("gone")),
            PickerListing::Failed {
                error: PickerError::NotFound
            }
        );
        let file = tmp.path().join("f.txt");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(
            list_dir(&file),
            PickerListing::Failed {
                error: PickerError::Other
            }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let locked = tmp.path().join("locked");
            std::fs::create_dir(&locked).unwrap();
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
            // Root can read anything; the check only holds for an ordinary user.
            if std::fs::read_dir(&locked).is_err() {
                assert_eq!(
                    list_dir(&locked),
                    PickerListing::Failed {
                        error: PickerError::NoAccess
                    }
                );
            }
            std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn serialises_as_the_view_expects() {
        let ok = serde_json::to_value(PickerListing::Entries {
            entries: vec![entry("a", PickerEntryKind::File)],
        })
        .unwrap();
        assert_eq!(
            ok,
            serde_json::json!({"entries": [{"name": "a", "kind": "file"}]})
        );
        let err = serde_json::to_value(PickerListing::Failed {
            error: PickerError::NoAccess,
        })
        .unwrap();
        assert_eq!(err, serde_json::json!({"error": "no-access"}));
    }

    #[cfg(unix)]
    #[test]
    fn root_has_space() {
        let s = statvfs_space("/").unwrap();
        assert!(s.total > 0 && s.free <= s.total);
    }
}
