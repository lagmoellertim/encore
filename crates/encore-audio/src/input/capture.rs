//! Microphone capture: one stream per device, shared by all mics on it.
//!
//! Two mics can be two channels of one interface, and some systems (ALSA without a sound server) open a device only
//! once. The first mic opens the device and the last one to leave closes it. The audio callback owns the list of mics
//! and takes changes to it from a queue, so it never waits for a lock and a mic that joins or leaves costs the others
//! no samples.

use super::{
    clamp_mic_gain, MicLiveStatus, MicPitchStream, MicProcessor, PitchHop, VoiceSendStage,
    PITCH_POOL_BUFFERS, PITCH_POOL_SAMPLES, VOICE_RING_CAPACITY,
};
use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{Device, DeviceId, InputCallbackInfo, StreamConfig};
use crossbeam_channel::{bounded, Receiver, RecvTimeoutError, Sender};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// The open devices. Locked while a device opens or closes, so one is never opened again before it is fully closed.
static OPEN: LazyLock<Mutex<HashMap<DeviceId, Weak<Capture>>>> = LazyLock::new(Mutex::default);

/// Most mics on one device. The callback's list is allocated for this many up front.
const MAX_MICS: usize = 64;

/// One open device. Dropping it closes the stream and waits until it is closed.
struct Capture {
    channels: u16,
    sample_rate: u32,
    block_frames: usize,
    latency_ms: Arc<AtomicU64>,
    /// The stream reported a fatal error: the next mic opens the device again instead of joining.
    dead: Arc<AtomicBool>,
    join_tx: Sender<MicInput>,
    close_tx: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        drop(self.close_tx.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// A mic's share of an open device. The last one dropped closes the device.
pub(super) struct CaptureShare(Option<Arc<Capture>>);

impl Drop for CaptureShare {
    fn drop(&mut self) {
        let mut open = OPEN.lock();
        drop(self.0.take());
        open.retain(|_, capture| capture.strong_count() > 0);
    }
}

type Chunk = (Vec<f32>, Instant);

/// One mic's part of the audio callback: the voice send, and the hand-over to the mic's pitch thread through a pool
/// of buffers.
struct MicInput {
    running: Arc<AtomicBool>,
    voice: Option<VoiceSendStage>,
    free_rx: Receiver<Vec<f32>>,
    free_tx: Sender<Vec<f32>>,
    work_tx: Sender<Chunk>,
}

impl MicInput {
    fn process(&mut self, data: &[f32], channels: usize, captured: Instant) {
        if let Some(voice) = &mut self.voice {
            voice.process(data);
        }
        // If the pitch thread fell behind and no buffer is free, pitch skips this chunk; the voice send above is
        // never held up. Whole frames only, so a 3-channel device's channels stay in place.
        for piece in data.chunks((PITCH_POOL_SAMPLES / channels).max(1) * channels) {
            if let Ok(mut buffer) = self.free_rx.try_recv() {
                buffer.clear();
                buffer.extend_from_slice(piece);
                if let Err(e) = self.work_tx.try_send((buffer, captured)) {
                    let _ = self.free_tx.try_send(e.into_inner().0);
                }
            }
        }
    }
}

/// The mics on one device, owned by its audio callback. Never allocates, frees or waits for a lock.
struct Mics {
    channels: usize,
    list: Vec<MicInput>,
    join_rx: Receiver<MicInput>,
    /// Mics that left, for the capture thread to free.
    left_tx: Sender<MicInput>,
}

impl Mics {
    fn new(channels: usize, join_rx: Receiver<MicInput>, left_tx: Sender<MicInput>) -> Self {
        Self {
            channels,
            list: Vec::with_capacity(MAX_MICS),
            join_rx,
            left_tx,
        }
    }

    fn process(&mut self, data: &[f32], captured: Instant) {
        let mut i = 0;
        while i < self.list.len() {
            if self.list[i].running.load(Ordering::Relaxed) {
                i += 1;
            } else if let Err(e) = self.left_tx.try_send(self.list.swap_remove(i)) {
                // No room to hand it over: keep it and try again with the next block.
                self.list.push(e.into_inner());
                break;
            }
        }
        while self.list.len() < MAX_MICS {
            let Ok(mic) = self.join_rx.try_recv() else {
                break;
            };
            self.list.push(mic);
        }
        for mic in &mut self.list {
            if mic.running.load(Ordering::Relaxed) {
                mic.process(data, self.channels, captured);
            }
        }
    }
}

/// Input latency of one block in ms: what the device reports, but at least the block's own length.
fn block_latency_ms(frames: usize, sample_rate: u32, info: &InputCallbackInfo) -> f64 {
    let block_ms = frames as f64 / sample_rate as f64 * 1000.0;
    let ts = info.timestamp();
    let reported_ms = ts.callback.duration_since(ts.capture).as_secs_f64() * 1000.0;
    // Guard against bogus backend timestamps (> 200 ms) while keeping real CoreAudio/WASAPI latency.
    if reported_ms > 0.0 && reported_ms < 200.0 {
        reported_ms.max(block_ms)
    } else {
        block_ms
    }
}

impl Capture {
    fn open(device: Device) -> anyhow::Result<Self> {
        let default_config = device.default_input_config().or_else(|_| {
            device
                .supported_input_configs()?
                .next()
                .map(|r| r.with_max_sample_rate())
                .ok_or_else(|| anyhow::anyhow!("Device has no supported input configs"))
        })?;
        let channels = default_config.channels();
        let sample_rate = default_config.sample_rate();
        let buffer_sizes = crate::engine::buffer_size_candidates(
            default_config.buffer_size(),
            crate::host::preferred_buffer_frames(&device),
        );
        let config: StreamConfig = default_config.into();

        let latency_ms = Arc::new(AtomicU64::new(0f64.to_bits()));
        let dead = Arc::new(AtomicBool::new(false));
        let (join_tx, join_rx) = bounded(MAX_MICS);
        let (close_tx, close_rx) = bounded::<()>(0);
        let (ready_tx, ready_rx) = bounded::<Result<usize, cpal::Error>>(1);

        let thread_latency = Arc::clone(&latency_ms);
        let thread_dead = Arc::clone(&dead);
        let thread = std::thread::spawn(move || {
            // Keeps its own sender, so `left_rx` stays connected even if the system drops the callback.
            let (left_tx, left_rx) = bounded(MAX_MICS);
            let build = |size| {
                // A refused buffer size consumes the callback it was built with, so each attempt gets a fresh one.
                let mut mics = Mics::new(channels.into(), join_rx.clone(), left_tx.clone());
                let latency = Arc::clone(&thread_latency);
                let dead = Arc::clone(&thread_dead);
                device.build_input_stream(
                    StreamConfig {
                        buffer_size: size,
                        ..config
                    },
                    move |data: &[f32], info: &InputCallbackInfo| {
                        let captured = Instant::now();
                        let frames = data.len() / usize::from(channels);
                        let ms = block_latency_ms(frames, sample_rate, info);
                        latency.store(ms.to_bits(), Ordering::Relaxed);
                        mics.process(data, captured);
                    },
                    move |err| {
                        if crate::host::is_fatal_stream_error(&err) {
                            tracing::error!("Audio input stream error: {}", err);
                            dead.store(true, Ordering::Relaxed);
                        }
                    },
                    None,
                )
            };

            let mut built = None;
            let mut last_err = None;
            for size in buffer_sizes {
                match build(size) {
                    Ok(stream) => {
                        tracing::info!("mic input stream built with buffer size {:?}", size);
                        let block_frames = match size {
                            cpal::BufferSize::Fixed(n) => n as usize,
                            cpal::BufferSize::Default => 256,
                        };
                        built = Some((stream, block_frames));
                        break;
                    }
                    Err(e) => {
                        tracing::warn!("mic input refused buffer size {:?}: {}", size, e);
                        last_err = Some(e);
                    }
                }
            }
            let Some((stream, block_frames)) = built else {
                // The candidate list always ends with the device default, so an error was recorded.
                let e = last_err.expect("buffer size candidates are never empty");
                let _ = ready_tx.send(Err(e));
                return;
            };
            let block_ms = block_frames as f64 / sample_rate as f64 * 1000.0;
            thread_latency.store(block_ms.to_bits(), Ordering::Relaxed);
            if let Err(e) = stream.play() {
                drop(stream);
                let _ = ready_tx.send(Err(e));
                return;
            }
            let _ = ready_tx.send(Ok(block_frames));

            // Free the mics that leave, until the last one closes the device.
            loop {
                crossbeam_channel::select! {
                    recv(left_rx) -> mic => drop(mic),
                    recv(close_rx) -> _ => break,
                }
            }
        });

        let block_frames = ready_rx
            .recv()
            .map_err(|_| anyhow::anyhow!("Audio thread initialization failed"))?
            .map_err(|e| anyhow::anyhow!("Failed to start microphone: {}", e))?;
        Ok(Self {
            channels,
            sample_rate,
            block_frames,
            latency_ms,
            dead,
            join_tx,
            close_tx: Some(close_tx),
            thread: Some(thread),
        })
    }

    /// The device's open capture, or a new one.
    fn share(device: Device) -> anyhow::Result<CaptureShare> {
        let id = device.id()?;
        let mut open = OPEN.lock();
        let alive = open
            .get(&id)
            .and_then(Weak::upgrade)
            .filter(|capture| !capture.dead.load(Ordering::Relaxed));
        let capture = match alive {
            Some(capture) => capture,
            None => {
                let capture = Arc::new(Self::open(device)?);
                open.insert(id, Arc::downgrade(&capture));
                capture
            }
        };
        Ok(CaptureShare(Some(capture)))
    }
}

/// The channel count of a device that is open. Asking such a device itself can fail, because it is busy.
pub(super) fn open_channels(id: &DeviceId) -> Option<u16> {
    let open = OPEN.lock();
    // Never the last reference: a mic gives its own up only under this lock.
    open.get(id)?.upgrade().map(|capture| capture.channels)
}

/// Starts a mic on `device`, sharing its stream with the mics already on it.
#[allow(clippy::too_many_arguments)] // Internal CPAL input stream builder.
pub(super) fn start(
    device: Device,
    channel: Option<u32>,
    gain: Option<f32>,
    pitch_enabled: Arc<AtomicBool>,
    live_status: Arc<MicLiveStatus>,
    pitch_sender: Option<Sender<PitchHop>>,
    voice_send: bool,
    output_level: Arc<AtomicU32>,
) -> anyhow::Result<MicPitchStream> {
    let share = Capture::share(device)?;
    let capture = share.0.as_ref().expect("a new share holds its capture");
    let sample_rate = capture.sample_rate;
    let channels = usize::from(capture.channels);
    let target_channel = channel.unwrap_or(0); // 0 = all/mixdown, 1..N = 1-indexed channel

    let running = Arc::new(AtomicBool::new(true));
    let sample_tap = Arc::new(parking_lot::RwLock::new(None));
    let mic_gain = Arc::new(AtomicU32::new(clamp_mic_gain(gain).to_bits()));
    let voiced = Arc::new(AtomicBool::new(false));
    let voice_ring =
        voice_send.then(|| Arc::new(crate::voice::VoiceRing::new(VOICE_RING_CAPACITY)));
    let voice = voice_ring.as_ref().map(|ring| {
        VoiceSendStage::new(
            sample_rate,
            channels,
            target_channel,
            Arc::clone(&mic_gain),
            Arc::clone(ring),
            Arc::clone(&voiced),
        )
    });

    let (free_tx, free_rx) = bounded::<Vec<f32>>(PITCH_POOL_BUFFERS);
    let (work_tx, work_rx) = bounded::<Chunk>(PITCH_POOL_BUFFERS);
    for _ in 0..PITCH_POOL_BUFFERS {
        let _ = free_tx.try_send(Vec::with_capacity(PITCH_POOL_SAMPLES));
    }

    // Pitch detection runs on the mic's own thread, not in the callback, so a 2048-sample pitch analysis can never
    // make the callback late (crackles, dropouts).
    let mut processor = MicProcessor::with_voice_send(
        sample_rate,
        channels,
        target_channel,
        Arc::clone(&mic_gain),
        pitch_sender,
        Arc::clone(&pitch_enabled),
        Arc::clone(&live_status),
        Arc::clone(&sample_tap),
        None,
    );
    processor.set_output_level(output_level);
    processor.set_voiced_output(voiced);
    let thread_running = Arc::clone(&running);
    let thread_free = free_tx.clone();

    capture
        .join_tx
        .try_send(MicInput {
            running: Arc::clone(&running),
            voice,
            free_rx,
            free_tx,
            work_tx,
        })
        .map_err(|_| anyhow::anyhow!("The microphone's device takes no more mics"))?;

    let thread = std::thread::spawn(move || {
        while thread_running.load(Ordering::Relaxed) {
            match work_rx.recv_timeout(Duration::from_millis(50)) {
                Ok((buffer, captured)) => {
                    processor.process_block_at(&buffer, captured);
                    let _ = thread_free.try_send(buffer);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    Ok(MicPitchStream {
        running,
        pitch_enabled,
        live_status,
        sample_tap,
        mic_gain,
        sample_rate,
        input_latency_ms: Arc::clone(&capture.latency_ms),
        voice_ring,
        voice_target_fill: (capture.block_frames * 2).clamp(256, 1024),
        _thread: Some(thread),
        _capture: Some(share),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mic() -> (MicInput, Arc<AtomicBool>, Receiver<Chunk>) {
        let running = Arc::new(AtomicBool::new(true));
        let (free_tx, free_rx) = bounded(PITCH_POOL_BUFFERS);
        let (work_tx, work_rx) = bounded(PITCH_POOL_BUFFERS);
        for _ in 0..PITCH_POOL_BUFFERS {
            free_tx
                .try_send(Vec::with_capacity(PITCH_POOL_SAMPLES))
                .unwrap();
        }
        let input = MicInput {
            running: Arc::clone(&running),
            voice: None,
            free_rx,
            free_tx,
            work_tx,
        };
        (input, running, work_rx)
    }

    fn received(work: &Receiver<Chunk>) -> Vec<f32> {
        work.try_iter().flat_map(|(data, _)| data).collect()
    }

    #[test]
    fn a_mic_that_joins_or_leaves_costs_the_others_no_samples() {
        let (join_tx, join_rx) = bounded(MAX_MICS);
        let (left_tx, left_rx) = bounded(MAX_MICS);
        let mut mics = Mics::new(2, join_rx, left_tx);
        let block = |n: usize| [n as f32, -(n as f32)];

        let (first, _first_running, first_work) = mic();
        join_tx.try_send(first).unwrap();
        mics.process(&block(1), Instant::now());

        let (second, second_running, second_work) = mic();
        join_tx.try_send(second).unwrap();
        mics.process(&block(2), Instant::now());

        second_running.store(false, Ordering::Relaxed);
        mics.process(&block(3), Instant::now());

        assert_eq!(received(&first_work), [1.0, -1.0, 2.0, -2.0, 3.0, -3.0]);
        assert_eq!(received(&second_work), [2.0, -2.0]);
        assert_eq!(mics.list.len(), 1);
        assert_eq!(left_rx.len(), 1, "the mic is freed outside the callback");
    }

    #[test]
    fn a_mic_that_cannot_be_handed_over_is_kept_silent() {
        let (join_tx, join_rx) = bounded(MAX_MICS);
        let (left_tx, left_rx) = bounded(1);
        let mut mics = Mics::new(1, join_rx, left_tx);
        let mut leaving = Vec::new();
        for _ in 0..2 {
            let (input, running, work) = mic();
            join_tx.try_send(input).unwrap();
            leaving.push((running, work));
        }
        mics.process(&[1.0], Instant::now());
        for (running, _) in &leaving {
            running.store(false, Ordering::Relaxed);
        }
        mics.process(&[2.0], Instant::now());
        assert_eq!(mics.list.len(), 1);
        for (_, work) in &leaving {
            assert_eq!(received(work), [1.0]);
        }
        drop(left_rx.try_recv().unwrap());
        mics.process(&[3.0], Instant::now());
        assert!(mics.list.is_empty());
    }

    /// Run with `ENCORE_TEST_STEREO_INPUT=<device id> cargo test -p encore-audio --lib share_one -- --ignored`.
    #[test]
    #[ignore = "needs ENCORE_TEST_STEREO_INPUT, the id of an input with two channels"]
    fn two_mics_share_one_device() {
        let id = std::env::var("ENCORE_TEST_STEREO_INPUT").unwrap();
        let parsed: DeviceId = id.parse().unwrap();
        let mic = |channel| {
            let (tx, rx) = crossbeam_channel::unbounded();
            let stream =
                crate::start_mic_pitch_tracking_full(Some(&id), Some(channel), None, tx).unwrap();
            (stream, rx)
        };
        let hears = |rx: &Receiver<PitchHop>| {
            while rx.try_recv().is_ok() {}
            rx.recv_timeout(Duration::from_secs(2)).is_ok()
        };
        let mics_on_device = || OPEN.lock().get(&parsed).map_or(0, Weak::strong_count);

        let (left, left_rx) = mic(1);
        let (right, right_rx) = mic(2);
        assert_eq!(mics_on_device(), 2);
        assert!(hears(&left_rx) && hears(&right_rx));
        assert!(open_channels(&parsed).is_some_and(|n| n >= 2));

        drop(left);
        assert!(hears(&right_rx), "the other mic keeps going");

        // Close and reopen at once: the device has to be free again when the last mic is dropped.
        drop(right);
        assert_eq!(mics_on_device(), 0);
        let (_again, again_rx) = mic(2);
        assert!(hears(&again_rx));
    }
}
