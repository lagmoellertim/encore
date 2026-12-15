//! Black bars baked into a video file, measured once from its keyframes.
//!
//! Many music videos carry black bars in the picture itself: a wide film in a 16:9 file, a 4:3
//! clip with black sides, or a thin black frame all round. The Sing screen cuts them off before
//! fitting the video. Measured live from the frames as they play, a fade-in or a dark first
//! scene with a bright middle read as thick bars, so the picture started cut and jumped as the
//! measurement settled, in some videos for most of a minute. Keyframes spread over the whole
//! file give the final answer at once (about 0.7 s for a song), and it is kept per file.
//!
//! The measurement is the screen's own (`detectFrameBars` in `videoBackdropUtils.ts`): keep the
//! two in step.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};

use serde::Serialize;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::sync::watch;

/// Bars as shares of the frame: `y` taken off top and bottom each, `x` off left and right each.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct FrameBars {
    pub x: f64,
    pub y: f64,
}

/// One frame's dark edges. `None` on an axis: no bar can be told there (thicker than `BAR_MAX`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeenBars {
    pub x: Option<f64>,
    pub y: Option<f64>,
}

/// Brightest a bar pixel may be (0–255 luma): JPEG noise lifts true black to about 20.
const BAR_MAX_LUMA: f64 = 32.0;
/// How bright the middle of the frame must be on average to judge it at all.
const CONTENT_MIN_LUMA: f64 = 24.0;
const BAR_MAX: f64 = 0.3;

/// Size the keyframes are measured at, the same as the screen's live check.
pub const SCAN_W: usize = 256;
pub const SCAN_H: usize = 144;

/// Measures the dark edges of one small RGBA frame. `None` for a frame too dark to judge.
/// A bar is black on both sides, so the thinner dark edge of the two is the most it can be.
pub fn detect_frame_bars(rgba: &[u8], w: usize, h: usize) -> Option<SeenBars> {
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let luma = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        0.299 * rgba[i] as f64 + 0.587 * rgba[i + 1] as f64 + 0.114 * rgba[i + 2] as f64
    };

    let (y0, y1) = (
        (h as f64 * 0.35) as usize,
        (h as f64 * 0.65).ceil() as usize,
    );
    let (x0, x1) = (
        (w as f64 * 0.35) as usize,
        (w as f64 * 0.65).ceil() as usize,
    );
    let mut middle = 0.0;
    let mut count = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            middle += luma(x, y);
            count += 1;
        }
    }
    if count == 0 || middle / (count as f64) < CONTENT_MIN_LUMA {
        return None;
    }

    let row_dark = |y: usize| (0..w).all(|x| luma(x, y) <= BAR_MAX_LUMA);
    let col_dark = |x: usize| (0..h).all(|y| luma(x, y) <= BAR_MAX_LUMA);
    let side = |len: usize, dark: &dyn Fn(usize) -> bool| -> Option<f64> {
        let from_start = (0..len).take_while(|&i| dark(i)).count();
        let from_end = (0..len).take_while(|&i| dark(len - 1 - i)).count();
        let n = from_start.min(from_end);
        if n == 0 {
            return Some(0.0);
        }
        // The row where the picture starts is part dark from compression, so take it too.
        let bar = (n + 1) as f64 / len as f64;
        (bar <= BAR_MAX).then_some(bar)
    };

    Some(SeenBars {
        y: side(h, &row_dark),
        x: side(w, &col_dark),
    })
}

/// Bars only ever get thinner over a video: a bar is black in every frame, while a dark patch
/// of scene that looked like one lights up somewhere else in the file.
pub fn merge_bars(known: SeenBars, seen: Option<SeenBars>) -> SeenBars {
    let Some(seen) = seen else { return known };
    let min = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, None) => a,
        (None, b) => b,
    };
    SeenBars {
        x: min(known.x, seen.x),
        y: min(known.y, seen.y),
    }
}

/// The bars of a whole video from its frames. `None` when not one frame could be judged.
pub fn bars_of_frames<'a>(frames: impl IntoIterator<Item = &'a [u8]>) -> Option<FrameBars> {
    let mut known = SeenBars { x: None, y: None };
    let mut judged = false;
    for frame in frames {
        let seen = detect_frame_bars(frame, SCAN_W, SCAN_H);
        judged |= seen.is_some();
        known = merge_bars(known, seen);
    }
    // An axis never told apart (always darker than BAR_MAX) is left whole.
    judged.then(|| FrameBars {
        x: known.x.unwrap_or(0.0),
        y: known.y.unwrap_or(0.0),
    })
}

/// Decodes only the keyframes of a video file, small, and measures its bars over all of them.
pub async fn scan_video_bars(ffmpeg_bin: &Path, source: &str) -> Option<FrameBars> {
    let mut cmd = Command::new(ffmpeg_bin);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-skip_frame")
        .arg("nokey")
        .arg("-i")
        .arg(source)
        .arg("-an")
        .arg("-fps_mode")
        .arg("passthrough")
        .arg("-vf")
        .arg(format!("scale={SCAN_W}:{SCAN_H}:flags=bilinear"))
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;

    let frame_len = SCAN_W * SCAN_H * 4;
    let mut frame = vec![0u8; frame_len];
    let mut known = SeenBars { x: None, y: None };
    let mut judged = false;
    // Ends with the last keyframe, or when ffmpeg fails.
    while stdout.read_exact(&mut frame).await.is_ok() {
        let seen = detect_frame_bars(&frame, SCAN_W, SCAN_H);
        judged |= seen.is_some();
        known = merge_bars(known, seen);
    }
    let _ = child.wait().await;
    judged.then(|| FrameBars {
        x: known.x.unwrap_or(0.0),
        y: known.y.unwrap_or(0.0),
    })
}

