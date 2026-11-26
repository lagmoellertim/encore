//! Stem splitting queue, song-folder stem writing/removal, and battery power monitoring
//! Background queue, live-split tracking, power state, and on-disk cache.

pub mod live;
mod partial;
pub mod power;
pub mod queue;
pub mod write;

#[cfg(test)]
mod tests;

pub use live::{set_low_thread_priority, LiveStemsRegistry};
pub use power::{
    MockPowerMonitor, PowerMonitor, PowerStatus, SystemPowerMonitor, BATTERY_POLL_INTERVAL,
};
pub use queue::{
    estimate_ready_in_s, estimate_ready_in_s_f64, target_done_s, CurrentSplitJob,
    GeneratedStemsSummary, PausedReason, RemoveGeneratedResult, SongStemsState, StemsEvent,
    StemsQueueStatus, StemsService, FIRST_WINDOW_S,
};
pub use write::{
    pick_free_stem_name, probe_folder_writable, remove_generated_stems_for_song,
    write_stems_to_song_folder, WriteStemsError, WrittenStems,
};
