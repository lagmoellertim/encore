//! Key transposition (±8 semitones) for the backing track and the vocal stem.
//!
//! Uses Signalsmith Stretch (vendored in `encore-stretch`), which replaced a hand-written
//! phase vocoder whose 2048-sample window could not separate the partials of chords and bass
//! and made them warble.
//!
//! Every shifter here keeps the input's timing: output frame `i` is input frame `i` transposed,
//! so a job that starts at frame `a` can write its output at `a + i`. Output trails the input
//! by the library's latency (about 0.1 s) until `flush`, which emits the rest.

use encore_stretch::Stretch;

/// Largest supported transposition either way, in semitones.
pub const MAX_SEMITONES: i32 = 8;

/// Pitch-shifts an interleaved stereo audio buffer by `semitones` without changing tempo or duration.
/// `semitones` is clamped to ±[`MAX_SEMITONES`]; `0` returns a copy of the input.
pub fn pitch_shift_stereo(input: &[f32], sample_rate: u32, semitones: i32) -> Vec<f32> {
    if semitones == 0 || input.is_empty() {
        return input.to_vec();
    }

    let mut shifter = StreamingPitchShifter::new(sample_rate, semitones);
    let mut output = Vec::with_capacity(input.len() + 4096);
    shifter.process_interleaved(input, &mut output);
    shifter.flush_interleaved(&mut output);
    output.resize(input.len(), 0.0);
    output
}

/// A streaming Signalsmith Stretch instance whose output lines up with its input.
///
/// Follows the library's own `exact()`: the first `input_latency` frames are given as pre-roll,
/// the first `output_latency` output frames are dropped, and at the end `input_latency` frames
/// of silence push the tail out before the final flush.
struct AlignedStretch {
    stretch: Stretch,
    channels: usize,
    input_latency: usize,
    output_latency: usize,
    /// Input held back until there is enough for the pre-roll.
    preroll: Vec<f32>,
    primed: bool,
    /// Output frames still to drop.
    skip_frames: usize,
    scratch: Vec<f32>,
}

impl AlignedStretch {
    fn new(channels: usize, sample_rate: u32, semitones: i32) -> Self {
        let mut stretch = Stretch::new(channels, sample_rate);
        stretch.set_transpose_semitones(semitones as f32, 0.0);
        let input_latency = stretch.input_latency();
        let output_latency = stretch.output_latency();
        Self {
            stretch,
            channels,
            input_latency,
            output_latency,
            preroll: Vec::with_capacity(input_latency * channels),
            primed: false,
            skip_frames: output_latency,
            scratch: Vec::new(),
        }
    }

    fn process(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if self.primed {
            self.run(input, output);
            return;
        }
        self.preroll.extend_from_slice(input);
        let need = self.input_latency * self.channels;
        if self.preroll.len() >= need {
            let preroll = std::mem::take(&mut self.preroll);
            self.prime(&preroll[..need]);
            self.run(&preroll[need..], output);
        }
    }

    fn flush(&mut self, output: &mut Vec<f32>) {
        if !self.primed {
            // Shorter than the pre-roll: pad it with silence.
            let mut preroll = std::mem::take(&mut self.preroll);
            preroll.resize(self.input_latency * self.channels, 0.0);
            self.prime(&preroll);
        }
        let silence = vec![0.0; self.input_latency * self.channels];
        self.run(&silence, output);
        let mut tail = vec![0.0; self.output_latency * self.channels];
        self.stretch.flush(&mut tail);
        self.emit(&tail, output);
    }

    fn prime(&mut self, preroll: &[f32]) {
        self.stretch.seek(preroll, 1.0);
        self.primed = true;
    }

    fn run(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if input.is_empty() {
            return;
        }
        let mut out = std::mem::take(&mut self.scratch);
        out.clear();
        out.resize(input.len(), 0.0);
        self.stretch.process(input, &mut out);
        self.emit(&out, output);
        self.scratch = out;
    }

    fn emit(&mut self, data: &[f32], output: &mut Vec<f32>) {
        let frames = data.len() / self.channels;
        let skip = self.skip_frames.min(frames);
        self.skip_frames -= skip;
        output.extend_from_slice(&data[skip * self.channels..]);
    }
}

/// Continuous streaming stereo pitch shifter for interleaved audio.
pub struct StreamingPitchShifter {
    semitones: i32,
    inner: Option<AlignedStretch>,
}

impl StreamingPitchShifter {
    pub fn new(sample_rate: u32, semitones: i32) -> Self {
        let semitones = semitones.clamp(-MAX_SEMITONES, MAX_SEMITONES);
        let inner = (semitones != 0).then(|| AlignedStretch::new(2, sample_rate, semitones));
        Self { semitones, inner }
    }

    pub fn semitones(&self) -> i32 {
        self.semitones
    }

    /// Processes an interleaved stereo chunk `[L0, R0, L1, R1, ...]`, appending shifted samples to `output`.
    pub fn process_interleaved(&mut self, input: &[f32], output: &mut Vec<f32>) {
        match &mut self.inner {
            Some(s) => s.process(&input[..input.len() & !1], output),
            None => output.extend_from_slice(input),
        }
    }

