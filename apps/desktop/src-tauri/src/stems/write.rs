//! Writing separated stems into a song folder, updating `#VOCALS` / `#INSTRUMENTAL` via
//! `SongWriter`, and removing app-generated stems without touching a song's own vocal tracks
//! (doc-37 decisions 11, 13, 15).

use encore_core::ultrastar::writer::SongWriter;
use encore_stems::{encode_ogg, Separation};
use encore_store::{SongRecord, SplitSongRecord};
use std::collections::HashSet;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Result of writing stems into a song folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenStems {
    pub vocals_file: String,
    pub instrumental_file: String,
    pub total_bytes: u64,
}

/// Errors that can occur while checking writability, writing, or deleting stems.
#[derive(Debug)]
pub enum WriteStemsError {
    NotWritable(String),
    HasOwnVocals,
    Encode(String),
    Io(String),
}

impl std::fmt::Display for WriteStemsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotWritable(msg) => write!(f, "song folder is not writable: {msg}"),
            Self::HasOwnVocals => write!(f, "song already has its own #VOCALS header"),
            Self::Encode(msg) => write!(f, "failed to encode stems: {msg}"),
            Self::Io(msg) => write!(f, "I/O error writing stems: {msg}"),
        }
    }
}

impl std::error::Error for WriteStemsError {}

impl WriteStemsError {
    pub fn is_not_writable(&self) -> bool {
        matches!(self, Self::NotWritable(_))
    }
}

fn classify_io_err(err: std::io::Error, context: &str) -> WriteStemsError {
    if is_readonly_or_permission_err(&err) {
        WriteStemsError::NotWritable(format!("{context}: {err}"))
    } else {
        WriteStemsError::Io(format!("{context}: {err}"))
    }
}

fn is_readonly_or_permission_err(err: &std::io::Error) -> bool {
    matches!(
        err.kind(),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem
    )
}

/// Checks whether a song folder and its `.txt` file are writable before running separation.
///
/// Uses both metadata readonly flags and a temporary probe file in `folder` so read-only
/// directories, mounts, and ACLs are detected reliably on macOS, Windows, and Linux.
pub fn probe_folder_writable(folder: &Path, txt_path: &Path) -> Result<(), WriteStemsError> {
    let dir_meta = std::fs::metadata(folder)
        .map_err(|e| classify_io_err(e, "reading song folder metadata"))?;
    if !dir_meta.is_dir() {
        return Err(WriteStemsError::NotWritable(format!(
            "{} is not a directory",
            folder.display()
        )));
    }
    if dir_meta.permissions().readonly() {
        return Err(WriteStemsError::NotWritable(format!(
            "{} is marked read-only",
            folder.display()
        )));
    }

    let txt_meta = std::fs::metadata(txt_path)
        .map_err(|e| classify_io_err(e, "reading song txt metadata"))?;
    if txt_meta.permissions().readonly() {
        return Err(WriteStemsError::NotWritable(format!(
            "{} is marked read-only",
            txt_path.display()
        )));
    }

    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let probe_path = folder.join(format!(".encore-stems-probe.{pid}.{seq}"));
    match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe_path)
    {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe_path);
            Ok(())
        }
        Err(err) => Err(classify_io_err(err, "creating probe file in song folder")),
    }
}

/// Picks a free filename in `folder` starting with `<base>.<ext>`, falling back to
/// `<base>-2.<ext>`, `<base>-3.<ext>`, etc. Matching is case-insensitive so filenames behave
/// identically across macOS, Windows, and Linux.
pub fn pick_free_stem_name(folder: &Path, base: &str, ext: &str) -> Result<String, WriteStemsError> {
    let mut existing = HashSet::new();
    let entries =
        std::fs::read_dir(folder).map_err(|e| classify_io_err(e, "listing song folder"))?;
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            existing.insert(name.to_ascii_lowercase());
        }
    }

    let first = format!("{base}.{ext}");
    if !existing.contains(&first.to_ascii_lowercase()) {
        return Ok(first);
    }

    for n in 2u32.. {
        let candidate = format!("{base}-{n}.{ext}");
        if !existing.contains(&candidate.to_ascii_lowercase()) {
            return Ok(candidate);
        }
    }

    Err(WriteStemsError::Io(
        "exhausted candidate stem filenames".to_string(),
    ))
}

