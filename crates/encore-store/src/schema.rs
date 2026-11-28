use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SongStatus {
    Ok,
    Missing,
    Duplicate,
    /// A song on its way: a download job is getting it (doc-33 part 9).
    Pending,
    /// A download that failed; the message is in `broken_reason`.
    Failed,
}

impl SongStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Missing => "missing",
            Self::Duplicate => "duplicate",
            Self::Pending => "pending",
            Self::Failed => "failed",
        }
    }

    #[allow(clippy::should_implement_trait)] // Returns Option<Self> for nullable DB column mapping.
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ok" => Some(Self::Ok),
            "missing" => Some(Self::Missing),
            "duplicate" => Some(Self::Duplicate),
            "pending" => Some(Self::Pending),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

impl fmt::Display for SongStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SongRecord {
    pub id: String,
    pub notes_fingerprint: String,
    pub meta_key: String,
    pub folder: String,
    pub txt_path: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub language: Option<String>,
    pub edition: Option<String>,
    pub duration_ms: f64,
    pub parts: u32,
    pub is_duet: bool,
    pub has_video: bool,
    pub has_golden: bool,
    pub has_vocals_stem: bool,
    pub preview_start_ms: Option<f64>,
    pub cover_path: Option<String>,
    pub audio_path: String,
    pub video_path: Option<String>,
    pub txt_mtime: i64,
    pub added_at: i64,
    pub broken_reason: Option<String>,
    pub status: SongStatus,
    pub missing_since: Option<i64>,
    pub duplicate_of: Option<String>,
    pub creator: Option<String>,
    pub p1_name: Option<String>,
    pub p2_name: Option<String>,
    pub screen_color: Option<String>,
    pub sort_title: Option<String>,
    pub sort_artist: Option<String>,
    #[serde(default)]
    pub stems_by: Option<String>,
    #[serde(default)]
    pub stems_skipped: bool,
    #[serde(default)]
    pub stems_bytes: u64,
    /// File name of the vocal stem the app wrote (`None` when the app did not write it).
    #[serde(default)]
    pub stems_vocals_file: Option<String>,
    /// File name of the instrumental the app wrote (`None` when the song's own instrumental is kept).
    #[serde(default)]
    pub stems_instrumental_file: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LibraryFolderRecord {
    pub path: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct MicRecord {
    pub number: u32,
    pub device_id: String,
    pub device_name: String,
    pub channel: u32,
    pub gain: f64,
    pub created_at: i64,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct FavoriteRecord {
    pub song_id: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SongPrefsRecord {
    pub song_id: String,
    pub last_key: i32,
    pub last_setup: Option<String>,
    pub play_count: u32,
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct ScoreRecord {
    pub id: String,
    pub song_id: String,
    pub played_at: i64,
    pub mic_number: u32,
    pub part: u32,
    pub singer_name: Option<String>,
    pub profile_id: Option<String>,
    pub is_guest: bool,
    pub difficulty: String,
    pub key_shift: i32,
    pub score: u32,
    pub notes_hit: u32,
    pub notes_total: u32,
    pub golden_hit: u32,
    pub golden_total: u32,
    pub rating: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum SearchMatchField {
    Title,
    Artist,
    Lyrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SongSummary {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    pub duration_ms: f64,
    pub cover: Option<String>,
    pub video: Option<String>,
    pub mp3: Option<String>,
    pub vocals: Option<String>,
    pub preview_mp3: Option<String>,
    pub preview_start_ms: Option<f64>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub language: Option<String>,
    pub edition: Option<String>,
    pub has_video: bool,
    #[specta(type = u32)]
    pub note_count: usize,
    pub has_golden_notes: bool,
    pub is_duet: bool,
    pub p1_name: Option<String>,
    pub p2_name: Option<String>,
    pub is_favorite: bool,
    pub broken_reason: Option<String>,
    pub screen_color: Option<String>,
    /// The download job of a pending or failed row; `None` for songs in the library.
    #[serde(default)]
    pub download_job_id: Option<String>,
    /// True while the song is on its way (status pending).
    #[serde(default)]
    pub pending: bool,
    #[serde(default)]
    pub title_matches: Vec<(usize, usize)>,
    #[serde(default)]
    pub artist_matches: Vec<(usize, usize)>,
}

/// A song on its way into the library, written by the download manager (doc-33 part 9).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PendingSong {
    pub job_id: String,
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    pub genre: Option<String>,
    pub is_duet: bool,
    pub has_video: bool,
    /// A local image file.
    pub cover_path: Option<String>,
}

impl PendingSong {
    /// The songs-table id of a job's row: `pending:<job id>`.
    pub fn row_id(job_id: &str) -> String {
        format!("pending:{job_id}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct ShelfInfo {
    pub id: String,
    pub label: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct BestScoreInfo {
    pub score: u32,
    pub singer_name: Option<String>,
    pub rating: String,
    pub played_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct SongDetail {
    pub song: SongRecord,
    pub best_score: Option<BestScoreInfo>,
    pub is_favorite: bool,
    pub warnings: Vec<String>,
    pub play_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LibrarySection {
    pub label: String,
    pub offset: u32,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LibrarySectionArgs {
    pub shelf: String,
    pub sort: String,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct LibraryPositionArgs {
    pub song_id: String,
    pub shelf: String,
    pub sort: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LibraryQueryArgs {
    pub shelf: String,
    pub sort: String,
    pub text: Option<String>,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct LibraryQueryResult {
    pub songs: Vec<SongSummary>,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SongSourceRecord {
    pub source_id: String,
    pub result_id: String,
    pub song_id: String,
    pub added_at: i64,
}
