//! Clock-drift converter for one mic's voice send (doc-35, component 1).
//!
//! A mic's frames land in a `VoiceRing`, written from the mic's clock. A `DriftResampler` reads them
//! on the output clock and steers its rate from the ring's fill, so a mic whose clock runs fast or
//! slow stays centred on its target fill. Neither side allocates after construction.

use crate::dsp::{hermite_interpolate, Ramp};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// Largest rate correction the resampler applies, as a fraction (500 ppm).
pub const MAX_DRIFT_CORRECTION: f64 = 500e-6;
/// Underrun fades and overflow crossfades both take this long.
const FADE_MS: usize = 2;
/// A crossfade starts this many frames before the first post-gap frame is fetched, because the
/// Hermite window looks two frames ahead of the output.
const SEAM_LOOKAHEAD: usize = 3;
/// Natural frequency of the fill loop, in rad/s (a settling time of a few seconds).
const LOOP_OMEGA: f64 = 0.2;

/// Single-producer, single-consumer ring of stereo f32 frames, sized at creation.
///
/// `push` runs on the mic's side and `pop` on the output's. Samples are stored as atomic bits, so
/// both sides are lock-free and need no unsafe code. When a push does not fit, the frames that do
/// not fit are dropped and counted, and the consumer is told where the gap is.
pub struct VoiceRing {
    samples: Box<[AtomicU32]>,
    capacity: usize,
    /// Frames ever accepted by `push`: the producer's index.
    written: AtomicUsize,
    /// Frames ever taken by `pop`: the consumer's index.
    read: AtomicUsize,
    /// Pushes that dropped frames.
    drop_events: AtomicUsize,
    /// Frames dropped in total.
    dropped: AtomicUsize,
    /// Accepted-frame index of the latest gap: the first frame after it.
    seam: AtomicUsize,
}

impl VoiceRing {
    /// Creates a ring holding `capacity_frames` stereo frames. All storage is allocated here.
    pub fn new(capacity_frames: usize) -> Self {
        assert!(capacity_frames > 0, "a voice ring needs room for at least one frame");
        Self {
            samples: (0..capacity_frames * 2).map(|_| AtomicU32::new(0)).collect(),
            capacity: capacity_frames,
            written: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
            drop_events: AtomicUsize::new(0),
            dropped: AtomicUsize::new(0),
            seam: AtomicUsize::new(0),
        }
    }

    /// Capacity in stereo frames.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Frames waiting to be popped.
    pub fn fill(&self) -> usize {
        let r = self.read.load(Ordering::Acquire);
        let w = self.written.load(Ordering::Acquire);
        w.saturating_sub(r)
    }

    /// Frames dropped by overflow since creation.
    pub fn dropped_frames(&self) -> usize {
        self.dropped.load(Ordering::Relaxed)
    }

    /// Producer side. Writes as many interleaved stereo frames as fit and returns that count; the
    /// rest are dropped. Never allocates.
    pub fn push(&self, interleaved: &[f32]) -> usize {
        let frames = interleaved.len() / 2;
        let w = self.written.load(Ordering::Relaxed);
        let r = self.read.load(Ordering::Acquire);
        let n = frames.min(self.capacity - (w - r));
        for i in 0..n {
            let slot = ((w + i) % self.capacity) * 2;
            self.samples[slot].store(interleaved[2 * i].to_bits(), Ordering::Relaxed);
            self.samples[slot + 1].store(interleaved[2 * i + 1].to_bits(), Ordering::Relaxed);
        }
        self.written.store(w + n, Ordering::Release);
        if n < frames {
            self.seam.store(w + n, Ordering::Relaxed);
            self.dropped.fetch_add(frames - n, Ordering::Relaxed);
            self.drop_events.fetch_add(1, Ordering::Release);
        }
        n
    }

    /// Consumer side. Takes the oldest frame, or `None` when empty. Never allocates.
    pub fn pop(&self) -> Option<[f32; 2]> {
        let r = self.read.load(Ordering::Relaxed);
        if r == self.written.load(Ordering::Acquire) {
            return None;
        }
        let slot = (r % self.capacity) * 2;
        let frame = [
            f32::from_bits(self.samples[slot].load(Ordering::Relaxed)),
            f32::from_bits(self.samples[slot + 1].load(Ordering::Relaxed)),
        ];
        self.read.store(r + 1, Ordering::Release);
        Some(frame)
    }

