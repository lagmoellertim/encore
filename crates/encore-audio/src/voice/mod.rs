//! Singers heard through the speakers (doc-35): the per-mic building blocks of the voice bus.

pub mod bus;
pub mod ring;

pub use bus::{VoiceBus, MAX_VOICE_SLOTS, VOICE_FADE_MS, VOICE_LATENCY_LIMIT_MS};
pub use ring::{DriftResampler, VoiceRing, MAX_DRIFT_CORRECTION};
