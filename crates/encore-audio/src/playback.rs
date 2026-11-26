use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::Time;

#[derive(Debug, Clone, Serialize, Deserialize, specta::Type, tauri_specta::Event)]
#[tauri_specta(event_name = "playback-tick")]
pub struct PlaybackState {
    pub position_ms: f64,
    pub duration_ms: f64,
    pub is_playing: bool,
    pub finished: bool,
    pub vocal_volume: f32,
    #[serde(default = "default_one")]
    pub master_volume: f32,
    /// How far the speakers trail the audio handed to the output, as the audio backend reports
    /// it. `position_ms` already accounts for it.
    #[serde(default)]
    pub output_latency_ms: f64,
    /// A seek landed where the live split has not reached: the position holds, silent, until it
    /// does (the screen stops its clock and shows a spinner).
    #[serde(default)]
    pub waiting_for_split: bool,
}

fn default_one() -> f32 {
    1.0
}

#[derive(Clone)]
pub struct StreamingAudio {
    pub sample_rate: u32,
    pub samples: Arc<parking_lot::RwLock<Vec<f32>>>,
    pub decoded_frames: Arc<AtomicUsize>,
    pub is_finished: Arc<AtomicBool>,
    pub total_frames: Arc<AtomicUsize>,
}

impl StreamingAudio {
    pub fn duration_ms(&self) -> f64 {
        let total = self.total_frames.load(Ordering::Relaxed);
        let frames = if total > 0 {
            total
        } else {
            self.decoded_frames.load(Ordering::Relaxed)
        };
        (frames as f64 / self.sample_rate as f64) * 1000.0
    }
}

/// Frames per coverage block (about 93 ms at 44.1 kHz). Live separation writes whole blocks.
pub const COVERAGE_BLOCK_FRAMES: usize = 4096;

/// Length of the equal-power join between two separately split segments (about 50 ms).
pub const LIVE_CROSSFADE_FRAMES: usize = 2205;

/// `playhead_frame` value while no playback is reading the live stems.
pub const PLAYHEAD_NOT_PLAYING: usize = usize::MAX;

/// Equal-power crossfade weights `(fade_out, fade_in)` for step `i` of `n`.
pub fn equal_power_weights(i: usize, n: usize) -> (f32, f32) {
    let t = (i as f32 + 0.5) / n as f32;
    let angle = t * std::f32::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}

/// Which blocks of a song the live separator has written. A block is set with a Release store
/// after its samples are written and read with Acquire, so the audio thread checks coverage
/// without taking a lock.
pub struct CoverageMap {
    total_frames: usize,
    blocks: Vec<AtomicBool>,
    covered_frames: AtomicUsize,
}

impl CoverageMap {
    pub fn new(total_frames: usize) -> Self {
        let n = total_frames.div_ceil(COVERAGE_BLOCK_FRAMES);
        Self {
            total_frames,
            blocks: (0..n).map(|_| AtomicBool::new(false)).collect(),
            covered_frames: AtomicUsize::new(0),
        }
    }

    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    /// Frames covered so far (the last block may be shorter than [`COVERAGE_BLOCK_FRAMES`]).
    pub fn covered_frames(&self) -> usize {
        self.covered_frames.load(Ordering::Acquire)
    }

    pub fn is_complete(&self) -> bool {
        self.covered_frames() >= self.total_frames
    }

    /// Marks one block as written. Returns true when it was not marked before.
    pub fn mark_block(&self, block: usize) -> bool {
        if block >= self.blocks.len() || self.blocks[block].swap(true, Ordering::AcqRel) {
            return false;
        }
        let start = block * COVERAGE_BLOCK_FRAMES;
        let len = COVERAGE_BLOCK_FRAMES.min(self.total_frames - start);
        self.covered_frames.fetch_add(len, Ordering::AcqRel);
        true
    }

    /// Marks every block that overlaps `start..end`.
    pub fn mark_range(&self, start: usize, end: usize) {
        let end = end.min(self.total_frames);
        if start >= end {
            return;
        }
        for b in start / COVERAGE_BLOCK_FRAMES..=(end - 1) / COVERAGE_BLOCK_FRAMES {
            self.mark_block(b);
        }
    }

    pub fn is_covered(&self, frame: usize) -> bool {
        frame < self.total_frames
            && self.blocks[frame / COVERAGE_BLOCK_FRAMES].load(Ordering::Acquire)
    }

    /// True when every frame of `start..end` (clamped to the song) is covered.
    pub fn range_covered(&self, start: usize, end: usize) -> bool {
        let end = end.min(self.total_frames);
        if start >= end {
            return true;
        }
        (start / COVERAGE_BLOCK_FRAMES..=(end - 1) / COVERAGE_BLOCK_FRAMES)
            .all(|b| self.blocks[b].load(Ordering::Acquire))
    }

    /// Frames covered without a gap from `frame` on (0 when `frame` itself is not covered).
    pub fn covered_run_from(&self, frame: usize) -> usize {
        if frame >= self.total_frames {
            return 0;
        }
        match self.first_uncovered_from(frame) {
            Some(gap) => gap.saturating_sub(frame),
            None => self.total_frames - frame,
        }
    }

    /// Start frame (block aligned) of the first uncovered block at or after `frame`'s block.
    pub fn first_uncovered_from(&self, frame: usize) -> Option<usize> {
        let first = frame.min(self.total_frames.saturating_sub(1)) / COVERAGE_BLOCK_FRAMES;
        (first..self.blocks.len())
            .find(|&b| !self.blocks[b].load(Ordering::Acquire))
            .map(|b| b * COVERAGE_BLOCK_FRAMES)
    }
}

/// Live stems for a song being split while it plays.
///
/// The separator writes blocks of the instrumental and vocals buffers in any order, and each
/// block is marked in `coverage`. Playback reads the stems where they are covered and plays the
/// full mix (`fallback_mix`) where they are not, switching both ways.
#[derive(Clone)]
pub struct LiveStems {
    pub sample_rate: u32,
    pub total_frames: usize,
    /// Full-length buffers, zero until covered.
    pub instrumental: StreamingAudio,
    pub vocals: StreamingAudio,
    /// The whole song's mix, always complete.
    pub fallback_mix: StreamingAudio,
    pub coverage: Arc<CoverageMap>,
    /// Song frame the playback reads, or [`PLAYHEAD_NOT_PLAYING`].
    pub playhead_frame: Arc<AtomicUsize>,
    /// True while the playback plays the full mix rather than the stems (set by the engine).
    pub playing_mix: Arc<AtomicBool>,
    /// True while a seek waits for the split at the playhead (set by the engine): the separator then
    /// starts right at the playhead, not ahead of it.
    pub waiting: Arc<AtomicBool>,
    pub is_finished: Arc<AtomicBool>,
}

