use anyhow::{Context, Result};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::broadcast;

use crate::playback::AudioClock;

pub fn normalize_videogap_to_ms(gap: f64) -> f64 {
    // In UltraStar, VIDEOGAP is conventionally in seconds (e.g. 1.5, -2.0).
    // If abs(gap) < 50.0, convert seconds to milliseconds.
    if gap.abs() < 50.0 {
        gap * 1000.0
    } else {
        gap
    }
}

pub struct VideoEngine {
    port: u16,
    running: Arc<AtomicBool>,
    generation: Arc<AtomicUsize>,
    source: String,
    videogap_ms: f64,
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
    ) -> Result<Self> {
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

        // Spawn HTTP streaming loopback server
        let running_srv = Arc::clone(&running);
        let tx_srv = frame_tx.clone();
        let latest_srv = Arc::clone(&latest_frame);

        tokio::spawn(async move {
            while running_srv.load(Ordering::Relaxed) {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut rx = tx_srv.subscribe();
                    let latest = Arc::clone(&latest_srv);
                    tokio::spawn(async move {
                        // Read initial HTTP request line
                        let mut req_buf = [0u8; 1024];
                        let _ = socket.read(&mut req_buf).await;

                        let header = "HTTP/1.1 200 OK\r\n\
                                      Content-Type: multipart/x-mixed-replace; boundary=frame\r\n\
                                      Access-Control-Allow-Origin: *\r\n\
                                      Cache-Control: no-cache, no-store, must-revalidate\r\n\
                                      Connection: close\r\n\r\n";
                        if socket.write_all(header.as_bytes()).await.is_err() {
                            return;
                        }

                        // Send the latest cached frame immediately so the video doesn't show blank
                        let cached_frame = latest.read().ok().and_then(|g| g.clone());
                        if let Some(frame) = cached_frame {
                            let part_header = format!(
                                "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                                frame.len()
                            );
                            let _ = socket.write_all(part_header.as_bytes()).await;
                            let _ = socket.write_all(&frame).await;
                            let _ = socket.write_all(b"\r\n").await;
                        }

                        // Stream paced frames in real time
                        while let Ok(frame) = rx.recv().await {
                            let part_header = format!(
                                "--frame\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
                                frame.len()
                            );
                            if socket.write_all(part_header.as_bytes()).await.is_err() {
                                break;
                            }
                            if socket.write_all(&frame).await.is_err() {
                                break;
                            }
                            if socket.write_all(b"\r\n").await.is_err() {
                                break;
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
            ffmpeg_killer,
            frame_tx,
            latest_frame,
            clock,
        };

        engine.spawn_ffmpeg(start_ms).await?;

        Ok(engine)
    }

    pub fn stream_url(&self) -> String {
        format!("http://127.0.0.1:{}/video_feed", self.port)
    }

    pub async fn spawn_ffmpeg(&self, start_ms: f64) -> Result<()> {
        let gen = self.generation.fetch_add(1, Ordering::SeqCst) + 1;

        let mut killer = self.ffmpeg_killer.lock().await;
        if let Some(mut old) = killer.take() {
            let _ = old.kill().await;
        }

        let is_live_stream = self.source.starts_with("rtsp://")
            || self.source.starts_with("rtmp://")
            || self.source.starts_with("srt://")
            || self.source.starts_with("udp://")
            || self.source.ends_with(".m3u8");

        let mut cmd = Command::new("ffmpeg");

        // Use videotoolbox hardware acceleration on macOS if possible
        #[cfg(target_os = "macos")]
        cmd.arg("-hwaccel").arg("videotoolbox");

        // If local file, seek accurately to target video time
        if !is_live_stream {
            let effective_start_sec = ((start_ms + self.videogap_ms).max(0.0) / 1000.0).to_string();
            cmd.arg("-ss").arg(&effective_start_sec);
        }

        cmd.arg("-i")
            .arg(&self.source)
            // Fix frame rate strictly to 30 fps and resize/pad cleanly to 720p 16:9
            .arg("-vf")
            .arg("fps=30,scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2")
            .arg("-f")
            .arg("image2pipe")
            .arg("-vcodec")
            .arg("mjpeg")
            .arg("-q:v")
            .arg("5")
            .arg("-an")
            .arg("pipe:1")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn().context("Failed to spawn FFmpeg video process")?;
        let stdout = child.stdout.take().context("Failed to open FFmpeg stdout")?;
        *killer = Some(child);

        let tx = self.frame_tx.clone();
        let latest_frame = Arc::clone(&self.latest_frame);
        let running = Arc::clone(&self.running);
        let generation = Arc::clone(&self.generation);
        let clock = self.clock.clone();
        let videogap_ms = self.videogap_ms;

        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::with_capacity(128 * 1024, stdout);
            let mut buffer = Vec::with_capacity(256 * 1024);
            let mut chunk = vec![0u8; 64 * 1024];
            let mut frame_idx: u64 = 0;

            while running.load(Ordering::Relaxed) && generation.load(Ordering::Relaxed) == gen {
                let frame_bytes = match read_next_jpeg_frame(&mut reader, &mut buffer, &mut chunk).await {
                    Some(fb) => fb,
                    None => break, // EOF or killed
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
                        let sleep_ms = diff.clamp(2.0, 25.0) as u64;
                        tokio::time::sleep(tokio::time::Duration::from_millis(sleep_ms)).await;
                        continue;
                    }

                    // If behind audio by more than 120ms, drop frame to catch up immediately
                    if audio_ms > target_audio_ms + 120.0 {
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
}
