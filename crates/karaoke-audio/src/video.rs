use anyhow::{Context, Result};
use futures_util::SinkExt;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::Message;

use crate::playback::AudioClock;

#[cfg(target_os = "windows")]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg.exe";
#[cfg(not(target_os = "windows"))]
pub const FFMPEG_BIN_NAME: &str = "ffmpeg";

/// Resolves the FFmpeg executable path in priority order:
/// 1. `AURA_FFMPEG` environment variable
/// 2. Binary adjacent to the running executable (for future bundled sidecar)
/// 3. System `PATH`
pub fn ffmpeg_path() -> Option<PathBuf> {
    // 1. AURA_FFMPEG environment variable
    if let Ok(env_path) = std::env::var("AURA_FFMPEG") {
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
    return "Install via Homebrew: `brew install ffmpeg` or set AURA_FFMPEG environment variable.";
    #[cfg(target_os = "windows")]
    return "Install via Winget: `winget install Gyan.FFmpeg` or set AURA_FFMPEG environment variable.";
    #[cfg(target_os = "linux")]
    return "Install via your package manager (e.g. `sudo apt install ffmpeg` or `sudo dnf install ffmpeg`) or set AURA_FFMPEG environment variable.";
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    return "Install FFmpeg or set AURA_FFMPEG environment variable.";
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

pub fn normalize_videogap_to_ms(gap: f64) -> f64 {
    // In UltraStar, VIDEOGAP is conventionally in seconds (e.g. 1.5, -2.0).
    // If abs(gap) < 50.0, convert seconds to milliseconds.
    if gap.abs() < 50.0 {
        gap * 1000.0
    } else {
        gap
    }
}

fn build_ffmpeg_command(
    ffmpeg_bin: &std::path::Path,
    source: &str,
    videogap_ms: f64,
    start_ms: f64,
    hwaccel: Option<&str>,
) -> Command {
    let is_live_stream = source.starts_with("rtsp://")
        || source.starts_with("rtmp://")
        || source.starts_with("srt://")
        || source.starts_with("udp://")
        || source.ends_with(".m3u8");

    let mut cmd = Command::new(ffmpeg_bin);

    if let Some(accel) = hwaccel {
        cmd.arg("-hwaccel").arg(accel);
    }

    if !is_live_stream {
        let effective_start_sec = ((start_ms + videogap_ms).max(0.0) / 1000.0).to_string();
        cmd.arg("-ss").arg(&effective_start_sec);
    }

    cmd.arg("-i")
        .arg(source)
        // Fix frame rate strictly to 30 fps and preserve Full HD resolution up to 1080p
        .arg("-vf")
        .arg("fps=30,scale='min(1920,iw)':'min(1080,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2")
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
    ffmpeg_bin: PathBuf,
    ffmpeg_killer: Arc<tokio::sync::Mutex<Option<tokio::process::Child>>>,
    frame_tx: broadcast::Sender<Arc<Vec<u8>>>,
    latest_frame: Arc<RwLock<Option<Arc<Vec<u8>>>>>,
    clock: AudioClock,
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

        tokio::spawn(async move {
            while running_srv.load(Ordering::Relaxed) {
                if let Ok((socket, _)) = listener.accept().await {
                    let mut rx = tx_srv.subscribe();
                    let latest = Arc::clone(&latest_srv);
                    tokio::spawn(async move {
                        if let Ok(mut ws_stream) = tokio_tungstenite::accept_async(socket).await {
                            // Send the latest cached frame immediately so the video doesn't show blank
                            let cached_frame = latest.read().ok().and_then(|g| g.clone());
                            if let Some(frame) = cached_frame {
                                let msg = Message::Binary((*frame).clone().into());
                                if ws_stream.send(msg).await.is_err() {
                                    return;
                                }
                            }

                            // Stream paced frames in real time over WebSocket
                            while let Ok(frame) = rx.recv().await {
                                let msg = Message::Binary((*frame).clone().into());
                                if ws_stream.send(msg).await.is_err() {
                                    break;
                                }
                            }
                        }
                    });
                }
            }
        });

        let videogap_ms = normalize_videogap_to_ms(videogap);

        let engine = Self {
            port,
            running,
            generation,
            source,
            videogap_ms,
            ffmpeg_bin,
            ffmpeg_killer,
            frame_tx,
            latest_frame,
            clock,
        };

        engine.spawn_ffmpeg(start_ms).await?;

        Ok(Some(engine))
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
            initial_hwaccel,
        );

        let mut child = cmd.spawn().context("Failed to spawn FFmpeg video process")?;
        let stdout = child.stdout.take().context("Failed to open FFmpeg stdout")?;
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
                let frame_bytes = match read_next_jpeg_frame(&mut reader, &mut buffer, &mut chunk).await {
                    Some(fb) => fb,
                    None => {
                        // If hwaccel failed on the very first frame, fall back to software decoding
                        if frame_idx == 0 && hwaccel_active && running.load(Ordering::Relaxed) && generation.load(Ordering::Relaxed) == gen {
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
                                    reader = tokio::io::BufReader::with_capacity(128 * 1024, sw_stdout);
                                    buffer.clear();
                                    continue;
                                }
                            }
                        }
                        break; // EOF or killed
                    }
                };

                let frame_video_time_ms = (frame_idx as f64) * (1000.0 / 30.0);
                let target_audio_ms = start_ms + videogap_ms + frame_video_time_ms;

                // Pacing loop locked to CPAL audio master clock
                loop {
                    if !running.load(Ordering::Relaxed) || generation.load(Ordering::Relaxed) != gen {
                        return;
                    }

                    let audio_ms = clock.get_position_ms();
                    let is_playing = clock.is_playing();

                    // If audio is paused, sleep and do not emit
                    if !is_playing {
                        tokio::time::sleep(tokio::time::Duration::from_millis(15)).await;
                        continue;
                    }

                    // If ahead of audio clock, wait until audio catches up
                    if audio_ms < target_audio_ms {
                        let diff = target_audio_ms - audio_ms;
                        let sleep_ms = diff.clamp(1.0, 20.0) as u64;
                        tokio::time::sleep(tokio::time::Duration::from_millis(sleep_ms)).await;
                        continue;
                    }

                    // If behind audio by more than 80ms, drop frame to catch up immediately
                    if audio_ms > target_audio_ms + 80.0 {
                        frame_idx += 1;
                        break;
                    }

                    // Target time reached: emit frame
                    let arc_frame = Arc::new(frame_bytes);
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
    for i in 0..data.len() - 1 {
        if data[i] == 0xFF && data[i + 1] == marker {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_videogap_normalization() {
        assert_eq!(normalize_videogap_to_ms(1.5), 1500.0);
        assert_eq!(normalize_videogap_to_ms(-2.0), -2000.0);
        assert_eq!(normalize_videogap_to_ms(1500.0), 1500.0);
        assert_eq!(normalize_videogap_to_ms(-2000.0), -2000.0);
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
        assert!(hint.contains("AURA_FFMPEG"));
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

        std::env::set_var("AURA_FFMPEG", dummy_path.to_string_lossy().to_string());
        let resolved = ffmpeg_path();
        assert_eq!(resolved, Some(dummy_path.clone()));

        std::env::remove_var("AURA_FFMPEG");
        let _ = std::fs::remove_file(dummy_path);
    }
}