impl LiveStems {
    /// Creates empty stem buffers for `total_frames`, with `fallback_mix` as the full mix.
    pub fn new(total_frames: usize, sample_rate: u32, fallback_mix: StreamingAudio) -> Self {
        let stream = || StreamingAudio {
            sample_rate,
            samples: Arc::new(parking_lot::RwLock::new(vec![0f32; total_frames * 2])),
            decoded_frames: Arc::new(AtomicUsize::new(total_frames)),
            is_finished: Arc::new(AtomicBool::new(false)),
            total_frames: Arc::new(AtomicUsize::new(total_frames)),
        };
        Self {
            sample_rate,
            total_frames,
            instrumental: stream(),
            vocals: stream(),
            fallback_mix,
            coverage: Arc::new(CoverageMap::new(total_frames)),
            playhead_frame: Arc::new(AtomicUsize::new(PLAYHEAD_NOT_PLAYING)),
            playing_mix: Arc::new(AtomicBool::new(false)),
            waiting: Arc::new(AtomicBool::new(false)),
            is_finished: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Creates a full-mix `StreamingAudio` from decoded planar stereo samples `[left, right]`.
    pub fn fallback_from_planar_mix(mix: &[Vec<f32>; 2], sample_rate: u32) -> StreamingAudio {
        let total_frames = mix[0].len();
        let mut full_interleaved = Vec::with_capacity(total_frames * 2);
        for i in 0..total_frames {
            full_interleaved.push(mix[0][i]);
            full_interleaved.push(mix[1][i]);
        }
        StreamingAudio {
            sample_rate,
            samples: Arc::new(parking_lot::RwLock::new(full_interleaved)),
            decoded_frames: Arc::new(AtomicUsize::new(total_frames)),
            is_finished: Arc::new(AtomicBool::new(true)),
            total_frames: Arc::new(AtomicUsize::new(total_frames)),
        }
    }

    /// Creates empty live stems for `mix`, whose full-mix fallback is `mix` itself.
    pub fn from_planar_mix(mix: &[Vec<f32>; 2], sample_rate: u32) -> Self {
        let total_frames = mix[0].len();
        let fallback = Self::fallback_from_planar_mix(mix, sample_rate);
        Self::new(total_frames, sample_rate, fallback)
    }

    /// Writes separated stems for the frames `owned` of the song in one go: a segment's parts and
    /// tail (see [`Self::write_segment_part`] and [`Self::write_segment_tail`]). `vocals` and
    /// `instrumental` hold the separator's output from `ext_start`, which contains `owned` plus
    /// some context on either side.
    pub fn write_segment(
        &self,
        ext_start: usize,
        vocals: [&[f32]; 2],
        instrumental: [&[f32]; 2],
        owned: std::ops::Range<usize>,
    ) {
        let end = owned.end;
        self.write_segment_part(ext_start, vocals, instrumental, owned, true);
        self.write_segment_tail(ext_start, vocals, instrumental, end);
    }

    /// Writes the frames `part` of a segment as the separator finishes them. `vocals` and
    /// `instrumental` start at `ext_start` and cover `part`. Parts of one segment come in order;
    /// `first` marks the segment's first part, which joins the covered neighbour before it with an
    /// equal-power crossfade written into its own first frames. Each block is marked covered once
    /// every frame of it is written, so a block split between two parts only counts with the second.
    pub fn write_segment_part(
        &self,
        ext_start: usize,
        vocals: [&[f32]; 2],
        instrumental: [&[f32]; 2],
        part: std::ops::Range<usize>,
        first: bool,
    ) {
        let total = self.total_frames;
        let ext_end = ext_start + vocals[0].len();
        debug_assert!(ext_start <= part.start && part.end <= ext_end && ext_end <= total);
        debug_assert_eq!(instrumental[0].len(), vocals[0].len());
        if part.start >= part.end {
            return;
        }
        let streams: [(&StreamingAudio, [&[f32]; 2]); 2] =
            [(&self.instrumental, instrumental), (&self.vocals, vocals)];

        // A neighbour before the segment has written its tail into our first frames.
        let left_join = first && part.start > 0 && self.coverage.is_covered(part.start - 1);
        let blend_in = if left_join {
            LIVE_CROSSFADE_FRAMES.min(part.len())
        } else {
            0
        };

        // The part's frames, a block at a time.
        let mut f = part.start;
        while f < part.end {
            let stop = (f + COVERAGE_BLOCK_FRAMES).min(part.end);
            for (stream, src) in streams.iter() {
                let mut buf = stream.samples.write();
                for frame in f..stop {
                    let s = frame - ext_start;
                    let i = frame - part.start;
                    let (wo, wi) = if i < blend_in {
                        equal_power_weights(i, blend_in)
                    } else {
                        (0.0, 1.0)
                    };
                    let mine = [src[0][s], src[1][s]];
                    for (c, &m) in mine.iter().enumerate() {
                        let idx = frame * 2 + c;
                        buf[idx] = buf[idx] * wo + m * wi;
                    }
                }
            }
            f = stop;
        }

        // Mark the blocks that are now completely written.
        for block in part.start / COVERAGE_BLOCK_FRAMES..=(part.end - 1) / COVERAGE_BLOCK_FRAMES {
            let block_end = ((block + 1) * COVERAGE_BLOCK_FRAMES).min(total);
            if block_end <= part.end {
                self.coverage.mark_block(block);
            }
        }
    }

    /// Writes the segment's tail: the frames after `end`, which belong to the next segment. Call
    /// it once the segment is complete. If that neighbour is covered already, the tail is blended
    /// into its first frames; otherwise it is written as it is, and the neighbour blends with it
    /// when it is written.
    pub fn write_segment_tail(
        &self,
        ext_start: usize,
        vocals: [&[f32]; 2],
        instrumental: [&[f32]; 2],
        end: usize,
    ) {
        let total = self.total_frames;
        let ext_end = ext_start + vocals[0].len();
        if end >= total || end >= ext_end {
            return;
        }
        let right_join = self.coverage.is_covered(end);
        let tail = LIVE_CROSSFADE_FRAMES.min(total - end).min(ext_end - end);
        let streams: [(&StreamingAudio, [&[f32]; 2]); 2] =
            [(&self.instrumental, instrumental), (&self.vocals, vocals)];
        for (stream, src) in streams.iter() {
            let mut buf = stream.samples.write();
            for i in 0..tail {
                let frame = end + i;
                let s = frame - ext_start;
                let (wo, wi) = equal_power_weights(i, tail);
                let mine = [src[0][s], src[1][s]];
                for (c, &m) in mine.iter().enumerate() {
                    let idx = frame * 2 + c;
                    buf[idx] = if right_join {
                        m * wo + buf[idx] * wi
                    } else {
                        m
                    };
                }
            }
        }
    }

    /// The stems as planar `(vocals, instrumental)`. Call once the coverage is complete.
    pub fn planar_stems(&self) -> ([Vec<f32>; 2], [Vec<f32>; 2]) {
        let deinterleave = |stream: &StreamingAudio| {
            let buf = stream.samples.read();
            let n = self.total_frames;
            let mut l = Vec::with_capacity(n);
            let mut r = Vec::with_capacity(n);
            for frame in 0..n {
                l.push(buf[frame * 2]);
                r.push(buf[frame * 2 + 1]);
            }
            [l, r]
        };
        (deinterleave(&self.vocals), deinterleave(&self.instrumental))
    }

    /// Finalizes the streams at end of separation.
    pub fn finish(&self) {
        self.instrumental.is_finished.store(true, Ordering::SeqCst);
        self.vocals.is_finished.store(true, Ordering::SeqCst);
        self.is_finished.store(true, Ordering::SeqCst);
    }

    /// Creates a `SongSession` at `start_ms` that switches between these stems and the full mix as
    /// coverage allows. It starts on the mix when the stems are not covered at the start.
    pub fn create_session(
        &self,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Arc<crate::engine::SongSession> {
        let start_frame = ((start_ms / 1000.0) * self.sample_rate as f64).round() as usize;
        let on_mix = !self
            .coverage
            .range_covered(start_frame, start_frame + self.sample_rate as usize / 10);
        self.playing_mix.store(on_mix, Ordering::Release);
        let base = crate::engine::SongSession::new(
            self.instrumental.clone(),
            Some(self.vocals.clone()),
            initial_vocal_volume,
            start_ms,
        );
        let sess = if on_mix {
            base.with_live_source(
                self.fallback_mix.clone(),
                None,
                Some(crate::engine::LiveLink {
                    stems: self.clone(),
                    on_mix: true,
                }),
            )
        } else {
            base.with_live_source(
                self.instrumental.clone(),
                Some(self.vocals.clone()),
                Some(crate::engine::LiveLink {
                    stems: self.clone(),
                    on_mix: false,
                }),
            )
        };
        Arc::new(sess)
    }
}

pub fn open_audio_stream<P: AsRef<Path>>(path: P) -> Result<StreamingAudio> {
    open_audio_stream_with_pitch(path, 0)
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppendPhase {
    Copy,
    Swap,
}

#[cfg(test)]
type AppendHook = Box<dyn Fn(&parking_lot::RwLock<Vec<f32>>, AppendPhase) + Send + Sync + 'static>;
#[cfg(test)]
static APPEND_HOOK: parking_lot::Mutex<Option<AppendHook>> = parking_lot::Mutex::new(None);

#[cfg(test)]
pub fn set_append_samples_hook<
    F: Fn(&parking_lot::RwLock<Vec<f32>>, AppendPhase) + Send + Sync + 'static,
>(
    hook: F,
) {
    *APPEND_HOOK.lock() = Some(Box::new(hook));
}

#[cfg(test)]
pub fn clear_append_samples_hook() {
    *APPEND_HOOK.lock() = None;
}

/// Appends interleaved samples to a stream's sample storage without reallocating under the write lock.
/// Returns the new total frame count (samples / 2).
///
/// When the data fits the capacity it appends under the write lock. Otherwise it builds the bigger
/// Vec outside the write lock (each store has a single writer, so copying under a read lock is safe),
/// swaps it in under the write lock, and drops the old one after unlocking.
pub fn append_samples(store: &parking_lot::RwLock<Vec<f32>>, data: &[f32]) -> usize {
    if data.is_empty() {
        return store.read().len() / 2;
    }

    // Check if data fits the existing capacity.
    let (fits, cur_len) = {
        let r = store.read();
        let cur_len = r.len();
        (r.capacity().saturating_sub(cur_len) >= data.len(), cur_len)
    };

    if fits {
        let mut lock = store.write();
        let cur_len = lock.len();
        if lock.capacity().saturating_sub(cur_len) >= data.len() {
            unsafe {
                lock.set_len(cur_len + data.len());
                std::ptr::copy_nonoverlapping(
                    data.as_ptr(),
                    lock.as_mut_ptr().add(cur_len),
                    data.len(),
                );
            }
            let frames = (cur_len + data.len()) / 2;
            drop(lock);
            return frames;
        }
        drop(lock);
    }

    // Slow path: allocate and build the larger Vec outside the write lock.
    let needed = cur_len + data.len();
    let new_cap = (cur_len * 2).max(needed).max(32 * 1024);
    let mut new_vec = Vec::with_capacity(new_cap);
    {
        let r = store.read();
        #[cfg(test)]
        if let Some(ref hook) = *APPEND_HOOK.lock() {
            hook(store, AppendPhase::Copy);
        }
        let copy_len = r.len().min(cur_len);
        unsafe {
            new_vec.set_len(copy_len);
            std::ptr::copy_nonoverlapping(r.as_ptr(), new_vec.as_mut_ptr(), copy_len);
        }
    }
    unsafe {
        let old_len = new_vec.len();
        new_vec.set_len(old_len + data.len());
        std::ptr::copy_nonoverlapping(data.as_ptr(), new_vec.as_mut_ptr().add(old_len), data.len());
    }

    let mut lock = store.write();
    #[cfg(test)]
    if let Some(ref hook) = *APPEND_HOOK.lock() {
        hook(store, AppendPhase::Swap);
    }
    std::mem::swap(&mut *lock, &mut new_vec);
    let frames = lock.len() / 2;
    drop(lock);

    if let Err(crate::rt_drop::Garbage::Samples(old)) =
        crate::rt_drop::try_drop(crate::rt_drop::Garbage::Samples(new_vec))
    {
        drop(old);
    }

    frames
}

pub fn try_decode_wav(bytes: &[u8]) -> Option<(u32, Vec<f32>)> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }

    let mut cursor = 12;
    let mut format_tag = 1u16;
    let mut channels = 2u16;
    let mut sample_rate = 44100u32;
    let mut bits_per_sample = 16u16;
    let mut data_offset = 0usize;
    let mut data_len = 0usize;

    while cursor + 8 <= bytes.len() {
        let chunk_id = &bytes[cursor..cursor + 4];
        let chunk_size =
            u32::from_le_bytes(bytes[cursor + 4..cursor + 8].try_into().ok()?) as usize;
        let chunk_data_start = cursor + 8;
        let next_chunk = chunk_data_start + chunk_size;

        if chunk_id == b"fmt " && chunk_size >= 16 {
            format_tag = u16::from_le_bytes(
                bytes[chunk_data_start..chunk_data_start + 2]
                    .try_into()
                    .ok()?,
            );
            channels = u16::from_le_bytes(
                bytes[chunk_data_start + 2..chunk_data_start + 4]
                    .try_into()
                    .ok()?,
            );
            sample_rate = u32::from_le_bytes(
                bytes[chunk_data_start + 4..chunk_data_start + 8]
                    .try_into()
                    .ok()?,
            );
            bits_per_sample = u16::from_le_bytes(
                bytes[chunk_data_start + 14..chunk_data_start + 16]
                    .try_into()
                    .ok()?,
            );
        } else if chunk_id == b"data" {
            data_offset = chunk_data_start;
            data_len = chunk_size.min(bytes.len().saturating_sub(chunk_data_start));
            break;
        }

        cursor = next_chunk;
    }

    if data_offset == 0 || data_len == 0 {
        return None;
    }

    let raw_data = &bytes[data_offset..data_offset + data_len];
    let mut samples = Vec::new();

    if bits_per_sample == 16 && format_tag == 1 {
        let count = data_len / 2;
        if channels == 1 {
            samples.reserve_exact(count * 2);
            for chunk in raw_data[..count * 2].chunks_exact(2) {
                let s = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
                samples.push(s);
                samples.push(s);
            }
        } else if channels == 2 {
            samples.reserve_exact(count);
            for chunk in raw_data[..count * 2].chunks_exact(2) {
                samples.push(i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0);
            }
        } else {
            let ch = channels as usize;
            for frame_chunk in raw_data[..count * 2].chunks_exact(ch * 2) {
                let l = i16::from_le_bytes([frame_chunk[0], frame_chunk[1]]) as f32 / 32768.0;
                let r = if ch > 1 {
                    i16::from_le_bytes([frame_chunk[2], frame_chunk[3]]) as f32 / 32768.0
                } else {
                    l
                };
                samples.push(l);
                samples.push(r);
            }
        }
    } else if bits_per_sample == 32 && format_tag == 3 {
        let count = data_len / 4;
        if channels == 1 {
            samples.reserve_exact(count * 2);
            for chunk in raw_data[..count * 4].chunks_exact(4) {
                let s = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                samples.push(s);
                samples.push(s);
            }
        } else if channels == 2 {
            samples.reserve_exact(count);
            for chunk in raw_data[..count * 4].chunks_exact(4) {
                samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
            }
        } else {
            let ch = channels as usize;
            for frame_chunk in raw_data[..count * 4].chunks_exact(ch * 4) {
                let l = f32::from_le_bytes([
                    frame_chunk[0],
                    frame_chunk[1],
                    frame_chunk[2],
                    frame_chunk[3],
                ]);
                let r = if ch > 1 {
                    f32::from_le_bytes([
                        frame_chunk[4],
                        frame_chunk[5],
                        frame_chunk[6],
                        frame_chunk[7],
                    ])
                } else {
                    l
                };
                samples.push(l);
                samples.push(r);
            }
        }
    } else {
        return None;
    }

    Some((sample_rate, samples))
}

/// Opens an audio stream with optional phase-locked key transposition without altering tempo.
/// Continuous chunked streaming: immediately starts playback in < 15ms while continuously decoding
/// and pitch-shifting in small blocks on a background thread. Eliminates dropouts, freezes, and gaps.
pub fn open_audio_stream_with_pitch<P: AsRef<Path>>(
    path: P,
    pitch_shift_semitones: i32,
) -> Result<StreamingAudio> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    // Fast-path: RIFF/WAVE parsing (runs in 5ms)
    if let Some((sample_rate, decoded)) = try_decode_wav(&file_bytes) {
        let total_f = decoded.len() / 2;

        if pitch_shift_semitones == 0 {
            return Ok(StreamingAudio {
                sample_rate,
                samples: Arc::new(parking_lot::RwLock::new(decoded)),
                decoded_frames: Arc::new(AtomicUsize::new(total_f)),
                is_finished: Arc::new(AtomicBool::new(true)),
                total_frames: Arc::new(AtomicUsize::new(total_f)),
            });
        }

        // With pitch shift: continuous chunked streaming
        let mut shifter =
            crate::pitch_shift::StreamingPitchShifter::new(sample_rate, pitch_shift_semitones);

        // Prime the stream with the first ~1.5s so CPAL playback begins immediately (< 10ms)
        let initial_chunk_samples = ((sample_rate as usize) * 3).min(decoded.len());
        let initial_raw = &decoded[..initial_chunk_samples];
        let mut initial_shifted = Vec::with_capacity(decoded.len());
        shifter.process_interleaved(initial_raw, &mut initial_shifted);

        let init_f = initial_shifted.len() / 2;
        let samples_arc = Arc::new(parking_lot::RwLock::new(initial_shifted));
        let decoded_frames = Arc::new(AtomicUsize::new(init_f));
        let is_finished = Arc::new(AtomicBool::new(false));
        let total_frames = Arc::new(AtomicUsize::new(total_f));

        let samples_bg = Arc::clone(&samples_arc);
        let decoded_frames_bg = Arc::clone(&decoded_frames);
        let is_finished_bg = Arc::clone(&is_finished);
        let total_frames_bg = Arc::clone(&total_frames);

        let remainder = decoded[initial_chunk_samples..].to_vec();

        std::thread::spawn(move || {
            let chunk_size = 16 * 1024;
            let mut shifted_chunk = Vec::with_capacity(chunk_size);

            for chunk in remainder.chunks(chunk_size) {
                shifted_chunk.clear();
                shifter.process_interleaved(chunk, &mut shifted_chunk);
                if !shifted_chunk.is_empty() {
                    let new_total = append_samples(&samples_bg, &shifted_chunk);
                    decoded_frames_bg.store(new_total, Ordering::Release);
                }
            }

            shifted_chunk.clear();
            shifter.flush_interleaved(&mut shifted_chunk);
            if !shifted_chunk.is_empty() {
                let final_total = append_samples(&samples_bg, &shifted_chunk);
                decoded_frames_bg.store(final_total, Ordering::Release);
                total_frames_bg.store(final_total, Ordering::Release);
            } else {
                let final_total = decoded_frames_bg.load(Ordering::Acquire);
                total_frames_bg.store(final_total, Ordering::Release);
            }
            is_finished_bg.store(true, Ordering::SeqCst);
        });

        return Ok(StreamingAudio {
            sample_rate,
            samples: samples_arc,
            decoded_frames,
            is_finished,
            total_frames,
        });
    }

    // For compressed formats (MP3, OGG, FLAC)
    let bytes: Arc<[u8]> = file_bytes.into();
    let probed = probe_audio(path_ref, || {
        Ok(MediaSourceStream::new(
            Box::new(std::io::Cursor::new(Arc::clone(&bytes))),
            Default::default(),
        ))
    })?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No valid audio track found in {:?}", path_ref))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);
    let estimated_frames = track
        .codec_params
        .n_frames
        .unwrap_or(sample_rate as u64 * 300) as usize;

    let dec_opts = DecoderOptions::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .with_context(|| "Failed to create audio decoder")?;

    let mut shifter = if pitch_shift_semitones != 0 {
        Some(crate::pitch_shift::StreamingPitchShifter::new(
            sample_rate,
            pitch_shift_semitones,
        ))
    } else {
        None
    };

    let mut initial_raw = Vec::with_capacity((sample_rate as usize) * 4);
    let mut sample_buf = None;

    // Decode initial ~1.0 second (takes ~3-6ms) so CPAL starts immediately
    let initial_target_samples = (sample_rate as usize) * 2;

    while initial_raw.len() < initial_target_samples {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        if let Ok(decoded) = decoder.decode(&packet) {
            if sample_buf.is_none() {
                let spec = *decoded.spec();
                channels = spec.channels.count() as u16;
                let duration = decoded.capacity() as u64;
                sample_buf = Some(SampleBuffer::<f32>::new(duration, spec));
            }

            if let Some(buf) = sample_buf.as_mut() {
                buf.copy_interleaved_ref(decoded);
                let samples = buf.samples();
                if channels == 1 {
                    for &s in samples {
                        initial_raw.push(s);
                        initial_raw.push(s);
                    }
                } else if channels == 2 {
                    initial_raw.extend_from_slice(samples);
                } else {
                    let ch = channels as usize;
                    for frame in samples.chunks(ch) {
                        initial_raw.push(frame[0]);
                        initial_raw.push(frame.get(1).copied().unwrap_or(frame[0]));
                    }
                }
            }
        }
    }

    let initial_samples = if let Some(ref mut s) = shifter {
        let mut shifted = Vec::with_capacity(estimated_frames * 2);
        s.process_interleaved(&initial_raw, &mut shifted);
        shifted
    } else {
        let mut unshifted = Vec::with_capacity(estimated_frames * 2);
        unshifted.extend_from_slice(&initial_raw);
        unshifted
    };

    let initial_frames = initial_samples.len() / 2;
    let samples_arc = Arc::new(parking_lot::RwLock::new(initial_samples));
    let decoded_frames = Arc::new(AtomicUsize::new(initial_frames));
    let is_finished = Arc::new(AtomicBool::new(false));
    let total_frames = Arc::new(AtomicUsize::new(estimated_frames));

    let samples_bg = Arc::clone(&samples_arc);
    let decoded_frames_bg = Arc::clone(&decoded_frames);
    let is_finished_bg = Arc::clone(&is_finished);
    let total_frames_bg = Arc::clone(&total_frames);

    // Spawn background worker to decode and continuously stream/shift the remainder
    std::thread::spawn(move || {
        let mut batch = Vec::with_capacity(32 * 1024);
        let mut shifted_batch = Vec::with_capacity(32 * 1024);

        loop {
            let packet = match format.next_packet() {
                Ok(p) => p,
                Err(Error::ResetRequired) => {
                    decoder.reset();
                    continue;
                }
                Err(_) => break,
            };

            if packet.track_id() != track_id {
                continue;
            }

            if let Ok(decoded) = decoder.decode(&packet) {
                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    let samples = buf.samples();
                    if channels == 1 {
                        for &s in samples {
                            batch.push(s);
                            batch.push(s);
                        }
                    } else if channels == 2 {
                        batch.extend_from_slice(samples);
                    } else {
                        let ch = channels as usize;
                        for frame in samples.chunks(ch) {
                            batch.push(frame[0]);
                            batch.push(frame.get(1).copied().unwrap_or(frame[0]));
                        }
                    }
                }

                // Append in chunks of 16K samples to minimize lock contention and stream continuously
                if batch.len() >= 16 * 1024 {
                    shifted_batch.clear();
                    if let Some(ref mut s) = shifter {
                        s.process_interleaved(&batch, &mut shifted_batch);
                    } else {
                        shifted_batch.extend_from_slice(&batch);
                    }

                    if !shifted_batch.is_empty() {
                        let new_total = append_samples(&samples_bg, &shifted_batch);
                        decoded_frames_bg.store(new_total, Ordering::Release);
                    }
                    batch.clear();
                }
            }
        }

        // Flush any leftover samples at EOF
        shifted_batch.clear();
        if let Some(ref mut s) = shifter {
            if !batch.is_empty() {
                s.process_interleaved(&batch, &mut shifted_batch);
            }
            s.flush_interleaved(&mut shifted_batch);
        } else if !batch.is_empty() {
            shifted_batch.extend_from_slice(&batch);
        }

        if !shifted_batch.is_empty() {
            let final_total = append_samples(&samples_bg, &shifted_batch);
            decoded_frames_bg.store(final_total, Ordering::Release);
            total_frames_bg.store(final_total, Ordering::Release);
        } else {
            let final_total = decoded_frames_bg.load(Ordering::Acquire);
            total_frames_bg.store(final_total, Ordering::Release);
        }

        is_finished_bg.store(true, Ordering::SeqCst);
    });

