//! Debug-only simulated room for fake microphones.
//!
//! A fake mic hears the engine's own output (the song) through a room impulse response, a coupling
//! gain and a delay, and that is mixed into its voice file. This lets feedback, bleed and guide-vocal
//! scoring be reproduced headless. Configured by `ENCORE_SIM_ROOM_COUPLING_DB`,
//! `ENCORE_SIM_ROOM_DELAY_MS` and `ENCORE_SIM_ROOM_IR` (optional WAV path; default a synthetic
//! 150 ms decaying room). Compiled only in debug builds and tests.

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Samples handled per FFT block. Fake mic chunks are split into pieces no larger than this.
pub const BLOCK: usize = 512;

/// Coupling at or below this level means no room: the fake mic is then exactly as without a room.
pub const SILENT_COUPLING_DB: f32 = -100.0;

const SONG_RING_LEN: usize = 1 << 17;

/// Latest mono samples of the engine's master output, filled by the engine's render path.
struct SongRing {
    buf: [f32; SONG_RING_LEN],
    write: usize,
    count: usize,
}

static SONG_RING: parking_lot::Mutex<SongRing> = parking_lot::Mutex::new(SongRing {
    buf: [0.0; SONG_RING_LEN],
    write: 0,
    count: 0,
});

/// Called from the engine's render path with interleaved stereo output. Never waits for the lock:
/// if a reader holds it, this buffer is skipped.
pub fn push_song_output(interleaved: &[f32], channels: usize) {
    let Some(mut ring) = SONG_RING.try_lock() else { return };
    let channels = channels.max(1);
    for frame in interleaved.chunks_exact(channels) {
        let mono = frame.iter().sum::<f32>() / channels as f32;
        let w = ring.write;
        ring.buf[w] = mono;
        ring.write = (w + 1) % SONG_RING_LEN;
        ring.count = (ring.count + 1).min(SONG_RING_LEN);
    }
}

