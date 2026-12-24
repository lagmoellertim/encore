//! Streaming FFmpeg NV12 video decoder feeding Rune's GPU `NativeSurface` directly.
//!
//! Zero GStreamer, zero AVFoundation, zero MediaFoundation, zero local WebSocket, zero JPEG
//! encode/decode: FFmpeg pipes raw biplanar NV12 frames straight into recycled Rust buffers and
//! `NativeSurface::push_bytes_with_recycler`. Frame presentation tracks `AudioClock` (with
//! `VIDEOGAP`, pause, seek, and baked-in black bar cropping via `crop_insets` on the GPU).

use encore_audio::video::{ffmpeg_path, os_hwaccel_name};
use encore_audio::video_bars::{cached_video_bars, VideoFileKey};
use parking_lot::Mutex;
use rune::native_surface::{ByteFrame, ColorInfo, Format, PlaneRecycler};
use rune::NativeSurface;
use std::collections::VecDeque;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

/// Frames decoded ahead.
const QUEUED: usize = 8;

/// What ffmpeg says about a video: its size and its own frame rate (forcing 30 fps on a 25 fps video repeats every
/// fifth frame, a visible judder).
fn parse_video(description: &str) -> Option<(u32, u32, f64)> {
    let line = description.lines().find(|l| l.contains("Video:"))?;
    let size = line.split([' ', ',']).find_map(|t| {
        let (w, h) = t.split_once('x')?;
        Some((w.parse::<u32>().ok().filter(|w| *w > 15)?, h.parse::<u32>().ok().filter(|h| *h > 15)?))
    })?;
    let at = line.find(" fps")?;
    let fps: f64 = line[..at].rsplit([' ', ',']).next()?.parse().ok()?;
    (fps.is_finite() && fps > 0.0).then_some((size.0, size.1, fps.clamp(5.0, 60.0)))
}

/// The picture without its baked-in black bars, and its size on the way to the screen: its own, at most Full HD.
fn crop_and_size(w: u32, h: u32, bars: Option<(f64, f64)>) -> ([u32; 4], (u32, u32)) {
    let (bx, by) = bars.unwrap_or_default();
    let (x, y) = ((w as f64 * bx.clamp(0.0, 0.4)).round() as u32 & !1, (h as f64 * by.clamp(0.0, 0.4)).round() as u32 & !1);
    let (cw, ch) = ((w - 2 * x) & !1, (h - 2 * y) & !1);
    let k = (1920.0 / cw as f64).min(1080.0 / ch as f64).min(1.0);
    let even = |v: u32| (((v as f64 * k) / 2.0).round() as u32 * 2).max(2);
    ([cw, ch, x, y], (even(cw), even(ch)))
}

