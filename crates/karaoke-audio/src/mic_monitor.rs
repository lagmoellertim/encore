use anyhow::Result;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleRate, StreamConfig};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use crate::vocal_fx::{VocalFxConfig, VocalFxProcessor};

/// Smooth, click-free audio soft limiter with continuous first derivative (C^1 smooth).
/// Passes signals up to +/- 0.70 with 100% linear transparency.
/// For loud signals above 0.70, smoothly and asymptotically saturates up to +/- 0.98 using tanh.
/// Zero discontinuity, zero slope cliff-edges, zero digital clicks.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    const THRESHOLD: f32 = 0.70;
    const CEILING: f32 = 0.98;
    const MARGIN: f32 = CEILING - THRESHOLD; // 0.28

    let ax = x.abs();
    if ax <= THRESHOLD {
        x
    } else {
        let sign = if x > 0.0 { 1.0 } else { -1.0 };
        sign * (THRESHOLD + MARGIN * ((ax - THRESHOLD) / MARGIN).tanh())
    }
}

/// Linear interpolation resampler for real-time audio streams.
/// Converts arbitrary input sample rates to the target playback sample rate
/// with phase continuity across chunk boundaries, zero memory allocation, and negligible latency.
pub fn resample_linear(
    input: &[f32],
    in_rate: u32,
    out_rate: u32,
    phase: &mut f64,
    prev_sample: &mut f32,
    output: &mut Vec<f32>,
) {
    if input.is_empty() {
        return;
    }

    if in_rate == out_rate {
        output.extend_from_slice(input);
        if let Some(&last) = input.last() {
            *prev_sample = last;
        }
        *phase = 0.0;
        return;
    }

    let ratio = in_rate as f64 / out_rate as f64;
    let mut p = *phase;
    let n = input.len();

    while p < n as f64 {
        let i0 = p.floor() as isize - 1;
        let i1 = i0 + 1;
        let frac = (p - p.floor()) as f32;

        let s0 = if i0 < 0 {
            *prev_sample
        } else {
            input[i0 as usize]
        };

        let s1 = if i1 < 0 {
            *prev_sample
        } else if (i1 as usize) < n {
            input[i1 as usize]
        } else {
            input[n - 1]
        };

        output.push(s0 * (1.0 - frac) + s1 * frac);
        p += ratio;
    }

    *phase = p - n as f64;
    if let Some(&last) = input.last() {
        *prev_sample = last;
    }
}

/// A dedicated single-producer, single-consumer (SPSC) ring buffer
/// for an active microphone channel.
/// Designed for wait-free audio callback writes and low-latency reads.
pub struct MicChannelBuffer {
    buffer: Vec<f32>,
    capacity: usize,
    write_idx: AtomicUsize,
    read_idx: AtomicUsize,
    resample_phase: parking_lot::Mutex<f64>,
    resample_prev: parking_lot::Mutex<f32>,
    resample_scratch: parking_lot::Mutex<Vec<f32>>,
    volume: AtomicU32,
    enabled: AtomicBool,
}

