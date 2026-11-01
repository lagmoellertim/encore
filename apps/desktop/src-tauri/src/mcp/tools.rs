use crate::{scan_folder_recursive, AppState};
use karaoke_audio::{list_input_devices, start_voice_debug_recording};
use karaoke_core::PitchResult;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

pub fn list_tools() -> Vec<crate::mcp::protocol::McpTool> {
    use crate::mcp::protocol::McpTool;
    vec![
        McpTool {
            name: "aurakaraoke_take_screenshot".into(),
            description: "Capture a full-resolution 1080p Retina screenshot of the live AuraKaraoke native desktop window directly through the embedded driver, saving to disk and returning image data.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Optional output file path (defaults to temporary directory)" }
                }
            }),
        },
        McpTool {
            name: "aurakaraoke_get_library".into(),
            description: "List real scanned UltraStar songs from the local music library, with optional title/artist search filtering.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Fuzzy search query by artist or title" },
                    "limit": { "type": "integer", "description": "Maximum number of songs to return (default 20)" }
                }
            }),
        },
        McpTool {
            name: "aurakaraoke_get_playback_state".into(),
            description: "Query current media playback status (track position, duration, play/pause state, vocal volume, mic volume).".into(),
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        McpTool {
            name: "aurakaraoke_send_key".into(),
            description: "Dispatch a keyboard or gamepad navigation key into the live desktop webview (e.g. ArrowRight, ArrowLeft, ArrowUp, ArrowDown, Enter, Escape, e, q, F1, d, Space).".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string", "description": "Key name to send (e.g. ArrowRight, Enter, Escape, e, q, F1, d, Space)" },
                    "repeat": { "type": "integer", "description": "Number of times to press the key (default 1)" }
                },
                "required": ["key"]
            }),
        },
        McpTool {
            name: "aurakaraoke_eval_js".into(),
            description: "Evaluate a JavaScript expression inside the running Tauri desktop webview context.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "code": { "type": "string", "description": "JavaScript code to execute in the webview" }
                },
                "required": ["code"]
            }),
        },
        McpTool {
            name: "aurakaraoke_get_ui_state".into(),
            description: "Inspect the current DOM state of the native window (window title, dimensions, focused element, active screen).".into(),
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
        McpTool {
            name: "aurakaraoke_inject_pitch".into(),
            description: "Inject a synthetic vocal pitch packet directly into the AuraKaraoke scoring & highway engine for automated DSP and scoring regression testing without physical singing.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "player": { "type": "integer", "description": "Singer track index (1 or 2, default 1)" },
                    "midi": { "type": "number", "description": "Midi pitch number (e.g. 60.0 for C4, 69.0 for A4)" },
                    "clarity": { "type": "number", "description": "Autocorrelation confidence [0.0 - 1.0] (default 0.95)" },
                    "rms": { "type": "number", "description": "RMS vocal energy (default 0.08)" }
                },
                "required": ["midi"]
            }),
        },
        McpTool {
            name: "aurakaraoke_record_voice_sample".into(),
            description: "Record 5.0 seconds of uncompressed 48 kHz microphone audio to debug_singing.wav and simultaneously dump debug_pitch_trace.json for DSP analysis.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "duration_seconds": { "type": "number", "description": "Duration in seconds (default 5.0)" }
                }
            }),
        },
        McpTool {
            name: "aurakaraoke_get_audio_devices".into(),
            description: "List all physical audio input devices detected by CPAL on the host machine.".into(),
            input_schema: json!({
                "type": "object",
                "properties": {}
            }),
        },
    ]
}