/// Returns `true` if `name` is a single plain filename (no subdirectories or traversal).
fn is_plain_filename(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') {
        return false;
    }
    let mut comps = Path::new(trimmed).components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

/// Resolves a relative tag path inside `folder`, refusing any path that escapes `folder`.
fn resolve_inside_folder(folder: &Path, tag_value: &str) -> Option<PathBuf> {
    let normalized = tag_value.trim().trim_matches('"').replace('\\', "/");
    if normalized.is_empty() {
        return None;
    }
    for comp in Path::new(&normalized).components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    crate::library::resolve_path_case_insensitive(folder, &normalized)
}

/// Checks whether a song's `.txt` file already declares a `#VOCALS` tag on disk.
pub fn txt_has_vocals_tag(txt_path: &Path) -> Result<bool, WriteStemsError> {
    let writer =
        SongWriter::open(txt_path).map_err(|e| WriteStemsError::Io(format!("open txt: {e}")))?;
    Ok(writer.has_tag("VOCALS"))
}

/// Encodes `separation` to Ogg Vorbis temp files in `song.folder`, atomically moves them into
/// place, and updates `#VOCALS` and `#INSTRUMENTAL` in `song.txt_path` with [`SongWriter`].
///
/// - When `is_resplit` is `false`: refuses to touch a song whose `.txt` already has `#VOCALS`,
///   and picks `vocals.ogg` / `instrumental.ogg` (or numbered variants if those names are taken).
/// - When `is_resplit` is `true`: keeps existing stems untouched until encoding finishes, then
///   replaces the app-created files atomically in place.
pub fn write_stems_to_song_folder(
    song: &SongRecord,
    separation: &Separation,
    is_resplit: bool,
) -> Result<WrittenStems, WriteStemsError> {
    let folder = Path::new(&song.folder);
    let txt_path = Path::new(&song.txt_path);

    probe_folder_writable(folder, txt_path)?;

    let mut writer = SongWriter::open(txt_path).map_err(|e| match e {
        encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
            classify_io_err(io_err, "opening song txt")
        }
        other => WriteStemsError::Io(other.to_string()),
    })?;

    if !is_resplit && writer.has_tag("VOCALS") {
        return Err(WriteStemsError::HasOwnVocals);
    }

    let old_vocals_tag = writer.get_tag("VOCALS").map(str::to_string);
    let old_inst_tag = writer.get_tag("INSTRUMENTAL").map(str::to_string);

    let (vocals_name, replace_vocals) = if is_resplit {
        match old_vocals_tag.as_deref() {
            Some(existing)
                if is_plain_filename(existing)
                    && existing.to_ascii_lowercase().ends_with(".ogg") =>
            {
                (existing.to_string(), true)
            }
            _ => (pick_free_stem_name(folder, "vocals", "ogg")?, false),
        }
    } else {
        (pick_free_stem_name(folder, "vocals", "ogg")?, false)
    };

    let (inst_name, replace_inst) = if is_resplit {
        match old_inst_tag.as_deref() {
            Some(existing)
                if is_plain_filename(existing)
                    && existing.to_ascii_lowercase().ends_with(".ogg") =>
            {
                (existing.to_string(), true)
            }
            _ => (pick_free_stem_name(folder, "instrumental", "ogg")?, false),
        }
    } else {
        (pick_free_stem_name(folder, "instrumental", "ogg")?, false)
    };

    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_vocals = folder.join(format!(".{vocals_name}.tmp.{pid}.{seq}"));
    let tmp_inst = folder.join(format!(".{inst_name}.tmp.{pid}.{seq}"));

    if let Err(err) = encode_ogg(&separation.vocals, separation.sample_rate, &tmp_vocals) {
        let _ = std::fs::remove_file(&tmp_vocals);
        return Err(map_stems_encode_err(err, "encoding vocals.ogg"));
    }

    if let Err(err) = encode_ogg(&separation.instrumental, separation.sample_rate, &tmp_inst) {
        let _ = std::fs::remove_file(&tmp_vocals);
        let _ = std::fs::remove_file(&tmp_inst);
        return Err(map_stems_encode_err(err, "encoding instrumental.ogg"));
    }

    let vocals_bytes = std::fs::metadata(&tmp_vocals).map(|m| m.len()).unwrap_or(0);
    let inst_bytes = std::fs::metadata(&tmp_inst).map(|m| m.len()).unwrap_or(0);
    let total_bytes = vocals_bytes.saturating_add(inst_bytes);

    let final_vocals = folder.join(&vocals_name);
    let final_inst = folder.join(&inst_name);

    if let Err(err) = std::fs::rename(&tmp_vocals, &final_vocals) {
        let _ = std::fs::remove_file(&tmp_vocals);
        let _ = std::fs::remove_file(&tmp_inst);
        return Err(classify_io_err(err, "moving vocals stem into place"));
    }

    if let Err(err) = std::fs::rename(&tmp_inst, &final_inst) {
        let _ = std::fs::remove_file(&tmp_inst);
        if !replace_vocals {
            let _ = std::fs::remove_file(&final_vocals);
        }
        return Err(classify_io_err(err, "moving instrumental stem into place"));
    }

    writer.set_tag("VOCALS", &vocals_name);
    writer.set_tag("INSTRUMENTAL", &inst_name);

    if let Err(err) = writer.write() {
        if !replace_vocals {
            let _ = std::fs::remove_file(&final_vocals);
        }
        if !replace_inst {
            let _ = std::fs::remove_file(&final_inst);
        }
        return Err(match err {
            encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
                classify_io_err(io_err, "writing updated song txt")
            }
            other => WriteStemsError::Io(other.to_string()),
        });
    }

    // If a resplit wrote under a new filename because the previous app-owned tag had a different
    // extension or path, clean up the old app-owned file now that the new tags are committed.
    if is_resplit {
        if let Some(old) = old_vocals_tag.as_deref() {
            if !old.eq_ignore_ascii_case(&vocals_name) {
                if let Some(old_path) = resolve_inside_folder(folder, old) {
                    if old_path != final_vocals {
                        let _ = std::fs::remove_file(old_path);
                    }
                }
            }
        }
        if let Some(old) = old_inst_tag.as_deref() {
            if !old.eq_ignore_ascii_case(&inst_name) {
                if let Some(old_path) = resolve_inside_folder(folder, old) {
                    if old_path != final_inst {
                        let _ = std::fs::remove_file(old_path);
                    }
                }
            }
        }
    }

    Ok(WrittenStems {
        vocals_file: vocals_name,
        instrumental_file: inst_name,
        total_bytes,
    })
}

