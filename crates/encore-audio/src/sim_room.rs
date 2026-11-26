//! Debug-only simulated room for fake microphones.
//!
//! A fake mic hears the engine's own output (the song) through a room impulse response, a coupling
//! gain and a delay, and that is mixed into its voice file. This lets feedback, bleed and guide-vocal
//! scoring be reproduced headless.
//!
//! The room hears the mix before master gain (music, preview, sfx and calibration, clamped to
//! +-1), so muted runs (master gain 0) still simulate a room. The speakers are not what the mic hears
//! in a muted run, but the room is about the song, not the output level. Configured by `ENCORE_SIM_ROOM_COUPLING_DB`,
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

/// Song samples a reader starts behind the newest, so its first interpolation points exist.
const SONG_READER_CUSHION: usize = 48;

/// Mono copy of the engine's master output, filled by the engine's render path. `written` counts
/// every sample ever pushed, so readers can follow it at their own rate.
struct SongRing {
    buf: [f32; SONG_RING_LEN],
    written: u64,
    rate: u32,
}

/// Set once a room is configured from the environment (a fake mic with a room started). Until then the
/// engine's render path does not write to the ring, so unrelated engine runs cannot disturb it.
static ROOM_TAP_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static SONG_RING: parking_lot::Mutex<SongRing> = parking_lot::Mutex::new(SongRing {
    buf: [0.0; SONG_RING_LEN],
    written: 0,
    rate: 48_000,
});

#[cfg(any(debug_assertions, test))]
thread_local! {
    /// A song ring private to the test thread, so tests cannot see the engine or each other.
    static TEST_RING: std::cell::RefCell<Option<&'static parking_lot::Mutex<SongRing>>> =
        const { std::cell::RefCell::new(None) };
}

/// Gives the calling test its own song ring. Call first in a test that uses the song.
#[cfg(any(debug_assertions, test))]
pub fn use_test_ring() {
    let ring: &'static parking_lot::Mutex<SongRing> =
        Box::leak(Box::new(parking_lot::Mutex::new(SongRing {
            buf: [0.0; SONG_RING_LEN],
            written: 0,
            rate: 48_000,
        })));
    TEST_RING.with(|c| *c.borrow_mut() = Some(ring));
}

/// The ring the calling thread reads and writes: its test ring, or the global one once a room is on.
fn song_ring() -> Option<&'static parking_lot::Mutex<SongRing>> {
    #[cfg(any(debug_assertions, test))]
    if let Some(ring) = TEST_RING.with(|c| *c.borrow()) {
        return Some(ring);
    }
    if ROOM_TAP_ON.load(std::sync::atomic::Ordering::Relaxed) {
        Some(&SONG_RING)
    } else {
        None
    }
}

/// Called from the engine's render path with interleaved output at `rate`. Never waits for the lock:
/// if a reader holds it, this buffer is skipped.
pub fn push_song_output(interleaved: &[f32], channels: usize, rate: u32) {
    let Some(ring_lock) = song_ring() else { return };
    let Some(mut ring) = ring_lock.try_lock() else {
        return;
    };
    ring.rate = rate;
    let channels = channels.max(1);
    for frame in interleaved.chunks_exact(channels) {
        let mono = frame.iter().sum::<f32>() / channels as f32;
        let idx = (ring.written % SONG_RING_LEN as u64) as usize;
        ring.buf[idx] = mono;
        ring.written += 1;
    }
}

/// Reads the song at the mic's sample rate, continuing where it left off, with 4-point Hermite
/// interpolation. It waits (plays zeros) when it catches up with the engine output, and skips ahead
/// if it falls far behind. Does not allocate.
pub struct SongReader {
    /// Absolute index in the song of the next output sample (fractional).
    next: f64,
    /// Song samples per output sample.
    step: f64,
}

