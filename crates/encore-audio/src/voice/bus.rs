//! The voice bus (doc-35, component 2): up to eight voice slots, each reading one mic's `VoiceRing`
//! through a `DriftResampler`, summed into one stereo bus with its own gain.
//!
//! The bus lives in `MixerState`, so it is only touched under the mixer lock the callback already
//! holds. Attach and detach run on the control side and never free anything inside the callback:
//! a detached slot keeps its ring until the next attach replaces it there.

use super::ring::{DriftResampler, VoiceRing};
use crate::dsp::Ramp;
use std::sync::Arc;

/// Voice slots the bus can hold at once.
pub const MAX_VOICE_SLOTS: usize = 8;
/// Attach, detach and bus-gain changes take this long, so nothing clicks (doc-35 component 2).
pub const VOICE_FADE_MS: f64 = 20.0;
/// Above this reported output latency the bus is muted (doc-35 component 3).
pub const VOICE_LATENCY_LIMIT_MS: f64 = 60.0;
/// Frames the scratch buffers hold before they have to grow.
const SCRATCH_FRAMES: usize = 4096;

fn fade_frames(out_rate: u32) -> usize {
    ((VOICE_FADE_MS / 1000.0) * out_rate as f64).round().max(1.0) as usize
}

struct VoiceSlot {
    ring: Option<Arc<VoiceRing>>,
    resampler: Option<DriftResampler>,
    mic_rate: u32,
    target_fill: usize,
    gain: Ramp,
    /// Summed into the bus, from attach until a detach has faded out.
    live: bool,
    detaching: bool,
}

impl VoiceSlot {
    fn empty() -> Self {
        Self {
            ring: None,
            resampler: None,
            mic_rate: 0,
            target_fill: 0,
            gain: Ramp::new(0.0),
            live: false,
            detaching: false,
        }
    }
}

pub struct VoiceBus {
    slots: [VoiceSlot; MAX_VOICE_SLOTS],
    /// Bus gain: follows the voice volume, and goes to zero while the output latency is too high.
    gain: Ramp,
    /// Output rate the resamplers were built for.
    rate: u32,
    scratch: Vec<f32>,
    /// The summed bus, interleaved stereo, valid for the frames of the last `render_block`.
    pub mix: Vec<f32>,
}

impl VoiceBus {
    pub fn new(rate: u32) -> Self {
        Self {
            slots: std::array::from_fn(|_| VoiceSlot::empty()),
            gain: Ramp::new(0.0),
            rate,
            scratch: vec![0.0; SCRATCH_FRAMES * 2],
            mix: vec![0.0; SCRATCH_FRAMES * 2],
        }
    }

    /// Number of slots that are summed into the bus, including ones still fading out.
    pub fn live_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.live).count()
    }

    /// Puts `ring` (written at `mic_rate`) into a free slot and fades it in over 20 ms. Returns the
    /// slot index, or `None` when all eight are in use. Runs off the callback.
    pub fn attach(&mut self, ring: Arc<VoiceRing>, mic_rate: u32, target_fill: usize, out_rate: u32) -> Option<usize> {
        let index = self.slots.iter().position(|s| !s.live)?;
        let slot = &mut self.slots[index];
        slot.ring = Some(ring);
        slot.resampler = Some(DriftResampler::new(mic_rate, out_rate, target_fill));
        slot.mic_rate = mic_rate;
        slot.target_fill = target_fill;
        slot.gain = Ramp::new(0.0);
        slot.gain.set_target(1.0, fade_frames(out_rate));
        slot.live = true;
        slot.detaching = false;
        Some(index)
    }

    /// Fades slot `index` out over 20 ms; it stops being summed once the fade ends.
    pub fn detach(&mut self, index: usize, out_rate: u32) {
        if let Some(slot) = self.slots.get_mut(index) {
            if slot.live && !slot.detaching {
                slot.gain.set_target(0.0, fade_frames(out_rate));
                slot.detaching = true;
            }
        }
    }

    /// Renders `frames` of the bus into `mix`. `bus_target` is the gain the bus should reach (zero
    /// when muted). Every live slot is read even when the bus is silent, so its ring keeps draining
    /// at the output rate. Never allocates unless a block is longer than `SCRATCH_FRAMES`.
    pub fn render_block(&mut self, out_rate: u32, frames: usize, bus_target: f32) {
        if out_rate != self.rate {
            for slot in self.slots.iter_mut().filter(|s| s.live) {
                slot.resampler = Some(DriftResampler::new(slot.mic_rate, out_rate, slot.target_fill));
            }
            self.rate = out_rate;
        }
        if self.scratch.len() < frames * 2 {
            self.scratch.resize(frames * 2, 0.0);
        }
        if self.mix.len() < frames * 2 {
            self.mix.resize(frames * 2, 0.0);
        }
        if self.gain.target() != bus_target {
            self.gain.set_target(bus_target, fade_frames(out_rate));
        }

        let mix = &mut self.mix[..frames * 2];
        let scratch = &mut self.scratch[..frames * 2];
        mix.fill(0.0);
        for slot in self.slots.iter_mut().filter(|s| s.live) {
            if let (Some(ring), Some(resampler)) = (slot.ring.as_ref(), slot.resampler.as_mut()) {
                resampler.pull(ring, scratch);
                for i in 0..frames {
                    let g = slot.gain.next();
                    mix[2 * i] += scratch[2 * i] * g;
                    mix[2 * i + 1] += scratch[2 * i + 1] * g;
                }
            }
            if slot.detaching && slot.gain.is_settled() && slot.gain.value() == 0.0 {
                slot.live = false;
                slot.detaching = false;
            }
        }
        for i in 0..frames {
            let g = self.gain.next();
            mix[2 * i] *= g;
            mix[2 * i + 1] *= g;
        }
    }
}