    /// Emits the remaining output at end of stream, appending to `output`.
    pub fn flush_interleaved(&mut self, output: &mut Vec<f32>) {
        if let Some(s) = &mut self.inner {
            s.flush(output);
        }
    }
}

/// Pitch shifter for the backing track and the vocal stem together.
///
/// Each stem has its own instance with the same settings and latency, fed the same number of
/// frames, so both outputs stay sample-aligned. Separate instances keep one stem's spectrum from
/// steering how the other is shifted.
pub struct Synchronized4ChPitchShifter {
    semitones: i32,
    stems: Option<(AlignedStretch, AlignedStretch)>,
    vocals_in: Vec<f32>,
    vocals_out: Vec<f32>,
}

impl Synchronized4ChPitchShifter {
    pub fn new(sample_rate: u32, semitones: i32) -> Self {
        let semitones = semitones.clamp(-MAX_SEMITONES, MAX_SEMITONES);
        let stems = (semitones != 0).then(|| {
            (
                AlignedStretch::new(2, sample_rate, semitones),
                AlignedStretch::new(2, sample_rate, semitones),
            )
        });
        Self {
            semitones,
            stems,
            vocals_in: Vec::new(),
            vocals_out: Vec::new(),
        }
    }

    pub fn semitones(&self) -> i32 {
        self.semitones
    }

    /// Processes interleaved stereo backing and optional interleaved stereo vocals synchronously.
    /// The vocal chunk is padded with silence or cut to the backing chunk's length.
    pub fn process_interleaved_4ch(
        &mut self,
        backing_in: &[f32],
        vocals_in: Option<&[f32]>,
        backing_out: &mut Vec<f32>,
        vocals_out: &mut Option<Vec<f32>>,
    ) {
        let Some((backing, vocals)) = &mut self.stems else {
            backing_out.extend_from_slice(backing_in);
            if let (Some(vin), Some(vout)) = (vocals_in, vocals_out.as_mut()) {
                vout.extend_from_slice(vin);
            }
            return;
        };

        let backing_in = &backing_in[..backing_in.len() & !1];
        self.vocals_in.clear();
        if let Some(vin) = vocals_in {
            self.vocals_in
                .extend_from_slice(&vin[..vin.len().min(backing_in.len())]);
        }
        self.vocals_in.resize(backing_in.len(), 0.0);

        backing.process(backing_in, backing_out);
        self.vocals_out.clear();
        vocals.process(&self.vocals_in, &mut self.vocals_out);
        if let Some(vout) = vocals_out.as_mut() {
            vout.extend_from_slice(&self.vocals_out);
        }
    }