impl SongReader {
    /// Starts at the current end of the song, for a mic at `out_rate` with clock drift `drift_ppm`.
    /// Called at setup, not per chunk.
    pub fn new(out_rate: u32, drift_ppm: f64) -> Self {
        // One sample ahead, so the first interpolation point is never before the song starts.
        let (written, rate) = match song_ring() {
            Some(ring_lock) => {
                let ring = ring_lock.lock();
                (ring.written, ring.rate)
            }
            None => (0, 48_000),
        };
        let drift_factor = 1.0 + (drift_ppm * 1e-6);
        Self {
            next: (written as f64 - SONG_READER_CUSHION as f64).max(1.0),
            step: (rate as f64 / out_rate as f64) / drift_factor,
        }
    }

    /// Fills `out` with the next song samples. Never waits for the lock: if the ring is busy, zeros.
    pub fn read(&mut self, out: &mut [f32]) {
        let Some(ring_lock) = song_ring() else {
            out.fill(0.0);
            return;
        };
        let Some(ring) = ring_lock.try_lock() else {
            out.fill(0.0);
            return;
        };
        let total = ring.written;
        if total as f64 - self.next > (SONG_RING_LEN / 2) as f64 {
            self.next = total as f64 - 2.0;
        }
        let get = |k: u64| ring.buf[(k % SONG_RING_LEN as u64) as usize];
        for o in out.iter_mut() {
            let i = self.next.floor();
            if i < 1.0 || i as u64 + 2 >= total {
                *o = 0.0;
                continue;
            }
            let i_u = i as u64;
            let t = (self.next - i) as f32;
            let p0 = get(i_u - 1);
            let p1 = get(i_u);
            let p2 = get(i_u + 1);
            let p3 = get(i_u + 2);
            let c1 = 0.5 * (p2 - p0);
            let c2 = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let c3 = 0.5 * (p3 - p0) + 1.5 * (p1 - p2);
            *o = ((c3 * t + c2) * t + c1) * t + p1;
            self.next += self.step;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomConfig {
    pub coupling_db: f32,
    pub delay_ms: f32,
    pub tail_ms: f32,
    pub drift_ppm: f64,
    pub ir_path: Option<String>,
}

impl RoomConfig {
    /// Reads the room from the environment. None when no room is configured or it is silent.
    pub fn from_env() -> Option<Self> {
        Self::from_settings(
            std::env::var("ENCORE_SIM_ROOM_COUPLING_DB").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_DELAY_MS").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_TAIL_MS").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_DRIFT_PPM").ok().as_deref(),
            std::env::var("ENCORE_SIM_ROOM_IR").ok().as_deref(),
        )
    }

    /// Builds the room from raw settings (as the environment gives them). None when all are unset,
    /// or when the coupling is at or below `SILENT_COUPLING_DB`.
    pub fn from_settings(
        coupling: Option<&str>,
        delay: Option<&str>,
        tail: Option<&str>,
        drift: Option<&str>,
        ir: Option<&str>,
    ) -> Option<Self> {
        let ir = ir.filter(|s| !s.is_empty());
        if coupling.is_none()
            && delay.is_none()
            && tail.is_none()
            && drift.is_none()
            && ir.is_none()
        {
            return None;
        }
        let coupling_db: f32 = coupling.and_then(|s| s.parse().ok()).unwrap_or(-20.0);
        let delay_ms: f32 = delay.and_then(|s| s.parse().ok()).unwrap_or(40.0);
        let tail_ms: f32 = tail.and_then(|s| s.parse().ok()).unwrap_or(150.0);
        let drift_ppm: f64 = drift.and_then(|s| s.parse().ok()).unwrap_or(0.0);
        if coupling_db <= SILENT_COUPLING_DB {
            return None;
        }
        Some(Self {
            coupling_db,
            delay_ms: delay_ms.max(0.0),
            tail_ms: tail_ms.max(1.0),
            drift_ppm,
            ir_path: ir.map(str::to_string),
        })
    }
}

/// Synthetic decaying room: a direct tap of 1.0 at 0 and smaller decaying reflections over `tail_ms`.
pub fn synthetic_ir(sample_rate: u32, tail_ms: f32) -> Vec<f32> {
    let len = ((tail_ms / 1000.0) * sample_rate as f32).round() as usize;
    let mut seed: u32 = 0x1234_5678;
    let mut ir = vec![0.0f32; len.max(1)];
    let scale = (20.0 / len.max(1) as f32).sqrt().min(0.3);
    for (n, tap) in ir.iter_mut().enumerate().skip(1) {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
        let t = n as f32 / len as f32;
        *tap = scale * noise * (-6.9 * t).exp();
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
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect()
    };
    if mono.is_empty() {
        anyhow::bail!("impulse response {path} contains no samples");
    }
    Ok(mono)
}

/// Overlap-save FFT convolution with a fixed impulse response, followed by a delay line and a gain.
/// Works at the fake mic's sample rate; the song is read in at that rate by `SongReader`.
pub struct SimRoom {
    gain: f32,
    delay_ms: f32,
    reader: SongReader,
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
    pub fn delay_ms(&self) -> f32 {
        self.delay_ms
    }

    /// Builds the room for a fake mic at `sample_rate`. Allocates here, never while processing.
    pub fn new(config: &RoomConfig, sample_rate: u32) -> anyhow::Result<Self> {
        let ir = match &config.ir_path {
            Some(path) => load_ir(path, sample_rate)?,
            None => synthetic_ir(sample_rate, config.tail_ms),
        };
        let fft_len = (BLOCK + ir.len() - 1).next_power_of_two();
        let hist_len = fft_len - BLOCK;
        let mut planner = FftPlanner::<f32>::new();
        let fwd = planner.plan_fft_forward(fft_len);
        let inv = planner.plan_fft_inverse(fft_len);
        let scratch_len = fwd
            .get_inplace_scratch_len()
            .max(inv.get_inplace_scratch_len());

        let mut spectrum = vec![Complex::new(0.0f32, 0.0); fft_len];
        for (s, &h) in spectrum.iter_mut().zip(ir.iter()) {
            *s = Complex::new(h, 0.0);
        }
        let mut scratch = vec![Complex::new(0.0f32, 0.0); scratch_len];
        fwd.process_with_scratch(&mut spectrum, &mut scratch);

        let delay_len = (config.delay_ms as f64 * sample_rate as f64 / 1000.0).round() as usize;
        Ok(Self {
            gain: 10f32.powf(config.coupling_db / 20.0),
            delay_ms: config.delay_ms,
            reader: SongReader::new(sample_rate, config.drift_ppm),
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
        ROOM_TAP_ON.store(true, std::sync::atomic::Ordering::Relaxed);
        match Self::new(&config, sample_rate) {
            Ok(room) => Some(room),
            Err(e) => {
                tracing::warn!("Simulated room disabled: {e}");
                None
            }
        }
    }

    /// Adds the room's response to the live song to `out` (mic frames, mono), in place. Does not allocate.
    pub fn add_room(&mut self, out: &mut [f32]) {
        let n = out.len();
        let mut done = 0;
        while done < n {
            let b = (n - done).min(BLOCK);
            let mut song = [0.0f32; BLOCK];
            self.reader.read(&mut song[..b]);
            self.mix(&song[..b], &mut out[done..done + b]);
            done += b;
        }
    }

    /// Adds the room's response to `song` to `voice`, in place. `song` and `voice` have the same length.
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
        self.fwd
            .process_with_scratch(&mut self.work, &mut self.scratch);
        for (w, s) in self.work.iter_mut().zip(self.spectrum.iter()) {
            *w *= *s;
        }
        self.inv
            .process_with_scratch(&mut self.work, &mut self.scratch);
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
        let (idx, peak) = voice.iter().enumerate().fold((0, 0.0f32), |acc, (i, &v)| {
            if v.abs() > acc.1 {
                (i, v.abs())
            } else {
                acc
            }
        });
        (idx, peak)
    }

    #[test]
    fn click_arrives_at_delay_and_coupling_level() {
        let sr = 48_000;
        for (delay_ms, coupling_db) in [(40.0f32, -6.0f32), (12.5, -20.0), (80.0, 0.0)] {
            let config = RoomConfig {
                coupling_db,
                delay_ms,
                tail_ms: 150.0,
                drift_ppm: 0.0,
                ir_path: None,
            };
            let (idx, peak) = run_click(&config, sr, 0.4);
            let at_ms = idx as f32 * 1000.0 / sr as f32;
            assert!(
                (at_ms - delay_ms).abs() <= 1.0,
                "click at {at_ms} ms, expected {delay_ms} ms"
            );
            let level_db = 20.0 * peak.log10();
            assert!(
                (level_db - coupling_db).abs() <= 0.5,
                "level {level_db} dB, expected {coupling_db} dB"
            );
        }
    }

    #[test]
    fn click_at_48k_arrives_at_delay_in_44k_mic() {
        use_test_ring();
        let config = RoomConfig {
            coupling_db: 0.0,
            delay_ms: 40.0,
            tail_ms: 150.0,
            drift_ppm: 0.0,
            ir_path: None,
        };
        let mut room = SimRoom::new(&config, 44_100).expect("room");
        // 10 ms of silence, then a click at 48 kHz: it should be heard at 10 ms + 40 ms = 50 ms.
        push_song_output(&vec![0.0f32; 2 * 480], 2, 48_000);
        let mut click = vec![0.0f32; 2 * 24_000];
        click[0] = 1.0;
        click[1] = 1.0;
        push_song_output(&click, 2, 48_000);
        let mut voice = vec![0.0f32; 22_050]; // 0.5 s at 44.1 kHz
        for chunk in voice.chunks_mut(441) {
            room.add_room(chunk);
        }
        let (idx, _) = voice.iter().enumerate().fold((0, 0.0f32), |acc, (i, &v)| {
            if v.abs() > acc.1 {
                (i, v.abs())
            } else {
                acc
            }
        });
        let at_ms = idx as f32 * 1000.0 / 44_100.0;
        assert!(
            (at_ms - 50.0).abs() <= 1.0,
            "click at {at_ms} ms, expected 50 ms"
        );
    }

    #[test]
    fn convolution_matches_direct_form() {
        let sr = 48_000;
        let config = RoomConfig {
            coupling_db: 0.0,
            delay_ms: 0.0,
            tail_ms: 150.0,
            drift_ppm: 0.0,
            ir_path: None,
        };
        let mut room = SimRoom::new(&config, sr).expect("room");
        let ir = synthetic_ir(sr, 150.0);
        let song: Vec<f32> = (0..2000)
            .map(|i| ((i * 37 % 101) as f32 / 50.0) - 1.0)
            .collect();
        let mut voice = vec![0.0f32; song.len()];
        for start in (0..song.len()).step_by(BLOCK) {
            let end = (start + BLOCK).min(song.len());
            room.mix(&song[start..end], &mut voice[start..end]);
        }
        for n in (0..song.len()).step_by(137) {
            let direct: f32 = (0..ir.len().min(n + 1)).map(|k| ir[k] * song[n - k]).sum();
            assert!(
                (direct - voice[n]).abs() < 1e-3,
                "sample {n}: {} vs {direct}",
                voice[n]
            );
        }
    }

    #[test]
    fn silent_coupling_means_no_room() {
        assert!(RoomConfig::from_settings(None, None, None, None, None).is_none());
        assert!(RoomConfig::from_settings(Some("-100"), Some("40"), None, None, None).is_none());
        assert!(RoomConfig::from_settings(Some("-120"), None, None, None, None).is_none());
        let audible = RoomConfig::from_settings(Some("-99.5"), Some("40"), None, None, None)
            .expect("audible room");
        assert_eq!(audible.delay_ms, 40.0);
        assert_eq!(audible.tail_ms, 150.0);
        assert_eq!(audible.drift_ppm, 0.0);
    }
}
