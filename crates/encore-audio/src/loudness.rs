//! Song loudness: ITU-R BS.1770-4 / EBU R128 integrated loudness and true peak, measured once per
//! song, and the gain that brings a song to [`MUSIC_TARGET_LUFS`].
//!
//! Masters differ by 10 dB and more (an old recording at -18 LUFS, a modern one at -8), so a fixed
//! trim leaves the party turning the volume up for one song and down for the next. Each song is
//! measured in the background and plays at the same loudness: louder songs are turned down, quieter
//! ones up as far as their true peak allows, so the limiter is asked for at most about 1 dB.

use std::path::Path;

use anyhow::Result;

/// Loudness every song plays at, before the music volume. -14 LUFS is a streaming service's
/// normal setting: loud enough for a party once the speakers are set up, with room above it so a
/// quiet master can be brought up without being squashed by the limiter.
pub const MUSIC_TARGET_LUFS: f64 = -14.0;

/// How far above 0 dBTP a boosted song's true peak may go. The limiter's ceiling is -1 dBFS, so
/// it then works by at most about 1 dB on the loudest peaks of a song that was turned up.
pub const MAX_BOOSTED_TRUE_PEAK_DBTP: f64 = 0.0;

/// Most a song is ever turned up. Guards against a near-silent or broken file.
pub const MAX_BOOST_DB: f64 = 12.0;

/// Most a song is ever turned down.
pub const MAX_CUT_DB: f64 = 24.0;

/// Gain for a song that has not been measured yet: a typical modern master (about -9.5 LUFS) at
/// the target. Old, quieter recordings play a few dB under the target until they are measured.
pub const UNMEASURED_SONG_GAIN: f32 = 0.6; // -4.4 dB

/// What a song measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Integrated loudness in LUFS (gated, BS.1770-4). `None` for a file too short or too quiet
    /// to measure (nothing above the -70 LUFS absolute gate).
    pub integrated_lufs: Option<f64>,
    /// True peak (4x oversampled) in dBTP. `-inf` for digital silence.
    pub true_peak_dbtp: f64,
}

impl Loudness {
    /// The linear gain that plays this song at [`MUSIC_TARGET_LUFS`].
    pub fn song_gain(&self) -> f32 {
        song_gain_db(self.integrated_lufs, self.true_peak_dbtp)
            .map(|db| 10f64.powf(db / 20.0) as f32)
            .unwrap_or(UNMEASURED_SONG_GAIN)
    }
}

/// The gain in dB for a song with this loudness and true peak, `None` when it has no loudness.
///
/// A loud song is turned down to the target. A quiet song is turned up to the target, but only
/// until its true peak reaches [`MAX_BOOSTED_TRUE_PEAK_DBTP`]: a quiet song with loud peaks (an old
/// recording with a lot of dynamics) may stay a little under the target rather than be limited.
pub fn song_gain_db(integrated_lufs: Option<f64>, true_peak_dbtp: f64) -> Option<f64> {
    let lufs = integrated_lufs.filter(|l| l.is_finite())?;
    let want = MUSIC_TARGET_LUFS - lufs;
    let db = if want > 0.0 {
        let room = if true_peak_dbtp.is_finite() {
            (MAX_BOOSTED_TRUE_PEAK_DBTP - true_peak_dbtp).max(0.0)
        } else {
            0.0
        };
        want.min(room).min(MAX_BOOST_DB)
    } else {
        want.max(-MAX_CUT_DB)
    };
    Some(db)
}

/// Decodes a file and measures it. Takes a second or two for a song, so run it off the main
/// thread.
pub fn measure_file<P: AsRef<Path>>(path: P) -> Result<Loudness> {
    let (sample_rate, samples) = crate::playback::decode_all_interleaved(path)?;
    Ok(measure_interleaved(&samples, sample_rate))
}

/// Measures interleaved stereo samples (the way the engine plays them: a mono file is on both
/// channels).
pub fn measure_interleaved(samples: &[f32], sample_rate: u32) -> Loudness {
    Loudness {
        integrated_lufs: integrated_loudness(samples, sample_rate),
        true_peak_dbtp: true_peak_dbtp(samples),
    }
}

/// A biquad in direct form I, in f64 so a whole song's sum stays exact.
#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// The two K-weighting stages of BS.1770 (a high shelf for the head, then a high pass), designed
/// for any sample rate. At 48 kHz these are the coefficients the standard lists.
fn k_weighting(sample_rate: u32) -> (Biquad, Biquad) {
    let fs = sample_rate as f64;

    let f0 = 1_681.974_450_955_533;
    let g = 3.999_843_853_973_347;
    let q = 0.707_175_236_955_419_6;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad::new(
        (vh + vb * k / q + k * k) / a0,
        2.0 * (k * k - vh) / a0,
        (vh - vb * k / q + k * k) / a0,
        2.0 * (k * k - 1.0) / a0,
        (1.0 - k / q + k * k) / a0,
    );

    let f0 = 38.135_470_876_024_44;
    let q = 0.500_327_037_323_877_3;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let high_pass = Biquad::new(
        1.0,
        -2.0,
        1.0,
        2.0 * (k * k - 1.0) / a0,
        (1.0 - k / q + k * k) / a0,
    );

    (shelf, high_pass)
}

