use anyhow::{Context, Result};
use futures_util::SinkExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::{broadcast, watch};
use tokio_tungstenite::tungstenite::Message;

use crate::playback::AudioClock;
use crate::video_bars::{cached_video_bars, measure_video_bars, FrameBars, VideoFileKey};

#[cfg(target_os = "windows")]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg.exe";
#[cfg(not(target_os = "windows"))]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg";

/// Resolves the FFmpeg executable path in priority order:
/// 1. `ENCORE_FFMPEG` environment variable
/// 2. Binary adjacent to the running executable (for future bundled sidecar)
/// 3. System `PATH`
pub fn ffmpeg_path() -> Option<PathBuf> {
    // 1. ENCORE_FFMPEG environment variable
    if let Ok(env_path) = std::env::var("ENCORE_FFMPEG") {
        let p = PathBuf::from(env_path);
        if p.is_file() {
            return Some(p);
        }
    }

    // 2. Binary adjacent to the running executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let next_to_exe = parent.join(FFMPEG_BIN_NAME);
            if next_to_exe.is_file() {
                return Some(next_to_exe);
            }
        }
    }

    // 3. Search system PATH
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(FFMPEG_BIN_NAME);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Returns a user-friendly platform-specific installation hint when FFmpeg is missing.
pub fn ffmpeg_install_hint() -> &'static str {
    #[cfg(target_os = "macos")]
    return "Install via Homebrew: `brew install ffmpeg` or set ENCORE_FFMPEG environment variable.";
    #[cfg(target_os = "windows")]
    return "Install via Winget: `winget install Gyan.FFmpeg` or set ENCORE_FFMPEG environment variable.";
    #[cfg(target_os = "linux")]
    return "Install via your package manager (e.g. `sudo apt install ffmpeg` or `sudo dnf install ffmpeg`) or set ENCORE_FFMPEG environment variable.";
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return "Install FFmpeg or set ENCORE_FFMPEG environment variable.";
}

/// Returns the platform-specific hardware acceleration decoder name.
pub fn os_hwaccel_name() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return Some("videotoolbox");
    #[cfg(target_os = "windows")]
    return Some("d3d11va");
    #[cfg(target_os = "linux")]
    return Some("vaapi");
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return None;
}

/// How early a frame is sent before its time. The screen decodes it ahead and shows it on the
/// display refresh where its time comes up, so network and decode delays don't move it.
pub const FRAME_LEAD_MS: f64 = 200.0;

/// Song time a video frame belongs to. VIDEOGAP is how far into the video the song starts, so
/// video time = song time + gap, and ffmpeg can't start before the video's own start.
pub fn frame_song_ms(start_ms: f64, videogap_ms: f64, frame_idx: u64, frame_ms: f64) -> f64 {
    let video_start = (start_ms + videogap_ms).max(0.0);
    video_start - videogap_ms + frame_idx as f64 * frame_ms
}

/// A frame on the wire: the song time it belongs to (f64, little-endian), then the JPEG.
fn frame_message(song_ms: f64, jpeg: &[u8]) -> Vec<u8> {
    let mut msg = Vec::with_capacity(8 + jpeg.len());
    msg.extend_from_slice(&song_ms.to_le_bytes());
    msg.extend_from_slice(jpeg);
    msg
}

/// Windows: start console programs (ffmpeg) without opening a console window of their own.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The video's own frame rate, read from ffmpeg's description of the file. Forcing 30 fps made
/// a 25 fps video repeat every fifth frame, a visible judder.
async fn probe_frame_rate(ffmpeg_bin: &std::path::Path, source: &str) -> Option<f64> {
    let mut cmd = Command::new(ffmpeg_bin);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    let out = cmd
        .arg("-hide_banner")
        .arg("-i")
        .arg(source)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .await
        .ok()?;
    parse_frame_rate(&String::from_utf8_lossy(&out.stderr))
}

/// The first video stream's "N fps" from ffmpeg's stream description.
fn parse_frame_rate(description: &str) -> Option<f64> {
    let line = description.lines().find(|l| l.contains("Video:"))?;
    let at = line.find(" fps")?;
    let fps: f64 = line[..at].rsplit([' ', ',']).next()?.parse().ok()?;
    (fps.is_finite() && fps > 0.0).then_some(fps)
}

