//! Stem splitting queue, song-folder stem writing/removal, and battery power monitoring
//! Background queue, live-split tracking, power state, and on-disk cache.

pub mod live;
mod partial;
pub mod power;
pub mod queue;
#[cfg(test)]
mod tests;
pub mod write;

pub use live::set_low_thread_priority;
pub use power::SystemPowerMonitor;
pub use queue::{PausedReason, SongStemsState, StemsEvent, StemsService};
