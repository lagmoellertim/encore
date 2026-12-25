//! Streaming FFmpeg NV12 video decoder feeding Rune's GPU `NativeSurface` directly.
//!
//! Zero GStreamer, zero AVFoundation, zero MediaFoundation, zero local WebSocket, zero JPEG
//! encode/decode: FFmpeg pipes raw biplanar NV12 frames straight into recycled Rust buffers and
//! `NativeSurface::push_bytes_with_recycler`. Frame presentation tracks `AudioClock` (with
//! `VIDEOGAP`, pause, seek, and baked-in black bar cropping via `crop_insets` on the GPU).

use encore_audio::video::{ffmpeg_path, os_hwaccel_name};
use encore_audio::video_bars::{
    detect_frame_bars, measure_video_bars, merge_bars, FrameBars, SeenBars,
};
use parking_lot::Mutex;
use rune::native_surface::{ByteFrame, ColorInfo, Format, PlaneRecycler};
use rune::NativeSurface;
use std::collections::VecDeque;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

/// How long the first frame waits for the bars measured before: usually Get Ready has done it, and the answer is kept.
const BARS_KEPT: Duration = Duration::from_millis(300);
/// How long the video shows whole while its keyframes are measured, before its bars are taken from what plays
/// instead.
const BARS_WAIT: Duration = Duration::from_secs(3);
/// How often a frame that plays is checked for bars.
const BARS_CHECK: Duration = Duration::from_millis(400);
/// Bars thinner than this share are left alone.
const BAR_MIN: f64 = 0.01;

/// Where the measuring runs: a scan is shared by all who wait for it, so it can't end with one of them.
static RUNTIME: OnceLock<tokio::runtime::Handle> = OnceLock::new();

pub fn set_runtime(handle: tokio::runtime::Handle) {
    let _ = RUNTIME.set(handle);
}

/// The bars baked into a video: measured from its keyframes, then from what plays, which only ever makes them thinner.
/// A dark scene that looked like a bar lights up sooner or later.
struct Bars {
    known: SeenBars,
    scan: Option<mpsc::Receiver<Option<FrameBars>>>,
    since: Instant,
    checked: Option<Instant>,
}

impl Bars {
    /// `found`: the bars found before a seek. With them no frame waits for the measured ones.
    fn measure(ffmpeg: &std::path::Path, source: &str, found: Option<SeenBars>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (bin, path) = (ffmpeg.to_path_buf(), source.to_string());
        if let Some(rt) = RUNTIME.get() {
            rt.spawn(async move {
                let _ = tx.send(measure_video_bars(&bin, &path).await);
            });
        }
        let mut bars = Self {
            known: found.unwrap_or(SeenBars { x: None, y: None }),
            scan: Some(rx),
            since: Instant::now(),
            checked: None,
        };
        if found.is_none() {
            bars.listen(BARS_KEPT);
        }
        bars
    }

    /// Takes the measured bars when they are there.
    fn listen(&mut self, wait: Duration) {
        let Some(rx) = &self.scan else { return };
        match rx.recv_timeout(wait) {
            Ok(found) => {
                let found = found.map(|b| SeenBars {
                    x: Some(b.x),
                    y: Some(b.y),
                });
                self.known = merge_bars(self.known, found);
                self.scan = None;
            }
            Err(mpsc::RecvTimeoutError::Timeout) if self.since.elapsed() < BARS_WAIT => {}
            Err(_) => self.scan = None,
        }
    }

    /// The part of this frame to show.
    fn cut(&mut self, luma: &[u8], (w, h): (u32, u32)) -> Cut {
        self.listen(Duration::ZERO);
        if self.scan.is_none() && self.checked.is_none_or(|at| at.elapsed() >= BARS_CHECK) {
            self.checked = Some(Instant::now());
            self.known = merge_bars(self.known, bars_in(luma, (w as usize, h as usize)));
        }
        cut(w, h, self.known)
    }
}

