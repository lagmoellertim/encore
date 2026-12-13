//! Feedback protection on a mic's voice send:
//! 100 Hz high-pass and a gentle level/voiced gate (−10 dB closed, 5 ms attack, 300 ms release).
//!
//! Runs in the input callback on the cleaned mono signal before mic gain; never allocates.

use crate::dsp::Biquad;

/// High-pass cutoff frequency on the voice send.
pub const VOICE_HIGH_PASS_HZ: f32 = 100.0;
/// Closed-gate attenuation in dB. A gentle −10 dB, not a hard gate: with the
/// song coming back through the mic, quiet singing often sits near the tracked floor, and a −20 dB
/// gate cut it out in listening tests.
pub const GATE_CLOSED_DB: f32 = -10.0;
/// Linear gain corresponding to `GATE_CLOSED_DB` (−10 dB ≈ 0.316).
pub const GATE_CLOSED_GAIN: f32 = 0.316_227_77;
/// Gate attack time from closed (−10 dB) to open (0 dB), in ms.
pub const GATE_ATTACK_MS: f32 = 5.0;
/// Gate release time from open (0 dB) to closed (−10 dB), in ms; long enough to ride over the
/// quiet ends of words.
pub const GATE_RELEASE_MS: f32 = 300.0;

/// Fast RMS follower time constants (applied to squared sample `x * x`).
/// `tau_down = 1.5 ms` on `x^2` gives a 3 ms amplitude decay: little ripple at 100 Hz while
/// dropping promptly when a phrase ends.
const FAST_ATTACK_SECS: f64 = 0.001;
const FAST_RELEASE_SECS: f64 = 0.0015;

/// Tracked room floor time constants (downward faster so quiet settles quickly, upward very slow
/// so singing does not pull the floor up).
const FLOOR_DOWN_SECS: f64 = 0.2;
const FLOOR_UP_SECS: f64 = 5.0;
const FLOOR_MIN: f64 = 0.001; // -60 dBFS
const FLOOR_MAX: f64 = 0.05; // -26 dBFS

/// Hysteresis relative to the tracked room floor (+6 dB to open, +3 dB to stay open), with
/// absolute minimums so digital silence stays closed and quiet singing still opens.
const OPEN_RATIO: f64 = 1.99526231; // +6 dB
const CLOSE_RATIO: f64 = 1.41253754; // +3 dB
const MIN_OPEN_THRESH: f64 = 0.005; // -46 dBFS
const MIN_CLOSE_THRESH: f64 = 0.0025; // -52 dBFS

/// Margin in dB above the tracked room floor that a pitch hop must reach to count for scoring
/// Bleed from the speakers sits at or below the floor; a singer holding the
/// mic is far louder at the mic.
pub const NEAR_VOICE_MARGIN_DB: f64 = 10.0;

/// Tracked room floor, shared by the voice gate and the near-voice
/// check so both judge a level against the same background.
///
/// A fast level follower (1–1.5 ms) feeds a floor that drops quickly to any quieter level and
/// rises slowly, and only while `voiced` is false, so singing does not pull it up.
#[derive(Debug, Clone)]
pub struct RoomFloor {
    env_sq: f64,
    floor: f64,
    fast_attack_alpha: f64,
    fast_release_alpha: f64,
    floor_down_alpha: f64,
    floor_up_alpha: f64,
}

impl RoomFloor {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let one_pole = |tau_secs: f64| 1.0 - (-1.0 / (tau_secs * sr)).exp();
        Self {
            env_sq: 0.0,
            floor: FLOOR_MIN,
            fast_attack_alpha: one_pole(FAST_ATTACK_SECS),
            fast_release_alpha: one_pole(FAST_RELEASE_SECS),
            floor_down_alpha: one_pole(FLOOR_DOWN_SECS),
            floor_up_alpha: one_pole(FLOOR_UP_SECS),
        }
    }

    /// Advances by one sample and returns the fast level (linear).
    #[inline]
    pub fn process(&mut self, x: f64, voiced: bool) -> f64 {
        let x_sq = x * x;
        let alpha = if x_sq > self.env_sq {
            self.fast_attack_alpha
        } else {
            self.fast_release_alpha
        };
        self.env_sq += alpha * (x_sq - self.env_sq);
        let fast_level = self.env_sq.sqrt();

        // Never pulled upward while voiced.
        if fast_level < self.floor {
            self.floor += self.floor_down_alpha * (fast_level - self.floor);
        } else if !voiced {
            self.floor += self.floor_up_alpha * (fast_level - self.floor);
        }
        self.floor = self.floor.clamp(FLOOR_MIN, FLOOR_MAX);
        fast_level
    }

    /// Current tracked floor (linear).
    #[inline]
    pub fn floor(&self) -> f64 {
        self.floor
    }
}