/// Fills `out` with the most recent song samples, oldest first. Zeros where none are known yet,
/// and zeros if the ring is busy.
pub fn pull_latest_song(out: &mut [f32]) {
    let Some(ring) = SONG_RING.try_lock() else {
        out.fill(0.0);
        return;
    };
    let k = out.len().min(SONG_RING_LEN);
    let available = ring.count.min(k);
    let lead = out.len() - available;
    out[..lead].fill(0.0);
    let start = (ring.write + SONG_RING_LEN - available) % SONG_RING_LEN;
    for i in 0..available {
        out[lead + i] = ring.buf[(start + i) % SONG_RING_LEN];
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomConfig {
    pub coupling_db: f32,
    pub delay_ms: f32,
    pub ir_path: Option<String>,
}

impl RoomConfig {
    /// Reads the room from the environment. None when no room is configured or it is silent.
    pub fn from_env() -> Option<Self> {
        Self::from_settings(
            std::env::var("ENCORE_SIM_ROOM_COUPLING_DB").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_DELAY_MS").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_IR").ok().as_deref(),
        )
    }

    /// Builds the room from raw settings (as the environment gives them). None when all are unset,
    /// or when the coupling is at or below `SILENT_COUPLING_DB`.
    pub fn from_settings(coupling: Option<&str>, delay: Option<&str>, ir: Option<&str>) -> Option<Self> {
        let ir = ir.filter(|s| !s.is_empty());
        if coupling.is_none() && delay.is_none() && ir.is_none() {
            return None;
        }
        let coupling_db: f32 = coupling.and_then(|s| s.parse().ok()).unwrap_or(-20.0);
        let delay_ms: f32 = delay.and_then(|s| s.parse().ok()).unwrap_or(40.0);
        if coupling_db <= SILENT_COUPLING_DB {
            return None;
        }
        Some(Self {
            coupling_db,
            delay_ms: delay_ms.max(0.0),
            ir_path: ir.map(str::to_string),
        })
    }
}

/// Synthetic 150 ms decaying room: a direct tap of 1.0 at 0 and smaller decaying reflections.
pub fn synthetic_ir(sample_rate: u32) -> Vec<f32> {
    let len = (0.150 * sample_rate as f32).round() as usize;
    let mut seed: u32 = 0x1234_5678;
    let mut ir = vec![0.0f32; len.max(1)];
    for (n, tap) in ir.iter_mut().enumerate().skip(1) {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
        let t = n as f32 / len as f32;
        *tap = 0.3 * noise * (-6.9 * t).exp();
    }
    ir[0] = 1.0;
    ir
}

/// Loads a WAV impulse response as mono at `sample_rate`.
pub fn load_ir(path: &str, sample_rate: u32) -> anyhow::Result<Vec<f32>> {
    let (samples, sr, channels) = crate::input::read_audio_file(path)?;
    let ch = channels.max(1);
    let mono: Vec<f32> = samples.chunks_exact(ch).map(|f| f[0]).collect();
    let mono = if sr == sample_rate {
        mono
    } else {
        // resample_linear works on interleaved stereo frames, so feed it as stereo pairs.
        let stereo: Vec<f32> = mono.iter().flat_map(|&s| [s, s]).collect();
        crate::engine::resample_linear(&stereo, sr, sample_rate)
            .chunks_exact(2)
            .map(|f| f[0])
            .collect()
    };
    if mono.is_empty() {
        anyhow::bail!("impulse response {path} contains no samples");
    }
    Ok(mono)
}

/// Overlap-save FFT convolution with a fixed impulse response, followed by a delay line and a gain.
pub struct SimRoom {
    gain: f32,
    delay: Vec<f32>,
    delay_pos: usize,
    fft_len: usize,
    hist_len: usize,
    hist: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    work: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    conv_out: [f32; BLOCK],
}

impl SimRoom {
    /// Builds the room for a fake mic at `sample_rate`. Allocates here, never while processing.
    pub fn new(config: &RoomConfig, sample_rate: u32) -> anyhow::Result<Self> {
        let ir = match &config.ir_path {
            Some(path) => load_ir(path, sample_rate)?,
            None => synthetic_ir(sample_rate),
        };
        let fft_len = (BLOCK + ir.len() - 1).next_power_of_two();
        let hist_len = fft_len - BLOCK;
        let mut planner = FftPlanner::<f32>::new();
        let fwd = planner.plan_fft_forward(fft_len);
        let inv = planner.plan_fft_inverse(fft_len);
        let scratch_len = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());

        let mut spectrum = vec![Complex::new(0.0f32, 0.0); fft_len];
        for (s, &h) in spectrum.iter_mut().zip(ir.iter()) {
            *s = Complex::new(h, 0.0);
        }
        let mut scratch = vec![Complex::new(0.0f32, 0.0); scratch_len];
        fwd.process_with_scratch(&mut spectrum, &mut scratch);

        let delay_len = (config.delay_ms as f64 * sample_rate as f64 / 1000.0).round() as usize;
        Ok(Self {
            gain: 10f32.powf(config.coupling_db / 20.0),
            delay: vec![0.0; delay_len],
            delay_pos: 0,
            fft_len,
            hist_len,
            hist: vec![0.0; hist_len],
            spectrum,
            work: vec![Complex::new(0.0, 0.0); fft_len],
            scratch,
            fwd,
            inv,
            conv_out: [0.0; BLOCK],
        })
    }

    /// Builds the room from the environment for a fake mic at `sample_rate`, if one is configured.
    pub fn from_env(sample_rate: u32) -> Option<Self> {
        let config = RoomConfig::from_env()?;
        match Self::new(&config, sample_rate) {
            Ok(room) => Some(room),
            Err(e) => {
                tracing::warn!("Simulated room disabled: {e}");
                None
            }
        }
    }

    /// Adds the room's response to the song to `voice`, in place. `song` and `voice` have the same length.
    /// Does not allocate.
    pub fn mix(&mut self, song: &[f32], voice: &mut [f32]) {
        let n = song.len().min(voice.len());
        let mut done = 0;
        while done < n {
            let b = (n - done).min(BLOCK);
            self.convolve_block(&song[done..done + b]);
            for i in 0..b {
                let delayed = self.delay_sample(self.conv_out[i]);
                voice[done + i] += self.gain * delayed;
            }
            done += b;
        }
    }

    fn delay_sample(&mut self, x: f32) -> f32 {
        if self.delay.is_empty() {
            return x;
        }
        let out = self.delay[self.delay_pos];
        self.delay[self.delay_pos] = x;
        self.delay_pos = (self.delay_pos + 1) % self.delay.len();
        out
    }

    fn convolve_block(&mut self, input: &[f32]) {
        let b = input.len();
        let h = self.hist_len;
        for (w, &x) in self.work[..h].iter_mut().zip(self.hist.iter()) {
            *w = Complex::new(x, 0.0);
        }
        for (w, &x) in self.work[h..h + b].iter_mut().zip(input.iter()) {
            *w = Complex::new(x, 0.0);
        }
        for w in self.work[h + b..].iter_mut() {
            *w = Complex::new(0.0, 0.0);
        }
        self.fwd.process_with_scratch(&mut self.work, &mut self.scratch);
        for (w, s) in self.work.iter_mut().zip(self.spectrum.iter()) {
            *w *= *s;
        }
        self.inv.process_with_scratch(&mut self.work, &mut self.scratch);
        let scale = 1.0 / self.fft_len as f32;
        for i in 0..b {
            self.conv_out[i] = self.work[h + i].re * scale;
        }
        // Keep the last hist_len input samples for the next block.
        if b >= h {
            self.hist.copy_from_slice(&input[b - h..]);
        } else {
            self.hist.copy_within(b.., 0);
            self.hist[h - b..].copy_from_slice(input);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_click(config: &RoomConfig, sr: u32, seconds: f32) -> (usize, f32) {
        let mut room = SimRoom::new(config, sr).expect("room");
        let total = (seconds * sr as f32) as usize;
        let mut song = vec![0.0f32; total];
        song[0] = 1.0; // a click at the start of the song
        let mut voice = vec![0.0f32; total];
        for start in (0..total).step_by(BLOCK) {
            let end = (start + BLOCK).min(total);
            room.mix(&song[start..end], &mut voice[start..end]);
        }
        let (idx, peak) = voice
            .iter()
            .enumerate()
            .fold((0, 0.0f32), |acc, (i, &v)| if v.abs() > acc.1 { (i, v.abs()) } else { acc });
        (idx, peak)
    }

    #[test]
    fn click_arrives_at_delay_and_coupling_level() {
        let sr = 48_000;
        for (delay_ms, coupling_db) in [(40.0f32, -6.0f32), (12.5, -20.0), (80.0, 0.0)] {
            let config = RoomConfig { coupling_db, delay_ms, ir_path: None };
            let (idx, peak) = run_click(&config, sr, 0.4);
            let at_ms = idx as f32 * 1000.0 / sr as f32;
            assert!((at_ms - delay_ms).abs() <= 1.0, "click at {at_ms} ms, expected {delay_ms} ms");
            let level_db = 20.0 * peak.log10();
            assert!((level_db - coupling_db).abs() <= 0.5, "level {level_db} dB, expected {coupling_db} dB");
        }
    }

    #[test]
    fn convolution_matches_direct_form() {
        let sr = 48_000;
        let config = RoomConfig { coupling_db: 0.0, delay_ms: 0.0, ir_path: None };
        let mut room = SimRoom::new(&config, sr).expect("room");
        let ir = synthetic_ir(sr);
        let song: Vec<f32> = (0..2000).map(|i| ((i * 37 % 101) as f32 / 50.0) - 1.0).collect();
        let mut voice = vec![0.0f32; song.len()];
        for start in (0..song.len()).step_by(BLOCK) {
            let end = (start + BLOCK).min(song.len());
            room.mix(&song[start..end], &mut voice[start..end]);
        }
        for n in (0..song.len()).step_by(137) {
            let direct: f32 = (0..ir.len().min(n + 1)).map(|k| ir[k] * song[n - k]).sum();
            assert!((direct - voice[n]).abs() < 1e-3, "sample {n}: {} vs {direct}", voice[n]);
        }
    }

    #[test]
    fn silent_coupling_means_no_room() {
        assert!(RoomConfig::from_settings(None, None, None).is_none());
        assert!(RoomConfig::from_settings(Some("-100"), Some("40"), None).is_none());
        assert!(RoomConfig::from_settings(Some("-120"), None, None).is_none());
        let audible = RoomConfig::from_settings(Some("-99.5"), Some("40"), None).expect("audible room");
        assert_eq!(audible.delay_ms, 40.0);
    }
}