impl MicChannelBuffer {
    pub const DEFAULT_CAPACITY: usize = 16384; // ~340ms at 48kHz
    pub const MAX_LATENCY_BACKLOG: usize = 2400; // ~50ms catchup threshold
    pub const TARGET_LATENCY_SAMPLES: usize = 768; // ~16ms target during catchup

    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0.0; capacity],
            capacity,
            write_idx: AtomicUsize::new(0),
            read_idx: AtomicUsize::new(0),
            resample_phase: parking_lot::Mutex::new(0.0),
            resample_prev: parking_lot::Mutex::new(0.0),
            resample_scratch: parking_lot::Mutex::new(Vec::with_capacity(1024)),
            volume: AtomicU32::new(1.0f32.to_bits()),
            enabled: AtomicBool::new(true),
        }
    }

    pub fn set_volume(&self, vol: f32) {
        self.volume.store(vol.clamp(0.0, 3.0).to_bits(), Ordering::SeqCst);
    }

    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Push microphone input samples into the ring buffer.
    /// Resamples to `out_sample_rate` if needed.
    pub fn push_samples(&self, samples: &[f32], in_sample_rate: u32, out_sample_rate: u32) {
        if samples.is_empty() {
            return;
        }

        if in_sample_rate == out_sample_rate {
            self.push_raw(samples);
        } else {
            let mut scratch = self.resample_scratch.lock();
            scratch.clear();
            let mut phase = self.resample_phase.lock();
            let mut prev = self.resample_prev.lock();
            resample_linear(samples, in_sample_rate, out_sample_rate, &mut phase, &mut prev, &mut scratch);
            self.push_raw(&scratch);
        }
    }

    /// Internal raw push of samples at target sample rate.
    /// Strictly Single Producer: ONLY updates write_idx. Never touches read_idx to avoid race conditions.
    pub fn push_raw(&self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }

        let cap = self.capacity;
        let mut w = self.write_idx.load(Ordering::Relaxed);
        let ptr = self.buffer.as_ptr() as *mut f32;

        for &s in samples {
            unsafe {
                *ptr.add(w) = s;
            }
            w += 1;
            if w >= cap {
                w = 0;
            }
        }
        self.write_idx.store(w, Ordering::Release);
    }

    /// Add buffered samples from this channel into the output buffer with volume scaling.
    /// Strictly Single Consumer: ONLY updates read_idx.
    /// Non-blocking, zero heap allocation.
    pub fn add_to(&self, out: &mut [f32]) {
        if !self.is_enabled() {
            return;
        }
        let vol = self.volume();
        if vol <= 0.0 {
            return;
        }

        let cap = self.capacity;
        let w = self.write_idx.load(Ordering::Acquire);
        let mut r = self.read_idx.load(Ordering::Relaxed);

        let available = (w + cap - r) % cap;
        if available == 0 {
            return;
        }

        let to_read = out.len();

        // Latency Bounding on the reader side:
        // Only if available backlog exceeds MAX_LATENCY_BACKLOG (e.g. on startup or after a long freeze),
        // snap read position to the most recent target window.
        if available > Self::MAX_LATENCY_BACKLOG + to_read {
            r = (w + cap).saturating_sub(Self::TARGET_LATENCY_SAMPLES + to_read) % cap;
        }

        let available_now = (w + cap - r) % cap;
        let count = to_read.min(available_now);

        let ptr = self.buffer.as_ptr();
        for dst in out.iter_mut().take(count) {
            let s = unsafe { *ptr.add(r) };
            *dst += s * vol;
            r += 1;
            if r >= cap {
                r = 0;
            }
        }

        self.read_idx.store(r, Ordering::Release);
    }
}

/// Central routing hub and mixer for all active microphone streams.
/// Mixes all registered microphone channels, scales by master mic mix volume,
/// and processes the mix through the real-time studio vocal FX chain.
pub struct MicMonitorHub {
    channels: RwLock<HashMap<String, Arc<MicChannelBuffer>>>,
    master_volume: AtomicU32,
    enabled: AtomicBool,
    output_sample_rate: AtomicU32,
    vocal_fx: parking_lot::Mutex<VocalFxProcessor>,
}

impl MicMonitorHub {
    pub fn new(output_sample_rate: u32) -> Self {
        let fx = VocalFxProcessor::new(output_sample_rate, VocalFxConfig::default());
        Self {
            channels: RwLock::new(HashMap::new()),
            master_volume: AtomicU32::new(0.80f32.to_bits()), // Default 80% volume
            enabled: AtomicBool::new(true),
            output_sample_rate: AtomicU32::new(output_sample_rate),
            vocal_fx: parking_lot::Mutex::new(fx),
        }
    }

    pub fn set_master_volume(&self, vol: f32) {
        self.master_volume.store(vol.clamp(0.0, 3.0).to_bits(), Ordering::SeqCst);
    }

    pub fn master_volume(&self) -> f32 {
        f32::from_bits(self.master_volume.load(Ordering::Relaxed))
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::SeqCst);
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_output_sample_rate(&self, rate: u32) {
        self.output_sample_rate.store(rate, Ordering::SeqCst);
        let mut fx = self.vocal_fx.lock();
        let cfg = fx.config().clone();
        *fx = VocalFxProcessor::new(rate, cfg);
    }