fn build_ffmpeg_command(
    ffmpeg_bin: &std::path::Path,
    source: &str,
    videogap_ms: f64,
    start_ms: f64,
    fps: f64,
    hwaccel: Option<&str>,
) -> Command {
    let is_live_stream = source.starts_with("rtsp://")
        || source.starts_with("rtmp://")
        || source.starts_with("srt://")
        || source.starts_with("udp://")
        || source.ends_with(".m3u8");

    let mut cmd = Command::new(ffmpeg_bin);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    if let Some(accel) = hwaccel {
        cmd.arg("-hwaccel").arg(accel);
    }

    if !is_live_stream {
        let effective_start_sec = ((start_ms + videogap_ms).max(0.0) / 1000.0).to_string();
        cmd.arg("-ss").arg(&effective_start_sec);
    }

    cmd.arg("-i")
        .arg(source)
        // The video's own frame rate (constant), at most Full HD
        .arg("-vf")
        .arg(format!(
            "fps={fps},scale='min(1920,iw)':'min(1080,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2"
        ))
        .arg("-f")
        .arg("image2pipe")
        .arg("-vcodec")
        .arg("mjpeg")
        .arg("-q:v")
        .arg("2")
        .arg("-an")
        .arg("pipe:1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    cmd
}

#[derive(Clone)]
pub struct VideoEngine {
    port: u16,
    running: Arc<AtomicBool>,
    generation: Arc<AtomicUsize>,
    source: String,
    videogap_ms: f64,
    /// Frames per second ffmpeg is asked for: the video's own rate, 10 to 60.
    fps: f64,
    ffmpeg_bin: PathBuf,
    ffmpeg_killer: Arc<tokio::sync::Mutex<Option<tokio::process::Child>>>,
    frame_tx: broadcast::Sender<Arc<Vec<u8>>>,
    latest_frame: Arc<RwLock<Option<Arc<Vec<u8>>>>>,
    /// The bars baked into the video, as the text message the screen gets (`bars_message`);
    /// `None` while they are still being measured.
    bars_tx: Arc<watch::Sender<Option<Arc<str>>>>,
    clock: AudioClock,
}

/// The bars message on the video stream: `{"bars":{"x":…,"y":…}}`, or `{"bars":null}` when they
/// could not be measured and the screen measures them from the frames as they play.
fn bars_message(bars: Option<FrameBars>) -> Arc<str> {
    serde_json::json!({ "bars": bars }).to_string().into()
}

impl VideoEngine {
    pub async fn start(
        source: String,
        videogap: f64,
        start_ms: f64,
        clock: AudioClock,
    ) -> Result<Option<Self>> {
        let ffmpeg_bin = match ffmpeg_path() {
            Some(path) => path,
            None => {
                tracing::warn!(
                    "FFmpeg was not found. Video playback is disabled for '{}'. {}",
                    source,
                    ffmpeg_install_hint()
                );
                return Ok(None);
            }
        };

        let (frame_tx, _) = broadcast::channel::<Arc<Vec<u8>>>(16);
        let running = Arc::new(AtomicBool::new(true));
        let generation = Arc::new(AtomicUsize::new(0));
        let latest_frame: Arc<RwLock<Option<Arc<Vec<u8>>>>> = Arc::new(RwLock::new(None));
        let (bars_tx, _) = watch::channel::<Option<Arc<str>>>(None);
        let bars_tx = Arc::new(bars_tx);

        // Bind to a free dynamic port on localhost
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .context("Failed to bind local video loopback server")?;
        let port = listener.local_addr()?.port();

        let ffmpeg_killer = Arc::new(tokio::sync::Mutex::new(None));

        // Spawn WebSocket loopback server
        let running_srv = Arc::clone(&running);
        let tx_srv = frame_tx.clone();
        let latest_srv = Arc::clone(&latest_frame);
        let bars_srv = Arc::clone(&bars_tx);

        tokio::spawn(async move {
            while running_srv.load(Ordering::Relaxed) {
                if let Ok((socket, _)) = listener.accept().await {
                    let mut rx = tx_srv.subscribe();
                    let latest = Arc::clone(&latest_srv);
                    let mut bars_rx = bars_srv.subscribe();
                    tokio::spawn(async move {
                        if let Ok(mut ws_stream) = tokio_tungstenite::accept_async(socket).await {
                            // The bars first, when known, so the first frame is already cut right
                            let known_bars = bars_rx.borrow_and_update().clone();
                            if let Some(text) = known_bars {
                                if ws_stream.send(Message::Text((*text).into())).await.is_err() {
                                    return;
                                }
                            }

                            // Send the latest cached frame immediately so the video doesn't show blank
                            let cached_frame = latest.read().ok().and_then(|g| g.clone());
                            if let Some(frame) = cached_frame {
                                let msg = Message::Binary((*frame).clone().into());
                                if ws_stream.send(msg).await.is_err() {
                                    return;
                                }
                            }

                            // Stream paced frames in real time over WebSocket, and the bars when
                            // their measurement comes in
                            let mut bars_open = true;
                            loop {
                                let msg = tokio::select! {
                                    frame = rx.recv() => match frame {
                                        Ok(frame) => Message::Binary((*frame).clone().into()),
                                        Err(_) => break,
                                    },
                                    changed = bars_rx.changed(), if bars_open => {
                                        if changed.is_err() {
                                            bars_open = false;
                                            continue;
                                        }
                                        let text = bars_rx.borrow_and_update().clone();
                                        match text {
                                            Some(text) => Message::Text((*text).into()),
                                            None => continue,
                                        }
                                    }
                                };
                                if ws_stream.send(msg).await.is_err() {
                                    break;
                                }
                            }
                        }
                    });
                }
            }
        });

        // `videogap` is in milliseconds (the screen converts the song's seconds). Guessing the
        // unit by size turned a 20 ms gap into 20 seconds.
        let videogap_ms = videogap;
        let is_file = !source.contains("://") && !source.ends_with(".m3u8");
        let fps = if is_file {
            probe_frame_rate(&ffmpeg_bin, &source).await
        } else {
            None
        }
        .unwrap_or(30.0)
        .clamp(10.0, 60.0);

        let engine = Self {
            port,
            running,
            generation,
            source,
            videogap_ms,
            fps,
            ffmpeg_bin,
            ffmpeg_killer,
            frame_tx,
            latest_frame,
            bars_tx,
            clock,
        };

        engine.measure_bars(is_file);
        engine.spawn_ffmpeg(start_ms).await?;

        Ok(Some(engine))
    }

    /// The bars baked into the video: kept from an earlier play of the same file, or measured
    /// from its keyframes now (and kept). A stream isn't measured: the screen measures it live.
    fn measure_bars(&self, is_file: bool) {
        let key = is_file.then(|| VideoFileKey::of(&self.source)).flatten();
        let Some(key) = key else {
            self.bars_tx.send_replace(Some(bars_message(None)));
            return;
        };
        if let Some(bars) = cached_video_bars(&key) {
            self.bars_tx.send_replace(Some(bars_message(Some(bars))));
            return;
        }
        // Not kept yet: measure now, or wait for the scan Get Ready started.
        let ffmpeg_bin = self.ffmpeg_bin.clone();
        let bars_tx = Arc::clone(&self.bars_tx);
        tokio::spawn(async move {
            let bars = measure_video_bars(&ffmpeg_bin, &key.path).await;
            bars_tx.send_replace(Some(bars_message(bars)));
        });
    }

    pub fn stream_url(&self) -> String {
        format!("ws://127.0.0.1:{}/video_ws", self.port)
    }

    pub async fn spawn_ffmpeg(&self, start_ms: f64) -> Result<()> {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;

        let mut killer = self.ffmpeg_killer.lock().await;
        if let Some(mut old) = killer.take() {
            let _ = old.kill().await;
        }

        let initial_hwaccel = os_hwaccel_name();
        let mut cmd = build_ffmpeg_command(
            &self.ffmpeg_bin,
            &self.source,
            self.videogap_ms,
            start_ms,
            self.fps,
            initial_hwaccel,
        );

        let mut child = cmd
            .spawn()
            .context("Failed to spawn FFmpeg video process")?;
        let stdout = child
            .stdout
            .take()
            .context("Failed to open FFmpeg stdout")?;
        let stderr = child.stderr.take();

        if let Some(err_stream) = stderr {
            tokio::spawn(async move {
                let mut reader = tokio::io::BufReader::new(err_stream);
                let mut line = String::new();
                use tokio::io::AsyncBufReadExt;
                while let Ok(n) = reader.read_line(&mut line).await {
                    if n == 0 {
                        break;
                    }
                    let trimmed = line.trim();
                    if trimmed.contains("Error")
                        || trimmed.contains("failed")
                        || trimmed.contains("No such file")
                    {
                        tracing::warn!("FFmpeg: {}", trimmed);
                    }
                    line.clear();
                }
            });
        }

        *killer = Some(child);
        drop(killer);

        let tx = self.frame_tx.clone();
        let latest_frame = Arc::clone(&self.latest_frame);
        let running = Arc::clone(&self.running);
        let generation = Arc::clone(&self.generation);
        let clock = self.clock.clone();
        let videogap_ms = self.videogap_ms;
        let fps = self.fps;
        let ffmpeg_bin = self.ffmpeg_bin.clone();
        let source = self.source.clone();
        let killer_ref = Arc::clone(&self.ffmpeg_killer);

        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::with_capacity(128 * 1024, stdout);
            let mut buffer = Vec::with_capacity(256 * 1024);
            let mut chunk = vec![0u8; 64 * 1024];
            let mut frame_idx: u64 = 0;
            let mut hwaccel_active = initial_hwaccel.is_some();

            while running.load(Ordering::Relaxed) && generation.load(Ordering::Relaxed) == gen {
                let frame_bytes = match read_next_jpeg_frame(&mut reader, &mut buffer, &mut chunk)
                    .await
                {
                    Some(fb) => fb,
                    None => {
                        // If hwaccel failed on the very first frame, fall back to software decoding
                        if frame_idx == 0
                            && hwaccel_active
                            && running.load(Ordering::Relaxed)
                            && generation.load(Ordering::Relaxed) == gen
                        {
                            tracing::warn!(
                                "Hardware-accelerated decoding failed for '{}'. Falling back to software decoding.",
                                source
                            );
                            hwaccel_active = false;
                            let mut sw_cmd = build_ffmpeg_command(
                                &ffmpeg_bin,
                                &source,
                                videogap_ms,
                                start_ms,
                                fps,
                                None, // Software decoding fallback
                            );
                            if let Ok(mut sw_child) = sw_cmd.spawn() {
                                if let Some(sw_stdout) = sw_child.stdout.take() {
                                    let mut k = killer_ref.lock().await;
                                    if let Some(mut old) = k.take() {
                                        let _ = old.kill().await;
                                    }
                                    *k = Some(sw_child);
                                    drop(k);
                                    reader =
                                        tokio::io::BufReader::with_capacity(128 * 1024, sw_stdout);
                                    buffer.clear();
                                    continue;
                                }
                            }
                        }
                        break; // EOF or killed
                    }
                };

                let song_ms = frame_song_ms(start_ms, videogap_ms, frame_idx, 1000.0 / fps);

                // Send each frame FRAME_LEAD_MS before its time, paused or playing: the screen
                // queues it and shows it on time by the clock of what is heard.
                loop {
                    if !running.load(Ordering::Relaxed) || generation.load(Ordering::Relaxed) != gen
                    {
                        return;
                    }

                    let audio_ms = clock.get_position_ms();

                    if audio_ms < song_ms - FRAME_LEAD_MS {
                        let wait = if clock.is_playing() {
                            (song_ms - FRAME_LEAD_MS - audio_ms).clamp(1.0, 20.0)
                        } else {
                            15.0
                        };
                        tokio::time::sleep(tokio::time::Duration::from_millis(wait as u64)).await;
                        continue;
                    }

                    // Far behind (a slow start or a stall): skip to catch up. The screen trails
                    // this clock by the output latency, so allow for that.
                    if clock.is_playing() && audio_ms > song_ms + 500.0 {
                        frame_idx += 1;
                        break;
                    }

                    let arc_frame = Arc::new(frame_message(song_ms, &frame_bytes));
                    if let Ok(mut l) = latest_frame.write() {
                        *l = Some(Arc::clone(&arc_frame));
                    }
                    let _ = tx.send(arc_frame);
                    frame_idx += 1;
                    break;
                }
            }
        });

        Ok(())
    }

    pub async fn seek(&self, position_ms: f64) -> Result<()> {
        self.spawn_ffmpeg(position_ms).await
    }

    pub async fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        let mut killer = self.ffmpeg_killer.lock().await;
        if let Some(mut child) = killer.take() {
            let _ = child.kill().await;
        }
    }
}

