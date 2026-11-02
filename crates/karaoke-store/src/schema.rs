use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SongStatus {
    Ok,
    Missing,
    Duplicate,
}

impl SongStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Missing => "missing",
            Self::Duplicate => "duplicate",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "ok" => Some(Self::Ok),
            "missing" => Some(Self::Missing),
            "duplicate" => Some(Self::Duplicate),
            _ => None,
        }
    }
}

impl fmt::Display for SongStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryFolderRecord {
    pub path: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicRecord {
    pub number: u32,
    pub device_id: String,
    pub device_name: String,
    pub channel: u32,
    pub gain: f64,
    pub created_at: i64,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteRecord {
    pub song_id: String,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SongPrefsRecord {
    pub song_id: String,
    pub last_key: i32,
    pub last_setup: Option<String>,
    pub play_count: u32,
    pub last_played_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