pub async fn call_tool(
    name: &str,
    args: Value,
    app: &AppHandle,
    state: &AppState,
) -> crate::mcp::protocol::McpCallResult {
    use crate::mcp::protocol::{McpCallResult, McpContent};

    match name {
        "aurakaraoke_take_screenshot" => {
            let custom_path = args.get("path").and_then(|v| v.as_str());
            let out_path = match custom_path {
                Some(p) => std::path::PathBuf::from(p),
                None => std::path::PathBuf::from("/var/folders/xh/8mw04jcd0_g64xd_xd6dntdw0000gp/T/opencode/aurakaraoke_mcp_screenshot.png"),
            };

            match query_webdriver_screenshot().await {
                Ok((b64, bytes)) => {
                    if let Err(e) = std::fs::write(&out_path, &bytes) {
                        return McpCallResult::error(format!("Failed to write screenshot file: {}", e));
                    }
                    McpCallResult {
                        content: vec![
                            McpContent::Text {
                                text: format!("Native desktop screenshot captured successfully: {}", out_path.display()),
                            },
                            McpContent::Image {
                                data: b64,
                                mime_type: "image/png".into(),
                            },
                        ],
                        is_error: false,
                    }
                }
                Err(e) => McpCallResult::error(format!("Screenshot capture failed: {}", e)),
            }
        }

        "aurakaraoke_get_library" => {
            let query = args.get("query").and_then(|v| v.as_str()).map(|s| s.to_lowercase());
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as usize;

            let paths = match state.library_paths.lock() {
                Ok(p) => p.clone(),
                Err(e) => return McpCallResult::error(format!("Failed to lock library paths: {}", e)),
            };

            let mut songs = Vec::new();
            for dir in paths.iter() {
                scan_folder_recursive(dir, &mut songs);
            }

            if let Some(q) = query {
                songs.retain(|s| s.title.to_lowercase().contains(&q) || s.artist.to_lowercase().contains(&q));
            }

            songs.truncate(limit);
            McpCallResult::json(&songs)
        }

        "aurakaraoke_get_playback_state" => {
            let player_lock = state.media_player.lock().await;
            if let Some(player) = player_lock.as_ref() {
                let playback_state = player.state();
                let mic_vol = f32::from_bits(state.mic_playback_volume.load(std::sync::atomic::Ordering::Relaxed));
                let info = json!({
                    "has_active_player": true,
                    "playback_state": playback_state,
                    "mic_monitor_volume": mic_vol,
                });
                McpCallResult::json(&info)
            } else {
                McpCallResult::json(&json!({
                    "has_active_player": false,
                    "message": "No media playback currently active"
                }))
            }
        }

        "aurakaraoke_send_key" => {
            let key = match args.get("key").and_then(|v| v.as_str()) {
                Some(k) => k,
                None => return McpCallResult::error("Missing required parameter 'key'"),
            };
            let repeat = args.get("repeat").and_then(|v| v.as_u64()).unwrap_or(1);

            let Some(window) = app.get_webview_window("main") else {
                return McpCallResult::error("Main desktop window not found");
            };

            let script = format!(
                r#"(() => {{
                    for (let i = 0; i < {repeat}; i++) {{
                        window.dispatchEvent(new KeyboardEvent('keydown', {{ key: '{key}', code: '{key}', bubbles: true, cancelable: true }}));
                        window.dispatchEvent(new KeyboardEvent('keyup', {{ key: '{key}', code: '{key}', bubbles: true, cancelable: true }}));
                    }}
                }})();"#,
                key = key.replace('\'', "\\'"),
                repeat = repeat
            );

            if let Err(e) = window.eval(&script) {
                return McpCallResult::error(format!("Failed to dispatch key event in webview: {}", e));
            }

            McpCallResult::text(format!("Dispatched key '{}' ({}x) to AuraKaraoke window", key, repeat))
        }

        "aurakaraoke_eval_js" => {
            let code = match args.get("code").and_then(|v| v.as_str()) {
                Some(c) => c,
                None => return McpCallResult::error("Missing required parameter 'code'"),
            };

            let Some(window) = app.get_webview_window("main") else {
                return McpCallResult::error("Main desktop window not found");
            };

            if let Err(e) = window.eval(code) {
                return McpCallResult::error(format!("Eval error: {}", e));
            }

            McpCallResult::text("JavaScript expression executed in main webview")
        }

        "aurakaraoke_get_ui_state" => {
            let Some(window) = app.get_webview_window("main") else {
                return McpCallResult::error("Main desktop window not found");
            };

            let script = r#"(() => {
                const info = {
                    title: document.title,
                    url: window.location.href,
                    viewport: { width: window.innerWidth, height: window.innerHeight, dpr: window.devicePixelRatio },
                    activeElement: document.activeElement ? (document.activeElement.tagName + ' ' + (document.activeElement.className || '')) : 'none',
                    bodySnippet: (document.body ? document.body.innerText : '').slice(0, 300)
                };
                console.log('[AuraKaraoke MCP UI State]', JSON.stringify(info));
            })();"#;

            let _ = window.eval(script);

            McpCallResult::text("UI state inspection trigger sent to webview (visible in console logs)")
        }

        "aurakaraoke_inject_pitch" => {
            let midi = match args.get("midi").and_then(|v| v.as_f64()) {
                Some(m) => m as f32,
                None => return McpCallResult::error("Missing required parameter 'midi'"),
            };
            let clarity = args.get("clarity").and_then(|v| v.as_f64()).unwrap_or(0.95) as f32;
            let rms = args.get("rms").and_then(|v| v.as_f64()).unwrap_or(0.08) as f32;
            let player = args.get("player").and_then(|v| v.as_u64()).unwrap_or(1);

            let freq = 440.0 * 2.0_f32.powf((midi - 69.0) / 12.0);
            let semitone = midi.round() as i32;
            let cents_offset = (midi - semitone as f32) * 100.0;
            let note_names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
            let note_idx = (semitone % 12).rem_euclid(12) as usize;
            let octave = (semitone / 12) - 1;
            let note_name = format!("{}{}", note_names[note_idx], octave);

            let result = PitchResult {
                frequency: freq,
                clarity,
                rms,
                midi_note: midi,
                semitone,
                cents_offset,
                note_name,
            };

            let event_name = if player == 2 { "pitch-p2" } else { "pitch-p1" };
            if let Err(e) = app.emit(event_name, &result) {
                return McpCallResult::error(format!("Failed to emit pitch event: {}", e));
            }

            McpCallResult::text(format!(
                "Injected synthetic pitch into {}: MIDI {:.2} ({:.1} Hz, clarity: {:.0}%, rms: {:.3})",
                event_name, midi, freq, clarity * 100.0, rms
            ))
        }

        "aurakaraoke_record_voice_sample" => {
            let dur = args.get("duration_seconds").and_then(|v| v.as_f64()).unwrap_or(5.0) as f32;
            let cwd = match std::env::current_dir() {
                Ok(c) => c,
                Err(e) => return McpCallResult::error(format!("Failed to get working directory: {}", e)),
            };
            let wav_path = cwd.join("debug_singing.wav");
            let wav_str = wav_path.to_string_lossy().to_string();

            if let Err(e) = start_voice_debug_recording(dur, &wav_str) {
                return McpCallResult::error(format!("Failed to start recording: {}", e));
            }

            McpCallResult::text(format!("Recording {:.1}s voice sample to {}", dur, wav_str))
        }

        "aurakaraoke_get_audio_devices" => {
            match list_input_devices() {
                Ok(devices) => McpCallResult::json(&devices),
                Err(e) => McpCallResult::error(format!("Failed to list audio devices: {}", e)),
            }
        }

        _ => McpCallResult::error(format!("Unknown tool: '{}'", name)),
    }
}