/// Draws a frame small and measures its dark edges.
fn bars_in(luma: &[u8], (w, h): (usize, usize)) -> Option<SeenBars> {
    let sw = 256.min(w);
    let sh = (sw * h / w).max(16).min(h);
    let mut small = Vec::with_capacity(sw * sh * 4);
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = 0;
            for k in 0..16 {
                let px = (x * 4 + k % 4) * w / (sw * 4);
                let py = (y * 4 + k / 4) * h / (sh * 4);
                sum += luma[py * w + px] as u32;
            }
            let grey = ((sum as f32 / 16.0 - 16.0) * 1.1644).round() as u8;
            small.extend([grey, grey, grey, 255]);
        }
    }
    detect_frame_bars(&small, sw, sh)
}

/// The part of a frame without its bars, in pixels, all of them even.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cut {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

fn cut(w: u32, h: u32, bars: SeenBars) -> Cut {
    let bar = |share: Option<f64>, of: u32| match share {
        Some(b) if b >= BAR_MIN => (of as f64 * b.min(0.4)).round() as u32 & !1,
        _ => 0,
    };
    let (x, y) = (bar(bars.x, w), bar(bars.y, h));
    Cut {
        x,
        y,
        w: (w - 2 * x) & !1,
        h: (h - 2 * y) & !1,
    }
}

/// Copies the part to show out of a whole NV12 frame.
fn copy_cut(from: &[Vec<u8>; 2], w: u32, c: Cut, to: &mut [Vec<u8>; 2]) {
    for (plane, rows, top) in [(0, c.h, c.y), (1, c.h / 2, c.y / 2)] {
        for row in 0..rows {
            let src = ((top + row) * w + c.x) as usize;
            let dst = (row * c.w) as usize;
            let len = c.w as usize;
            to[plane][dst..dst + len].copy_from_slice(&from[plane][src..src + len]);
        }
    }
}

/// After this long without a picture, the cover shows.
const LONG_WAIT: Duration = Duration::from_secs(3);

/// Frames decoded ahead.
const QUEUED: usize = 8;

/// The processor decodes the first pictures after a start or a seek, then the graphics chip takes over, which needs
/// far less power but about 300 ms to get going (the processor 90 ms, both on an M1 Pro).
const QUICK_START: Duration = Duration::from_secs(2);
/// Videos larger than this start on the graphics chip: the processor may be too slow for them.
const QUICK_START_PIXELS: u32 = 1920 * 1088;

/// A video's size and its own frame rate.
type About = (u32, u32, f64);

