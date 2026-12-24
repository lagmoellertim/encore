//! Streaming FFmpeg NV12 video decoder feeding Rune's GPU `NativeSurface` directly.
//!
//! Zero GStreamer, zero AVFoundation, zero MediaFoundation, zero local WebSocket, zero JPEG
//! encode/decode: FFmpeg pipes raw biplanar NV12 frames straight into recycled Rust buffers and
//! `NativeSurface::push_bytes_with_recycler`. Frame presentation tracks `AudioClock` (with
//! `VIDEOGAP`, pause, seek, and baked-in black bar cropping via `crop_insets` on the GPU).

use encore_audio::video::{ffmpeg_path, os_hwaccel_name};
use encore_audio::video_bars::measure_video_bars;
use parking_lot::Mutex;
use rune::native_surface::{ByteFrame, ColorInfo, Format, PlaneRecycler};
use rune::NativeSurface;
use std::collections::VecDeque;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How long the first frame waits for the bars measured from the video's keyframes: usually Get Ready has measured
/// them already, otherwise it takes a second or so. With bars left in, the picture would keep them for the whole song.
const BARS_WAIT: Duration = Duration::from_secs(10);
/// Bars thinner than this share are left alone (`BAR_MIN` in videoBackdropUtils.ts).
const BAR_MIN: f64 = 0.01;

/// Where the measuring runs: a scan is shared by all who wait for it, so it can't end with one of them.
static RUNTIME: OnceLock<tokio::runtime::Handle> = OnceLock::new();

pub fn set_runtime(handle: tokio::runtime::Handle) {
    let _ = RUNTIME.set(handle);
}

/// The bars baked into a video, kept from before or measured now. None when they can't be told, or `stop` came first.
fn bars_of(ffmpeg: &std::path::Path, source: &str, stop: &AtomicBool) -> Option<(f64, f64)> {
    let (tx, rx) = mpsc::channel();
    let (bin, path) = (ffmpeg.to_path_buf(), source.to_string());
    RUNTIME.get()?.spawn(async move {
        let _ = tx.send(measure_video_bars(&bin, &path).await);
    });
    let since = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(15)) {
            Ok(bars) => return bars.map(|b| (b.x, b.y)),
            Err(mpsc::RecvTimeoutError::Timeout) if since.elapsed() < BARS_WAIT => {}
            Err(_) => {
                tracing::warn!("The black bars of {source} were not measured in time");
                return None;
            }
        }
    }
    None
}

/// Frames decoded ahead.
const QUEUED: usize = 8;

/// What ffmpeg says about a video: its size and its own frame rate (forcing 30 fps on a 25 fps video repeats every
/// fifth frame, a visible judder).
fn parse_video(description: &str) -> Option<(u32, u32, f64)> {
    let line = description.lines().find(|l| l.contains("Video:"))?;
    let size = line.split([' ', ',']).find_map(|t| {
        let (w, h) = t.split_once('x')?;
        Some((
            w.parse::<u32>().ok().filter(|w| *w > 15)?,
            h.parse::<u32>().ok().filter(|h| *h > 15)?,
        ))
    })?;
    let at = line.find(" fps")?;
    let fps: f64 = line[..at].rsplit([' ', ',']).next()?.parse().ok()?;
    (fps.is_finite() && fps > 0.0).then_some((size.0, size.1, fps.clamp(5.0, 60.0)))
}