/// Mean-square-to-RMS helper for a block of samples. Non-finite samples count as silence.
/// Used for the engine's published output level and the near-voice check. Does not allocate.
pub fn block_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&x| {
            let x = if x.is_finite() { x as f64 } else { 0.0 };
            x * x
        })
        .sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// Publishes a block of the engine's output as its RMS, one lock-free value per block.
pub fn publish_output_level(level: &std::sync::atomic::AtomicU32, interleaved: &[f32]) {
    level.store(
        block_rms(interleaved).to_bits(),
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// Output level below which nothing is considered to be playing (about -54 dBFS RMS).
pub const MUSIC_MIN_LEVEL: f64 = 0.002;
/// Time the output level's peak hold takes to fall. It covers the room delay and the reverb tail, which
/// keeps the bleed going after the output drops.
pub const OUTPUT_HOLD_SECS: f64 = 0.25;
/// The coupling before anything is learned: +20 dB, so the bleed is blocked until the first real
/// ratio pulls it down (it falls at once).
pub const NEAR_VOICE_START_COUPLING: f64 = 10.0;
/// How fast the learned coupling rises again (it falls at once), in dB per second.
pub const COUPLING_RISE_DB_PER_S: f64 = 1.0;

/// Near-voice check. Expected bleed is the output's recent level times the
/// speaker-to-mic coupling. The coupling is the lowest mic-to-output level ratio seen while music
/// plays: a singer only adds level at the mic, so the minimum is the bleed. Nothing else adapts,
/// so it cannot diverge. While nothing plays, every hop counts.
#[derive(Debug, Clone)]
pub struct NearVoice {
    sample_rate: f64,
    mic_sq: f64,
    out_hold: f64,
    /// How long the output has been playing, so learning waits for the mic to catch up (the room delay).
    playing_secs: f64,
    coupling: f64,
}

impl NearVoice {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate: (sample_rate as f64).max(1.0),
            mic_sq: 0.0,
            out_hold: 0.0,
            playing_secs: 0.0,
            coupling: NEAR_VOICE_START_COUPLING,
        }
    }

    /// Advances by one mic chunk: `raw` is the pre-gain mono chunk and `output_level` the engine's
    /// latest published output RMS. Does not allocate.
    pub fn update(&mut self, raw: &[f32], output_level: f32) {
        if raw.is_empty() {
            return;
        }
        let dt = raw.len() as f64 / self.sample_rate;
        // The mic side is smoothed over the same 100 ms, so single loud peaks of the reverb do not
        // pull the lowest ratio down.
        let chunk_rms = block_rms(raw) as f64;
        let smooth = 1.0 - (-dt / OUTPUT_HOLD_SECS).exp();
        self.mic_sq += smooth * (chunk_rms * chunk_rms - self.mic_sq);

        let level = if output_level.is_finite() {
            output_level.max(0.0) as f64
        } else {
            0.0
        };
        self.out_hold = (self.out_hold * (-dt / OUTPUT_HOLD_SECS).exp()).max(level);

        if self.out_hold < MUSIC_MIN_LEVEL {
            self.playing_secs = 0.0;
            return;
        }
        self.playing_secs += dt;
        if self.playing_secs >= 3.0 * OUTPUT_HOLD_SECS {
            let ratio = self.mic_sq.sqrt() / self.out_hold;
            if ratio < self.coupling {
                self.coupling = ratio;
            } else if ratio < self.coupling * 10f64.powf(NEAR_VOICE_MARGIN_DB / 20.0) {
                // Rises only while the mic is still within the margin: a singer far above the
                // bleed must not pull the expected bleed up (it would then block the singer).
                let rise = 10f64.powf(COUPLING_RISE_DB_PER_S * dt / 20.0);
                self.coupling = (self.coupling * rise).min(ratio);
            }
        }
    }

    /// Learned speaker-to-mic coupling (linear, mic RMS over output RMS).
    pub fn coupling(&self) -> f32 {
        self.coupling as f32
    }

    /// Mic level (post mic gain) a hop must reach to count for scoring. Zero while nothing plays.
    pub fn threshold(&self, mic_gain: f32) -> f32 {
        if self.out_hold < MUSIC_MIN_LEVEL {
            return 0.0;
        }
        let margin = 10f64.powf(NEAR_VOICE_MARGIN_DB / 20.0);
        (self.coupling * self.out_hold * mic_gain.max(0.0) as f64 * margin) as f32
    }
}

