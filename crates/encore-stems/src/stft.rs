//! Host-side STFT / iSTFT matching PyTorch's `torch.stft(..., center=True, pad_mode="reflect")`.
//!
//! Used by both shipped model families:
//! - `roformer-core` (Duality / Duality Karaoke): periodic Hann window, `n_fft = 2048`, `hop = 441`.
//! - `scnet`: rectangular window (`window = None`), `n_fft = 4096`, `hop = 1024`.

use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Periodic Hann window of length `n` (matches `torch.hann_window(n, periodic=True)`).
pub fn hann_periodic(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()) as f32
        })
        .collect()
}

/// Reflect padding matching `numpy`/`torch`: `out[left - k] = in[k]`.
fn reflect_pad(input: &[f32], left: usize, right: usize) -> Vec<f32> {
    let n = input.len();
    assert!(
        n > left && n > right,
        "reflect_pad requires input length ({n}) > pad ({left}, {right})"
    );
    let mut out = Vec::with_capacity(n + left + right);
    for i in 0..left {
        out.push(input[left - i]);
    }
    out.extend_from_slice(input);
    for i in 0..right {
        out.push(input[n - 2 - i]);
    }
    out
}

/// Torch-style centered STFT with reflect padding and configurable analysis/synthesis window.
pub struct CenterStft {
    pub n: usize,
    pub hop: usize,
    win: Vec<f32>,
    fwd: Arc<dyn RealToComplex<f32>>,
    inv: Arc<dyn ComplexToReal<f32>>,
}

impl CenterStft {
    /// Creates a centered STFT with a periodic Hann window (used by `roformer-core`).
    pub fn new(n: usize, hop: usize) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        Self {
            n,
            hop,
            win: hann_periodic(n),
            fwd: planner.plan_fft_forward(n),
            inv: planner.plan_fft_inverse(n),
        }
    }

    /// Creates a centered STFT with a rectangular window (`torch.stft(window=None)`, used by `scnet`).
    pub fn new_rect(n: usize, hop: usize) -> Self {
        let mut s = Self::new(n, hop);
        s.win = vec![1.0; n];
        s
    }

    /// Number of STFT frames for a signal of `len` samples: `1 + len / hop`.
    pub fn frames(&self, len: usize) -> usize {
        1 + len / self.hop
    }

    /// Forward transform returning `(re, im)`, each `bins * frames` long, indexed as
    /// `k * frames + t` for bins `0..=n/2`.
    pub fn forward(&self, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
        let n = self.n;
        let padded = reflect_pad(x, n / 2, n / 2);
        let frames = self.frames(x.len());
        let bins = n / 2 + 1;
        let (mut re, mut im) = (vec![0f32; bins * frames], vec![0f32; bins * frames]);
        let mut buf = vec![0f32; n];
        let mut out = self.fwd.make_output_vec();
        for t in 0..frames {
            for j in 0..n {
                buf[j] = padded[t * self.hop + j] * self.win[j];
            }
            self.fwd.process(&mut buf, &mut out).expect("rfft");
            for k in 0..bins {
                re[k * frames + t] = out[k].re;
                im[k * frames + t] = out[k].im;
            }
        }
        (re, im)
    }

    /// Inverse of [`Self::forward`]: overlap-adds windowed frames, divides by the squared-window
    /// envelope, trims `n/2` samples at the start, and returns `out_len` samples.
    pub fn inverse(&self, re: &[f32], im: &[f32], frames: usize, out_len: usize) -> Vec<f32> {
        let n = self.n;
        let bins = n / 2 + 1;
        let total = n + self.hop * (frames - 1);
        let mut acc = vec![0f32; total];
        let mut env = vec![0f32; total];
        let mut spec = self.inv.make_input_vec();
        let mut out = vec![0f32; n];
        let scale = 1.0 / n as f32; // realfft's inverse is unnormalized
        for t in 0..frames {
            for k in 0..bins {
                spec[k] = realfft::num_complex::Complex::new(re[k * frames + t], im[k * frames + t]);
            }
            spec[0].im = 0.0;
            spec[n / 2].im = 0.0;
            self.inv.process(&mut spec, &mut out).expect("irfft");
            for j in 0..n {
                acc[t * self.hop + j] += out[j] * scale * self.win[j];
                env[t * self.hop + j] += self.win[j] * self.win[j];
            }
        }
        (0..out_len)
            .map(|i| {
                let e = env[n / 2 + i];
                if e > 1e-11 {
                    acc[n / 2 + i] / e
                } else {
                    0.0
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::null_db;

    fn test_signal(len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| {
                ((i as f32) * 0.013).sin() * 0.4
                    + (((i * 7919) % 1000) as f32 / 1000.0 - 0.5) * 0.25
            })
            .collect()
    }

    #[test]
    fn center_stft_hann_round_trips() {
        let stft = CenterStft::new(2048, 441);
        let x = test_signal(44_100);
        let (re, im) = stft.forward(&x);
        let y = stft.inverse(&re, &im, stft.frames(x.len()), x.len());
        let db = null_db(&x, &y);
        assert!(db < -120.0, "Hann STFT round trip was {db:.1} dB");
    }

    #[test]
    fn center_stft_rect_round_trips() {
        let stft = CenterStft::new_rect(4096, 1024);
        let x = test_signal(44_100);
        let (re, im) = stft.forward(&x);
        let y = stft.inverse(&re, &im, stft.frames(x.len()), x.len());
        let db = null_db(&x, &y);
        assert!(db < -120.0, "Rectangular STFT round trip was {db:.1} dB");
    }
}
