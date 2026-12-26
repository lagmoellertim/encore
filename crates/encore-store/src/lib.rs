pub mod color;
pub mod identity;
pub mod loudness;
pub mod migrations;
pub mod plugins;
pub mod rescan;
pub mod scan;
pub mod schema;
pub mod search;
pub mod sessions;
pub mod settings;
pub mod stems;
pub mod store;

pub use identity::{
    compute_meta_key, compute_notes_fingerprint, compute_sort_key, normalise_text, strip_diacritics,
};
pub use loudness::AudioLoudnessRecord;
pub use migrations::{get_user_version, run_migrations};
pub use plugins::PluginStateRecord;
pub use rescan::{
    execute_rescan, is_canonical_over, ParsedSongData, RescanAction, RescanBatch, RescanResult,
    ScannedFileInfo, THIRTY_DAYS_SECONDS,
};
pub use schema::{
    BestScoreInfo, FavoriteRecord, LibraryFolderRecord, LibraryPositionArgs, LibraryQueryArgs,
    LibraryQueryResult, LibrarySection, LibrarySectionArgs, MicRecord, PendingSong, ScoreRecord,
    SearchMatchField, ShelfInfo, SongDetail, SongPrefsRecord, SongRecord, SongSourceRecord,
    SongStatus, SongSummary,
};
pub use search::{SearchHit, SearchIndex, SqliteSearchIndex};
pub use sessions::{
    score_id, SessionDetail, SessionRecord, SessionRound, SessionRoundInput, SessionScore,
    SessionSinger, SESSION_NAME_MAX,
};
pub use settings::{
    ConfirmButton, LaneMode, Settings, SettingsPatch, StemsMode, StemsRunOn, StemsSpeed, WindowMode,
};
pub use stems::{PendingStemsSummary, SplitSongRecord, StemLibraryCounts, StemModelRecord};
pub use store::Store;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Store worker thread channel closed")]
    ChannelClosed,
    #[error("Failed to spawn store worker thread: {0}")]
    ThreadSpawn(String),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Other(String),
}