    /// Emits the remaining output of both stems at end of stream.
    pub fn flush_interleaved_4ch(
        &mut self,
        backing_out: &mut Vec<f32>,
        vocals_out: &mut Option<Vec<f32>>,
    ) {
        let Some((backing, vocals)) = &mut self.stems else {
            return;
        };
        backing.flush(backing_out);
        self.vocals_out.clear();
        vocals.flush(&mut self.vocals_out);
        if let Some(vout) = vocals_out.as_mut() {
            vout.extend_from_slice(&self.vocals_out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const SR: u32 = 44_100;

    fn stereo(mono: &[f32]) -> Vec<f32> {
        mono.iter().flat_map(|&v| [v, v]).collect()
    }

    fn left(interleaved: &[f32]) -> Vec<f32> {
        interleaved.chunks(2).map(|c| c[0]).collect()
    }

    /// Short decaying 1 kHz bursts starting at `onsets`.
    fn bursts(frames: usize, onsets: &[usize]) -> Vec<f32> {
        let mut m = vec![0.0f32; frames];
        for &on in onsets {
            for i in 0..2000.min(frames - on) {
                m[on + i] += (2.0 * PI * 1000.0 * i as f32 / SR as f32).sin()
                    * (-(i as f32) / 300.0).exp()
                    * 0.5;
            }
        }
        m
    }

    /// First frame after `from` whose level reaches a quarter of the burst peak.
    fn onset(x: &[f32], from: usize) -> usize {
        let peak = x[from..from + 4000]
            .iter()
            .fold(0.0f32, |a, v| a.max(v.abs()));
        from + x[from..]
            .iter()
            .position(|v| v.abs() >= peak * 0.25)
            .unwrap()
    }

    #[test]
    fn test_pitch_shift_identity() {
        let input = vec![0.1, -0.2, 0.3, -0.4, 0.5, -0.6];
        let output = pitch_shift_stereo(&input, SR, 0);
        assert_eq!(input, output);
    }

    #[test]
    fn test_pitch_shift_keeps_length_and_energy() {
        let input = stereo(
            &(0..SR as usize)
                .map(|i| (2.0 * PI * 440.0 * i as f32 / SR as f32).sin() * 0.5)
                .collect::<Vec<_>>(),
        );
        for st in [-6, 6] {
            let shifted = pitch_shift_stereo(&input, SR, st);
            assert_eq!(shifted.len(), input.len());
            let energy: f32 = shifted.iter().map(|&x| x * x).sum();
            assert!(energy > 0.1, "{st:+}: shifted audio must retain energy");
        }
    }

    #[test]
    fn test_pitch_shift_lands_on_target_frequency() {
        let n = SR as usize * 2;
        let input = stereo(
            &(0..n)
                .map(|i| (2.0 * PI * 440.0 * i as f32 / SR as f32).sin() * 0.5)
                .collect::<Vec<_>>(),
        );
        for st in [-5, 3] {
            let out = left(&pitch_shift_stereo(&input, SR, st));
            let mid = &out[n / 4..3 * n / 4];
            let crossings = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            let hz = crossings as f32 / (mid.len() as f32 / SR as f32);
            let expected = 440.0 * 2f32.powf(st as f32 / 12.0);
            assert!(
                (hz - expected).abs() < 3.0,
                "{st:+}: expected ~{expected} Hz, got {hz} Hz"
            );
        }
    }

    #[test]
    fn test_output_keeps_input_timing() {
        let onsets = [20_000, 50_000, 80_000];
        let input = bursts(110_000, &onsets);
        for st in [-8, -3, 3, 8] {
            let out = left(&pitch_shift_stereo(&stereo(&input), SR, st));
            for &on in &onsets {
                let (want, got) = (onset(&input, on - 1000), onset(&out, on - 1000));
                let err_ms = (got as f32 - want as f32) * 1000.0 / SR as f32;
                assert!(
                    err_ms.abs() < 3.0,
                    "{st:+}: burst at {on} moved by {err_ms:.1} ms"
                );
            }
        }
    }

    fn shift_in_chunks(input: &[f32], semitones: i32, chunk_frames: usize) -> Vec<f32> {
        let mut shifter = StreamingPitchShifter::new(SR, semitones);
        let mut out = Vec::new();
        for chunk in input.chunks(2 * chunk_frames) {
            shifter.process_interleaved(chunk, &mut out);
        }
        shifter.flush_interleaved(&mut out);
        out.truncate(input.len());
        out
    }

    #[test]
    fn test_chunking_does_not_change_output() {
        // Never digitally silent, so the library never takes its silence shortcut.
        let bed: Vec<f32> = (0..40_000)
            .map(|i| (2.0 * PI * 220.0 * i as f32 / SR as f32).sin() * 0.05)
            .collect();
        let input: Vec<f32> = bursts(40_000, &[5_000, 25_000])
            .iter()
            .zip(&bed)
            .map(|(a, b)| a + b)
            .collect();
        let input = stereo(&input);
        let whole = pitch_shift_stereo(&input, SR, 4);
        for chunk_frames in [777, 4096, 16_384] {
            let chunked = shift_in_chunks(&input, 4, chunk_frames);
            let max_diff = whole
                .iter()
                .zip(&chunked)
                .fold(0.0f32, |a, (x, y)| a.max((x - y).abs()));
            assert!(
                max_diff < 1e-4,
                "{chunk_frames}-frame chunks differ by {max_diff}"
            );
        }
    }

    #[test]
    fn test_sound_after_digital_silence_stays_on_time() {
        // After 2 blocks of exact silence the library passes input through and restarts its
        // phases when sound returns, so chunked output differs in phase but not in timing.
        let input = bursts(60_000, &[5_000, 45_000]);
        for chunk_frames in [777, 4096, 16_384] {
            let out = left(&shift_in_chunks(&stereo(&input), -3, chunk_frames));
            let err = onset(&out, 44_000) as i64 - onset(&input, 44_000) as i64;
            assert!(
                err.abs() <= 44,
                "{chunk_frames}-frame chunks: burst after silence moved {err} frames"
            );
        }
    }

    #[test]
    fn test_synchronized_4ch_zero_timing_drift() {
        let onsets = [10_000, 20_000, 30_000];
        let frames = SR as usize;
        let backing = stereo(&bursts(frames, &onsets));
        let vocals: Vec<f32> = backing.iter().map(|v| v * 0.8).collect();

        let mut sync_shifter = Synchronized4ChPitchShifter::new(SR, 4);
        let mut backing_out = Vec::new();
        let mut vocals_out = Some(Vec::new());
        for (b_chunk, v_chunk) in backing.chunks(4096).zip(vocals.chunks(4096)) {
            sync_shifter.process_interleaved_4ch(
                b_chunk,
                Some(v_chunk),
                &mut backing_out,
                &mut vocals_out,
            );
        }
        sync_shifter.flush_interleaved_4ch(&mut backing_out, &mut vocals_out);

        let v_res = vocals_out.unwrap();
        assert_eq!(
            backing_out.len(),
            v_res.len(),
            "backing and vocals must have identical length"
        );
        assert!(backing_out.len() >= backing.len());
        let (b, v) = (left(&backing_out), left(&v_res));
        for &on in &onsets {
            assert_eq!(
                onset(&b, on - 1000),
                onset(&v, on - 1000),
                "stems drifted apart at {on}"
            );
        }
    }
}