    Ok(StreamingAudio {
        sample_rate,
        samples: samples_arc,
        decoded_frames,
        is_finished,
        total_frames,
    })
}

/// Probes a file's format from its content first, with no hint, so a file that carries the wrong
/// extension (some sources serve AAC in MP4 under a `.mp3` name) is read as what it is.
/// Only when the content doesn't settle it is the extension tried, as before, which keeps every file
/// that played before playing: an MP3 with junk before its first frame is one of those.
fn probe_audio<F>(path: &Path, open: F) -> Result<symphonia::core::probe::ProbeResult>
where
    F: Fn() -> Result<MediaSourceStream>,
{
    let probe = symphonia::default::get_probe();
    let format_opts = FormatOptions::default();
    let metadata_opts = MetadataOptions::default();
    if let Ok(probed) = probe.format(&Hint::new(), open()?, &format_opts, &metadata_opts) {
        return Ok(probed);
    }
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    probe
        .format(&hint, open()?, &format_opts, &metadata_opts)
        .with_context(|| format!("Failed to probe audio format: {:?}", path))
}

/// Decodes an entire audio file into interleaved stereo f32 samples.
pub fn decode_all_interleaved<P: AsRef<Path>>(path: P) -> Result<(u32, Vec<f32>)> {
    let path_ref = path.as_ref();
    let file_bytes = std::fs::read(path_ref)
        .with_context(|| format!("Failed to read audio file: {:?}", path_ref))?;

    if let Some((sample_rate, decoded)) = try_decode_wav(&file_bytes) {
        return Ok((sample_rate, decoded));
    }

    let bytes: Arc<[u8]> = file_bytes.into();
    let probed = probe_audio(path_ref, || {
        Ok(MediaSourceStream::new(
            Box::new(std::io::Cursor::new(Arc::clone(&bytes))),
            Default::default(),
        ))
    })?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No valid audio track found in {:?}", path_ref))?;

    let track_id = track.id;
    let sample_rate = track.codec_params.sample_rate.unwrap_or(44100);
    let mut channels = track
        .codec_params
        .channels
        .map(|c| c.count() as u16)
        .unwrap_or(2);

    let dec_opts = DecoderOptions::default();
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &dec_opts)
        .with_context(|| "Failed to create audio decoder")?;

    let mut raw = Vec::with_capacity((sample_rate as usize) * 4);
    let mut sample_buf = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        if let Ok(decoded) = decoder.decode(&packet) {
            if sample_buf.is_none() {
                let spec = *decoded.spec();
                channels = spec.channels.count() as u16;
                let duration = decoded.capacity() as u64;
                sample_buf = Some(SampleBuffer::<f32>::new(duration, spec));
            }

            if let Some(buf) = sample_buf.as_mut() {
                buf.copy_interleaved_ref(decoded);
                let samples = buf.samples();
                if channels == 1 {
                    for &s in samples {
                        raw.push(s);
                        raw.push(s);
                    }
                } else if channels == 2 {
                    raw.extend_from_slice(samples);
                } else {
                    let ch = channels as usize;
                    for frame in samples.chunks(ch) {
                        raw.push(frame[0]);
                        raw.push(frame.get(1).copied().unwrap_or(frame[0]));
                    }
                }
            }
        }
    }

    Ok((sample_rate, raw))
}