const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const RELATIVE_GATE_LU: f64 = -10.0;

#[inline]
fn block_lufs(mean_square: f64) -> f64 {
    -0.691 + 10.0 * mean_square.log10()
}

/// Gated integrated loudness of interleaved stereo (BS.1770-4): 400 ms blocks every 100 ms, an
/// absolute gate at -70 LUFS and a relative gate 10 LU under the loudness of the blocks above it.
pub fn integrated_loudness(samples: &[f32], sample_rate: u32) -> Option<f64> {
    if sample_rate == 0 {
        return None;
    }
    let step = (sample_rate as usize / 10).max(1); // 100 ms
    let frames = samples.len() / 2;

    let (mut shelf_l, mut hp_l) = k_weighting(sample_rate);
    let (mut shelf_r, mut hp_r) = (shelf_l, hp_l);

    // Sum of squares of the K-weighted signal (both channels, weight 1.0) per 100 ms step.
    let mut steps: Vec<f64> = Vec::with_capacity(frames / step + 1);
    let mut acc = 0.0f64;
    for (i, frame) in samples.as_chunks::<2>().0.iter().enumerate() {
        let l = hp_l.process(shelf_l.process(frame[0] as f64));
        let r = hp_r.process(shelf_r.process(frame[1] as f64));
        acc += l * l + r * r;
        if (i + 1) % step == 0 {
            steps.push(acc);
            acc = 0.0;
        }
    }

    let block_frames = (step * 4) as f64;
    let blocks: Vec<f64> = steps
        .windows(4)
        .map(|w| w.iter().sum::<f64>() / block_frames)
        .filter(|&z| z > 0.0 && block_lufs(z) > ABSOLUTE_GATE_LUFS)
        .collect();
    if blocks.is_empty() {
        return None;
    }

    let ungated = blocks.iter().sum::<f64>() / blocks.len() as f64;
    let relative_gate = block_lufs(ungated) + RELATIVE_GATE_LU;
    let gated: Vec<f64> = blocks
        .into_iter()
        .filter(|&z| block_lufs(z) > relative_gate)
        .collect();
    if gated.is_empty() {
        return None;
    }
    Some(block_lufs(gated.iter().sum::<f64>() / gated.len() as f64))
}

/// Taps per phase of the 4x oversampling filter.
const TP_TAPS: usize = 12;
const TP_PHASES: usize = 4;

/// Windowed-sinc interpolation filters for the three in-between points of 4x oversampling.
fn true_peak_filters() -> [[f64; TP_TAPS]; TP_PHASES - 1] {
    let mut filters = [[0.0f64; TP_TAPS]; TP_PHASES - 1];
    let half = TP_TAPS as f64 / 2.0;
    for (p, filter) in filters.iter_mut().enumerate() {
        let frac = (p + 1) as f64 / TP_PHASES as f64;
        let mut sum = 0.0;
        for (t, tap) in filter.iter_mut().enumerate() {
            // Tap t weighs input sample n - (TP_TAPS/2 - 1) + t for a point at n + frac.
            let x = (t as f64 - (half - 1.0)) - frac;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
            };
            // Hann window over the filter span.
            let w = 0.5 + 0.5 * (std::f64::consts::PI * x / half).cos();
            *tap = sinc * w;
            sum += *tap;
        }
        for tap in filter.iter_mut() {
            *tap /= sum;
        }
    }
    filters
}