    fn drop_events(&self) -> usize {
        self.drop_events.load(Ordering::Acquire)
    }

    fn seam(&self) -> usize {
        self.seam.load(Ordering::Relaxed)
    }
}

/// Reads a `VoiceRing` on the output clock and converts between the two clocks.
///
/// The rate is `nominal * (1 + correction)`, where `correction` comes from a critically damped PI
/// loop on the ring's fill (kp = 2w, ki = w^2), clamped to `MAX_DRIFT_CORRECTION` with anti-windup.
/// Interpolation is 4-point Hermite. An empty ring fades the output to silence over 2 ms and back
/// over 2 ms. A push that dropped frames is bridged by a 2 ms crossfade from the last output frame.
pub struct DriftResampler {
    nominal: f64,
    target_fill: f64,
    kp: f64,
    ki: f64,
    integral_limit: f64,
    integral: f64,
    correction: f64,
    /// Read position between `window[1]` and `window[2]`, in input frames.
    pos: f64,
    /// Four input frames around `pos`, oldest first.
    window: [[f32; 2]; 4],
    /// Fresh frames still needed before the first output.
    prime_left: usize,
    /// Frames popped so far: the absolute index of the next pop.
    popped: usize,
    drop_events_seen: usize,
    /// Absolute index of the first frame after the latest gap, until the crossfade has started.
    seam: Option<usize>,
    /// Last output frame before the crossfade starts.
    held: [f32; 2],
    crossfade: Ramp,
    gate: Ramp,
    gate_open: bool,
    fade_frames: usize,
}

impl DriftResampler {
    /// `in_rate` is the mic's clock, `out_rate` the output's, and `target_fill` the ring fill, in
    /// frames, that the loop holds.
    pub fn new(in_rate: u32, out_rate: u32, target_fill: usize) -> Self {
        let omega = LOOP_OMEGA / out_rate as f64;
        Self {
            nominal: in_rate as f64 / out_rate as f64,
            target_fill: target_fill as f64,
            kp: 2.0 * omega,
            ki: omega * omega,
            integral_limit: MAX_DRIFT_CORRECTION / (omega * omega),
            integral: 0.0,
            correction: 0.0,
            pos: 0.0,
            window: [[0.0; 2]; 4],
            prime_left: 4,
            popped: 0,
            drop_events_seen: 0,
            seam: None,
            held: [0.0; 2],
            crossfade: Ramp::new(1.0),
            gate: Ramp::new(0.0),
            gate_open: false,
            fade_frames: (out_rate as usize * FADE_MS) / 1000,
        }
    }

    /// Current input-per-output frame ratio.
    pub fn ratio(&self) -> f64 {
        self.nominal * (1.0 + self.correction)
    }

    /// Fills `out` (interleaved stereo at the output rate) from `ring`. Never allocates.
    pub fn pull(&mut self, ring: &VoiceRing, out: &mut [f32]) {
        let frames = out.len() / 2;
        let error = ring.fill() as f64 - self.target_fill;
        self.integral =
            (self.integral + error * frames as f64).clamp(-self.integral_limit, self.integral_limit);
        self.correction = (self.kp * error + self.ki * self.integral)
            .clamp(-MAX_DRIFT_CORRECTION, MAX_DRIFT_CORRECTION);

        let drops = ring.drop_events();
        if drops != self.drop_events_seen {
            self.drop_events_seen = drops;
            self.seam = Some(ring.seam());
        }

        while self.prime_left > 0 && self.fetch(ring) {}

        let rate = self.ratio();
        for frame in out.chunks_exact_mut(2) {
            while self.pos >= 1.0 {
                self.pos -= 1.0;
                self.fetch(ring);
            }
            let t = self.pos as f32;
            let w = self.window;
            let mut x = [0.0f32; 2];
            for c in 0..2 {
                x[c] = hermite_interpolate(w[0][c], w[1][c], w[2][c], w[3][c], t);
            }
            let fade = self.crossfade.next();
            if fade < 1.0 {
                for c in 0..2 {
                    x[c] = self.held[c] + (x[c] - self.held[c]) * fade;
                }
            }
            self.held = x;
            let gain = self.gate.next();
            frame[0] = x[0] * gain;
            frame[1] = x[1] * gain;
            self.pos += rate;
        }
    }