fn map_stems_encode_err(err: encore_stems::Error, context: &str) -> WriteStemsError {
    match err {
        encore_stems::Error::Io(io_err) => classify_io_err(io_err, context),
        other => WriteStemsError::Encode(format!("{context}: {other}")),
    }
}

/// Deletes the app-generated stem files and `#VOCALS` / `#INSTRUMENTAL` header lines for a song
/// that has `stems_by` set in the store. Returns the number of bytes freed on disk.
pub fn remove_generated_stems_for_song(record: &SplitSongRecord) -> Result<u64, WriteStemsError> {
    let folder = Path::new(&record.folder);
    let txt_path = Path::new(&record.txt_path);

    let mut writer = SongWriter::open(txt_path).map_err(|e| match e {
        encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
            classify_io_err(io_err, "opening song txt for stem removal")
        }
        other => WriteStemsError::Io(other.to_string()),
    })?;

    let vocals_tag = writer.get_tag("VOCALS").map(str::to_string);
    let inst_tag = writer.get_tag("INSTRUMENTAL").map(str::to_string);

    let removed_vocals = writer.remove_tag("VOCALS");
    let removed_inst = writer.remove_tag("INSTRUMENTAL");

    if removed_vocals || removed_inst {
        writer.write().map_err(|e| match e {
            encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
                classify_io_err(io_err, "writing song txt after stem removal")
            }
            other => WriteStemsError::Io(other.to_string()),
        })?;
    }

    let mut freed = 0u64;
    for tag in [vocals_tag, inst_tag].into_iter().flatten() {
        if let Some(file_path) = resolve_inside_folder(folder, &tag) {
            if let Ok(meta) = std::fs::metadata(&file_path) {
                if meta.is_file() {
                    let len = meta.len();
                    match std::fs::remove_file(&file_path) {
                        Ok(()) => freed = freed.saturating_add(len),
                        Err(e) if e.kind() == ErrorKind::NotFound => {}
                        Err(e) => {
                            tracing::warn!(
                                song_id = %record.id,
                                path = %file_path.display(),
                                error = %e,
                                "failed to delete generated stem file"
                            );
                        }
                    }
                }
            }
        }
    }

    Ok(freed)
}
