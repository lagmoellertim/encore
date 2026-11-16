//! Singers heard through the speakers (doc-35): the per-mic building blocks of the voice bus.

pub mod ring;

pub use ring::{DriftResampler, VoiceRing, MAX_DRIFT_CORRECTION};