/// What a video file's measurement is kept under: a changed or replaced file is measured again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFileKey {
    pub path: String,
    pub size: i64,
    pub mtime_ms: i64,
}

impl VideoFileKey {
    pub fn of(path: &str) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        let mtime_ms = meta
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_millis() as i64;
        Some(Self {
            path: path.to_string(),
            size: meta.len() as i64,
            mtime_ms,
        })
    }
}

/// Where measured bars are kept between plays (the app's database).
pub trait VideoBarsCache: Send + Sync {
    fn get(&self, key: &VideoFileKey) -> Option<FrameBars>;
    fn put(&self, key: &VideoFileKey, bars: FrameBars);
}

static CACHE: OnceLock<Arc<dyn VideoBarsCache>> = OnceLock::new();

/// Set once at startup. Without it every play measures again.
pub fn set_video_bars_cache(cache: Arc<dyn VideoBarsCache>) {
    let _ = CACHE.set(cache);
}

pub(crate) fn video_bars_cache() -> Option<&'static Arc<dyn VideoBarsCache>> {
    CACHE.get()
}

/// The bars kept for this exact file (same size and time), without measuring.
pub fn cached_video_bars(key: &VideoFileKey) -> Option<FrameBars> {
    video_bars_cache().and_then(|c| c.get(key))
}

/// Scans under way, by path: Get Ready starts one, and the song starting meanwhile waits for it
/// instead of decoding the same keyframes again.
type InFlight = Mutex<HashMap<String, watch::Receiver<Option<Option<FrameBars>>>>>;
static IN_FLIGHT: OnceLock<InFlight> = OnceLock::new();

/// A video file's bars: kept from before, or measured from its keyframes now and kept. Started
/// as early as Get Ready, so a song's first play usually finds them ready (at the song's start
/// the scan shares the machine with playback and took 4 s on the Linux test box). `None`: no
/// frame could be judged, or not a readable file.
pub async fn measure_video_bars(ffmpeg_bin: &Path, path: &str) -> Option<FrameBars> {
    let key = VideoFileKey::of(path)?;
    if let Some(bars) = cached_video_bars(&key) {
        return Some(bars);
    }

    let in_flight = IN_FLIGHT.get_or_init(|| Mutex::new(HashMap::new()));
    let tx = {
        let mut scans = in_flight.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(rx) = scans.get(path) {
            Err(rx.clone())
        } else {
            let (tx, rx) = watch::channel(None);
            scans.insert(path.to_string(), rx);
            Ok(tx)
        }
    };
    let tx = match tx {
        Ok(tx) => tx,
        Err(mut rx) => {
            // Someone else is measuring it: wait for their answer.
            return match rx.wait_for(|r| r.is_some()).await {
                Ok(r) => r.flatten(),
                Err(_) => None,
            };
        }
    };

    let started = std::time::Instant::now();
    let bars = scan_video_bars(ffmpeg_bin, &key.path).await;
    tracing::info!(
        "Video bars of '{}': {:?} ({} ms)",
        key.path,
        bars,
        started.elapsed().as_millis()
    );
    if let (Some(bars), Some(cache)) = (bars, video_bars_cache()) {
        cache.put(&key, bars);
    }
    in_flight
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(path);
    tx.send_replace(Some(bars));
    bars
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(w: usize, h: usize, dark: impl Fn(usize, usize) -> bool) -> Vec<u8> {
        let mut d = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let v = if dark(x, y) { 8 } else { 120 };
                let i = (y * w + x) * 4;
                d[i..i + 3].fill(v);
                d[i + 3] = 255;
            }
        }
        d
    }

    #[test]
    fn letterbox_is_found_with_the_mixed_edge_row() {
        let (w, h) = (128, 72);
        let bars = detect_frame_bars(&frame(w, h, |_, y| y < 9 || y >= h - 9), w, h).unwrap();
        assert_eq!(bars.y, Some(10.0 / h as f64));
        assert_eq!(bars.x, Some(0.0));
    }

    #[test]
    fn dark_sky_at_one_side_is_no_bar_and_a_black_frame_says_nothing() {
        let (w, h) = (128, 72);
        assert_eq!(
            detect_frame_bars(&frame(w, h, |_, y| y < 20), w, h)
                .unwrap()
                .y,
            Some(0.0)
        );
        assert_eq!(detect_frame_bars(&frame(w, h, |_, _| true), w, h), None);
    }

    #[test]
    fn a_fade_in_does_not_outweigh_the_rest_of_the_video() {
        // A fade-in frame with wide dark sides, then the real picture with a thin frame all round.
        let fade = frame(SCAN_W, SCAN_H, |x, y| {
            !(54..SCAN_W - 54).contains(&x) || !(8..SCAN_H - 8).contains(&y)
        });
        let picture = frame(SCAN_W, SCAN_H, |x, y| {
            !(3..SCAN_W - 3).contains(&x) || !(4..SCAN_H - 4).contains(&y)
        });
        let black = frame(SCAN_W, SCAN_H, |_, _| true);
        let bars = bars_of_frames([black.as_slice(), fade.as_slice(), picture.as_slice()]).unwrap();
        assert_eq!(bars.x, 4.0 / SCAN_W as f64);
        assert_eq!(bars.y, 5.0 / SCAN_H as f64);
    }

    #[test]
    fn no_judged_frame_gives_no_answer() {
        let black = frame(SCAN_W, SCAN_H, |_, _| true);
        assert_eq!(bars_of_frames([black.as_slice()]), None);
    }
}
