//! Safe wrapper around the vendored [Signalsmith Stretch](https://signalsmith-audio.co.uk/code/stretch/)
//! C++ library, used for key changes. See `vendor/README.md`.

use std::os::raw::c_int;

#[repr(C)]
struct RawStretch {
    _private: [u8; 0],
}

extern "C" {
    fn encore_stretch_create(channels: c_int, sample_rate: f32) -> *mut RawStretch;
    fn encore_stretch_destroy(s: *mut RawStretch);
    fn encore_stretch_input_latency(s: *const RawStretch) -> usize;
    fn encore_stretch_output_latency(s: *const RawStretch) -> usize;
    fn encore_stretch_set_transpose_semitones(
        s: *mut RawStretch,
        semitones: f32,
        tonality_limit: f32,
    );
    fn encore_stretch_seek(s: *mut RawStretch, input: *mut f32, frames: usize, playback_rate: f64);
    fn encore_stretch_process(
        s: *mut RawStretch,
        input: *mut f32,
        in_frames: usize,
        output: *mut f32,
        out_frames: usize,
    );
    fn encore_stretch_flush(s: *mut RawStretch, output: *mut f32, frames: usize);
}

/// One Signalsmith Stretch instance working on interleaved `f32` audio.
pub struct Stretch {
    raw: *mut RawStretch,
    channels: usize,
}

// SAFETY: The instance owns all its state and is only reached through `&mut self`.
unsafe impl Send for Stretch {}

impl Stretch {
    /// The library's default preset (about 120 ms blocks, 30 ms interval) for `sample_rate`.
    pub fn new(channels: usize, sample_rate: u32) -> Self {
        assert!(channels > 0, "at least one channel");
        // SAFETY: `channels > 0` and `encore_stretch_create` returns a valid pointer or null (checked below).
        let raw = unsafe { encore_stretch_create(channels as c_int, sample_rate as f32) };
        assert!(!raw.is_null(), "signalsmith stretch allocation failed");
        Self { raw, channels }
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Frames of input the library looks ahead.
    pub fn input_latency(&self) -> usize {
        // SAFETY: `self.raw` is a live `Stretch` instance owned by `self`.
        unsafe { encore_stretch_input_latency(self.raw) }
    }

    /// Frames by which output trails the input it belongs to, after the input latency.
    pub fn output_latency(&self) -> usize {
        // SAFETY: `self.raw` is a live `Stretch` instance owned by `self`.
        unsafe { encore_stretch_output_latency(self.raw) }
    }

    /// Transposes by `semitones`; `tonality_limit` (relative to the sample rate, 0 for none) limits
    /// which frequencies are treated as tonal.
    pub fn set_transpose_semitones(&mut self, semitones: f32, tonality_limit: f32) {
        // SAFETY: `self.raw` is exclusively borrowed via `&mut self`.
        unsafe { encore_stretch_set_transpose_semitones(self.raw, semitones, tonality_limit) }
    }

    /// Feeds input as pre-roll without producing output or moving the stream position.
    pub fn seek(&mut self, input: &[f32], playback_rate: f64) {
        let frames = self.frames(input.len());
        // SAFETY: `self.raw` is exclusively borrowed, `input` has `frames * self.channels` samples, and the C ABI only reads `input`.
        unsafe { encore_stretch_seek(self.raw, input.as_ptr() as *mut f32, frames, playback_rate) }
    }

    /// Consumes `input` and fills all of `output`; equal lengths keep the tempo.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) {
        let (inf, outf) = (self.frames(input.len()), self.frames(output.len()));
        // SAFETY: `self.raw` is exclusively borrowed and `input`/`output` hold `inf * channels` and `outf * channels` samples respectively.
        unsafe {
            encore_stretch_process(
                self.raw,
                input.as_ptr() as *mut f32,
                inf,
                output.as_mut_ptr(),
                outf,
            )
        }
    }

    /// Writes the remaining output (ideally `output_latency()` frames) and resets the stream.
    pub fn flush(&mut self, output: &mut [f32]) {
        let frames = self.frames(output.len());
        // SAFETY: `self.raw` is exclusively borrowed and `output` holds `frames * self.channels` writable samples.
        unsafe { encore_stretch_flush(self.raw, output.as_mut_ptr(), frames) }
    }

    fn frames(&self, samples: usize) -> usize {
        assert_eq!(
            samples % self.channels,
            0,
            "buffer is not whole frames of {} channels",
            self.channels
        );
        samples / self.channels
    }
}

impl Drop for Stretch {
    fn drop(&mut self) {
        // SAFETY: `self.raw` was allocated by `encore_stretch_create` and is destroyed once on drop.
        unsafe { encore_stretch_destroy(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transposes_a_sine_up_three_semitones() {
        let sr = 48_000u32;
        let n = sr as usize;
        let input: Vec<f32> = (0..n)
            .flat_map(|i| {
                let v = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr as f32).sin() * 0.5;
                [v, v]
            })
            .collect();
        let mut s = Stretch::new(2, sr);
        s.set_transpose_semitones(3.0, 0.0);
        let mut out = vec![0.0; input.len()];
        s.process(&input, &mut out);
        // Count rising zero crossings of the left channel over the second half.
        let left: Vec<f32> = out.chunks(2).map(|c| c[0]).skip(n / 2).collect();
        let crossings = left
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count();
        let hz = crossings as f32 / 0.5;
        let expected = 440.0 * 2f32.powf(3.0 / 12.0);
        assert!(
            (hz - expected).abs() < 4.0,
            "expected ~{expected} Hz, got {hz} Hz"
        );
    }
}
