//! Writing separated stems into a song folder, updating `#VOCALS` / `#INSTRUMENTAL` via
//! `SongWriter`, and removing app-generated stems without touching a song's own vocal tracks
//! Writes separated stem files to disk atomically.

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
    /// `None` when the song's own `#INSTRUMENTAL` was kept and no instrumental was written.
    pub instrumental_file: Option<String>,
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

    let txt_meta =
        std::fs::metadata(txt_path).map_err(|e| classify_io_err(e, "reading song txt metadata"))?;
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
pub fn pick_free_stem_name(
    folder: &Path,
    base: &str,
    ext: &str,
) -> Result<String, WriteStemsError> {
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

/// Returns `true` when a `#VOCALS` / `#INSTRUMENTAL` tag value names the file the app recorded.
fn tag_matches_recorded(tag: &str, recorded: &str) -> bool {
    tag.trim()
        .trim_matches('"')
        .eq_ignore_ascii_case(recorded.trim())
}

/// Encodes `separation` to Ogg Vorbis temp files in `song.folder`, atomically moves them into
/// place, and updates `#VOCALS` and `#INSTRUMENTAL` in `song.txt_path` with [`SongWriter`].
///
/// - A song whose `.txt` has its own `#INSTRUMENTAL` (not written by the app) gets only the
///   vocals file. That `#INSTRUMENTAL` line and its file are never changed.
/// - When `is_resplit` is `false`: refuses to touch a song whose `.txt` already has `#VOCALS`,
///   and picks `vocals.ogg` / `instrumental.ogg` (or numbered variants if those names are taken).
/// - When `is_resplit` is `true`: keeps existing app-written stems untouched until encoding
///   finishes, then replaces only the files and tags the app wrote (per `song.stems_*_file`).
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

    // Songs split before migration 0009 have `stems_by` but no recorded file names. The old code
    // always wrote both files, so their tags are the app's.
    let legacy_split = song.stems_by.is_some()
        && song.stems_vocals_file.is_none()
        && song.stems_instrumental_file.is_none();

    // Vocals: a resplit replaces only the vocals file the app recorded.
    let vocals_plan: (String, bool) = if is_resplit {
        match (old_vocals_tag.as_deref(), song.stems_vocals_file.as_deref()) {
            (Some(tag), Some(recorded)) if tag_matches_recorded(tag, recorded) => {
                (recorded.to_string(), true)
            }
            (Some(tag), None)
                if legacy_split
                    && is_plain_filename(tag)
                    && tag.to_ascii_lowercase().ends_with(".ogg") =>
            {
                (tag.to_string(), true)
            }
            // A #VOCALS the app did not write is the song's own: never replace it.
            (Some(_), _) => return Err(WriteStemsError::HasOwnVocals),
            (None, _) => (pick_free_stem_name(folder, "vocals", "ogg")?, false),
        }
    } else {
        (pick_free_stem_name(folder, "vocals", "ogg")?, false)
    };

    // Instrumental: a song's own #INSTRUMENTAL is kept as it is and no instrumental is written.
    let own_instrumental = match old_inst_tag.as_deref() {
        None => false,
        Some(tag) => match song.stems_instrumental_file.as_deref() {
            Some(recorded) => !tag_matches_recorded(tag, recorded),
            // The app wrote only vocals for this song, so the tag is the song's own.
            None if song.stems_vocals_file.is_some() => true,
            None if legacy_split => false,
            None => true,
        },
    };

    let inst_plan: Option<(String, bool)> = if own_instrumental {
        None
    } else {
        match old_inst_tag.as_deref() {
            Some(tag)
                if is_resplit
                    && is_plain_filename(tag)
                    && tag.to_ascii_lowercase().ends_with(".ogg") =>
            {
                Some((tag.to_string(), true))
            }
            _ => Some((pick_free_stem_name(folder, "instrumental", "ogg")?, false)),
        }
    };

    let (vocals_name, replace_vocals) = vocals_plan;

    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_vocals = folder.join(format!(".{vocals_name}.tmp.{pid}.{seq}"));
    let tmp_inst = inst_plan
        .as_ref()
        .map(|(name, _)| folder.join(format!(".{name}.tmp.{pid}.{seq}")));

    if let Err(err) = encode_ogg(&separation.vocals, separation.sample_rate, &tmp_vocals) {
        let _ = std::fs::remove_file(&tmp_vocals);
        return Err(map_stems_encode_err(err, "encoding vocals.ogg"));
    }

    if let Some(tmp_inst) = &tmp_inst {
        if let Err(err) = encode_ogg(&separation.instrumental, separation.sample_rate, tmp_inst) {
            let _ = std::fs::remove_file(&tmp_vocals);
            let _ = std::fs::remove_file(tmp_inst);
            return Err(map_stems_encode_err(err, "encoding instrumental.ogg"));
        }
    }

    let vocals_bytes = std::fs::metadata(&tmp_vocals).map(|m| m.len()).unwrap_or(0);
    let inst_bytes = tmp_inst
        .as_ref()
        .map(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .unwrap_or(0);
    let total_bytes = vocals_bytes.saturating_add(inst_bytes);

    let final_vocals = folder.join(&vocals_name);

    if let Err(err) = std::fs::rename(&tmp_vocals, &final_vocals) {
        let _ = std::fs::remove_file(&tmp_vocals);
        if let Some(tmp_inst) = &tmp_inst {
            let _ = std::fs::remove_file(tmp_inst);
        }
        return Err(classify_io_err(err, "moving vocals stem into place"));
    }

    let mut final_inst: Option<PathBuf> = None;
    if let (Some(tmp_inst), Some((inst_name, _))) = (&tmp_inst, &inst_plan) {
        let path = folder.join(inst_name);
        if let Err(err) = std::fs::rename(tmp_inst, &path) {
            let _ = std::fs::remove_file(tmp_inst);
            if !replace_vocals {
                let _ = std::fs::remove_file(&final_vocals);
            }
            return Err(classify_io_err(err, "moving instrumental stem into place"));
        }
        final_inst = Some(path);
    }

    writer.set_tag("VOCALS", &vocals_name);
    if let Some((inst_name, _)) = &inst_plan {
        writer.set_tag("INSTRUMENTAL", inst_name);
    }

    if let Err(err) = writer.write() {
        if !replace_vocals {
            let _ = std::fs::remove_file(&final_vocals);
        }
        if let (Some((_, replace_inst)), Some(path)) = (&inst_plan, &final_inst) {
            if !replace_inst {
                let _ = std::fs::remove_file(path);
            }
        }
        return Err(match err {
            encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
                classify_io_err(io_err, "writing updated song txt")
            }
            other => WriteStemsError::Io(other.to_string()),
        });
    }

    // A resplit whose instrumental moved to a new filename (the recorded one had a different
    // extension or path) removes the old app-written file once the new tags are committed.
    if is_resplit {
        if let (Some(old), Some((inst_name, _))) = (old_inst_tag.as_deref(), &inst_plan) {
            if !own_instrumental && !old.eq_ignore_ascii_case(inst_name) {
                if let Some(old_path) = resolve_inside_folder(folder, old) {
                    if final_inst.as_deref() != Some(old_path.as_path()) {
                        let _ = std::fs::remove_file(old_path);
                    }
                }
            }
        }
    }

    Ok(WrittenStems {
        vocals_file: vocals_name,
        instrumental_file: inst_plan.map(|(name, _)| name),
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
/// that has `stems_by` set in the store. Only what the app wrote is removed: a tag and its file
/// are removed when they match the recorded file name. A song's own `#INSTRUMENTAL` line and file
/// stay. Songs split before migration 0009 (no recorded names) lose both, as the old code wrote both.
/// Returns the number of bytes freed on disk.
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

    let legacy = record.stems_vocals_file.is_none() && record.stems_instrumental_file.is_none();
    let owned = |tag: &Option<String>, recorded: &Option<String>| match (tag, recorded) {
        (Some(tag), Some(recorded)) => tag_matches_recorded(tag, recorded),
        (Some(_), None) => legacy,
        (None, _) => false,
    };
    let remove_vocals = owned(&vocals_tag, &record.stems_vocals_file);
    let remove_inst = owned(&inst_tag, &record.stems_instrumental_file);

    let removed_vocals = remove_vocals && writer.remove_tag("VOCALS");
    let removed_inst = remove_inst && writer.remove_tag("INSTRUMENTAL");

    if removed_vocals || removed_inst {
        writer.write().map_err(|e| match e {
            encore_core::ultrastar::writer::SongWriterError::Io(io_err) => {
                classify_io_err(io_err, "writing song txt after stem removal")
            }
            other => WriteStemsError::Io(other.to_string()),
        })?;
    }

    let mut freed = 0u64;
    let owned_tags = [(vocals_tag, remove_vocals), (inst_tag, remove_inst)];
    for (tag, remove) in owned_tags {
        let Some(tag) = tag.filter(|_| remove) else {
            continue;
        };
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

#[cfg(test)]
mod tests {
    use super::*;
    use encore_store::SongStatus;

    /// Silent stereo separation, enough to exercise encoding and tag updates without any model.
    fn silent_separation() -> Separation {
        let frames = vec![0.0f32; 44_100];
        Separation {
            sample_rate: 44_100,
            vocals: [frames.clone(), frames.clone()],
            instrumental: [frames.clone(), frames],
        }
    }

    fn song_at(folder: &Path, txt: &Path) -> SongRecord {
        SongRecord {
            id: "song".to_string(),
            notes_fingerprint: "fp".to_string(),
            meta_key: "artist|title||1".to_string(),
            folder: folder.to_string_lossy().to_string(),
            txt_path: txt.to_string_lossy().to_string(),
            title: "Title".to_string(),
            artist: "Artist".to_string(),
            year: None,
            genre: None,
            language: None,
            edition: None,
            duration_ms: 180_000.0,
            parts: 1,
            is_duet: false,
            has_video: false,
            has_golden: false,
            has_vocals_stem: false,
            preview_start_ms: None,
            cover_path: None,
            audio_path: folder.join("song.mp3").to_string_lossy().to_string(),
            video_path: None,
            txt_mtime: 0,
            added_at: 0,
            broken_reason: None,
            status: SongStatus::Ok,
            missing_since: None,
            duplicate_of: None,
            creator: None,
            p1_name: None,
            p2_name: None,
            screen_color: None,
            sort_title: None,
            sort_artist: None,
            stems_by: None,
            stems_skipped: false,
            stems_bytes: 0,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        }
    }

    fn split_record(song: &SongRecord, written: &WrittenStems) -> SplitSongRecord {
        SplitSongRecord {
            id: song.id.clone(),
            folder: song.folder.clone(),
            txt_path: song.txt_path.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            stems_by: "fake".to_string(),
            stems_bytes: written.total_bytes,
            stems_vocals_file: Some(written.vocals_file.clone()),
            stems_instrumental_file: written.instrumental_file.clone(),
        }
    }

    /// Writes a txt with the given header lines and a short note body, returns its path.
    fn write_txt(folder: &Path, header: &str) -> PathBuf {
        let txt = folder.join("notes.txt");
        let body = format!("#TITLE:Title\n#ARTIST:Artist\n#MP3:song.mp3\n#BPM:120\n#GAP:0\n{header}: 0 4 60 La\nE\n");
        std::fs::write(&txt, body.as_bytes()).unwrap();
        txt
    }

    fn tag_line(txt: &Path, tag: &str) -> Option<String> {
        let prefix = format!("#{tag}:");
        std::fs::read_to_string(txt)
            .unwrap()
            .lines()
            .find(|l| l.starts_with(&prefix))
            .map(str::to_string)
    }

    #[test]
    fn own_instrumental_is_kept_and_only_vocals_are_written() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        std::fs::write(folder.join("own.mp3"), b"the song's own backing track").unwrap();
        let txt = write_txt(folder, "#INSTRUMENTAL:own.mp3\n");
        let original_inst_line = tag_line(&txt, "INSTRUMENTAL").unwrap();
        let song = song_at(folder, &txt);

        let written =
            write_stems_to_song_folder(&song, &silent_separation(), false).expect("split");

        assert_eq!(written.vocals_file, "vocals.ogg");
        assert_eq!(written.instrumental_file, None);
        assert!(folder.join("vocals.ogg").is_file());
        assert!(!folder.join("instrumental.ogg").exists());
        assert_eq!(
            tag_line(&txt, "VOCALS").as_deref(),
            Some("#VOCALS:vocals.ogg")
        );
        assert_eq!(tag_line(&txt, "INSTRUMENTAL").unwrap(), original_inst_line);
        assert_eq!(
            std::fs::read(folder.join("own.mp3")).unwrap(),
            b"the song's own backing track"
        );
        assert_eq!(
            written.total_bytes,
            std::fs::metadata(folder.join("vocals.ogg")).unwrap().len()
        );
    }

    #[test]
    fn removing_guide_vocals_leaves_own_instrumental_alone() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        std::fs::write(folder.join("own.mp3"), b"own backing").unwrap();
        let txt = write_txt(folder, "#INSTRUMENTAL:own.mp3\n");
        let song = song_at(folder, &txt);
        let written =
            write_stems_to_song_folder(&song, &silent_separation(), false).expect("split");

        let freed =
            remove_generated_stems_for_song(&split_record(&song, &written)).expect("remove");

        assert!(freed > 0);
        assert!(!folder.join("vocals.ogg").exists());
        assert_eq!(
            std::fs::read(folder.join("own.mp3")).unwrap(),
            b"own backing"
        );
        assert_eq!(tag_line(&txt, "VOCALS"), None);
        assert_eq!(
            tag_line(&txt, "INSTRUMENTAL").as_deref(),
            Some("#INSTRUMENTAL:own.mp3")
        );
    }

    #[test]
    fn song_without_tags_gets_both_files_and_both_are_removed() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        let txt = write_txt(folder, "");
        let song = song_at(folder, &txt);

        let written =
            write_stems_to_song_folder(&song, &silent_separation(), false).expect("split");

        assert_eq!(written.vocals_file, "vocals.ogg");
        assert_eq!(
            written.instrumental_file.as_deref(),
            Some("instrumental.ogg")
        );
        assert!(folder.join("vocals.ogg").is_file());
        assert!(folder.join("instrumental.ogg").is_file());
        assert_eq!(
            tag_line(&txt, "VOCALS").as_deref(),
            Some("#VOCALS:vocals.ogg")
        );
        assert_eq!(
            tag_line(&txt, "INSTRUMENTAL").as_deref(),
            Some("#INSTRUMENTAL:instrumental.ogg")
        );

        remove_generated_stems_for_song(&split_record(&song, &written)).expect("remove");

        assert!(!folder.join("vocals.ogg").exists());
        assert!(!folder.join("instrumental.ogg").exists());
        assert_eq!(tag_line(&txt, "VOCALS"), None);
        assert_eq!(tag_line(&txt, "INSTRUMENTAL"), None);
    }

    #[test]
    fn legacy_split_without_recorded_names_removes_both_tags_and_files() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        std::fs::write(folder.join("vocals.ogg"), b"v").unwrap();
        std::fs::write(folder.join("instrumental.ogg"), b"i").unwrap();
        let txt = write_txt(
            folder,
            "#VOCALS:vocals.ogg\n#INSTRUMENTAL:instrumental.ogg\n",
        );
        let song = song_at(folder, &txt);
        let legacy = SplitSongRecord {
            id: song.id.clone(),
            folder: song.folder.clone(),
            txt_path: song.txt_path.clone(),
            title: song.title.clone(),
            artist: song.artist.clone(),
            stems_by: "fake".to_string(),
            stems_bytes: 2,
            stems_vocals_file: None,
            stems_instrumental_file: None,
        };

        let freed = remove_generated_stems_for_song(&legacy).expect("remove");

        assert_eq!(freed, 2);
        assert!(!folder.join("vocals.ogg").exists());
        assert!(!folder.join("instrumental.ogg").exists());
        assert_eq!(tag_line(&txt, "VOCALS"), None);
        assert_eq!(tag_line(&txt, "INSTRUMENTAL"), None);
    }

    #[test]
    fn resplit_of_own_instrumental_song_replaces_only_vocals() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        std::fs::write(folder.join("own.mp3"), b"own backing").unwrap();
        let txt = write_txt(folder, "#INSTRUMENTAL:own.mp3\n");
        let song = song_at(folder, &txt);
        let first = write_stems_to_song_folder(&song, &silent_separation(), false).expect("split");

        let mut resplit_song = song.clone();
        resplit_song.stems_by = Some("fake".to_string());
        resplit_song.stems_vocals_file = Some(first.vocals_file.clone());
        resplit_song.stems_instrumental_file = None;
        let again =
            write_stems_to_song_folder(&resplit_song, &silent_separation(), true).expect("resplit");

        assert_eq!(again.vocals_file, "vocals.ogg");
        assert_eq!(again.instrumental_file, None);
        assert!(!folder.join("instrumental.ogg").exists());
        assert_eq!(
            std::fs::read(folder.join("own.mp3")).unwrap(),
            b"own backing"
        );
        assert_eq!(
            tag_line(&txt, "INSTRUMENTAL").as_deref(),
            Some("#INSTRUMENTAL:own.mp3")
        );
    }

    #[test]
    fn resplit_replaces_both_app_files_when_both_were_recorded() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        std::fs::write(folder.join("song.mp3"), b"mix").unwrap();
        let txt = write_txt(folder, "");
        let song = song_at(folder, &txt);
        let first = write_stems_to_song_folder(&song, &silent_separation(), false).expect("split");

        let mut resplit_song = song.clone();
        resplit_song.stems_by = Some("fake".to_string());
        resplit_song.stems_vocals_file = Some(first.vocals_file.clone());
        resplit_song.stems_instrumental_file = first.instrumental_file.clone();
        let again =
            write_stems_to_song_folder(&resplit_song, &silent_separation(), true).expect("resplit");

        assert_eq!(again.vocals_file, "vocals.ogg");
        assert_eq!(again.instrumental_file.as_deref(), Some("instrumental.ogg"));
        assert!(folder.join("vocals.ogg").is_file());
        assert!(folder.join("instrumental.ogg").is_file());
        assert_eq!(
            tag_line(&txt, "INSTRUMENTAL").as_deref(),
            Some("#INSTRUMENTAL:instrumental.ogg")
        );
    }
}