async fn query_webdriver_screenshot() -> Result<(String, Vec<u8>), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let port: u16 = std::env::var("TAURI_WEBDRIVER_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4445);
    let addr = format!("127.0.0.1:{}", port);

    let mut stream = None;
    for _ in 0..15 {
        if let Ok(s) = TcpStream::connect(&addr).await {
            stream = Some(s);
            break;
        }
        tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
    }

    let mut stream = match stream {
        Some(s) => s,
        None => return Err(format!("Could not connect to embedded WebDriver on {} after 4.5s", addr)),
    };

    let req_body = r#"{"capabilities":{"alwaysMatch":{}}}"#;
    let req = format!(
        "POST /session HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        addr,
        req_body.len(),
        req_body
    );
    stream.write_all(req.as_bytes()).await.map_err(|e| e.to_string())?;

    let mut resp = Vec::new();
    stream.read_to_end(&mut resp).await.map_err(|e| e.to_string())?;
    let resp_str = String::from_utf8_lossy(&resp);

    let body = resp_str.split("\r\n\r\n").nth(1).ok_or("Invalid HTTP response from WebDriver")?;
    let parsed: serde_json::Value = serde_json::from_str(body).map_err(|e| e.to_string())?;
    let session_id = parsed["value"]["sessionId"].as_str().ok_or("No sessionId in WebDriver response")?;

    let mut stream2 = TcpStream::connect(&addr)
        .await
        .map_err(|e| format!("Could not reconnect to WebDriver on {}: {}", addr, e))?;

    let req2 = format!(
        "GET /session/{}/screenshot HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        session_id,
        addr
    );
    stream2.write_all(req2.as_bytes()).await.map_err(|e| e.to_string())?;

    let mut resp2 = Vec::new();
    stream2.read_to_end(&mut resp2).await.map_err(|e| e.to_string())?;
    let resp_str2 = String::from_utf8_lossy(&resp2);

    let body2 = resp_str2.split("\r\n\r\n").nth(1).ok_or("Invalid HTTP response for screenshot")?;
    let parsed2: serde_json::Value = serde_json::from_str(body2).map_err(|e| e.to_string())?;
    let b64 = parsed2["value"].as_str().ok_or("No base64 screenshot data in response")?;

    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| format!("Failed to decode base64 screenshot: {}", e))?;

    Ok((b64.to_string(), bytes))
}