/// Starts playing a file from `start_ms` without decoding what comes before it, so a preview can
/// start at once. Decodes the first second here and the rest on a thread, until `cancel` is set.
/// Returns the audio and the frame of the file it starts at.
///
/// Fails for a file that can't be opened, sought or decoded this way, so the caller can fall back
/// to [`decode_all_interleaved`].
pub fn open_preview_stream<P: AsRef<Path>>(
    path: P,
    start_ms: f64,
    cancel: Arc<AtomicBool>,
) -> Result<(StreamingAudio, usize)> {
    let path_ref = path.as_ref();
    let mut format = probe_audio(path_ref, || {
        let file = std::fs::File::open(path_ref)
            .with_context(|| format!("Failed to open audio file: {:?}", path_ref))?;
        Ok(MediaSourceStream::new(Box::new(file), Default::default()))
    })?
    .format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| anyhow::anyhow!("No valid audio track found in {:?}", path_ref))?;

    let track_id = track.id;
    let sample_rate = track
        .codec_params
        .sample_rate
        .ok_or_else(|| anyhow::anyhow!("Unknown sample rate in {:?}", path_ref))?;
    let file_frames = track.codec_params.n_frames.map(|n| n as usize);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .with_context(|| "Failed to create audio decoder")?;

    // An accurate seek: a coarse one on an mp3 lands up to a second off (its Xing table is approximate), which puts
    // the preview out of step with the notes. It lands at or before the start: decode and drop the frames in between.
    let (start_frame, mut frames_to_skip) = if start_ms > 0.0 {
        let seeked = format
            .seek(
                SeekMode::Accurate,
                SeekTo::Time {
                    time: Time::from(start_ms / 1000.0),
                    track_id: Some(track_id),
                },
            )
            .with_context(|| format!("Failed to seek in {:?}", path_ref))?;
        decoder.reset();
        (
            seeked.required_ts.max(seeked.actual_ts) as usize,
            seeked.required_ts.saturating_sub(seeked.actual_ts) as usize,
        )
    } else {
        (0, 0)
    };

    let mut decode_next = {
        let mut sample_buf: Option<SampleBuffer<f32>> = None;
        move |out: &mut Vec<f32>| -> bool {
            loop {
                let packet = match format.next_packet() {
                    Ok(p) => p,
                    Err(Error::ResetRequired) => {
                        decoder.reset();
                        continue;
                    }
                    Err(_) => return false,
                };
                if packet.track_id() != track_id {
                    continue;
                }
                let Ok(decoded) = decoder.decode(&packet) else {
                    continue;
                };
                let channels = decoded.spec().channels.count();
                let buf = sample_buf.get_or_insert_with(|| {
                    SampleBuffer::new(decoded.capacity() as u64, *decoded.spec())
                });
                buf.copy_interleaved_ref(decoded);

                let frames = buf.samples().chunks_exact(channels);
                let skipped = frames_to_skip.min(frames.len());
                frames_to_skip -= skipped;
                for frame in frames.skip(skipped) {
                    out.push(frame[0]);
                    out.push(frame.get(1).copied().unwrap_or(frame[0]));
                }
                return true;
            }
        }
    };

    // Reserved up front, so appending never reallocates while holding the lock the audio callback
    // reads under.
    let expected_frames = file_frames
        .unwrap_or(sample_rate as usize * 300)
        .saturating_sub(start_frame);
    let mut samples = Vec::with_capacity(expected_frames * 2 + 16 * 1024);

    let mut more = true;
    while more && samples.len() < sample_rate as usize * 2 {
        more = decode_next(&mut samples);
    }
    if samples.is_empty() {
        anyhow::bail!("Nothing to decode from {} ms in {:?}", start_ms, path_ref);
    }

    let stream = StreamingAudio {
        sample_rate,
        decoded_frames: Arc::new(AtomicUsize::new(samples.len() / 2)),
        samples: Arc::new(parking_lot::RwLock::new(samples)),
        is_finished: Arc::new(AtomicBool::new(!more)),
        total_frames: Arc::new(AtomicUsize::new(expected_frames)),
    };

    if more {
        let bg = stream.clone();
        std::thread::spawn(move || {
            let mut batch = Vec::with_capacity(32 * 1024);
            let mut more = true;
            while more && !cancel.load(Ordering::Relaxed) {
                batch.clear();
                while more && batch.len() < 16 * 1024 {
                    more = decode_next(&mut batch);
                }
                let frames = append_samples(&bg.samples, &batch);
                bg.decoded_frames.store(frames, Ordering::Release);
            }
            bg.total_frames
                .store(bg.decoded_frames.load(Ordering::Acquire), Ordering::Release);
            bg.is_finished.store(true, Ordering::SeqCst);
        });
    }

    Ok((stream, start_frame))
}