    /// Shifts one input frame into the window. Returns false when the ring had nothing (the last
    /// frame is held, and the gate closes).
    fn fetch(&mut self, ring: &VoiceRing) -> bool {
        if let Some(seam) = self.seam {
            if self.popped + SEAM_LOOKAHEAD >= seam {
                self.seam = None;
                self.crossfade = Ramp::new(0.0);
                self.crossfade.set_target(1.0, self.fade_frames);
            }
        }
        self.window.rotate_left(1);
        let fresh = match ring.pop() {
            Some(frame) => {
                self.window[3] = frame;
                self.popped += 1;
                true
            }
            None => {
                self.window[3] = self.window[2];
                false
            }
        };
        if fresh && self.prime_left > 0 {
            self.prime_left -= 1;
        }
        self.set_gate(fresh && self.prime_left == 0);
        fresh
    }

    fn set_gate(&mut self, open: bool) {
        if open != self.gate_open {
            self.gate_open = open;
            self.gate.set_target(if open { 1.0 } else { 0.0 }, self.fade_frames);
        }
    }
}

/// Default capacity for the engine reference ring (mono samples, ~1.36 s at 48 kHz).
pub const REFERENCE_RING_CAPACITY: usize = 65536;

/// Lock-free ring buffer holding mono post-limiter output samples from the audio engine.
///
/// Written by the engine's output render callback, read concurrently by every microphone's
/// echo canceller without locks or heap allocation in either callback.
pub struct ReferenceRing {
    samples: Box<[AtomicU32]>,
    capacity: usize,
    written: AtomicUsize,
    sample_rate: AtomicU32,
}

impl ReferenceRing {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "reference ring requires positive capacity");
        Self {
            samples: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
            capacity,
            written: AtomicUsize::new(0),
            sample_rate: AtomicU32::new(48000),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Relaxed)
    }

    pub fn set_sample_rate(&self, rate: u32) {
        self.sample_rate.store(rate, Ordering::Relaxed);
    }

    pub fn written_frames(&self) -> usize {
        self.written.load(Ordering::Acquire)
    }

    /// Producer side (mono). Writes mono samples lock-free. Never allocates.
    pub fn push_mono(&self, mono: &[f32], rate: u32) {
        self.sample_rate.store(rate, Ordering::Relaxed);
        let w = self.written.load(Ordering::Relaxed);
        let n = mono.len();
        for i in 0..n {
            let slot = (w + i) % self.capacity;
            self.samples[slot].store(mono[i].to_bits(), Ordering::Relaxed);
        }
        self.written.store(w + n, Ordering::Release);
    }

    /// Producer side (stereo). Downmixes to mono and writes lock-free. Never allocates.
    pub fn push_stereo(&self, stereo: &[f32], rate: u32) {
        self.sample_rate.store(rate, Ordering::Relaxed);
        let w = self.written.load(Ordering::Relaxed);
        let frames = stereo.len() / 2;
        for i in 0..frames {
            let mono = (stereo[i * 2] + stereo[i * 2 + 1]) * 0.5;
            let slot = (w + i) % self.capacity;
            self.samples[slot].store(mono.to_bits(), Ordering::Relaxed);
        }
        self.written.store(w + frames, Ordering::Release);
    }
}

/// Dedicated reader cursor into a `ReferenceRing` for one microphone's echo canceller.
///
/// Maintains its own read pointer so multiple cancellers can read the shared engine output
/// independently and lock-free.
pub struct ReferenceReader {
    ring: std::sync::Arc<ReferenceRing>,
    read: usize,
    dropped: usize,
    drop_events: usize,
    seam: usize,
}