/// Voice send gate/expander.
///
/// Tracks a fast level against a slow room floor, stays open while the pitch detector reports
/// voiced, drops to −10 dB when closed, opens in 5 ms and releases over 300 ms (linear in dB).
#[derive(Debug, Clone)]
pub struct VoiceGate {
    room: RoomFloor,
    attack_mul: f64,
    release_mul: f64,
    gain: f64,
    is_open: bool,
}

impl VoiceGate {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let attack_frames = ((GATE_ATTACK_MS as f64 / 1000.0) * sr).max(1.0);
        let release_frames = ((GATE_RELEASE_MS as f64 / 1000.0) * sr).max(1.0);
        let closed = GATE_CLOSED_GAIN as f64;
        let attack_mul = (1.0 / closed).powf(1.0 / attack_frames);
        let release_mul = closed.powf(1.0 / release_frames);

        Self {
            room: RoomFloor::new(sample_rate),
            attack_mul,
            release_mul,
            gain: closed,
            is_open: false,
        }
    }

    /// Current linear gate gain in `[GATE_CLOSED_GAIN, 1.0]`.
    #[inline]
    pub fn gain(&self) -> f32 {
        self.gain as f32
    }

    /// Whether the gate detector currently wants the gate open.
    #[inline]
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Current tracked room floor (linear RMS).
    #[inline]
    pub fn room_floor(&self) -> f32 {
        self.room.floor() as f32
    }

    /// Advances the gate by one sample on the cleaned (post-HPF) signal and returns the gated sample.
    #[inline]
    pub fn process_sample(&mut self, x: f32, voiced: bool) -> f32 {
        let x64 = x as f64;
        let fast_level = self.room.process(x64, voiced);
        let floor = self.room.floor();

        let open_thresh = (floor * OPEN_RATIO).max(MIN_OPEN_THRESH);
        let close_thresh = (floor * CLOSE_RATIO).max(MIN_CLOSE_THRESH);

        self.is_open = if voiced {
            true
        } else if self.is_open {
            fast_level >= close_thresh
        } else {
            fast_level >= open_thresh
        };

        if self.is_open {
            self.gain = (self.gain * self.attack_mul).min(1.0);
        } else {
            self.gain = (self.gain * self.release_mul).max(GATE_CLOSED_GAIN as f64);
        }

        (x64 * self.gain) as f32
    }
}

/// Target level of a singing voice after the leveler: −18 dBFS RMS, a few dB under the songs, which
/// all play at [`crate::loudness::MUSIC_TARGET_LUFS`] (−14 LUFS). Tuned as −15 dBFS against songs at
/// −11 LUFS, and moved with the songs when they were normalized, so the singers keep their balance.
pub const LEVELER_TARGET_RMS: f64 = 0.125_89;
/// Most the leveler boosts a quiet singer: +14 dB.
pub const LEVELER_MAX_GAIN: f64 = 5.0;
/// Most it turns a loud singer down: −6 dB.
pub const LEVELER_MIN_GAIN: f64 = 0.5;
/// Level follower while singing, time constant in seconds (about a word).
const LEVELER_ENV_SECS: f64 = 0.15;
/// Gain moves down quickly (a loud note) and up slowly (a quiet passage), time constants in seconds.
const LEVELER_DOWN_SECS: f64 = 0.05;
const LEVELER_UP_SECS: f64 = 1.0;
/// Between phrases the gain eases back to 1.0, so a pause (or a howl that is not sung) never sits
/// on a big boost.
const LEVELER_REST_SECS: f64 = 3.0;
/// A sung level below this (−60 dBFS) is not used to raise the gain.
const LEVELER_MIN_LEVEL: f64 = 0.001;

/// Slow automatic gain on a mic's voice send: brings a quiet or uneven singer to a similar level.
/// It follows the level only while the singer is singing (`voiced`), holds the level between
/// phrases and eases back to unity, so noise and feedback are never boosted. Never allocates.
#[derive(Debug, Clone)]
pub struct VoiceLeveler {
    env_sq: f64,
    gain: f64,
    env_a: f64,
    down_a: f64,
    up_a: f64,
    rest_a: f64,
}