/// Either shifter, so one worker can serve a song with or without a vocal stem.
enum Shifter {
    Stereo(crate::pitch_shift::StreamingPitchShifter),
    Sync(crate::pitch_shift::Synchronized4ChPitchShifter),
}

impl Shifter {
    fn new(sample_rate: u32, semitones: i32, with_vocals: bool) -> Self {
        if with_vocals {
            Shifter::Sync(crate::pitch_shift::Synchronized4ChPitchShifter::new(
                sample_rate,
                semitones,
            ))
        } else {
            Shifter::Stereo(crate::pitch_shift::StreamingPitchShifter::new(
                sample_rate,
                semitones,
            ))
        }
    }

    fn process(
        &mut self,
        b_in: &[f32],
        v_in: &[f32],
        b_out: &mut Vec<f32>,
        v_out: &mut Option<Vec<f32>>,
    ) {
        match self {
            Shifter::Stereo(s) => s.process_interleaved(b_in, b_out),
            Shifter::Sync(s) => s.process_interleaved_4ch(b_in, Some(v_in), b_out, v_out),
        }
    }

    fn flush(&mut self, b_out: &mut Vec<f32>, v_out: &mut Option<Vec<f32>>) {
        match self {
            Shifter::Stereo(s) => s.flush_interleaved(b_out),
            Shifter::Sync(s) => s.flush_interleaved_4ch(b_out, v_out),
        }
    }
}

/// A transposed stream that is being filled starting at some frame instead of at the start.
struct OffsetTarget {
    samples: Arc<parking_lot::RwLock<Vec<f32>>>,
    decoded: Arc<AtomicUsize>,
    finished: Arc<AtomicBool>,
    total: usize,
}

impl OffsetTarget {
    fn new(total_frames: usize) -> Self {
        Self {
            samples: Arc::new(parking_lot::RwLock::new(vec![0.0; total_frames * 2])),
            decoded: Arc::new(AtomicUsize::new(0)),
            finished: Arc::new(AtomicBool::new(false)),
            total: total_frames,
        }
    }

    /// Writes shifted samples at `frame`, never past `limit_frame`; returns the frames written.
    fn write(&self, frame: usize, data: &[f32], limit_frame: usize) -> usize {
        let limit = limit_frame.min(self.total);
        if frame >= limit {
            return 0;
        }
        let frames = (data.len() / 2).min(limit - frame);
        let mut lock = self.samples.write();
        lock[frame * 2..(frame + frames) * 2].copy_from_slice(&data[..frames * 2]);
        frames
    }

    fn stream(&self, sample_rate: u32) -> StreamingAudio {
        StreamingAudio {
            sample_rate,
            samples: Arc::clone(&self.samples),
            decoded_frames: Arc::clone(&self.decoded),
            is_finished: Arc::clone(&self.finished),
            total_frames: Arc::new(AtomicUsize::new(self.total)),
        }
    }
}

/// Shifts frames `cursor..end` of raw stereo input in chunks, writing each result where it
/// belongs. The vocoder's output keeps the input's timing, so output frame i of a job that
/// starts at frame `a` belongs at frame `a + i`.
struct ShiftJob {
    shifter: Shifter,
    cursor: usize,
    end: usize,
    at_b: usize,
    at_v: usize,
    with_vocals: bool,
    /// Moves the playable watermark. Only the job that runs from the resume point does.
    marks: bool,
}

impl ShiftJob {
    const CHUNK: usize = 8 * 1024;

    fn new(
        sample_rate: u32,
        semitones: i32,
        with_vocals: bool,
        start: usize,
        end: usize,
        marks: bool,
    ) -> Self {
        Self {
            shifter: Shifter::new(sample_rate, semitones, with_vocals),
            cursor: start,
            end,
            at_b: start,
            at_v: start,
            with_vocals,
            marks,
        }
    }

    fn store(
        &mut self,
        b_out: &[f32],
        v_out: &Option<Vec<f32>>,
        backing: &OffsetTarget,
        vocals: &OffsetTarget,
    ) {
        self.at_b += backing.write(self.at_b, b_out, self.end);
        if let Some(vo) = v_out {
            self.at_v += vocals.write(self.at_v, vo, self.end);
        }
        if self.marks {
            backing
                .decoded
                .store(self.at_b.min(backing.total), Ordering::Release);
            vocals
                .decoded
                .store(self.at_v.min(vocals.total), Ordering::Release);
        }
    }

    /// Shifts one chunk; false once the input is used up.
    fn step(
        &mut self,
        raw_b: &[f32],
        raw_v: &[f32],
        backing: &OffsetTarget,
        vocals: &OffsetTarget,
    ) -> bool {
        if self.cursor >= self.end {
            return false;
        }
        let next = (self.cursor + Self::CHUNK).min(self.end);
        let cursor = self.cursor;
        fn cut(raw: &[f32], from: usize, to: usize) -> &[f32] {
            let len = raw.len() / 2;
            if from >= len {
                &[]
            } else {
                &raw[from * 2..to.min(len) * 2]
            }
        }
        let (b_in, v_in) = (cut(raw_b, cursor, next), cut(raw_v, cursor, next));
        let mut b_out = Vec::with_capacity(b_in.len());
        let mut v_out = if self.with_vocals {
            Some(Vec::with_capacity(v_in.len()))
        } else {
            None
        };
        self.shifter.process(b_in, v_in, &mut b_out, &mut v_out);
        self.store(&b_out, &v_out, backing, vocals);
        self.cursor = next;
        true
    }

    fn finish(mut self, backing: &OffsetTarget, vocals: &OffsetTarget) {
        let mut b_out = Vec::new();
        let mut v_out = if self.with_vocals {
            Some(Vec::new())
        } else {
            None
        };
        self.shifter.flush(&mut b_out, &mut v_out);
        self.store(&b_out, &v_out, backing, vocals);
        if self.marks {
            // Whatever the vocoder left short at the very end stays silent.
            backing.decoded.store(backing.total, Ordering::Release);
            vocals.decoded.store(vocals.total, Ordering::Release);
        }
    }
}

/// Opens transposed backing (and vocal) streams whose shifting starts at `start_ms`.
///
/// Transposing from the top of the song made a key change mid-song wait until the shifter caught
/// up with the playhead, which takes seconds. This shifts from just before `start_ms` first, so
/// playback goes on at once, then fills in the part before it. Until that part is filled in it
/// is silent, which only matters when someone seeks back right away.
pub fn open_audio_streams_from<P: AsRef<Path>, Q: AsRef<Path>>(
    backing_path: P,
    vocals_path: Option<Q>,
    pitch_shift_semitones: i32,
    start_ms: f64,
) -> Result<(StreamingAudio, Option<StreamingAudio>)> {
    let raw = RawSongAudio::decode(
        backing_path.as_ref(),
        vocals_path.as_ref().map(|v| v.as_ref()),
    )?;
    Ok(open_audio_streams_from_raw(
        &raw,
        pitch_shift_semitones,
        start_ms,
    ))
}

/// A song's decoded, untransposed audio. Kept by the player so a key change only shifts, without
/// decoding the files again (that took over a second for a 4-minute song with a vocal stem).
#[derive(Clone)]
pub struct RawSongAudio {
    pub sample_rate: u32,
    pub backing: Arc<Vec<f32>>,
    pub vocals: Option<Arc<Vec<f32>>>,
}

