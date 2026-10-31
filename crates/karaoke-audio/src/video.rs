use anyhow::{Context, Result};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::broadcast;

pub struct VideoEngine {
    port: u16,
    running: Arc<AtomicBool>,
    source: String,
    videogap_ms: f64,
    ffmpeg_killer: Arc<tokio::sync::Mutex<Option<tokio::process::Child>>>,
    frame_tx: broadcast::Sender<Arc<Vec<u8>>>,
}

impl VideoEngine {
    pub async fn start(source: String, videogap_ms: f64, start_ms: f64) -> Result<Self> {
        let (frame_tx, _) = broadcast::channel::<Arc<Vec<u8>>>(16);
        let running = Arc::new(AtomicBool::new(true));

        // Bind to a free dynamic port on localhost
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .context("Failed to bind local video loopback server")?;
        let port = listener.local_addr()?.port();

        let ffmpeg_killer = Arc::new(tokio::sync::Mutex::new(None));

        // Spawn HTTP streaming loopback server
        let running_srv = Arc::clone(&running);
        let tx_srv = frame_tx.clone();
        tokio::spawn(async move {
            while running_srv.load(Ordering::Relaxed) {
                if let Ok((mut socket, _)) = listener.accept().await {
                    let mut rx = tx_srv.subscribe();
                    tokio::spawn(async move {
                        // Read initial HTTP request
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

        let engine = Self {
            port,
            running,
            source: source.clone(),
            videogap_ms,
            ffmpeg_killer: ffmpeg_killer.clone(),
            frame_tx: frame_tx.clone(),
        };

        engine.spawn_ffmpeg(start_ms).await?;

        Ok(engine)
    }

    pub fn stream_url(&self) -> String {
        format!("http://127.0.0.1:{}/video_feed", self.port)
    }

    pub async fn spawn_ffmpeg(&self, start_ms: f64) -> Result<()> {
        let mut killer = self.ffmpeg_killer.lock().await;
        if let Some(mut old) = killer.take() {
            let _ = old.kill().await;
        }

        let effective_start_sec = ((start_ms + self.videogap_ms).max(0.0) / 1000.0).to_string();

        let mut cmd = Command::new("ffmpeg");
        // Use videotoolbox hardware acceleration on macOS if possible
        #[cfg(target_os = "macos")]
        cmd.arg("-hwaccel").arg("videotoolbox");

        cmd.arg("-ss")
            .arg(&effective_start_sec)
            .arg("-i")
            .arg(&self.source)
            .arg("-vf")
            .arg("scale=1280:720:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:(oh-ih)/2")
            .arg("-f")
            .arg("image2pipe")
            .arg("-vcodec")
            .arg("mjpeg")
            .arg("-q:v")
            .arg("4")
            .arg("-an")
            .arg("pipe:1")
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn().context("Failed to spawn FFmpeg video process")?;
        let stdout = child.stdout.take().context("Failed to open FFmpeg stdout")?;
        *killer = Some(child);

        let tx = self.frame_tx.clone();
        let running = Arc::clone(&self.running);

        tokio::spawn(async move {
            let mut reader = tokio::io::BufReader::new(stdout);
            let mut buf = vec![0u8; 64 * 1024];
            let mut frame_acc = Vec::with_capacity(128 * 1024);

            while running.load(Ordering::Relaxed) {
                let n = match reader.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(_) => break,
                };

                frame_acc.extend_from_slice(&buf[..n]);

                // Scan for complete JPEG frames (0xFF, 0xD8 to 0xFF, 0xD9)
                while let Some(soi_pos) = find_jpeg_marker(&frame_acc, 0xD8) {
                    if soi_pos > 0 {
                        frame_acc.drain(..soi_pos);
                    }
                    if let Some(eoi_pos) = find_jpeg_marker(&frame_acc, 0xD9) {
                        let full_frame = frame_acc.drain(..=eoi_pos + 1).collect::<Vec<u8>>();
                        let _ = tx.send(Arc::new(full_frame));
                    } else {
                        break;
                    }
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