impl VoiceLeveler {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate as f64).max(1.0);
        let a = |secs: f64| 1.0 - (-1.0 / (secs * sr)).exp();
        Self {
            env_sq: 0.0,
            gain: 1.0,
            env_a: a(LEVELER_ENV_SECS),
            down_a: a(LEVELER_DOWN_SECS),
            up_a: a(LEVELER_UP_SECS),
            rest_a: a(LEVELER_REST_SECS),
        }
    }

    /// Current linear gain.
    #[inline]
    pub fn gain(&self) -> f32 {
        self.gain as f32
    }

    /// Levels one sample. `voiced` says the singer is singing now.
    #[inline]
    pub fn process_sample(&mut self, x: f32, voiced: bool) -> f32 {
        let xf = x as f64;
        if voiced {
            // The level the listener hears: the input at the current gain.
            self.env_sq += self.env_a * (xf * xf - self.env_sq);
            let level = self.env_sq.sqrt();
            if level > LEVELER_MIN_LEVEL {
                let want = (LEVELER_TARGET_RMS / level).clamp(LEVELER_MIN_GAIN, LEVELER_MAX_GAIN);
                let a = if want < self.gain {
                    self.down_a
                } else {
                    self.up_a
                };
                self.gain += a * (want - self.gain);
            }
        } else {
            self.gain += self.rest_a * (1.0 - self.gain);
        }
        (xf * self.gain) as f32
    }
}

/// Per-mic voice send stage: 100 Hz high-pass followed by `VoiceGate`. There
/// is no howl detection: it was removed 2026-11-20 because it fired on real singing.
#[derive(Debug, Clone)]
pub struct VoiceProtect {
    high_pass: Biquad,
    gate: VoiceGate,
    leveler: VoiceLeveler,
}

impl VoiceProtect {
    pub fn new(sample_rate: u32) -> Self {
        Self::with_mic(sample_rate, 1)
    }

    pub fn with_mic(sample_rate: u32, _mic_number: u32) -> Self {
        Self {
            high_pass: Biquad::high_pass(
                sample_rate as f32,
                VOICE_HIGH_PASS_HZ,
                std::f32::consts::FRAC_1_SQRT_2,
            ),
            gate: VoiceGate::new(sample_rate),
            leveler: VoiceLeveler::new(sample_rate),
        }
    }

    /// Current leveler gain (1.0 when it does nothing).
    #[inline]
    pub fn leveler_gain(&self) -> f32 {
        self.leveler.gain()
    }

    /// The voice send's full stage: high-pass, gate, then the leveler. Never allocates.
    #[inline]
    pub fn process_voice(&mut self, x: f32, voiced: bool) -> f32 {
        let gated = self.process_sample(x, voiced);
        self.leveler.process_sample(gated, voiced)
    }

    /// Current linear gate gain.
    #[inline]
    pub fn gate_gain(&self) -> f32 {
        self.gate.gain()
    }

    /// Processes a single mono sample through the high-pass and the gate. Never allocates.
    #[inline]
    pub fn process_sample(&mut self, x: f32, voiced: bool) -> f32 {
        let hp = self.high_pass.process(x);
        self.gate.process_sample(hp, voiced)
    }
}

#[cfg(test)]
mod leveler_tests {
    use super::*;

    const SR: u32 = 48_000;

    fn sine(i: usize, amp: f32) -> f32 {
        (i as f64 * 220.0 * std::f64::consts::TAU / SR as f64).sin() as f32 * amp
    }

    fn rms_of(l: &mut VoiceLeveler, amp: f32, voiced: bool, secs: usize) -> f32 {
        let n = SR as usize * secs;
        let mut sq = 0.0f64;
        let tail = SR as usize / 2;
        for i in 0..n {
            let y = l.process_sample(sine(i, amp), voiced) as f64;
            if i >= n - tail {
                sq += y * y;
            }
        }
        (sq / tail as f64).sqrt() as f32
    }

    fn db(a: f32, b: f32) -> f32 {
        20.0 * (a / b).log10()
    }

    #[test]
    fn a_quiet_singer_comes_up_to_the_target() {
        let mut l = VoiceLeveler::new(SR);
        // 0.08 peak is 0.057 RMS, about -25 dBFS: needs +10 dB.
        let out = rms_of(&mut l, 0.08, true, 8);
        let err = db(out, LEVELER_TARGET_RMS as f32);
        assert!(
            err.abs() < 1.5,
            "quiet singer ends {err:+.1} dB from the target"
        );
    }