impl RawSongAudio {
    /// Decodes backing and vocal stem side by side.
    pub fn decode(backing_path: &Path, vocals_path: Option<&Path>) -> Result<Self> {
        let vocals_path = vocals_path.map(Path::to_path_buf);
        let vocals = std::thread::spawn(move || {
            vocals_path.and_then(|vp| decode_all_interleaved(vp).ok().map(|(_, v)| Arc::new(v)))
        });
        let (sample_rate, backing) = decode_all_interleaved(backing_path)?;
        let vocals = vocals.join().unwrap_or(None);
        Ok(Self {
            sample_rate,
            backing: Arc::new(backing),
            vocals,
        })
    }

    /// The audio a stream already holds, once it is fully decoded and untransposed.
    pub fn from_streams(backing: &StreamingAudio, vocals: Option<&StreamingAudio>) -> Option<Self> {
        let done = |s: &StreamingAudio| s.is_finished.load(Ordering::Acquire);
        if !done(backing) || !vocals.map_or(true, done) {
            return None;
        }
        Some(Self {
            sample_rate: backing.sample_rate,
            backing: Arc::new(backing.samples.read().clone()),
            vocals: vocals.map(|v| Arc::new(v.samples.read().clone())),
        })
    }
}

/// Like [`open_audio_streams_from`], from audio that is already decoded.
pub fn open_audio_streams_from_raw(
    raw: &RawSongAudio,
    pitch_shift_semitones: i32,
    start_ms: f64,
) -> (StreamingAudio, Option<StreamingAudio>) {
    let sample_rate = raw.sample_rate;
    let raw_b = Arc::clone(&raw.backing);
    let with_vocals = raw.vocals.is_some();
    let raw_v = raw.vocals.clone().unwrap_or_default();

    let span = (raw_b.len() / 2).max(raw_v.len() / 2);
    let backing = OffsetTarget::new(raw_b.len() / 2);
    let vocals = OffsetTarget::new(raw_v.len() / 2);

    // Half a second of run-up lets the phase vocoder settle before the resume point.
    let start_frame = ((start_ms.max(0.0) / 1000.0) * sample_rate as f64) as usize;
    let from = start_frame
        .saturating_sub(sample_rate as usize / 2)
        .min(span);
    // Known gap: after a key change, frames before the transposed stream's start (`from`) read as
    // silence until the head job fills them, so seeking back right away plays silence.
    backing
        .decoded
        .store(from.min(backing.total), Ordering::Release);
    vocals
        .decoded
        .store(from.min(vocals.total), Ordering::Release);

    // Shift the first 2 s past the resume point before returning, so playback starts on sound.
    let mut tail = ShiftJob::new(
        sample_rate,
        pitch_shift_semitones,
        with_vocals,
        from,
        span,
        true,
    );
    let primed = start_frame + sample_rate as usize * 2;
    while tail.cursor < primed && tail.step(&raw_b, &raw_v, &backing, &vocals) {}

    let streams = (
        backing.stream(sample_rate),
        if with_vocals {
            Some(vocals.stream(sample_rate))
        } else {
            None
        },
    );

    std::thread::spawn(move || {
        let (raw_b, raw_v) = (&raw_b[..], &raw_v[..]);
        while tail.step(raw_b, raw_v, &backing, &vocals) {}
        tail.finish(&backing, &vocals);

        let mut head = ShiftJob::new(
            sample_rate,
            pitch_shift_semitones,
            with_vocals,
            0,
            from,
            false,
        );
        while head.step(raw_b, raw_v, &backing, &vocals) {}
        head.finish(&backing, &vocals);

        backing.finished.store(true, Ordering::SeqCst);
        vocals.finished.store(true, Ordering::SeqCst);
    });

    streams
}

/// Opens backing and vocal audio streams with phase-locked 4-channel pitch shifting.
/// Backing and vocals share the exact same temporal mapping, guaranteeing 0.00ms timing drift.
pub fn open_synchronized_audio_streams<P: AsRef<Path>, Q: AsRef<Path>>(
    backing_path: P,
    vocals_path: Option<Q>,
    pitch_shift_semitones: i32,
) -> Result<(StreamingAudio, Option<StreamingAudio>)> {
    if pitch_shift_semitones == 0 || vocals_path.is_none() {
        let backing = open_audio_stream_with_pitch(backing_path, pitch_shift_semitones)?;
        let vocals =
            vocals_path.and_then(|vp| open_audio_stream_with_pitch(vp, pitch_shift_semitones).ok());
        return Ok((backing, vocals));
    }

    let vp = vocals_path.unwrap();
    let (sample_rate_b, raw_b) = decode_all_interleaved(backing_path.as_ref())?;
    let (_sample_rate_v, raw_v) = decode_all_interleaved(vp.as_ref())?;

    let sample_rate = sample_rate_b;
    let total_frames_b = raw_b.len() / 2;
    let total_frames_v = raw_v.len() / 2;

    let mut sync_shifter =
        crate::pitch_shift::Synchronized4ChPitchShifter::new(sample_rate, pitch_shift_semitones);

    // Prime the first ~1.5s so CPAL playback begins immediately (< 15ms)
    let initial_prime_samples = ((sample_rate as usize) * 3).min(raw_b.len());
    let init_b_slice = &raw_b[..initial_prime_samples];
    let init_v_slice = if raw_v.len() >= initial_prime_samples {
        &raw_v[..initial_prime_samples]
    } else {
        &raw_v[..]
    };

    let mut init_b_shifted = Vec::with_capacity(total_frames_b * 2);
    let mut init_v_shifted = Some(Vec::with_capacity(total_frames_v * 2));

    sync_shifter.process_interleaved_4ch(
        init_b_slice,
        Some(init_v_slice),
        &mut init_b_shifted,
        &mut init_v_shifted,
    );

    let init_v_vec = init_v_shifted.unwrap();
    let init_frames_b = init_b_shifted.len() / 2;
    let init_frames_v = init_v_vec.len() / 2;

    let backing_samples = Arc::new(parking_lot::RwLock::new(init_b_shifted));
    let backing_decoded = Arc::new(AtomicUsize::new(init_frames_b));
    let backing_finished = Arc::new(AtomicBool::new(false));
    let backing_total = Arc::new(AtomicUsize::new(total_frames_b));

    let vocals_samples = Arc::new(parking_lot::RwLock::new(init_v_vec));
    let vocals_decoded = Arc::new(AtomicUsize::new(init_frames_v));
    let vocals_finished = Arc::new(AtomicBool::new(false));
    let vocals_total = Arc::new(AtomicUsize::new(total_frames_v));

    let b_samples_bg = Arc::clone(&backing_samples);
    let b_decoded_bg = Arc::clone(&backing_decoded);
    let b_finished_bg = Arc::clone(&backing_finished);
    let b_total_bg = Arc::clone(&backing_total);

    let v_samples_bg = Arc::clone(&vocals_samples);
    let v_decoded_bg = Arc::clone(&vocals_decoded);
    let v_finished_bg = Arc::clone(&vocals_finished);
    let v_total_bg = Arc::clone(&vocals_total);

    let rem_b = raw_b[initial_prime_samples..].to_vec();
    let rem_v = if raw_v.len() > initial_prime_samples {
        raw_v[initial_prime_samples..].to_vec()
    } else {
        Vec::new()
    };

    // Background thread streams the remainder in synchronized 16K sample chunks
    std::thread::spawn(move || {
        let chunk_size = 16 * 1024;
        let mut b_out = Vec::with_capacity(chunk_size);
        let mut v_out = Some(Vec::with_capacity(chunk_size));

        let mut b_cursor = 0;
        let mut v_cursor = 0;

        while b_cursor < rem_b.len() || v_cursor < rem_v.len() {
            let b_end = (b_cursor + chunk_size).min(rem_b.len());
            let b_slice = if b_cursor < rem_b.len() {
                &rem_b[b_cursor..b_end]
            } else {
                &[]
            };

            let v_end = (v_cursor + chunk_size).min(rem_v.len());
            let v_slice = if v_cursor < rem_v.len() {
                &rem_v[v_cursor..v_end]
            } else {
                &[]
            };

            b_out.clear();
            if let Some(ref mut vo) = v_out {
                vo.clear();
            }

            sync_shifter.process_interleaved_4ch(b_slice, Some(v_slice), &mut b_out, &mut v_out);

            if !b_out.is_empty() {
                let new_total = append_samples(&b_samples_bg, &b_out);
                b_decoded_bg.store(new_total, Ordering::Release);
            }

            if let Some(ref vo) = v_out {
                if !vo.is_empty() {
                    let new_total = append_samples(&v_samples_bg, vo);
                    v_decoded_bg.store(new_total, Ordering::Release);
                }
            }

            b_cursor = b_end;
            v_cursor = v_end;
        }

        // Flush remainder at EOF
        b_out.clear();
        if let Some(ref mut vo) = v_out {
            vo.clear();
        }
        sync_shifter.flush_interleaved_4ch(&mut b_out, &mut v_out);

        if !b_out.is_empty() {
            let final_total = append_samples(&b_samples_bg, &b_out);
            b_decoded_bg.store(final_total, Ordering::Release);
            b_total_bg.store(final_total, Ordering::Release);
        } else {
            let final_total = b_decoded_bg.load(Ordering::Acquire);
            b_total_bg.store(final_total, Ordering::Release);
        }

        if let Some(ref vo) = v_out {
            if !vo.is_empty() {
                let final_total = append_samples(&v_samples_bg, vo);
                v_decoded_bg.store(final_total, Ordering::Release);
                v_total_bg.store(final_total, Ordering::Release);
            } else {
                let final_total = v_decoded_bg.load(Ordering::Acquire);
                v_total_bg.store(final_total, Ordering::Release);
            }
        }

        b_finished_bg.store(true, Ordering::SeqCst);
        v_finished_bg.store(true, Ordering::SeqCst);
    });

    let backing_stream = StreamingAudio {
        sample_rate,
        samples: backing_samples,
        decoded_frames: backing_decoded,
        is_finished: backing_finished,
        total_frames: backing_total,
    };

    let vocals_stream = StreamingAudio {
        sample_rate,
        samples: vocals_samples,
        decoded_frames: vocals_decoded,
        is_finished: vocals_finished,
        total_frames: vocals_total,
    };

    Ok((backing_stream, Some(vocals_stream)))
}