/// What ffmpeg says about a video: its size and its own frame rate (forcing 30 fps on a 25 fps video repeats every
/// fifth frame, a visible judder).
fn parse_video(description: &str) -> Option<About> {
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

/// The size of the frames on the way here: the video's own, at most Full HD.
fn frame_size(w: u32, h: u32) -> (u32, u32) {
    let k = (1920.0 / w as f64).min(1080.0 / h as f64).min(1.0);
    let even = |v: u32| (((v as f64 * k) / 2.0).round() as u32 * 2).max(2);
    (even(w), even(h))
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

/// What was found out about a video, so a seek doesn't have to ask again.
#[derive(Default, Clone, Copy)]
struct Known {
    about: Option<About>,
    bars: Option<SeenBars>,
}

/// What of a video is on the screen. It outlives the stream: after a seek the last picture stays until the next.
#[derive(Clone, Default)]
pub struct Shown {
    surface: NativeSurface,
    /// The same video small, blurred and dimmed, for the room the picture leaves free.
    soft: NativeSurface,
    soft_blur: Arc<Mutex<Option<SoftBlur>>>,
    /// The size of the frame on show, and when the first came.
    size: Arc<Mutex<Option<((u32, u32), Instant)>>>,
    known: Arc<Mutex<Known>>,
    last_id: Arc<AtomicU64>,
}

/// Active FFmpeg NV12 video stream synced to an `AudioClock` or manual song time.
pub struct FfmpegVideoStream {
    shown: Shown,
    started: Instant,
    queue: Arc<Mutex<VecDeque<QueuedNv12Frame>>>,
    decoders: Arc<Decoders>,
    pool: Arc<Nv12Pool>,
    last_presented_id: AtomicU64,
}

impl FfmpegVideoStream {
    /// Starts decoding from `start_ms` of the song, all of it in the background.
    /// `shown`: what is on the screen of the same video.
    pub fn start(
        source_path: &str,
        videogap_ms: f64,
        start_ms: f64,
        shown: Shown,
    ) -> Result<Self, String> {
        let ffmpeg = ffmpeg_path().ok_or_else(|| "FFmpeg not found on system PATH".to_string())?;
        let queue = Arc::new(Mutex::new(VecDeque::<QueuedNv12Frame>::with_capacity(
            QUEUED,
        )));
        let decoders = Arc::new(Decoders {
            ffmpeg,
            source: source_path.to_string(),
            stopped: AtomicBool::new(false),
            running: Mutex::default(),
        });
        let pool = Arc::new(Nv12Pool::default());
        {
            let (queue, decoders, pool, known) = (
                queue.clone(),
                decoders.clone(),
                pool.clone(),
                shown.known.clone(),
            );
            thread::Builder::new()
                .name("encore-ffmpeg-nv12".into())
                .spawn(move || {
                    decode(&decoders, &known, videogap_ms, start_ms, &queue, &pool);
                    decoders.close_all();
                })
                .map_err(|e| format!("Failed to spawn ffmpeg reader thread: {e}"))?;
        }
        Ok(Self {
            shown,
            started: Instant::now(),
            queue,
            decoders,
            pool,
            last_presented_id: AtomicU64::new(0),
        })
    }

    pub fn surface(&self) -> &NativeSurface {
        &self.shown.surface
    }

    pub fn soft_surface(&self) -> &NativeSurface {
        &self.shown.soft
    }

    pub fn shown(&self) -> &Shown {
        &self.shown
    }

    /// Seconds since the first picture came.
    pub fn age(&self) -> Option<f64> {
        let size = self.shown.size.lock();
        size.map(|(_, at)| at.elapsed().as_secs_f64())
    }

    /// Whether the picture has been on its way for so long that something else should show meanwhile.
    pub fn gave_up_waiting(&self) -> bool {
        self.shown.size.lock().is_none() && self.started.elapsed() > LONG_WAIT
    }

    /// Whether something else showed before the first picture came.
    pub fn came_late(&self) -> bool {
        let size = self.shown.size.lock();
        size.is_some_and(|(_, at)| at.saturating_duration_since(self.started) > LONG_WAIT)
    }

    /// How the picture lies on a screen of this size. None before the first frame.
    pub fn fitted(&self, screen: (f32, f32)) -> Option<Fitted> {
        let size = self.shown.size.lock();
        size.map(|(size, _)| fit_video(screen, size))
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
            let id = self.shown.last_id.fetch_add(1, Ordering::Relaxed) + 1;
            {
                let mut size = self.shown.size.lock();
                let since = size.map_or_else(Instant::now, |s| s.1);
                *size = Some((frame.size, since));
            }
            if !fit_video(screen, frame.size).fills() {
                let mut soft = self.shown.soft_blur.lock();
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
                    if let Err(e) = self.shown.soft.push_bytes(small, id) {
                        tracing::warn!("the blur around the video: {e}");
                    }
                }
            }
            let recycler: Arc<dyn PlaneRecycler> = self.pool.clone();
            let ok = self
                .shown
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

    /// Ends the decoding. Doesn't wait for it, so a seek never holds up the screen.
    pub fn stop(&mut self) {
        self.decoders.stop();
        self.queue.lock().clear();
    }
}

impl Drop for FfmpegVideoStream {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Where a video lies on the screen, in the screen's units.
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

/// The soft blur around a video: the frames drawn small and blended over about a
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
        soften(self.blended.clone())
    }
}

/// The blur of a still picture (`drawSoftBlurStill`), RGBA in and out: the song's cover, when there is no video.
pub fn soft_still(rgba: &[u8], (w, h): (usize, usize)) -> (u32, u32, Vec<u8>) {
    let step = (w as f32 / SOFT_W as f32).min(h as f32 / SOFT_H as f32);
    let (left, top) = (
        (w as f32 - step * SOFT_W as f32) / 2.0,
        (h as f32 - step * SOFT_H as f32) / 2.0,
    );
    let small = (0..SOFT_W * SOFT_H)
        .map(|i| {
            let mut sum = [0.0f32; 3];
            for k in 0..64 {
                let at = |start: f32, n: usize, k: usize, most: usize| {
                    ((start + step * (n as f32 + (k as f32 + 0.5) / 8.0)) as usize).min(most - 1)
                };
                let (x, y) = (
                    at(left, i % SOFT_W, k % 8, w),
                    at(top, i / SOFT_W, k / 8, h),
                );
                for (c, s) in sum.iter_mut().enumerate() {
                    *s += rgba[(y * w + x) * 4 + c] as f32 / 64.0;
                }
            }
            sum
        })
        .collect();
    (SOFT_W as u32, SOFT_H as u32, soften(small))
}

/// Blurs the small picture, dims it to 55 % and gives it 120 % colour (`softBlurPixels`), as RGBA.
fn soften(mut small: Vec<[f32; 3]>) -> Vec<u8> {
    let mut other = small.clone();
    for _ in 0..3 {
        box_blur(&small, &mut other, SOFT_W, SOFT_H, 1, SOFT_W);
        box_blur(&other, &mut small, SOFT_H, SOFT_W, SOFT_W, 1);
    }
    small
        .iter()
        .flat_map(|[r, g, b]| {
            let grey = 0.213 * r + 0.715 * g + 0.072 * b;
            let look = |c: &f32| (0.55 * (grey + 1.2 * (c - grey))).round().clamp(0.0, 255.0) as u8;
            [look(r), look(g), look(b), 255]
        })
        .collect()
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

/// The ffmpeg processes of one stream: usually one, two while one takes over from the other.
struct Decoders {
    ffmpeg: PathBuf,
    source: String,
    stopped: AtomicBool,
    running: Mutex<Vec<Child>>,
}

/// The pictures one ffmpeg sends.
struct Frames {
    process: u32,
    out: ChildStdout,
}

impl Frames {
    /// Reads the next whole frame. False at the end.
    fn read(&mut self, into: &mut [Vec<u8>; 2]) -> bool {
        self.out
            .read_exact(&mut into[0])
            .and_then(|_| self.out.read_exact(&mut into[1]))
            .is_ok()
    }
}

impl Decoders {
    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// The video's size and frame rate, or None when ffmpeg can't read it.
    fn ask_about(&self) -> Option<About> {
        let about = ffmpeg_command(&self.ffmpeg)
            .args(["-hide_banner", "-i", &self.source])
            .stdin(Stdio::null())
            .output();
        parse_video(&String::from_utf8_lossy(&about.ok()?.stderr))
    }

    /// Starts an ffmpeg that sends frames of `size` from `from_s` of the video.
    fn open(
        &self,
        from_s: f64,
        fps: f64,
        size: (u32, u32),
        hwaccel: Option<&str>,
    ) -> Option<Frames> {
        let mut cmd = ffmpeg_command(&self.ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error"]);
        if let Some(hw) = hwaccel {
            cmd.args(["-hwaccel", hw]);
        }
        cmd.args(["-ss", &format!("{from_s:.6}"), "-i", &self.source])
            .args(["-an", "-vf"])
            .arg(format!("fps={fps},scale={}:{}", size.0, size.1))
            .args(["-f", "rawvideo", "-pix_fmt", "nv12", "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        // Under the lock, so `stop` either sees this one or keeps it from starting
        let mut running = self.running.lock();
        if self.is_stopped() {
            return None;
        }
        let mut child = cmd.spawn().ok()?;
        let out = child.stdout.take()?;
        let process = child.id();
        running.push(child);
        Some(Frames { process, out })
    }

    fn close(&self, frames: Frames) {
        let mut running = self.running.lock();
        let at = running.iter().position(|c| c.id() == frames.process);
        let child = at.map(|at| running.swap_remove(at));
        drop(running);
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
        for child in self.running.lock().iter_mut() {
            let _ = child.kill();
        }
    }

    /// Ends every ffmpeg and waits until they are gone.
    fn close_all(&self) {
        self.stop();
        for mut child in self.running.lock().drain(..) {
            let _ = child.wait();
        }
    }
}

/// The graphics chip's frames and the first of them.
type Relief = (Frames, [Vec<u8>; 2]);

/// Reads the frames into the queue until the end.
fn decode(
    decoders: &Arc<Decoders>,
    known: &Mutex<Known>,
    videogap_ms: f64,
    start_ms: f64,
    queue: &Mutex<VecDeque<QueuedNv12Frame>>,
    pool: &Arc<Nv12Pool>,
) {
    let before = *known.lock();
    let mut bars = Bars::measure(&decoders.ffmpeg, &decoders.source, before.bars);
    let Some(about) = before.about.or_else(|| decoders.ask_about()) else {
        tracing::warn!("ffmpeg can't read the video {}", decoders.source);
        return;
    };
    known.lock().about = Some(about);
    let (w, h, fps) = about;
    let size = frame_size(w, h);
    let from_s = (start_ms + videogap_ms).max(0.0) / 1000.0;
    let origin_ms = from_s * 1000.0 - videogap_ms;

    let quick = w * h <= QUICK_START_PIXELS;
    let mut hwaccel = os_hwaccel_name().filter(|_| !quick);
    let Some(mut frames) = decoders.open(from_s, fps, size, hwaccel) else {
        return;
    };
    // The frame the graphics chip takes over at
    let relief_at = (QUICK_START.as_secs_f64() * fps).round() as u64;
    let mut relief: Option<mpsc::Receiver<Relief>> = None;

    let mut n: u64 = 0;
    let mut whole = pool.take(size.0, size.1);
    while !decoders.is_stopped() {
        if queue.lock().len() >= QUEUED {
            thread::sleep(Duration::from_millis(6));
            continue;
        }
        let ready = relief
            .as_ref()
            .filter(|_| n >= relief_at)
            .and_then(|rx| rx.try_recv().ok());
        let relieved = ready.is_some_and(|(mut next, first)| {
            relief = None;
            pool.recycle(std::mem::replace(&mut whole, first));
            // It may come late: on to the frame that is due
            let in_step = (relief_at..n).all(|_| next.read(&mut whole));
            if in_step {
                std::mem::swap(&mut frames, &mut next);
            }
            decoders.close(next);
            in_step
        });
        if !relieved && !frames.read(&mut whole) {
            // Where the graphics chip can't decode it, the processor does
            if n == 0 && hwaccel.take().is_some() {
                if let Some(next) = decoders.open(from_s, fps, size, None) {
                    decoders.close(std::mem::replace(&mut frames, next));
                    continue;
                }
            }
            return;
        }
        if n == 0 && quick {
            relief = os_hwaccel_name().and_then(|hw| {
                let at_s = from_s + relief_at as f64 / fps;
                start_relief(decoders.clone(), pool.clone(), at_s, fps, size, hw)
            });
        }
        let part = bars.cut(&whole[0], size);
        known.lock().bars = Some(bars.known);
        let mut planes = pool.take(part.w, part.h);
        copy_cut(&whole, size.0, part, &mut planes);
        let song_ms = origin_ms + n as f64 * 1000.0 / fps;
        n += 1;
        queue.lock().push_back(QueuedNv12Frame {
            size: (part.w, part.h),
            song_ms,
            frame_id: n,
            planes,
        });
    }
}

/// Gets the graphics chip going in the background, up to its first frame. Nothing comes when it can't decode the
/// video, or when the video ends before `at_s`.
fn start_relief(
    decoders: Arc<Decoders>,
    pool: Arc<Nv12Pool>,
    at_s: f64,
    fps: f64,
    size: (u32, u32),
    hwaccel: &'static str,
) -> Option<mpsc::Receiver<Relief>> {
    let (tx, rx) = mpsc::channel();
    thread::Builder::new()
        .name("encore-ffmpeg-relief".into())
        .spawn(move || {
            let Some(mut frames) = decoders.open(at_s, fps, size, Some(hwaccel)) else {
                return;
            };
            let mut first = pool.take(size.0, size.1);
            if !frames.read(&mut first) {
                decoders.close(frames);
            } else if let Err(mpsc::SendError((frames, _))) = tx.send((frames, first)) {
                decoders.close(frames);
            }
        })
        .ok()?;
    Some(rx)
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

    fn seen(x: f64, y: f64) -> SeenBars {
        SeenBars {
            x: Some(x),
            y: Some(y),
        }
    }

    #[test]
    fn cuts_bars_and_fits_full_hd() {
        let c = |w, h, bars| {
            let c = cut(w, h, bars);
            [c.w, c.h, c.x, c.y]
        };
        assert_eq!(c(1280, 720, seen(0.0, 0.125)), [1280, 540, 0, 90]);
        assert_eq!(c(1280, 720, seen(0.004, 0.0)), [1280, 720, 0, 0]);
        assert_eq!(
            c(1280, 720, SeenBars { x: None, y: None }),
            [1280, 720, 0, 0]
        );
        assert_eq!(frame_size(3840, 2160), (1920, 1080));
        assert_eq!(frame_size(640, 344), (640, 344));
    }

    #[test]
    fn a_frame_shows_its_bars_and_loses_them() {
        // Bright, with 20 black rows above and below
        let (w, h) = (320usize, 180usize);
        let mut whole = [vec![200u8; w * h], vec![128u8; w * h / 2]];
        whole[0][..w * 20].fill(16);
        whole[0][w * 160..].fill(16);
        let found = bars_in(&whole[0], (w, h)).unwrap();
        assert_eq!(found.x, Some(0.0));
        let part = cut(w as u32, h as u32, found);
        assert_eq!((part.x, part.w), (0, 320));
        assert!((20..=22).contains(&part.y), "{part:?}");
        let mut planes = [
            vec![0; (part.w * part.h) as usize],
            vec![0; (part.w * part.h / 2) as usize],
        ];
        copy_cut(&whole, w as u32, part, &mut planes);
        assert!(planes[0].iter().all(|&y| y == 200));
        // A later scene lights up there: the bars were none
        whole[0].fill(200);
        let later = bars_in(&whole[0], (w, h));
        assert_eq!(merge_bars(found, later), seen(0.0, 0.0));
    }

    #[test]
    fn the_covers_blur_is_the_cover_dimmed() {
        let (w, h, px) = soft_still(&[128, 128, 128, 255].repeat(300 * 300), (300, 300));
        assert_eq!((w, h, px.len()), (160, 90, 160 * 90 * 4));
        assert!(
            px.chunks(4).all(|p| p == [70, 70, 70, 255]),
            "{:?}",
            &px[..4]
        );
    }

    #[test]
    fn every_picture_comes_once_while_the_graphics_chip_takes_over() {
        let Some(ffmpeg) = ffmpeg_path() else { return };
        // Ten frames a second, each a little brighter than the one before
        let dir = tempfile::tempdir().unwrap();
        let clip = dir.path().join("brighter.mp4");
        let made = ffmpeg_command(&ffmpeg)
            .args(["-loglevel", "error", "-f", "lavfi", "-i"])
            .arg("color=black:s=320x180:r=10:d=5,geq=lum='36+4*N':cb=128:cr=128")
            .args(["-c:v", "mpeg4", "-q:v", "2", "-g", "50"])
            .arg(&clip)
            .status()
            .unwrap();
        assert!(made.success());

        let stream =
            FfmpegVideoStream::start(clip.to_str().unwrap(), 500.0, 500.0, Shown::default())
                .unwrap();
        // From 1 s of the video to its end, slowly enough for the graphics chip to get ready
        let mut seen = Vec::new();
        let since = Instant::now();
        while seen.len() < 40 && since.elapsed() < Duration::from_secs(20) {
            if let Some(f) = stream.queue.lock().pop_front() {
                seen.push((f.song_ms.round() as i64, f.planes[0][f.planes[0].len() / 2]));
            }
            thread::sleep(Duration::from_millis(40));
        }
        assert_eq!(seen.len(), 40);
        for (n, (song_ms, luma)) in seen.into_iter().enumerate() {
            assert_eq!(song_ms, 500 + 100 * n as i64);
            let drawn = 36 + 4 * (10 + n as i32);
            assert!(
                (luma as i32 - drawn).abs() <= 1,
                "frame {n}: {luma}, not {drawn}"
            );
        }
    }
}