    pub fn output_sample_rate(&self) -> u32 {
        self.output_sample_rate.load(Ordering::Relaxed)
    }

    pub fn vocal_fx_config(&self) -> VocalFxConfig {
        self.vocal_fx.lock().config().clone()
    }

    pub fn set_vocal_fx_config(&self, config: VocalFxConfig) {
        self.vocal_fx.lock().set_config(config);
    }

    /// Register a microphone channel. If it already exists, returns the existing buffer.
    pub fn register_channel(&self, id: &str) -> Arc<MicChannelBuffer> {
        let mut lock = self.channels.write();
        lock.entry(id.to_string())
            .or_insert_with(|| Arc::new(MicChannelBuffer::new(MicChannelBuffer::DEFAULT_CAPACITY)))
            .clone()
    }

    /// Unregister a microphone channel when it stops.
    pub fn unregister_channel(&self, id: &str) {
        let mut lock = self.channels.write();
        lock.remove(id);
    }

    /// Read mixed microphone audio from all active channels into `out`.
    /// Zeroes `out` and sums every enabled channel scaled by master volume.
    pub fn read_mixed_samples(&self, out: &mut [f32]) {
        out.fill(0.0);

        if !self.is_enabled() {
            return;
        }

        let m_vol = self.master_volume();
        if m_vol <= 0.0 {
            return;
        }

        {
            let channels = self.channels.read();
            for chan in channels.values() {
                chan.add_to(out);
            }
        }

        if (m_vol - 1.0).abs() > 1e-4 {
            for s in out.iter_mut() {
                *s *= m_vol;
            }
        }

        // Apply real-time studio vocal FX chain (HPF, 3-band EQ, delay, reverb, auto-tune)
        if let Some(mut fx) = self.vocal_fx.try_lock() {
            fx.process_mono(out);
        }
    }
}

/// Standalone audio output stream for testing microphones in Settings
/// when no song is currently playing.
pub struct MicMonitorStream {
    running: Arc<AtomicBool>,
    _thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for MicMonitorStream {
    fn drop(&mut self) {
        self.stop();
    }
}

impl MicMonitorStream {
    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(t) = self._thread.take() {
            let _ = t.join();
        }
    }
}