fn ffmpeg_command(ffmpeg: &std::path::Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(ffmpeg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd
}

/// Reusable NV12 planes, so streaming doesn't allocate for every frame.
#[derive(Default)]
struct Nv12Pool {
    free: Mutex<Vec<[Vec<u8>; 2]>>,
}

impl Nv12Pool {
    fn take(&self, w: u32, h: u32) -> [Vec<u8>; 2] {
        let y = (w * h) as usize;
        let mut buf = self.free.lock().pop().unwrap_or_default();
        buf[0].resize(y, 0);
        buf[1].resize(y / 2, 0);
        buf
    }
}

impl PlaneRecycler for Nv12Pool {
    fn recycle(&self, planes: [Vec<u8>; 2]) {
        let mut free = self.free.lock();
        if free.len() < QUEUED + 4 {
            free.push(planes);
        }
    }
}

struct QueuedNv12Frame {
    size: (u32, u32),
    song_ms: f64,
    frame_id: u64,
    planes: [Vec<u8>; 2],
}

/// Active FFmpeg NV12 video stream synced to an `AudioClock` or manual song time.
pub struct FfmpegVideoStream {
    surface: NativeSurface,
    queue: Arc<Mutex<VecDeque<QueuedNv12Frame>>>,
    stop: Arc<AtomicBool>,
    child: Arc<Mutex<Option<Child>>>,
    pool: Arc<Nv12Pool>,
    next_id: AtomicU64,
    last_presented_id: AtomicU64,
    worker: Option<JoinHandle<()>>,
}

impl FfmpegVideoStream {
    /// Starts decoding from `start_ms` of the song, all of it in the background.
    pub fn start(source_path: &str, videogap_ms: f64, start_ms: f64) -> Result<Self, String> {
        let ffmpeg = ffmpeg_path().ok_or_else(|| "FFmpeg not found on system PATH".to_string())?;
        let source = source_path.to_string();
        let queue = Arc::new(Mutex::new(VecDeque::<QueuedNv12Frame>::with_capacity(QUEUED)));
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let pool = Arc::new(Nv12Pool::default());
        let worker = {
            let (queue, stop, child, pool) = (queue.clone(), stop.clone(), child.clone(), pool.clone());
            thread::Builder::new()
                .name("encore-ffmpeg-nv12".into())
                .spawn(move || {
                    // Where the graphics chip can't decode it, the processor does
                    for hw in [os_hwaccel_name(), None] {
                        if decode(&ffmpeg, &source, videogap_ms, start_ms, hw, &queue, &stop, &child, &pool) || hw.is_none() {
                            break;
                        }
                    }
                })
                .map_err(|e| format!("Failed to spawn ffmpeg reader thread: {e}"))?
        };
        Ok(Self {
            surface: NativeSurface::new(),
            queue,
            stop,
            child,
            pool,
            next_id: AtomicU64::new(1),
            last_presented_id: AtomicU64::new(0),
            worker: Some(worker),
        })
    }

    pub fn surface(&self) -> &NativeSurface {
        &self.surface
    }

    /// Presents the latest decoded frame whose `song_ms <= target_ms` and recycles superseded ones.
    /// Returns `true` if a new frame was pushed to the GPU surface.
    pub fn present_for_song_ms(&self, target_ms: f64) -> bool {
        let chosen = {
            let mut q = self.queue.lock();
            let mut latest: Option<QueuedNv12Frame> = None;
            while let Some(front) = q.front() {
                if front.song_ms <= target_ms {
                    if let Some(prev) = latest.replace(q.pop_front().unwrap()) {
                        self.pool.recycle(prev.planes);
                    }
                } else {
                    break;
                }
            }
            // Before the first frame's timestamp, still present frame 1 so there is no blank flash.
            if latest.is_none() && self.last_presented_id.load(Ordering::Relaxed) == 0 {
                latest = q.pop_front();
            }
            latest
        };

        if let Some(frame) = chosen {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            let recycler: Arc<dyn PlaneRecycler> = self.pool.clone();
            let ok = self
                .surface
                .push_bytes_with_recycler(
                    ByteFrame::new(
                        frame.size.0,
                        frame.size.1,
                        Format::Nv12Video,
                        ColorInfo::default(),
                        frame.planes,
                    ),
                    id,
                    recycler,
                )
                .is_ok();
            if ok {
                self.last_presented_id.store(frame.frame_id, Ordering::Relaxed);
                return true;
            }
        }
        false
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(mut child) = self.child.lock().take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        let mut q = self.queue.lock();
        while let Some(frame) = q.pop_front() {
            self.pool.recycle(frame.planes);
        }
    }
}

impl Drop for FfmpegVideoStream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Reads the frames into the queue until the end. False when not one came.
#[allow(clippy::too_many_arguments)]
fn decode(
    ffmpeg: &std::path::Path,
    source: &str,
    videogap_ms: f64,
    start_ms: f64,
    hwaccel: Option<&str>,
    queue: &Mutex<VecDeque<QueuedNv12Frame>>,
    stop: &AtomicBool,
    slot: &Mutex<Option<Child>>,
    pool: &Nv12Pool,
) -> bool {
    let about = ffmpeg_command(ffmpeg).args(["-hide_banner", "-i", source]).stdin(Stdio::null()).output();
    let Some((w, h, fps)) = about.ok().and_then(|o| parse_video(&String::from_utf8_lossy(&o.stderr))) else {
        tracing::warn!("ffmpeg can't read the video {source}");
        return true;
    };
    let bars = VideoFileKey::of(source).and_then(|k| cached_video_bars(&k)).map(|b| (b.x, b.y));
    let ([cw, ch, cx, cy], size) = crop_and_size(w, h, bars);
    let from_s = (start_ms + videogap_ms).max(0.0) / 1000.0;
    let mut cmd = ffmpeg_command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if let Some(hw) = hwaccel {
        cmd.args(["-hwaccel", hw]);
    }
    cmd.args(["-ss", &format!("{from_s:.3}"), "-i", source, "-an", "-vf"])
        .arg(format!("fps={fps},crop={cw}:{ch}:{cx}:{cy},scale={}:{}", size.0, size.1))
        .args(["-f", "rawvideo", "-pix_fmt", "nv12", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else { return true };
    let Some(mut out) = child.stdout.take() else { return true };
    if let Some(mut old) = slot.lock().replace(child) {
        let _ = old.wait();
    }
    let origin_ms = from_s * 1000.0 - videogap_ms;
    let mut n: u64 = 0;
    while !stop.load(Ordering::Relaxed) {
        if queue.lock().len() >= QUEUED {
            thread::sleep(std::time::Duration::from_millis(6));
            continue;
        }
        let mut planes = pool.take(size.0, size.1);
        let read = out.read_exact(&mut planes[0]).and_then(|_| out.read_exact(&mut planes[1]));
        if read.is_err() {
            pool.recycle(planes);
            return n > 0 || stop.load(Ordering::Relaxed);
        }
        let song_ms = origin_ms + n as f64 * 1000.0 / fps;
        n += 1;
        queue.lock().push_back(QueuedNv12Frame { size, song_ms, frame_id: n, planes });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_size_and_rate() {
        let d = "  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1920x1080 [SAR 1:1 DAR 16:9], 4970 kb/s, 25 fps, 25 tbr";
        assert_eq!(parse_video(d), Some((1920, 1080, 25.0)));
        assert_eq!(parse_video("Stream #0:0: Video: vp9, yuv420p, 640x344, 23.98 fps"), Some((640, 344, 23.98)));
        assert_eq!(parse_video("Audio: aac"), None);
    }

    #[test]
    fn cuts_bars_and_fits_full_hd() {
        assert_eq!(crop_and_size(1920, 1080, None), ([1920, 1080, 0, 0], (1920, 1080)));
        assert_eq!(crop_and_size(1280, 720, Some((0.0, 0.125))), ([1280, 540, 0, 90], (1280, 540)));
        assert_eq!(crop_and_size(3840, 2160, None).1, (1920, 1080));
    }
}