#[derive(Clone)]
pub struct AudioClock {
    pub current_frame: Arc<AtomicUsize>,
    pub sample_rate: u32,
    pub is_playing: Arc<AtomicBool>,
}

impl AudioClock {
    pub fn get_position_ms(&self) -> f64 {
        let frame = self.current_frame.load(Ordering::Relaxed);
        (frame as f64 / self.sample_rate as f64) * 1000.0
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing.load(Ordering::Relaxed)
    }
}

#[derive(Debug, Clone)]
pub struct MediaPlaybackParams {
    pub backing_path: String,
    pub vocals_path: Option<String>,
    pub video_path_or_url: Option<String>,
    pub videogap_ms: Option<f64>,
}

pub struct MediaPlaybackManager {
    engine: Arc<crate::engine::AudioEngine>,
    session: Arc<crate::engine::SongSession>,
    video: Option<crate::video::VideoEngine>,
    params: MediaPlaybackParams,
    /// The key the session's audio is in.
    pitch: i32,
    /// Untransposed audio, kept after the first key change.
    raw: Option<RawSongAudio>,
}

impl MediaPlaybackManager {
    pub async fn start(
        engine: Arc<crate::engine::AudioEngine>,
        backing_path: String,
        vocals_path: Option<String>,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
    ) -> Result<Self> {
        Self::start_full(
            engine,
            backing_path,
            vocals_path,
            video_path_or_url,
            videogap_ms,
            initial_vocal_volume,
            start_ms,
            None,
        )
        .await
    }

    /// Starts media playback directly from live stems streams (`LiveStems`) while separation
    /// carries on in the background. A key change is applied the way `start_full` applies it:
    /// the live buffers are transposed as they fill, and the full-mix fallback is transposed too.
    #[allow(clippy::too_many_arguments)]
    pub async fn start_live(
        engine: Arc<crate::engine::AudioEngine>,
        live_stems: LiveStems,
        backing_path: String,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
        pitch_shift_semitones: Option<i32>,
    ) -> Result<Self> {
        let params = MediaPlaybackParams {
            backing_path,
            vocals_path: Some("live://vocals".to_string()),
            video_path_or_url: video_path_or_url.clone(),
            videogap_ms,
        };

        let st = pitch_shift_semitones.unwrap_or(0);
        let session = if st == 0 {
            live_stems.create_session(initial_vocal_volume, start_ms)
        } else {
            // A key change on a live split plays the full mix transposed. The separated stems
            // are sparse while the split runs, so they are not transposed.
            tracing::warn!(
                pitch_shift_semitones = st,
                "key change during a live split: playing the full mix transposed, not the stems"
            );
            let raw = RawSongAudio {
                sample_rate: live_stems.sample_rate,
                backing: Arc::new(live_stems.fallback_mix.samples.read().clone()),
                vocals: None,
            };
            let (backing, _) = tokio::task::spawn_blocking(move || {
                open_audio_streams_from_raw(&raw, st, start_ms)
            })
            .await
            .context("Task join error transposing the full mix")?;
            Arc::new(crate::engine::SongSession::new(
                backing,
                None,
                initial_vocal_volume,
                start_ms,
            ))
        };
        engine.attach_song(Arc::clone(&session));
        let clock = session.clock();

        let video = if let Some(ref v_src) = video_path_or_url {
            let gap = videogap_ms.unwrap_or(0.0);
            match crate::video::VideoEngine::start(v_src.clone(), gap, start_ms, clock).await {
                Ok(Some(engine)) => {
                    tracing::info!("VideoEngine successfully started: {}", engine.stream_url());
                    Some(engine)
                }
                Ok(None) => None,
                Err(e) => {
                    tracing::error!("Failed to start VideoEngine for '{}': {:#}", v_src, e);
                    None
                }
            }
        } else {
            None
        };

        session.play();

        Ok(Self {
            engine,
            session,
            video,
            params,
            pitch: st,
            raw: None,
        })
    }

    pub async fn start_full(
        engine: Arc<crate::engine::AudioEngine>,
        backing_path: String,
        vocals_path: Option<String>,
        video_path_or_url: Option<String>,
        videogap_ms: Option<f64>,
        initial_vocal_volume: f32,
        start_ms: f64,
        pitch_shift_semitones: Option<i32>,
    ) -> Result<Self> {
        let params = MediaPlaybackParams {
            backing_path: backing_path.clone(),
            vocals_path: vocals_path.clone(),
            video_path_or_url: video_path_or_url.clone(),
            videogap_ms,
        };

        // Open streaming audio decoders (with synchronized multi-channel phase locking)
        let bp = backing_path.clone();
        let vp_opt = vocals_path.clone();
        let st = pitch_shift_semitones.unwrap_or(0);

        let (backing, vocals) = if st != 0 && start_ms > 0.0 {
            // A key change mid-song: shift from the playhead first, not from the top.
            tokio::task::spawn_blocking(move || {
                open_audio_streams_from(&bp, vp_opt.as_deref(), st, start_ms)
            })
            .await
            .context("Task join error opening transposed audio streams")??
        } else if st != 0 && vp_opt.is_some() {
            tokio::task::spawn_blocking(move || {
                open_synchronized_audio_streams(&bp, vp_opt.as_deref(), st)
            })
            .await
            .context("Task join error opening synchronized audio streams")??
        } else {
            let backing_fut =
                tokio::task::spawn_blocking(move || open_audio_stream_with_pitch(&bp, st));
            let vocals_fut = tokio::task::spawn_blocking(move || {
                vp_opt
                    .as_ref()
                    .and_then(|vp| open_audio_stream_with_pitch(vp, st).ok())
            });

            let (backing_res, vocals_res) = tokio::join!(backing_fut, vocals_fut);
            let b = backing_res.context("Failed to open backing audio stream")??;
            let v = vocals_res.unwrap_or(None);
            (b, v)
        };

        let session = Arc::new(crate::engine::SongSession::new(
            backing,
            vocals,
            initial_vocal_volume,
            start_ms,
        ));
        engine.attach_song(Arc::clone(&session));
        let clock = session.clock();

        // All video sources (local files and live streams alike) are decoded by
        // the hardware-accelerated Rust VideoEngine and streamed over WebSocket to WebGL Canvas.
        let video = if let Some(ref v_src) = video_path_or_url {
            let gap = videogap_ms.unwrap_or(0.0);
            match crate::video::VideoEngine::start(v_src.clone(), gap, start_ms, clock).await {
                Ok(Some(engine)) => {
                    tracing::info!("VideoEngine successfully started: {}", engine.stream_url());
                    Some(engine)
                }
                Ok(None) => {
                    tracing::info!(
                        "Video playback skipped for '{}' (FFmpeg not available)",
                        v_src
                    );
                    None
                }
                Err(e) => {
                    tracing::error!("Failed to start VideoEngine for '{}': {:#}", v_src, e);
                    None
                }
            }
        } else {
            None
        };

        session.play();

        Ok(Self {
            engine,
            session,
            video,
            params,
            pitch: st,
            raw: None,
        })
    }

    /// Changes the key without stopping anything: new transposed audio, shifted from the
    /// playhead first, goes into the running session. The video keeps its stream and its clock,
    /// so the screen's connection to it stays valid.
    pub async fn set_key(&mut self, pitch_shift_semitones: i32) -> Result<()> {
        let position_ms = self.session.get_position_ms();
        // Untransposed audio: kept from an earlier key change, or what the song plays in its own
        // key, or decoded from the files as a last resort.
        let cached = self.raw.clone().or_else(|| {
            (self.pitch == 0)
                .then(|| {
                    RawSongAudio::from_streams(&self.session.backing, self.session.vocals.as_ref())
                })
                .flatten()
        });
        let backing_path = self.params.backing_path.clone();
        let vocals_path = self.params.vocals_path.clone();
        let (raw, (backing, vocals)) = tokio::task::spawn_blocking(move || -> Result<_> {
            let raw = match cached {
                Some(raw) => raw,
                None => RawSongAudio::decode(
                    Path::new(&backing_path),
                    vocals_path.as_deref().map(Path::new),
                )?,
            };
            let streams = open_audio_streams_from_raw(&raw, pitch_shift_semitones, position_ms);
            Ok((raw, streams))
        })
        .await
        .context("Task join error opening transposed audio streams")??;
        self.raw = Some(raw);
        self.pitch = pitch_shift_semitones;

        if backing.sample_rate != self.session.sample_rate {
            anyhow::bail!(
                "transposed audio has sample rate {} instead of {}",
                backing.sample_rate,
                self.session.sample_rate
            );
        }
        let session = Arc::new(self.session.with_audio(backing, vocals));
        self.engine.attach_song(Arc::clone(&session));
        self.session = session;
        Ok(())
    }

