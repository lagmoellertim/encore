//! Commands for a running Encore, for `tools/dev-harness`: what Rune's inspect socket can't do, such as the buttons
//! of a pad or a sung note. With `ENCORE_DEBUG_STDIN=1`, each line on stdin is `{"id": 1, "cmd": "pad", "args": {…}}`
//! and is answered on stdout as `@encore {"id": 1, "ok": …}` or `{"id": 1, "error": "…"}`. Encore quits when stdin
//! closes, so nothing stays behind when the harness goes. Debug builds only.

use crate::app::EncoreApp;
use crate::backend::events::AppEvent;
use crate::gamepad::{PadButton, PadFamily, PadInputEvent};
use crate::mics::MicPitchEvent;
use encore_store::LibraryQueryArgs;
use rune::Waker;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::BufRead;
use std::sync::Mutex;
use std::time::Duration;

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case")]
enum Command {
    Pad {
        button: PadButton,
        #[serde(default)]
        family: Option<PadFamily>,
        #[serde(default)]
        hold_ms: Option<u64>,
    },
    Pitch {
        mic: u32,
        midi: f32,
        #[serde(default)]
        clarity: Option<f32>,
        #[serde(default)]
        rms: Option<f32>,
    },
    OutputLoss {
        lost: bool,
    },
    RecordVoice {
        seconds: f32,
    },
    RecordOutput {
        seconds: f32,
    },
    Screen,
    State,
    Library {
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    Devices,
}

type Answer = Result<Value, String>;

static REQUESTS: Mutex<Vec<Request>> = Mutex::new(Vec::new());

/// Starts to listen, when asked to.
pub fn listen(wake: Waker) {
    if std::env::var("ENCORE_DEBUG_STDIN").as_deref() != Ok("1") {
        return;
    }
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match serde_json::from_str(&line) {
                Ok(request) => {
                    REQUESTS.lock().unwrap().push(request);
                    wake();
                }
                Err(e) => {
                    let id = serde_json::from_str::<Value>(&line);
                    let id = id.ok().and_then(|v| v["id"].as_u64()).unwrap_or(0);
                    answer(id, Err(e.to_string()));
                }
            }
        }
        std::process::exit(0);
    });
}

fn answer(id: u64, answer: Answer) {
    let line = match answer {
        Ok(ok) => json!({ "id": id, "ok": ok }),
        Err(error) => json!({ "id": id, "error": error }),
    };
    println!("@encore {line}");
}

/// Called every frame.
pub fn poll(app: &mut EncoreApp) {
    let requests = std::mem::take(&mut *REQUESTS.lock().unwrap());
    for r in requests {
        if let Some(a) = run(app, r.id, r.command) {
            answer(r.id, a);
        }
    }
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

fn value(v: impl serde::Serialize) -> Answer {
    serde_json::to_value(v).map_err(text)
}

/// `None`: answered later.
fn run(app: &mut EncoreApp, id: u64, command: Command) -> Option<Answer> {
    if let Command::Screen = command {
        return Some(Ok(json!({
            "screen": app.shell.route.screen_name(),
            "overlays": app.shell.overlays.iter().map(|o| format!("{o:?}")).collect::<Vec<_>>(),
            "dialog": app.dialog.is_some(),
            "toasts": app.shell.toasts.iter().map(|t| &t.message).collect::<Vec<_>>(),
        })));
    }
    let Some(state) = app.backend.app_state.clone() else {
        return Some(Err("Encore runs with made-up songs".into()));
    };
    let events = app.backend.events.clone();
    let done = || Some(Ok(Value::Null));
    let file = |kind: &str| {
        let dir = crate::paths::app_data_dir().join("debug");
        std::fs::create_dir_all(&dir).map_err(text)?;
        let now = chrono::Local::now().format("%Y%m%d_%H%M%S");
        Ok::<_, String>(dir.join(format!("{kind}_{now}.wav")).display().to_string())
    };
    match command {
        Command::Screen => None,
        Command::Pad {
            button,
            family,
            hold_ms,
        } => {
            let family = family.unwrap_or(PadFamily::Generic);
            std::thread::spawn(move || {
                for pressed in [true, false] {
                    let value = if pressed { 1.0 } else { 0.0 };
                    events.emit(AppEvent::PadInput(PadInputEvent {
                        button,
                        pressed,
                        value,
                        family,
                    }));
                    if pressed {
                        std::thread::sleep(Duration::from_millis(hold_ms.unwrap_or(50)));
                    }
                }
                answer(id, Ok(Value::Null));
            });
            None
        }
        Command::Pitch {
            mic,
            midi,
            clarity,
            rms,
        } => {
            let semitone = midi.round() as i32;
            let pitch = encore_core::PitchResult {
                frequency: encore_core::midi_to_frequency(midi),
                clarity: clarity.unwrap_or(0.9),
                rms: rms.unwrap_or(0.1),
                midi_note: midi,
                semitone,
                cents_offset: (midi - semitone as f32) * 100.0,
                note_name: encore_core::pitch::note_name_static(semitone),
                timestamp_ms: None,
            };
            events.emit(AppEvent::MicPitch(MicPitchEvent {
                number: mic,
                pitch: pitch.clone(),
            }));
            let hop = encore_audio::PitchHop {
                pitch: Some(pitch),
                timestamp_ms: None,
                captured_at: None,
                level: None,
            };
            state.mic_registry.dispatch_pitch(mic, &hop);
            done()
        }
        Command::OutputLoss { lost } => {
            state.audio_engine.simulate_output_loss(lost);
            done()
        }
        Command::RecordVoice { seconds } => Some(file("voice").and_then(|f| {
            encore_audio::start_voice_debug_recording(seconds, &f).map_err(text)?;
            Ok(json!(f))
        })),
        Command::RecordOutput { seconds } => {
            std::thread::spawn(move || {
                let made = file("output").and_then(|f| {
                    let engine = &state.audio_engine;
                    engine.write_output_debug_wav(seconds, &f).map_err(text)?;
                    Ok(json!(f))
                });
                answer(id, made);
            });
            None
        }
        Command::State => {
            let runtime = app.backend.runtime.clone()?;
            runtime.spawn(async move {
                let player = state.media_player.lock().await;
                let playback = player.as_ref().map(|p| p.state());
                drop(player);
                let mut plugins = state.plugin_host.list();
                plugins
                    .iter_mut()
                    .for_each(crate::commands::plugins::format_plugin_icon);
                let paths = state.library_paths.lock().map(|p| p.clone());
                let made = value(json!({
                    "active_mics": state.mic_registry.active_mic_numbers(),
                    "playback_state": playback,
                    "library_paths": paths.unwrap_or_default(),
                    "library_song_count": songs(&state, None, 1).map(|r| r.0).unwrap_or_default(),
                    "audio_engine": state.audio_engine.debug_state(),
                    "plugins": plugins,
                    "jobs": state.download_manager.list(),
                }));
                answer(id, made);
            });
            None
        }
        Command::Library { query, limit } => {
            Some(songs(&state, query, limit.unwrap_or(1000)).map(|r| r.1))
        }
        Command::Devices => Some(value(crate::commands::mics::input_devices_current(&state))),
    }
}

/// How many songs there are, and the first of them by title.
fn songs(
    state: &crate::state::AppState,
    text_: Option<String>,
    limit: u32,
) -> Result<(u64, Value), String> {
    let args = LibraryQueryArgs {
        shelf: "all".into(),
        sort: "title".into(),
        text: text_,
        offset: 0,
        limit,
    };
    let found = state.store.library_query(&args).map_err(text)?;
    Ok((found.total as u64, value(found.songs)?))
}