/// The picture without its baked-in black bars, and its size on the way to the screen: its own, at most Full HD.
fn crop_and_size(w: u32, h: u32, bars: Option<(f64, f64)>) -> ([u32; 4], (u32, u32)) {
    let (bx, by) = bars.unwrap_or_default();
    let (bx, by) = (
        if bx < BAR_MIN { 0.0 } else { bx },
        if by < BAR_MIN { 0.0 } else { by },
    );
    let (x, y) = (
        (w as f64 * bx.clamp(0.0, 0.4)).round() as u32 & !1,
        (h as f64 * by.clamp(0.0, 0.4)).round() as u32 & !1,
    );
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
    /// The same video small, blurred and dimmed, for the room the picture leaves free.
    soft: NativeSurface,
    soft_blur: Mutex<Option<SoftBlur>>,
    /// The size of the frame on show.
    size: Mutex<Option<(u32, u32)>>,
    started: Instant,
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
        let queue = Arc::new(Mutex::new(VecDeque::<QueuedNv12Frame>::with_capacity(
            QUEUED,
        )));
        let stop = Arc::new(AtomicBool::new(false));
        let child = Arc::new(Mutex::new(None));
        let pool = Arc::new(Nv12Pool::default());
        let worker = {
            let (queue, stop, child, pool) =
                (queue.clone(), stop.clone(), child.clone(), pool.clone());
            thread::Builder::new()
                .name("encore-ffmpeg-nv12".into())
                .spawn(move || {
                    let bars = bars_of(&ffmpeg, &source, &stop);
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // Where the graphics chip can't decode it, the processor does
                    for hw in [os_hwaccel_name(), None] {
                        if decode(
                            &ffmpeg,
                            &source,
                            bars,
                            videogap_ms,
                            start_ms,
                            hw,
                            &queue,
                            &stop,
                            &child,
                            &pool,
                        ) || hw.is_none()
                        {
                            break;
                        }
                    }
                })
                .map_err(|e| format!("Failed to spawn ffmpeg reader thread: {e}"))?
        };
        Ok(Self {
            surface: NativeSurface::new(),
            soft: NativeSurface::new(),
            soft_blur: Mutex::new(None),
            size: Mutex::new(None),
            started: Instant::now(),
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

    pub fn soft_surface(&self) -> &NativeSurface {
        &self.soft
    }

    /// Whether the picture has been on its way for so long that something else should show meanwhile.
    pub fn gave_up_waiting(&self) -> bool {
        self.size.lock().is_none() && self.started.elapsed() > Duration::from_secs(3)
    }

    /// How the picture lies on a screen of this size. None before the first frame.
    pub fn fitted(&self, screen: (f32, f32)) -> Option<Fitted> {
        self.size.lock().map(|size| fit_video(screen, size))
    }

    /// Presents the latest decoded frame whose `song_ms <= target_ms` and recycles superseded ones.
    /// Returns `true` if a new frame was pushed to the GPU surface. With `still` the blur around it keeps its first frame.
    pub fn present_for_song_ms(&self, target_ms: f64, screen: (f32, f32), still: bool) -> bool {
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
            *self.size.lock() = Some(frame.size);
            if !fit_video(screen, frame.size).fills() {
                let mut soft = self.soft_blur.lock();
                if !(still && soft.is_some()) {
                    let small = soft
                        .get_or_insert_with(SoftBlur::default)
                        .blend(&frame.planes, frame.size);
                    let small = ByteFrame::new(
                        SOFT_W as u32,
                        SOFT_H as u32,
                        Format::Rgbx,
                        ColorInfo::default(),
                        [small, Vec::new()],
                    );
                    if let Err(e) = self.soft.push_bytes(small, id) {
                        tracing::warn!("the blur around the video: {e}");
                    }
                }
            }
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
                self.last_presented_id
                    .store(frame.frame_id, Ordering::Relaxed);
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

/// Where a video lies on the screen, in the screen's units (`computeFittedVideoGeometry` in videoBackdropUtils.ts).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fitted {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Fitted {
    pub fn fills(&self) -> bool {
        self.x < 0.5 && self.y < 0.5
    }
}

/// How far a picture's shape may be from the screen's and still fill it, cut at its edges.
const FILL_TOLERANCE: f32 = 0.06;

fn fit_video(screen: (f32, f32), video: (u32, u32)) -> Fitted {
    let (kx, ky) = (screen.0 / video.0 as f32, screen.1 / video.1 as f32);
    let k = if (ky / kx - 1.0).abs() <= FILL_TOLERANCE {
        kx.max(ky)
    } else {
        kx.min(ky)
    };
    let (w, h) = ((video.0 as f32 * k).round(), (video.1 as f32 * k).round());
    Fitted {
        x: (screen.0 - w) / 2.0,
        y: (screen.1 - h) / 2.0,
        w,
        h,
    }
}

const SOFT_W: usize = 160;
const SOFT_H: usize = 90;

/// The soft blur of the web version (design-system/softBlur.ts): the frames drawn small and blended over about a
/// second, then blurred, dimmed to 55 % and with 120 % colour.
#[derive(Default)]
struct SoftBlur {
    blended: Vec<[f32; 3]>,
    last: Option<Instant>,
}

impl SoftBlur {
    /// Blends a frame in and gives the small picture to show, as RGBX.
    fn blend(&mut self, planes: &[Vec<u8>; 2], size: (u32, u32)) -> Vec<u8> {
        let alpha = match self.last.replace(Instant::now()) {
            // 5 % for a sixtieth of a second, by elapsed time
            Some(last) => 1.0 - 0.95f32.powf(last.elapsed().as_secs_f32().min(0.25) * 60.0),
            None => 1.0,
        };
        self.blended.resize(SOFT_W * SOFT_H, [0.0; 3]);
        let (w, h) = (size.0 as usize, size.1 as usize);
        // Pixels of the frame for one small pixel, the frame filling the small picture
        let step = (w as f32 / SOFT_W as f32).min(h as f32 / SOFT_H as f32);
        let (left, top) = (
            (w as f32 - step * SOFT_W as f32) / 2.0,
            (h as f32 - step * SOFT_H as f32) / 2.0,
        );
        for (i, px) in self.blended.iter_mut().enumerate() {
            let (cx, cy) = (
                left + (i % SOFT_W) as f32 * step,
                top + (i / SOFT_W) as f32 * step,
            );
            let mut yuv = [0.0f32; 3];
            for k in 0..16 {
                let x = ((cx + step * ((k % 4) as f32 + 0.5) / 4.0) as usize).min(w - 1);
                let y = ((cy + step * ((k / 4) as f32 + 0.5) / 4.0) as usize).min(h - 1);
                let uv = (y / 2) * w + (x & !1);
                yuv[0] += planes[0][y * w + x] as f32;
                yuv[1] += planes[1][uv] as f32;
                yuv[2] += planes[1][uv + 1] as f32;
            }
            // BT.709, video range
            let (y, u, v) = (
                (yuv[0] / 16.0 - 16.0) * 1.1644,
                yuv[1] / 16.0 - 128.0,
                yuv[2] / 16.0 - 128.0,
            );
            let rgb = [y + 1.7927 * v, y - 0.2132 * u - 0.5329 * v, y + 2.1124 * u];
            for (old, new) in px.iter_mut().zip(rgb) {
                *old += (new.clamp(0.0, 255.0) - *old) * alpha;
            }
        }
        let mut small = self.blended.clone();
        let mut other = small.clone();
        for _ in 0..3 {
            box_blur(&small, &mut other, SOFT_W, SOFT_H, 1, SOFT_W);
            box_blur(&other, &mut small, SOFT_H, SOFT_W, SOFT_W, 1);
        }
        small
            .iter()
            .flat_map(|[r, g, b]| {
                let grey = 0.213 * r + 0.715 * g + 0.072 * b;
                let look =
                    |c: &f32| (0.55 * (grey + 1.2 * (c - grey))).round().clamp(0.0, 255.0) as u8;
                [look(r), look(g), look(b), 255]
            })
            .collect()
    }
}

/// One box blur (two samples to each side) along `lines` lines of `len` samples; the edges repeat.
fn box_blur(
    src: &[[f32; 3]],
    dst: &mut [[f32; 3]],
    len: usize,
    lines: usize,
    step: usize,
    stride: usize,
) {
    for line in 0..lines {
        let at = |k: usize| line * stride + k * step;
        for k in 0..len {
            let mut sum = [0.0f32; 3];
            for o in 0..5 {
                let s = src[at((k + o).saturating_sub(2).min(len - 1))];
                for c in 0..3 {
                    sum[c] += s[c];
                }
            }
            dst[at(k)] = sum.map(|c| c / 5.0);
        }
    }
}

/// Reads the frames into the queue until the end. False when not one came.
#[allow(clippy::too_many_arguments)]
fn decode(
    ffmpeg: &std::path::Path,
    source: &str,
    bars: Option<(f64, f64)>,
    videogap_ms: f64,
    start_ms: f64,
    hwaccel: Option<&str>,
    queue: &Mutex<VecDeque<QueuedNv12Frame>>,
    stop: &AtomicBool,
    slot: &Mutex<Option<Child>>,
    pool: &Nv12Pool,
) -> bool {
    let about = ffmpeg_command(ffmpeg)
        .args(["-hide_banner", "-i", source])
        .stdin(Stdio::null())
        .output();
    let Some((w, h, fps)) = about
        .ok()
        .and_then(|o| parse_video(&String::from_utf8_lossy(&o.stderr)))
    else {
        tracing::warn!("ffmpeg can't read the video {source}");
        return true;
    };
    let ([cw, ch, cx, cy], size) = crop_and_size(w, h, bars);
    let from_s = (start_ms + videogap_ms).max(0.0) / 1000.0;
    let mut cmd = ffmpeg_command(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if let Some(hw) = hwaccel {
        cmd.args(["-hwaccel", hw]);
    }
    cmd.args(["-ss", &format!("{from_s:.3}"), "-i", source, "-an", "-vf"])
        .arg(format!(
            "fps={fps},crop={cw}:{ch}:{cx}:{cy},scale={}:{}",
            size.0, size.1
        ))
        .args(["-f", "rawvideo", "-pix_fmt", "nv12", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(mut child) = cmd.spawn() else {
        return true;
    };
    let Some(mut out) = child.stdout.take() else {
        return true;
    };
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
        let read = out
            .read_exact(&mut planes[0])
            .and_then(|_| out.read_exact(&mut planes[1]));
        if read.is_err() {
            pool.recycle(planes);
            return n > 0 || stop.load(Ordering::Relaxed);
        }
        let song_ms = origin_ms + n as f64 * 1000.0 / fps;
        n += 1;
        queue.lock().push_back(QueuedNv12Frame {
            size,
            song_ms,
            frame_id: n,
            planes,
        });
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
        assert_eq!(
            parse_video("Stream #0:0: Video: vp9, yuv420p, 640x344, 23.98 fps"),
            Some((640, 344, 23.98))
        );
        assert_eq!(parse_video("Audio: aac"), None);
    }

    #[test]
    fn a_picture_near_the_screens_shape_fills_it_and_any_other_is_whole() {
        let screen = (1920.0, 1080.0);
        assert!(fit_video(screen, (1920, 1080)).fills());
        assert!(fit_video(screen, (1850, 1000)).fills());
        let four_by_three = fit_video(screen, (960, 720));
        assert_eq!(
            four_by_three,
            Fitted {
                x: 240.0,
                y: 0.0,
                w: 1440.0,
                h: 1080.0
            }
        );
        assert!(!four_by_three.fills());
        assert_eq!(
            fit_video(screen, (1920, 960)),
            Fitted {
                x: 0.0,
                y: 60.0,
                w: 1920.0,
                h: 960.0
            }
        );
    }

    #[test]
    fn the_blur_is_the_picture_dimmed() {
        // Mid grey: luma 126 in video range is 128 of 255
        let planes = [vec![126u8; 320 * 240], vec![128u8; 320 * 120]];
        let small = SoftBlur::default().blend(&planes, (320, 240));
        assert_eq!(small.len(), SOFT_W * SOFT_H * 4);
        assert!(
            small
                .chunks(4)
                .all(|p| p[..3].iter().all(|c| (69..=72).contains(c))),
            "{:?}",
            &small[..4]
        );
    }

    #[test]
    fn cuts_bars_and_fits_full_hd() {
        assert_eq!(
            crop_and_size(1920, 1080, None),
            ([1920, 1080, 0, 0], (1920, 1080))
        );
        assert_eq!(
            crop_and_size(1280, 720, Some((0.0, 0.125))),
            ([1280, 540, 0, 90], (1280, 540))
        );
        assert_eq!(
            crop_and_size(1280, 720, Some((0.004, 0.0))).0,
            [1280, 720, 0, 0]
        );
        assert_eq!(crop_and_size(3840, 2160, None).1, (1920, 1080));
    }
}
