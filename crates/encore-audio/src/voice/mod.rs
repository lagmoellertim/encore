//! Singers heard through the speakers (doc-35): the per-mic building blocks of the voice bus.

pub mod bus;
pub mod protect;
pub mod ring;

pub use bus::{PreparedVoiceSlot, VoiceBus, MAX_VOICE_SLOTS, VOICE_FADE_MS, VOICE_LATENCY_LIMIT_MS};
pub use protect::{
    RoomFloor, VoiceGate, VoiceLeveler, VoiceProtect, GATE_ATTACK_MS, GATE_CLOSED_DB, GATE_CLOSED_GAIN,
    GATE_RELEASE_MS, VOICE_HIGH_PASS_HZ,
};
pub use ring::{DriftResampler, VoiceRing, MAX_DRIFT_CORRECTION};
