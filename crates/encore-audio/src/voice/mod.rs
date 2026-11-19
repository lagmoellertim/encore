//! Singers heard through the speakers (doc-35): the per-mic building blocks of the voice bus.

pub mod aec;
pub mod bus;
pub mod howl;
pub mod protect;
pub mod ring;

pub use aec::{EchoCanceller, AEC_BLOCK_SIZE, AEC_TAIL_MS};
pub use bus::{PreparedVoiceSlot, VoiceBus, MAX_VOICE_SLOTS, VOICE_FADE_MS, VOICE_LATENCY_LIMIT_MS};
pub use howl::{
    HowlSuppressor, NotchSlot, VoiceProtectionEvent, VoiceProtectionKind, CEILING_MIN_DB,
    CEILING_STEP_DB, DUCK_RECOVERY_SECS, EMERGENCY_DUCK_DB, MAX_NOTCHES, NOTCH_INITIAL_GAIN_DB,
    NOTCH_Q, NOTCH_RELEASE_SECS,
};
pub use protect::{
    VoiceGate, VoiceProtect, GATE_ATTACK_MS, GATE_CLOSED_DB, GATE_CLOSED_GAIN, GATE_RELEASE_MS,
    VOICE_HIGH_PASS_HZ,
};
pub use ring::{
    current_reference_ring, global_reference_ring, use_test_reference_ring, DriftResampler,
    MonoDriftResampler, ReferenceReader, ReferenceRing, VoiceRing, MAX_DRIFT_CORRECTION,
    REFERENCE_RING_CAPACITY,
};