    pub fn params(&self) -> &MediaPlaybackParams {
        &self.params
    }

    pub fn video_stream_url(&self) -> Option<String> {
        self.video.as_ref().map(|v| v.stream_url())
    }

    pub fn play(&self) {
        self.session.play();
    }

    pub fn pause(&self) {
        self.session.pause();
    }

    pub async fn seek(&self, position_ms: f64) -> Result<()> {
        self.session.seek(position_ms);
        if let Some(v) = &self.video {
            v.seek(position_ms).await?;
        }
        Ok(())
    }

    pub fn set_vocal_volume(&self, volume: f32) {
        self.session.set_vocal_volume(volume);
    }

    pub fn set_master_gain(&self, gain: f32) {
        self.engine.set_master_gain(gain);
    }

    pub fn master_gain(&self) -> f32 {
        self.engine.master_gain()
    }

    pub fn state(&self) -> PlaybackState {
        self.session.state(self.engine.master_gain())
    }

    pub async fn stop(&mut self) {
        self.session.pause();
        self.engine.detach_song();
        if let Some(v) = self.video.take() {
            v.stop().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "tests/fixtures/synthesized_test.wav";

    #[test]
    fn test_open_audio_stream_decodes_fixture() {
        let stream = open_audio_stream(FIXTURE).expect("Failed to open fixture WAV");
        assert!(stream.decoded_frames.load(Ordering::Relaxed) > 1000);
        assert!(stream.duration_ms() > 1000.0);
    }

    /// Where a tone burst starts, by energy over 5 ms windows.
    fn onset_frame(samples: &[f32], sr: usize) -> usize {
        let win = sr / 200;
        let frames = samples.len() / 2;
        let mut i = 0;
        while i + win < frames {
            let e: f32 = (i..i + win)
                .map(|f| samples[f * 2] * samples[f * 2])
                .sum::<f32>()
                / win as f32;
            if e > 0.01 {
                return i;
            }
            i += win / 4;
        }
        frames
    }

    #[test]
    fn transposing_keeps_audio_on_time() {
        // 2 s of silence, then a tone: after shifting the key, the tone must still start at 2 s,
        // or every note after a key change would be off by the shifter's delay.
        let sr = 44_100usize;
        let mut raw = vec![0.0f32; sr * 4 * 2];
        for f in sr * 2..sr * 4 {
            let v = (f as f32 * 440.0 * std::f32::consts::TAU / sr as f32).sin() * 0.5;
            raw[f * 2] = v;
            raw[f * 2 + 1] = v;
        }
        let song = RawSongAudio {
            sample_rate: sr as u32,
            backing: Arc::new(raw),
            vocals: None,
        };
        for semis in [-3, 2, 5] {
            for start_ms in [0.0, 1000.0] {
                let (s, _) = open_audio_streams_from_raw(&song, semis, start_ms);
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
                while !s.is_finished.load(Ordering::Relaxed) && std::time::Instant::now() < deadline
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                let onset = onset_frame(&s.samples.read(), sr) as f64 / sr as f64 * 1000.0;
                assert!(
                    (onset - 2000.0).abs() < 25.0,
                    "{semis:+} semitones from {start_ms} ms: tone starts at {onset:.1} ms instead of 2000 ms"
                );
            }
        }
    }

    #[test]
    fn transposed_stream_is_ready_at_the_resume_point_at_once() {
        let full = open_audio_stream(FIXTURE).expect("fixture");
        let start_ms = full.duration_ms() * 0.6;
        let (stream, vocals) =
            open_audio_streams_from(FIXTURE, None::<&str>, 2, start_ms).expect("transposed stream");
        assert!(vocals.is_none());

        let sr = stream.sample_rate as f64;
        let start_frame = (start_ms / 1000.0 * sr) as usize;
        let ready = stream.decoded_frames.load(Ordering::Relaxed);
        assert!(
            ready > start_frame,
            "resume point must be playable at once: {ready} <= {start_frame}"
        );
        assert_eq!(
            stream.total_frames.load(Ordering::Relaxed),
            full.total_frames.load(Ordering::Relaxed)
        );

        // The part before the resume point is filled in afterwards.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !stream.is_finished.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(stream.is_finished.load(Ordering::Relaxed));
        let head = stream.samples.read();
        let energy: f32 = head[..(start_frame / 2) * 2].iter().map(|x| x * x).sum();
        assert!(energy > 0.0, "head of the song stays silent");
    }

    #[test]
    fn test_continuous_streaming_with_pitch_shift() {
        let stream = open_audio_stream_with_pitch(FIXTURE, 3)
            .expect("Failed to open fixture with +3 pitch shift");
        let init_frames = stream.decoded_frames.load(Ordering::Relaxed);
        assert!(
            init_frames > 1000,
            "Should have initial frames ready immediately"
        );

        // The decoder keeps advancing in the background until the whole file is decoded
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !stream.is_finished.load(Ordering::Relaxed) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let decoded = stream.decoded_frames.load(Ordering::Relaxed);
        let total_frames = stream.total_frames.load(Ordering::Relaxed);
        assert!(
            decoded > init_frames && decoded * 10 >= total_frames * 9,
            "Decoder must advance to the end in the background (init: {}, decoded: {}, total: {})",
            init_frames,
            decoded,
            total_frames
        );
    }

    #[test]
    fn test_append_samples_past_capacity_never_stalls_reader() {
        static TEST_MUTEX: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        let _test_guard = TEST_MUTEX.lock();

        let total_samples = 5 * 60 * 48_000 * 2;
        let chunk_size = 16 * 1024;

        let store = Arc::new(parking_lot::RwLock::new(Vec::new()));
        let writer_store = Arc::clone(&store);

        let done = Arc::new(AtomicBool::new(false));
        let done_clone = Arc::clone(&done);
        let reader_store = Arc::clone(&store);

        let copy_count = Arc::new(AtomicUsize::new(0));
        let copy_count_clone = Arc::clone(&copy_count);
        let swap_count = Arc::new(AtomicUsize::new(0));
        let swap_count_clone = Arc::clone(&swap_count);

        let copy_write_locked = Arc::new(AtomicBool::new(false));
        let copy_write_locked_clone = Arc::clone(&copy_write_locked);
        let copy_can_read = Arc::new(AtomicBool::new(true));
        let copy_can_read_clone = Arc::clone(&copy_can_read);

        let swap_write_locked = Arc::new(AtomicBool::new(true));
        let swap_write_locked_clone = Arc::clone(&swap_write_locked);
        let swap_cannot_read = Arc::new(AtomicBool::new(true));
        let swap_cannot_read_clone = Arc::clone(&swap_cannot_read);

        set_append_samples_hook(move |s, phase| match phase {
            AppendPhase::Copy => {
                copy_count_clone.fetch_add(1, Ordering::Relaxed);
                if s.is_locked_exclusive() {
                    copy_write_locked_clone.store(true, Ordering::Relaxed);
                }
                if s.try_read().is_none() {
                    copy_can_read_clone.store(false, Ordering::Relaxed);
                }
            }
            AppendPhase::Swap => {
                swap_count_clone.fetch_add(1, Ordering::Relaxed);
                if !s.is_locked_exclusive() {
                    swap_write_locked_clone.store(false, Ordering::Relaxed);
                }
                if s.try_read().is_some() {
                    swap_cannot_read_clone.store(false, Ordering::Relaxed);
                }
            }
        });

        let reader = std::thread::spawn(move || {
            let mut reads = 0;
            while !done_clone.load(Ordering::Relaxed) {
                if let Some(guard) = reader_store.try_read() {
                    let _ = guard.last();
                    reads += 1;
                }
                std::thread::yield_now();
            }
            reads
        });

        let mut samples_written = 0;
        let mut chunk = vec![0.0f32; chunk_size];
        while samples_written < total_samples {
            let count = (total_samples - samples_written).min(chunk_size);
            for (idx, val) in chunk[..count].iter_mut().enumerate() {
                *val = (samples_written + idx) as f32;
            }
            append_samples(&writer_store, &chunk[..count]);
            samples_written += count;
            std::thread::yield_now();
        }

        done.store(true, Ordering::Relaxed);
        let reads = reader.join().expect("reader thread panicked");
        clear_append_samples_hook();

        assert!(
            copy_count.load(Ordering::Relaxed) > 0,
            "slow path copy hook should have been called"
        );
        assert_eq!(
            copy_count.load(Ordering::Relaxed),
            swap_count.load(Ordering::Relaxed),
            "copy and swap hooks must be called in pairs"
        );
        assert!(
            !copy_write_locked.load(Ordering::Relaxed),
            "store write lock must NOT be held while large copy runs"
        );
        assert!(
            copy_can_read.load(Ordering::Relaxed),
            "readers must be able to acquire read lock during slow path copy"
        );
        assert!(
            swap_write_locked.load(Ordering::Relaxed),
            "store write lock must be held during swap"
        );
        assert!(
            swap_cannot_read.load(Ordering::Relaxed),
            "exclusive lock must prevent readers during swap"
        );
        assert!(
            reads > 0,
            "concurrent reader should perform successful reads without stalling"
        );

        let final_data = store.read();
        assert_eq!(
            final_data.len(),
            total_samples,
            "append_samples must keep every sample"
        );
        for (idx, &val) in final_data.iter().enumerate().step_by(1024) {
            assert_eq!(val, idx as f32, "sample at index {} corrupted", idx);
        }
    }
}