    #[test]
    fn a_very_quiet_singer_is_boosted_at_most_14_db() {
        let mut l = VoiceLeveler::new(SR);
        rms_of(&mut l, 0.01, true, 10);
        assert!(
            l.gain() as f64 <= LEVELER_MAX_GAIN + 1e-6,
            "gain {}",
            l.gain()
        );
    }

    #[test]
    fn a_loud_singer_is_turned_down_but_not_below_6_db() {
        let mut l = VoiceLeveler::new(SR);
        rms_of(&mut l, 0.9, true, 5);
        assert!(
            (l.gain() as f64 - LEVELER_MIN_GAIN).abs() < 0.02,
            "gain {}",
            l.gain()
        );
    }

    #[test]
    fn nothing_is_boosted_when_nobody_sings() {
        let mut l = VoiceLeveler::new(SR);
        rms_of(&mut l, 0.08, true, 8);
        assert!(l.gain() > 1.5);
        // A pause, and a steady tone that is not sung (feedback, noise): the gain eases back to unity.
        rms_of(&mut l, 0.08, false, 15);
        assert!(
            (l.gain() - 1.0).abs() < 0.05,
            "gain {} after 15 s of not singing",
            l.gain()
        );
    }

    #[test]
    fn the_gain_moves_without_steps() {
        let mut l = VoiceLeveler::new(SR);
        let mut prev = l.gain();
        let mut worst = 0.0f32;
        for i in 0..SR as usize * 4 {
            l.process_sample(sine(i, if i < SR as usize * 2 { 0.05 } else { 0.8 }), true);
            worst = worst.max((l.gain() - prev).abs());
            prev = l.gain();
        }
        // The fastest it can move is the 50 ms downward slew over the whole range: about 2e-3 a sample.
        assert!(worst < 5e-3, "gain stepped by {worst} in one sample");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn sine_sample(i: usize, freq: f32, amp: f32) -> f32 {
        (i as f64 * freq as f64 * std::f64::consts::TAU / SR as f64).sin() as f32 * amp
    }

    fn ms_to_samples(ms: f32) -> usize {
        ((ms / 1000.0) * SR as f32).round() as usize
    }

    #[test]
    fn voice_protect_high_pass_is_minus_3_db_at_100_hz() {
        // Hold the gate open via voiced=true so only the high-pass response is measured.
        let measure_db = |freq: f32| -> f32 {
            let mut protect = VoiceProtect::new(SR);
            let total = SR as usize; // 1 s
            let settle = total / 2;
            let mut in_sq = 0.0f64;
            let mut out_sq = 0.0f64;
            for i in 0..total {
                let s = sine_sample(i, freq, 0.25);
                let y = protect.process_sample(s, true);
                if i >= settle {
                    in_sq += (s as f64) * (s as f64);
                    out_sq += (y as f64) * (y as f64);
                }
            }
            (20.0 * (out_sq / in_sq).sqrt().log10()) as f32
        };

        let at_95 = measure_db(95.0);
        let at_100 = measure_db(100.0);
        let at_105 = measure_db(105.0);
        let at_440 = measure_db(440.0);

        assert!(
            (at_100 - -3.01).abs() < 0.2,
            "high-pass at 100 Hz was {at_100:.2} dB, expected -3.01 dB"
        );
        assert!(
            at_95 < -3.0,
            "95 Hz should be below -3 dB, got {at_95:.2} dB"
        );
        assert!(
            at_105 > -3.0,
            "105 Hz should be above -3 dB, got {at_105:.2} dB"
        );
        assert!(
            at_440.abs() < 0.3,
            "440 Hz passband should be ~0 dB, got {at_440:.2} dB"
        );
    }

    #[test]
    fn gate_drops_closed_mic_by_10_db_with_5_ms_attack_and_300_ms_release() {
        let mut gate = VoiceGate::new(SR);

        // 1. Closed mic on low room noise: attenuation is -10 dB.
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        for i in 0..ms_to_samples(100.0) {
            let s = sine_sample(i, 440.0, 0.001);
            let y = gate.process_sample(s, false);
            in_sq += (s as f64) * (s as f64);
            out_sq += (y as f64) * (y as f64);
        }
        let closed_db = 20.0 * (out_sq / in_sq).sqrt().log10();
        assert!(
            (closed_db - -10.0).abs() < 0.2,
            "closed gate attenuation was {closed_db:.2} dB, expected -10 dB"
        );

        // 2. Attack: signal jumps to singing level (0.25). Gate opens from -10 dB to 0 dB in 5 ms.
        let mut trigger_sample = None;
        let mut full_open_sample = None;
        for i in 0..ms_to_samples(30.0) {
            let s = sine_sample(i, 440.0, 0.25);
            let _ = gate.process_sample(s, false);
            if trigger_sample.is_none() && gate.is_open() {
                trigger_sample = Some(i);
            }
            if full_open_sample.is_none() && gate.gain() >= 0.999 {
                full_open_sample = Some(i);
                break;
            }
        }
        let trig = trigger_sample.expect("gate must trigger open on singing signal");
        let open = full_open_sample.expect("gate must reach full open gain");
        let attack_ms = (open - trig) as f32 / SR as f32 * 1000.0;
        assert!(
            (attack_ms - 5.0).abs() <= 0.5,
            "gate attack took {attack_ms:.2} ms (expected 5 ms)"
        );

        // 3. Release: signal drops to silence. Gate closes from 0 dB to -10 dB over 300 ms.
        let mut release_start = None;
        let mut full_closed = None;
        for i in 0..ms_to_samples(600.0) {
            let _ = gate.process_sample(0.0, false);
            if release_start.is_none() && !gate.is_open() {
                release_start = Some(i);
            }
            if release_start.is_some()
                && full_closed.is_none()
                && gate.gain() <= GATE_CLOSED_GAIN + 1e-4
            {
                full_closed = Some(i);
                break;
            }
        }
        let rel_start = release_start.expect("gate must start releasing on silence");
        let rel_end = full_closed.expect("gate must reach -10 dB closed gain");
        let release_ms = (rel_end - rel_start) as f32 / SR as f32 * 1000.0;
        assert!(
            (release_ms - 300.0).abs() <= 1.0,
            "gate release took {release_ms:.2} ms (expected 300 ms)"
        );
    }

    #[test]
    fn gate_stays_open_through_sung_phrase_with_short_consonant_gaps() {
        let mut protect = VoiceProtect::new(SR);

        // Warm up into an open sung syllable (300 ms at 330 Hz, voiced)
        for i in 0..ms_to_samples(300.0) {
            protect.process_sample(sine_sample(i, 330.0, 0.25), true);
        }
        assert!(
            protect.gate_gain() >= 0.99,
            "gate should be open during first syllable"
        );

        // Three syllables separated by 40 ms unvoiced consonant gaps (quiet silence/plosive closure)
        let mut min_gain_during_phrase = 1.0f32;
        for _ in 0..3 {
            // 40 ms consonant gap (unvoiced, silent closure)
            for _ in 0..ms_to_samples(40.0) {
                protect.process_sample(0.0, false);
                min_gain_during_phrase = min_gain_during_phrase.min(protect.gate_gain());
            }
            // 200 ms voiced vowel
            for i in 0..ms_to_samples(200.0) {
                protect.process_sample(sine_sample(i, 330.0, 0.25), true);
                min_gain_during_phrase = min_gain_during_phrase.min(protect.gate_gain());
            }
        }

        // Gate must stay well above closed (-10 dB); over a 40 ms gap of a 300 ms release it stays > -2 dB.
        let min_db = 20.0 * min_gain_during_phrase.log10();
        assert!(
            min_gain_during_phrase > 0.79,
            "gate closed too far during 40 ms consonant gaps: min gain {min_gain_during_phrase:.3} ({min_db:.1} dB)"
        );

        // After the phrase ends (400 ms of silence), the gate closes cleanly to -10 dB.
        for _ in 0..ms_to_samples(400.0) {
            protect.process_sample(0.0, false);
        }
        assert!(
            (protect.gate_gain() - GATE_CLOSED_GAIN).abs() < 1e-3,
            "gate did not close after phrase ended: gain {}",
            protect.gate_gain()
        );
    }

    #[test]
    fn gate_is_held_open_while_voiced() {
        let mut gate = VoiceGate::new(SR);
        // Even a very quiet signal stays open while pitch detection reports voiced=true
        for i in 0..ms_to_samples(30.0) {
            gate.process_sample(sine_sample(i, 220.0, 0.002), true);
        }
        assert!(gate.is_open(), "voiced flag must hold gate open");
        assert!(
            gate.gain() >= 0.99,
            "gain should reach unity while voiced, got {}",
            gate.gain()
        );
    }
}