/// True peak of interleaved stereo in dBTP: the highest sample of the signal oversampled 4x, which
/// catches the overs a DAC makes between samples.
pub fn true_peak_dbtp(samples: &[f32]) -> f64 {
    let filters = true_peak_filters();
    let frames = samples.len() / 2;
    let mut peak = 0.0f64;
    for ch in 0..2 {
        let at = |i: isize| -> f64 {
            if i < 0 || i as usize >= frames {
                0.0
            } else {
                samples[i as usize * 2 + ch] as f64
            }
        };
        let offset = TP_TAPS as isize / 2 - 1;
        for n in 0..frames {
            let s = samples[n * 2 + ch] as f64;
            peak = peak.max(s.abs());
            let base = n as isize - offset;
            for filter in &filters {
                let mut y = 0.0;
                for (t, c) in filter.iter().enumerate() {
                    y += c * at(base + t as isize);
                }
                peak = peak.max(y.abs());
            }
        }
    }
    if peak > 0.0 {
        20.0 * peak.log10()
    } else {
        f64::NEG_INFINITY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f64, amp: f64, sample_rate: u32, secs: f64) -> Vec<f32> {
        let n = (sample_rate as f64 * secs) as usize;
        let mut out = Vec::with_capacity(n * 2);
        for i in 0..n {
            let s = (amp
                * (2.0 * std::f64::consts::PI * freq * i as f64 / sample_rate as f64).sin())
                as f32;
            out.push(s);
            out.push(s);
        }
        out
    }

    fn dbfs(amp: f64) -> f64 {
        20.0 * amp.log10()
    }

    // EBU Tech 3341 case 1: a 1 kHz sine at -23 dBFS on both channels reads -23 LUFS (the second
    // channel's +3.01 dB and the sine's RMS, -3.01 dB under its peak, cancel out).
    #[test]
    fn a_stereo_sine_at_minus_23_dbfs_reads_minus_23_lufs() {
        for &sr in &[44_100u32, 48_000] {
            let amp = 10f64.powf(-23.0 / 20.0);
            let l = integrated_loudness(&sine(1000.0, amp, sr, 20.0), sr).unwrap();
            assert!((l - -23.0).abs() < 0.1, "{sr} Hz: {l:.2} LUFS");
        }
    }

    #[test]
    fn gating_ignores_silence() {
        let sr = 48_000;
        let amp = 10f64.powf(-20.0 / 20.0);
        let mut s = sine(1000.0, amp, sr, 10.0);
        let tone = integrated_loudness(&s, sr).unwrap();
        s.extend(std::iter::repeat_n(0.0, sr as usize * 2 * 30));
        let with_silence = integrated_loudness(&s, sr).unwrap();
        assert!((tone - with_silence).abs() < 0.1);
    }

    #[test]
    fn silence_has_no_loudness() {
        let s = vec![0.0f32; 48_000 * 2 * 5];
        assert_eq!(integrated_loudness(&s, 48_000), None);
        assert_eq!(true_peak_dbtp(&s), f64::NEG_INFINITY);
    }

    #[test]
    fn true_peak_finds_the_peak_between_samples() {
        // A sine at fs/4 with a 45° phase: every sample sits at 0.707 of the real peak.
        let sr = 48_000u32;
        let n = sr as usize;
        let mut s = Vec::with_capacity(n * 2);
        for i in 0..n {
            let v = (0.5
                * (std::f64::consts::FRAC_PI_2 * i as f64 + std::f64::consts::FRAC_PI_4).sin())
                as f32;
            s.push(v);
            s.push(v);
        }
        let sample_peak = s.iter().fold(0.0f32, |m, v| m.max(v.abs())) as f64;
        assert!((dbfs(sample_peak) - dbfs(0.5 * std::f64::consts::FRAC_1_SQRT_2)).abs() < 0.05);
        let tp = true_peak_dbtp(&s);
        assert!((tp - dbfs(0.5)).abs() < 0.3, "true peak {tp:.2} dBTP");
    }

    #[test]
    fn loud_songs_are_turned_down_to_the_target() {
        let db = song_gain_db(Some(-8.0), 1.5).unwrap();
        assert!((db - -6.0).abs() < 1e-9);
    }

    #[test]
    fn quiet_songs_are_turned_up_as_far_as_their_peak_allows() {
        // Room to the target: full boost.
        assert!((song_gain_db(Some(-18.0), -6.0).unwrap() - 4.0).abs() < 1e-9);
        // Peaks at -1.5 dBTP: only 1.5 dB of the 4 dB.
        assert!((song_gain_db(Some(-18.0), -1.5).unwrap() - 1.5).abs() < 1e-9);
        // Peaks over 0 dBTP: not turned up at all, never down.
        assert_eq!(song_gain_db(Some(-18.0), 0.5).unwrap(), 0.0);
    }

    #[test]
    fn extremes_are_clamped() {
        assert_eq!(song_gain_db(Some(-60.0), -50.0).unwrap(), MAX_BOOST_DB);
        assert_eq!(song_gain_db(Some(20.0), 20.0).unwrap(), -MAX_CUT_DB);
        assert_eq!(song_gain_db(None, -3.0), None);
    }

    #[test]
    fn a_measured_song_lands_on_the_target() {
        let sr = 44_100;
        let amp = 10f64.powf(-8.0 / 20.0);
        let song = sine(440.0, amp, sr, 10.0);
        let m = measure_interleaved(&song, sr);
        let g = m.song_gain() as f64;
        let played: Vec<f32> = song.iter().map(|&s| (s as f64 * g) as f32).collect();
        let l = integrated_loudness(&played, sr).unwrap();
        assert!((l - MUSIC_TARGET_LUFS).abs() < 0.1, "{l:.2} LUFS");
    }
}