impl ReferenceReader {
    pub fn new(ring: std::sync::Arc<ReferenceRing>) -> Self {
        Self::new_with_cushion(ring, 0)
    }

    pub fn new_with_cushion(ring: std::sync::Arc<ReferenceRing>, cushion: usize) -> Self {
        let current_w = ring.written.load(Ordering::Acquire);
        if current_w < cushion {
            let zeros = vec![0.0f32; cushion - current_w];
            ring.push_mono(&zeros, ring.sample_rate());
        }
        let current_w = ring.written.load(Ordering::Acquire);
        Self {
            ring,
            read: current_w.saturating_sub(cushion),
            dropped: 0,
            drop_events: 0,
            seam: 0,
        }
    }

    pub fn ring(&self) -> &std::sync::Arc<ReferenceRing> {
        &self.ring
    }

    pub fn fill(&self) -> usize {
        let w = self.ring.written.load(Ordering::Acquire);
        w.saturating_sub(self.read)
    }

    pub fn dropped_frames(&self) -> usize {
        self.dropped
    }

    pub fn drop_events(&self) -> usize {
        self.drop_events
    }

    pub fn seam(&self) -> usize {
        self.seam
    }

    /// Consumer side. Pops the oldest unread mono sample, or None if caught up. Never allocates.
    pub fn pop(&mut self) -> Option<f32> {
        let w = self.ring.written.load(Ordering::Acquire);
        if self.read >= w {
            return None;
        }
        let lag = w - self.read;
        if lag > self.ring.capacity {
            let drop_count = lag - self.ring.capacity / 2;
            self.dropped += drop_count;
            self.drop_events += 1;
            self.read += drop_count;
            self.seam = self.read;
        }
        let slot = self.read % self.ring.capacity;
        let s = f32::from_bits(self.ring.samples[slot].load(Ordering::Relaxed));
        self.read += 1;
        Some(s)
    }
}

static GLOBAL_REF_RING: std::sync::OnceLock<std::sync::Arc<ReferenceRing>> = std::sync::OnceLock::new();

thread_local! {
    static TEST_REF_RING: std::cell::RefCell<Option<std::sync::Arc<ReferenceRing>>> = const { std::cell::RefCell::new(None) };
}

pub fn use_test_reference_ring(ring: std::sync::Arc<ReferenceRing>) {
    TEST_REF_RING.with(|cell| {
        *cell.borrow_mut() = Some(ring);
    });
}

pub fn global_reference_ring() -> std::sync::Arc<ReferenceRing> {
    GLOBAL_REF_RING
        .get_or_init(|| std::sync::Arc::new(ReferenceRing::new(REFERENCE_RING_CAPACITY)))
        .clone()
}

pub fn current_reference_ring() -> std::sync::Arc<ReferenceRing> {
    if let Some(ring) = TEST_REF_RING.with(|cell| cell.borrow().clone()) {
        return ring;
    }
    global_reference_ring()
}

/// Mono clock-drift resampler for bringing the engine output reference into the microphone's clock.
pub struct MonoDriftResampler {
    nominal: f64,
    target_fill: f64,
    kp: f64,
    ki: f64,
    integral_limit: f64,
    integral: f64,
    correction: f64,
    pos: f64,
    window: [f32; 4],
    prime_left: usize,
    popped: usize,
    drop_events_seen: usize,
    seam: Option<usize>,
    held: f32,
    crossfade: Ramp,
    gate: Ramp,
    gate_open: bool,
    fade_frames: usize,
}

impl MonoDriftResampler {
    pub fn new(in_rate: u32, out_rate: u32, target_fill: usize) -> Self {
        // Fast loop response (5.0 rad/s) for AEC reference ring so clock drift locks within 1 s
        let omega = 5.0 / out_rate as f64;
        Self {
            nominal: in_rate as f64 / out_rate as f64,
            target_fill: target_fill as f64,
            kp: 2.0 * omega,
            ki: omega * omega,
            integral_limit: MAX_DRIFT_CORRECTION / (omega * omega),
            integral: 0.0,
            correction: 0.0,
            pos: 0.0,
            window: [0.0; 4],
            prime_left: 3,
            popped: 0,
            drop_events_seen: 0,
            seam: None,
            held: 0.0,
            crossfade: Ramp::new(1.0),
            gate: Ramp::new(1.0),
            gate_open: true,
            fade_frames: (out_rate as usize * FADE_MS) / 1000,
        }
    }