async fn read_next_jpeg_frame<R: AsyncReadExt + Unpin>(
    reader: &mut R,
    buffer: &mut Vec<u8>,
    chunk: &mut [u8],
) -> Option<Vec<u8>> {
    loop {
        if let Some(soi) = find_jpeg_marker(buffer, 0xD8) {
            if soi > 0 {
                buffer.drain(..soi);
            }
            if let Some(eoi) = find_jpeg_marker(buffer, 0xD9) {
                if eoi > 0 {
                    let frame = buffer.drain(..=eoi + 1).collect::<Vec<u8>>();
                    return Some(frame);
                }
            }
        }

        let n = match reader.read(chunk).await {
            Ok(0) => {
                if let Some(soi) = find_jpeg_marker(buffer, 0xD8) {
                    if let Some(eoi) = find_jpeg_marker(buffer, 0xD9) {
                        if eoi > soi {
                            let frame = buffer.drain(..=eoi + 1).collect::<Vec<u8>>();
                            return Some(frame);
                        }
                    }
                }
                return None;
            }
            Ok(n) => n,
            Err(_) => return None,
        };

        buffer.extend_from_slice(&chunk[..n]);
    }
}

fn find_jpeg_marker(data: &[u8], marker: u8) -> Option<usize> {
    if data.len() < 2 {
        return None;
    }
    (0..data.len() - 1).find(|&i| data[i] == 0xFF && data[i + 1] == marker)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_belong_to_song_time_minus_the_gap() {
        // Gap 1.5 s: the song starts 1.5 s into the video, so the video's first frame belongs
        // to song time 0 when playback starts at 0.
        assert_eq!(frame_song_ms(0.0, 1500.0, 0, 40.0), 0.0);
        assert_eq!(frame_song_ms(0.0, 1500.0, 25, 40.0), 1000.0);
        // Started at 10 s: frames count from 10 s.
        assert_eq!(frame_song_ms(10_000.0, 1500.0, 1, 40.0), 10_040.0);
        // Gap -2 s: the video starts 2 s into the song; before that there is no frame.
        assert_eq!(frame_song_ms(0.0, -2000.0, 0, 40.0), 2000.0);
        assert_eq!(frame_song_ms(5000.0, -2000.0, 0, 40.0), 5000.0);
    }

    #[test]
    fn reads_the_video_frame_rate() {
        let desc = "  Stream #0:0[0x1](und): Video: h264 (High), yuv420p(tv, bt709), 1920x1080 [SAR 1:1 DAR 16:9], 4970 kb/s, 25 fps, 25 tbr, 12800 tbn (default)";
        assert_eq!(parse_frame_rate(desc), Some(25.0));
        let ntsc = "Stream #0:0: Video: h264, yuv420p, 1280x720, 29.97 fps, 29.97 tbr";
        assert_eq!(parse_frame_rate(ntsc), Some(29.97));
        assert_eq!(parse_frame_rate("Stream #0:1: Audio: aac, 44100 Hz"), None);
    }

    #[test]
    fn frame_message_carries_its_song_time() {
        let msg = frame_message(1234.5, &[0xFF, 0xD8]);
        assert_eq!(f64::from_le_bytes(msg[..8].try_into().unwrap()), 1234.5);
        assert_eq!(&msg[8..], &[0xFF, 0xD8]);
    }

    #[test]
    fn test_jpeg_marker_detection() {
        let dummy = vec![0x00, 0xFF, 0xD8, 0x12, 0x34, 0xFF, 0xD9, 0x56];
        assert_eq!(find_jpeg_marker(&dummy, 0xD8), Some(1));
        assert_eq!(find_jpeg_marker(&dummy, 0xD9), Some(5));
        assert_eq!(find_jpeg_marker(&dummy, 0xDA), None);
    }

    #[test]
    fn test_ffmpeg_install_hint_non_empty() {
        let hint = ffmpeg_install_hint();
        assert!(!hint.is_empty());
        assert!(hint.contains("ENCORE_FFMPEG"));
    }

    #[test]
    fn test_os_hwaccel_name() {
        let hwaccel = os_hwaccel_name();
        #[cfg(target_os = "macos")]
        assert_eq!(hwaccel, Some("videotoolbox"));
        #[cfg(target_os = "windows")]
        assert_eq!(hwaccel, Some("d3d11va"));
        #[cfg(target_os = "linux")]
        assert_eq!(hwaccel, Some("vaapi"));
    }

    #[test]
    fn test_ffmpeg_path_env_override() {
        let temp_dir = std::env::temp_dir();
        let dummy_path = temp_dir.join("test_dummy_ffmpeg_probe");
        let _ = std::fs::write(&dummy_path, b"dummy ffmpeg binary");

        std::env::set_var("ENCORE_FFMPEG", dummy_path.to_string_lossy().to_string());
        let resolved = ffmpeg_path();
        assert_eq!(resolved, Some(dummy_path.clone()));

        std::env::remove_var("ENCORE_FFMPEG");
        let _ = std::fs::remove_file(dummy_path);
    }
}
