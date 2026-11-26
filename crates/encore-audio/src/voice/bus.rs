//! The voice bus: up to eight voice slots, each reading one mic's `VoiceRing`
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
/// Attach, detach and bus-gain changes take this long, so nothing clicks.
pub const VOICE_FADE_MS: f64 = 20.0;
/// Above this reported output latency the bus is muted.
pub const VOICE_LATENCY_LIMIT_MS: f64 = 60.0;
/// Frames the scratch buffers hold before they have to grow.
const SCRATCH_FRAMES: usize = 4096;

fn fade_frames(out_rate: u32) -> usize {
    ((VOICE_FADE_MS / 1000.0) * out_rate as f64)
        .round()
        .max(1.0) as usize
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

/// Pre-built voice slot constructed outside `mixer_state`'s lock so the audio callback is never
/// stalled while building a `DriftResampler`.
pub struct PreparedVoiceSlot {
    ring: Arc<VoiceRing>,
    resampler: DriftResampler,
    mic_rate: u32,
    target_fill: usize,
    out_rate: u32,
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
    /// Post-gain RMS of the latest rendered window (used by `app_state` / harness checks).
    level_rms: f32,
    /// Previous block's `(sum_sq, sample_count)` for combining two short (< 256-frame) blocks.
    prev_block_energy: (f64, usize),
}

impl VoiceBus {
    pub fn new(rate: u32) -> Self {
        Self {
            slots: std::array::from_fn(|_| VoiceSlot::empty()),
            gain: Ramp::new(0.0),
            rate,
            scratch: vec![0.0; SCRATCH_FRAMES * 2],
            mix: vec![0.0; SCRATCH_FRAMES * 2],
            level_rms: 0.0,
            prev_block_energy: (0.0, 0),
        }
    }

    /// Number of slots that are summed into the bus, including ones still fading out.
    pub fn live_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.live).count()
    }

    /// Latest post-gain RMS level on the voice bus (0.0 when silent).
    pub fn level_rms(&self) -> f32 {
        self.level_rms
    }

    /// Latest post-gain level on the voice bus in dBFS, clamped to a finite floor of −120 dBFS.
    pub fn level_dbfs(&self) -> f32 {
        20.0 * self.level_rms.max(1e-6).log10()
    }

    /// Builds a voice slot outside any engine lock so `attach_prepared` only has to swap it in.
    pub fn prepare_slot(
        ring: Arc<VoiceRing>,
        mic_rate: u32,
        target_fill: usize,
        out_rate: u32,
    ) -> PreparedVoiceSlot {
        PreparedVoiceSlot {
            ring,
            resampler: DriftResampler::new(mic_rate, out_rate, target_fill),
            mic_rate,
            target_fill,
            out_rate,
        }
    }

    /// Swaps a pre-built slot into the first free entry and starts its 20 ms fade-in.
    /// Returns the slot index and any displaced old `VoiceRing` so the caller can drop it after
    /// releasing `mixer_state`'s lock, or `Err(prepared)` when all eight slots are in use.
    #[allow(clippy::result_large_err)] // Returns ownership of the pre-built slot without allocating.
    pub fn attach_prepared(
        &mut self,
        prepared: PreparedVoiceSlot,
    ) -> Result<(usize, Option<Arc<VoiceRing>>), PreparedVoiceSlot> {
        let Some(index) = self.slots.iter().position(|s| !s.live) else {
            return Err(prepared);
        };
        let slot = &mut self.slots[index];
        let old_ring = slot.ring.replace(prepared.ring);
        slot.resampler = Some(prepared.resampler);
        slot.mic_rate = prepared.mic_rate;
        slot.target_fill = prepared.target_fill;
        slot.gain = Ramp::new(0.0);
        slot.gain.set_target(1.0, fade_frames(prepared.out_rate));
        slot.live = true;
        slot.detaching = false;
        Ok((index, old_ring))
    }

    /// Puts `ring` (written at `mic_rate`) into a free slot and fades it in over 20 ms. Returns the
    /// slot index, or `None` when all eight are in use. Runs off the callback.
    pub fn attach(
        &mut self,
        ring: Arc<VoiceRing>,
        mic_rate: u32,
        target_fill: usize,
        out_rate: u32,
    ) -> Option<usize> {
        let prepared = Self::prepare_slot(ring, mic_rate, target_fill, out_rate);
        self.attach_prepared(prepared).ok().map(|(idx, _old)| idx)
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
                slot.resampler = Some(DriftResampler::new(
                    slot.mic_rate,
                    out_rate,
                    slot.target_fill,
                ));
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
        let mut sum_sq = 0.0f64;
        for i in 0..frames {
            let g = self.gain.next();
            // Non-finite samples become silence before the limiter.
            let l = crate::dsp::finite_or_zero(mix[2 * i] * g);
            let r = crate::dsp::finite_or_zero(mix[2 * i + 1] * g);
            mix[2 * i] = l;
            mix[2 * i + 1] = r;
            sum_sq += (l as f64) * (l as f64) + (r as f64) * (r as f64);
        }
        let count = frames * 2;
        if sum_sq == 0.0 && self.gain.value() == 0.0 {
            self.level_rms = 0.0;
            self.prev_block_energy = (0.0, 0);
        } else if frames < 256 {
            let (prev_sq, prev_n) = self.prev_block_energy;
            let total_n = (count + prev_n).max(1);
            self.level_rms = ((sum_sq + prev_sq) / total_n as f64).sqrt() as f32;
            self.prev_block_energy = (sum_sq, count);
        } else {
            self.level_rms = (sum_sq / count.max(1) as f64).sqrt() as f32;
            self.prev_block_energy = (sum_sq, count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_finite_voice_samples_never_reach_the_bus_output() {
        let ring = Arc::new(VoiceRing::new(4096));
        ring.push(&vec![f32::NAN; 512]);
        let mut bus = VoiceBus::new(48_000);
        bus.attach(Arc::clone(&ring), 48_000, 48, 48_000)
            .expect("a free slot");
        for _ in 0..2 {
            bus.render_block(48_000, 480, 1.0);
            assert!(
                bus.mix[..960].iter().all(|x| x.is_finite()),
                "bus output non-finite"
            );
        }
        assert!(bus.level_rms().is_finite());
    }
}