    pub fn ratio(&self) -> f64 {
        self.nominal * (1.0 + self.correction)
    }

    pub fn pull(&mut self, reader: &mut ReferenceReader, out: &mut [f32]) {
        let frames = out.len();
        let remaining = reader.fill().saturating_sub(frames);
        let error = (remaining as f64 - self.target_fill).clamp(-self.target_fill, self.target_fill * 2.0);
        self.integral =
            (self.integral + error * frames as f64).clamp(-self.integral_limit, self.integral_limit);
        self.correction = (self.kp * error + self.ki * self.integral)
            .clamp(-MAX_DRIFT_CORRECTION, MAX_DRIFT_CORRECTION);

        let drops = reader.drop_events();
        if drops != self.drop_events_seen {
            self.drop_events_seen = drops;
            self.seam = Some(reader.seam());
        }

        while self.prime_left > 0 && self.fetch(reader) {}

        let rate = self.ratio();
        for sample in out.iter_mut() {
            while self.pos >= 1.0 {
                self.pos -= 1.0;
                self.fetch(reader);
            }
            let t = self.pos as f32;
            let w = self.window;
            let mut x = hermite_interpolate(w[0], w[1], w[2], w[3], t);
            let fade = self.crossfade.next();
            if fade < 1.0 {
                x = self.held + (x - self.held) * fade;
            }
            self.held = x;
            let gain = self.gate.next();
            *sample = x * gain;
            self.pos += rate;
        }
    }

    fn fetch(&mut self, reader: &mut ReferenceReader) -> bool {
        if let Some(seam) = self.seam {
            if self.popped + SEAM_LOOKAHEAD >= seam {
                self.seam = None;
                self.crossfade = Ramp::new(0.0);
                self.crossfade.set_target(1.0, self.fade_frames);
            }
        }
        self.window.rotate_left(1);
        let fresh = match reader.pop() {
            Some(s) => {
                self.window[3] = s;
                self.popped += 1;
                true
            }
            None => {
                self.window[3] = self.window[2];
                false
            }
        };
        if fresh && self.prime_left > 0 {
            self.prime_left -= 1;
            if self.prime_left == 0 {
                self.window[0] = self.window[1];
            }
        }
        self.set_gate(fresh && self.prime_left == 0);
        fresh
    }