pub fn start_standalone_monitor_stream(
    hub: Arc<MicMonitorHub>,
) -> Result<MicMonitorStream, anyhow::Error> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("No default audio output device available"))?;

    let default_config = device.default_output_config()?;
    let sample_rate = default_config.sample_rate().0;
    hub.set_output_sample_rate(sample_rate);

    let config = StreamConfig {
        channels: 2,
        sample_rate: SampleRate(sample_rate),
        buffer_size: cpal::BufferSize::Default,
    };

    let running = Arc::new(AtomicBool::new(true));
    let running_thread = Arc::clone(&running);
    let (ready_tx, ready_rx) = crossbeam_channel::bounded::<Result<(), String>>(1);

    let thread = std::thread::spawn(move || {
        let mut mono_batch = Vec::with_capacity(512);

        let stream_res = device.build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let frames = data.len() / 2;
                if mono_batch.len() < frames {
                    mono_batch.resize(frames, 0.0);
                } else {
                    mono_batch[..frames].fill(0.0);
                }

                hub.read_mixed_samples(&mut mono_batch[..frames]);

                for (i, frame) in data.chunks_mut(2).enumerate() {
                    let s = mono_batch[i];
                    // Musical smooth soft limiter prevents any digital clipping
                    let out = soft_clip(s).clamp(-1.0, 1.0);
                    frame[0] = out;
                    if frame.len() > 1 {
                        frame[1] = out;
                    }
                }
            },
            |err| {
                tracing::error!("Standalone mic monitor stream error: {:?}", err);
            },
            None,
        );

        match stream_res {
            Ok(stream) => {
                if let Err(e) = stream.play() {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
                let _ = ready_tx.send(Ok(()));
                while running_thread.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e.to_string()));
            }
        }
    });

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(MicMonitorStream {
            running,
            _thread: Some(thread),
        }),
        Ok(Err(e)) => Err(anyhow::anyhow!("Failed to start standalone mic monitor: {}", e)),
        Err(_) => Err(anyhow::anyhow!("Standalone mic monitor thread failed")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_soft_clip_continuous_and_monotonic() {
        let mut prev = -10.0f32;
        for i in -500..=500 {
            let x = i as f32 / 100.0;
            let y = soft_clip(x);
            assert!(y >= prev, "Non-monotonic at x={}: y={} < prev={}", x, y, prev);
            assert!(y <= 0.981 && y >= -0.981, "Exceeded ceiling at x={}: y={}", x, y);
            prev = y;
        }

        // Exact continuity at threshold
        assert_eq!(soft_clip(0.70), 0.70);
        assert_eq!(soft_clip(-0.70), -0.70);
        assert!((soft_clip(0.7001) - 0.7001).abs() < 1e-4);
        assert!((soft_clip(0.6999) - 0.6999).abs() < 1e-4);
    }

    #[test]
    fn test_channel_buffer_push_and_read() {
        let buf = MicChannelBuffer::new(1024);
        let input = vec![0.1, 0.2, 0.3, 0.4, 0.5];
        buf.push_raw(&input);

        let mut out = vec![0.0; 5];
        buf.add_to(&mut out);

        for (a, b) in input.iter().zip(out.iter()) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn test_resample_linear_identity() {
        let input = vec![0.1, 0.2, 0.3, 0.4, 0.5];
        let mut phase = 0.0;
        let mut prev = 0.0;
        let mut output = Vec::new();

        resample_linear(&input, 48000, 48000, &mut phase, &mut prev, &mut output);
        assert_eq!(output, input);
    }

    #[test]
    fn test_resample_linear_downsample_smoothness() {
        // Downsample 48000 to 44100 across 2 chunk boundaries
        let mut phase = 0.0;
        let mut prev = 0.0;
        let mut output = Vec::new();

        // 440 Hz sine wave
        for chunk_idx in 0..4 {
            let chunk: Vec<f32> = (0..512)
                .map(|i| {
                    let t = (chunk_idx * 512 + i) as f32 / 48000.0;
                    (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                })
                .collect();
            resample_linear(&chunk, 48000, 44100, &mut phase, &mut prev, &mut output);
        }

        // Check for phase jumps
        for i in 0..(output.len() - 1) {
            let diff = (output[i + 1] - output[i]).abs();
            // Max step in 440Hz sine at 44.1kHz is ~0.063
            assert!(diff < 0.075, "Step discontinuity at {}: diff={}", i, diff);
        }
    }

    #[test]
    fn test_hub_multi_channel_mix_and_volume() {
        let hub = MicMonitorHub::new(44100);
        hub.set_master_volume(0.5);

        let mic1 = hub.register_channel("mic-1");
        let mic2 = hub.register_channel("mic-2");

        mic1.push_raw(&[0.2, 0.4, 0.6]);
        mic2.push_raw(&[0.4, 0.2, 0.2]);

        let mut out = vec![0.0; 3];
        hub.read_mixed_samples(&mut out);

        // mic1 + mic2 = [0.6, 0.6, 0.8] * master_volume 0.5 = [0.3, 0.3, 0.4]
        assert!((out[0] - 0.3).abs() < 1e-5);
        assert!((out[1] - 0.3).abs() < 1e-5);
        assert!((out[2] - 0.4).abs() < 1e-5);
    }

    #[test]
    fn test_hub_mute_toggle() {
        let hub = MicMonitorHub::new(44100);
        let mic = hub.register_channel("mic-1");
        mic.push_raw(&[0.5, 0.5, 0.5]);

        hub.set_enabled(false);
        let mut out = vec![0.0; 3];
        hub.read_mixed_samples(&mut out);

        assert_eq!(out, vec![0.0, 0.0, 0.0]);
    }
}