    fn set_gate(&mut self, open: bool) {
        if open != self.gate_open {
            self.gate_open = open;
            self.gate.set_target(if open { 1.0 } else { 0.0 }, self.fade_frames);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const SR: u32 = 48_000;
    const BLOCK: usize = 256;
    const TARGET: usize = 2048;
    const CAPACITY: usize = 8192;

    /// The 1 kHz test tone at mic sample index `i`, at 0.5 amplitude.
    fn tone(i: u64) -> [f32; 2] {
        let v = (0.5 * (i as f64 * 1000.0 * TAU / SR as f64).sin()) as f32;
        [v, v]
    }

    /// A mic on its own clock. `drift` is its rate error: +3e-4 runs 300 ppm fast.
    struct Mic {
        next: u64,
        acc: f64,
        drift: f64,
    }

    impl Mic {
        fn new(drift: f64) -> Self {
            Self { next: 0, acc: 0.0, drift }
        }

        /// Pushes the frames the mic makes while the output makes `block` frames.
        fn feed(&mut self, ring: &VoiceRing, block: usize) {
            self.acc += block as f64 * (1.0 + self.drift);
            let n = self.acc.floor();
            self.acc -= n;
            let mut buf = Vec::with_capacity(2 * n as usize);
            for _ in 0..n as usize {
                buf.extend_from_slice(&tone(self.next));
                self.next += 1;
            }
            ring.push(&buf);
        }
    }

    fn settle_check(drift: f64) {
        let ring = VoiceRing::new(CAPACITY);
        let mut mic = Mic::new(drift);
        let mut rs = DriftResampler::new(SR, SR, TARGET);
        mic.feed(&ring, TARGET);
        let mut out = vec![0f32; 2 * BLOCK];
        let blocks = 600 * SR as usize / BLOCK;
        let mut worst = 0f64;
        for b in 0..blocks {
            mic.feed(&ring, BLOCK);
            rs.pull(&ring, &mut out);
            if b * BLOCK > 60 * SR as usize {
                worst = worst.max((ring.fill() as f64 - TARGET as f64).abs());
            }
        }
        // One block, plus the one frame a whole-frame mic feed can add between two measurements.
        assert!(worst <= BLOCK as f64 + 1.0, "drift {drift}: fill strayed {worst} frames from target");
        assert!(
            (rs.ratio() - 1.0 - drift).abs() < 2e-6,
            "drift {drift}: ratio {} does not track the mic",
            rs.ratio()
        );
    }

    #[test]
    fn fill_holds_target_at_plus_300_ppm_for_ten_minutes() {
        settle_check(300e-6);
    }

    #[test]
    fn fill_holds_target_at_minus_300_ppm_for_ten_minutes() {
        settle_check(-300e-6);
    }

    #[test]
    fn ratio_settles_to_one_at_zero_drift() {
        let ring = VoiceRing::new(CAPACITY);
        let mut mic = Mic::new(0.0);
        let mut rs = DriftResampler::new(SR, SR, TARGET);
        // Start 500 frames off target so the loop has a transient to remove.
        mic.feed(&ring, TARGET + 500);
        let mut out = vec![0f32; 2 * BLOCK];
        for _ in 0..(120 * SR as usize / BLOCK) {
            mic.feed(&ring, BLOCK);
            rs.pull(&ring, &mut out);
        }
        assert!((rs.ratio() - 1.0).abs() < 1e-6, "ratio {} after settling", rs.ratio());
    }

    fn click_check(drift: f64) {
        let ring = VoiceRing::new(CAPACITY);
        let mut mic = Mic::new(drift);
        let mut rs = DriftResampler::new(SR, SR, TARGET);
        mic.feed(&ring, TARGET);
        let mut out = vec![0f32; 2 * BLOCK];
        let mut left = Vec::with_capacity(5 * SR as usize);
        for _ in 0..(5 * SR as usize / BLOCK) {
            mic.feed(&ring, BLOCK);
            rs.pull(&ring, &mut out);
            left.extend(out.chunks_exact(2).map(|f| f[0]));
        }
        // Largest step a 1 kHz, 0.5-amplitude sine makes at this output rate, with the correction's
        // full range allowed on top of the mic's drift.
        let ideal = TAU * 1000.0 * 0.5 / SR as f64 * (1.0 + MAX_DRIFT_CORRECTION);
        let steps = &left[SR as usize / 2..];
        let worst = steps.windows(2).map(|w| (w[1] - w[0]).abs() as f64).fold(0.0, f64::max);
        assert!(worst <= 1.05 * ideal, "drift {drift}: step {worst} exceeds the sine's own {ideal}");
    }

    #[test]
    fn sine_has_no_clicks_at_plus_300_ppm() {
        click_check(300e-6);
    }

    #[test]
    fn sine_has_no_clicks_at_minus_300_ppm() {
        click_check(-300e-6);
    }

    #[test]
    fn underrun_fades_to_silence_and_back_within_2_ms() {
        let ring = VoiceRing::new(CAPACITY);
        let mut rs = DriftResampler::new(SR, SR, TARGET);
        let dc = |frames: usize| vec![1.0f32; 2 * frames];
        ring.push(&dc(4096));
        let mut out = vec![0f32; 2 * BLOCK];
        while ring.fill() > 0 {
            rs.pull(&ring, &mut out);
        }
        // The ring is dry: the output fades out, and is exactly silent after 2 ms (96 frames) plus
        // the frames the Hermite window still holds.
        rs.pull(&ring, &mut out);
        assert!(out[2 * 98..].iter().all(|&s| s == 0.0), "output not silent 2 ms into underrun");

        ring.push(&dc(4096));
        rs.pull(&ring, &mut out);
        assert!(out[0] < 0.5, "output came back at full level at once");
        assert!(
            out[2 * 100..].iter().all(|&s| (s - 1.0).abs() < 1e-6),
            "output not back to full level 2 ms after data returned"
        );
    }

    #[test]
    fn overflow_drops_frames_and_crossfades_the_gap() {
        let ring = VoiceRing::new(1024);
        let mut rs = DriftResampler::new(SR, SR, 512);
        let mut next = 0u64;
        let push_tone = |ring: &VoiceRing, n: usize, next: &mut u64| {
            let mut buf = Vec::with_capacity(2 * n);
            for _ in 0..n {
                buf.extend_from_slice(&tone(*next));
                *next += 1;
            }
            ring.push(&buf)
        };
        // Fill the ring, then push 1024 frames that do not fit: they are dropped.
        push_tone(&ring, 1024, &mut next);
        let dropped_from = next;
        next += 1024;
        let accepted = push_tone(&ring, 0, &mut next);
        assert_eq!(accepted, 0);
        assert_eq!(ring.dropped_frames(), 0);
        let mut drop_next = dropped_from;
        let _ = push_tone(&ring, 1024, &mut drop_next);
        assert_eq!(ring.dropped_frames(), 1024, "overflow should drop the excess");

        // Output resumes after the gap, pulling and pushing in blocks so the ring stays full.
        let mut out = vec![0f32; 2 * BLOCK];
        let mut left = Vec::new();
        for _ in 0..24 {
            rs.pull(&ring, &mut out);
            left.extend(out.chunks_exact(2).map(|f| f[0]));
            push_tone(&ring, BLOCK, &mut next);
        }
        // Without the crossfade the seam is a jump of about 0.9 (tone(1023) to tone(2048)). With it,
        // the largest step is the sine's own plus a fraction of the crossfade.
        let worst = left[256..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(worst < 0.1, "seam step {worst} is a click");
    }

    #[test]
    fn reference_ring_multiple_readers_independent() {
        let ring = std::sync::Arc::new(ReferenceRing::new(1024));
        let mut r1 = ReferenceReader::new(std::sync::Arc::clone(&ring));
        let mut r2 = ReferenceReader::new(std::sync::Arc::clone(&ring));

        let data = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        ring.push_mono(&data, SR);

        assert_eq!(r1.fill(), 5);
        assert_eq!(r2.fill(), 5);

        assert_eq!(r1.pop(), Some(1.0));
        assert_eq!(r1.pop(), Some(2.0));
        assert_eq!(r1.fill(), 3);
        assert_eq!(r2.fill(), 5); // r2 unaffected

        assert_eq!(r2.pop(), Some(1.0));
        assert_eq!(r2.pop(), Some(2.0));
        assert_eq!(r2.pop(), Some(3.0));
        assert_eq!(r2.pop(), Some(4.0));
        assert_eq!(r2.pop(), Some(5.0));
        assert_eq!(r2.pop(), None);
    }

    #[test]
    fn mono_drift_resampler_settles_and_tracks() {
        let ring = std::sync::Arc::new(ReferenceRing::new(CAPACITY));
        let mut reader = ReferenceReader::new(std::sync::Arc::clone(&ring));
        let mut rs = MonoDriftResampler::new(SR, SR, TARGET);

        // Pre-fill ring to target
        let initial: Vec<f32> = (0..TARGET).map(|i| (i as f32 * 0.01).sin()).collect();
        ring.push_mono(&initial, SR);

        let mut out = vec![0f32; BLOCK];
        let iterations = 20 * SR as usize / BLOCK;
        for _ in 0..iterations {
            let chunk: Vec<f32> = (0..BLOCK).map(|i| (i as f32 * 0.01).sin()).collect();
            ring.push_mono(&chunk, SR);
            rs.pull(&mut reader, &mut out);
        }

        assert!((rs.ratio() - 1.0).abs() < 1e-4, "mono resampler ratio {} after steady run", rs.ratio());
    }
}
