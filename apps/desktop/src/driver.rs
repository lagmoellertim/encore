//! Drives a running Encore, for `tests/app` and `tools/dev-harness`: one channel for everything, whatever draws the screen. The packages
//! have it too, so the tests can try exactly what people install.
//!
//! Started with `--test-driver`, each line on stdin is `{"id": 1, "cmd": "press", "args": {"key": "Enter"}}` and is
//! answered on stdout as `@encore {"id": 1, "ok": …}` or `{"id": 1, "error": "…"}`. [`Command`] has them all. What a
//! player does and sees is in the words of [`crate::drive`], which the tests use too; the rest asks the app itself.
//! Encore quits when stdin closes, so nothing stays behind when the harness goes.
//!
//! In a released Encore this must not be a way in for others:
//! - Only the start option turns it on. An Encore that runs can't be switched over.
//! - Only who started Encore can send commands: they come over stdin, never over the network. Behind it, Rune listens on
//!   a socket that only the same user can open, and only in this mode.
//! - Nothing records the microphones or the sound: those commands are in debug builds only.
//! - Rune's own developer options and the tests' environment variables do nothing without it
//!   ([`close_other_ways_in`], [`start_args`]).
//!
//! `tests/app/test_released.py` checks these on every package.

use crate::app::EncoreApp;
use crate::backend::events::AppEvent;
use crate::backend::trackpad::{PadNudgeEvent, PadSwipeEvent};
use crate::drive::{self, rune::Running, Frontend, Target};
use crate::gamepad::{PadButton, PadFamily, PadInputEvent};
use encore_store::LibraryQueryArgs;
use rune::Waker;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::BufRead;
use std::sync::{mpsc, Mutex, OnceLock};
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
    /// A key, such as `ArrowUp`, `f` or `Control+f`, or a text to type.
    Press {
        key: String,
    },
    Move {
        #[serde(flatten)]
        to: Target,
    },
    Click {
        #[serde(flatten)]
        on: Target,
    },
    Wheel {
        #[serde(flatten)]
        over: Target,
        /// Above 0 goes down the list.
        down: f32,
    },
    Resize {
        width: f32,
        height: f32,
    },
    /// Puts the window before the others, and waits until it stays there.
    Front,
    /// Saves a PNG of the window.
    Picture {
        file: String,
    },
    /// Which screen it is, what has the focus and what it says.
    Screen,
    /// Everything on the screen, from back to front.
    Parts,
    Pad {
        button: PadButton,
        #[serde(default)]
        family: Option<PadFamily>,
        #[serde(default)]
        hold_ms: Option<u64>,
    },
    /// Steps of a swipe on a pad's trackpad, to the right and down.
    Swipe {
        #[serde(default)]
        dx: i32,
        #[serde(default)]
        dy: i32,
    },
    /// A thumb that rests on a pad's trackpad, so far (-1 to 1) toward the next step. Without a place it lifts.
    Thumb {
        #[serde(default)]
        at: Option<(f32, f32)>,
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
    #[cfg(debug_assertions)]
    RecordVoice {
        seconds: f32,
    },
    #[cfg(debug_assertions)]
    RecordOutput {
        seconds: f32,
    },
    State,
    Library {
        /// One shelf of the library, such as `favorites`; all songs without it.
        #[serde(default)]
        shelf: Option<String>,
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        limit: Option<u32>,
    },
    Devices,
    /// Which Encore this is, and whether the programs it brings are there and run.
    Tools,
}

type Answer = Result<Value, String>;
/// Where an answer goes, once.
type Reply = Box<dyn FnOnce(Answer) + Send>;
type Question = Box<dyn FnOnce(&mut EncoreApp) + Send>;

/// What waits for the app's own thread.
static QUESTIONS: Mutex<Vec<Question>> = Mutex::new(Vec::new());
static WAKE: OnceLock<Waker> = OnceLock::new();

/// The start option that lets the program which started Encore drive it.
const OPTION: &str = "--test-driver";

/// What only a test may set: another place for the data and the songs, and recordings instead of microphones.
const FOR_TESTS: [&str; 3] = ["ENCORE_DATA_DIR", "ENCORE_LIBRARY_DIR", "ENCORE_FAKE_MICS"];
/// What Rune's developer tools listen to.
const FOR_RUNE: [&str; 3] = ["RUNE_INSPECT", "RUNE_PERF", "OTEL_"];

fn driven() -> bool {
    static DRIVEN: OnceLock<bool> = OnceLock::new();
    *DRIVEN.get_or_init(|| std::env::args_os().skip(1).any(|a| a == OPTION))
}

/// Makes a released Encore deaf to the variables of the tests and of Rune's tools. First thing in `main`: nothing has
/// read them yet, and there are no other threads.
pub fn close_other_ways_in() {
    if cfg!(debug_assertions) {
        return;
    }
    let names: Vec<_> = std::env::vars_os().map(|(name, _)| name).collect();
    for name in names {
        let text = name.to_string_lossy().to_ascii_uppercase();
        let of_rune = FOR_RUNE.iter().any(|start| text.starts_with(start));
        if of_rune || (!driven() && FOR_TESTS.contains(&&*text)) {
            std::env::remove_var(&name);
        }
    }
}

/// What to start Rune with. `None` leaves it to read the arguments that Encore got, which only a debug build does.
pub fn start_args() -> Option<Vec<String>> {
    if driven() {
        Some(drive::rune::start_args(crate::window::is_headless()))
    } else {
        (!cfg!(debug_assertions)).then(Vec::new)
    }
}

/// Starts to listen, when asked to.
pub fn listen(wake: Waker) {
    if !driven() || WAKE.set(wake).is_err() {
        return;
    }
    // Hands and eyes work on a thread of their own, one thing after the other: they wait for the app's thread
    let (hands, work) = mpsc::channel::<(u64, Command)>();
    std::thread::spawn(move || {
        for (id, command) in work {
            answer(id, act(command));
        }
    });
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match serde_json::from_str::<Request>(&line) {
                Ok(Request { id, command }) if command.is_for_the_screen() => {
                    let _ = hands.send((id, command));
                }
                Ok(Request { id, command }) => {
                    in_the_app(move |app| run(app, command, Box::new(move |a| answer(id, a))));
                }
                Err(e) => {
                    let id = serde_json::from_str::<Value>(&line);
                    let id = id.ok().and_then(|v| v["id"].as_u64()).unwrap_or(0);
                    answer(id, Err(e.to_string()));
                }
            }
        }
        in_the_app(|app| app.quit());
        // Unless it hangs
        std::thread::sleep(crate::app::QUIT_LIMIT + Duration::from_secs(4));
        clean_up();
        crate::app::end_process(1);
    });
}

/// Encore ends.
pub fn clean_up() {
    if WAKE.get().is_some() {
        drive::rune::clean_up();
    }
}

fn answer(id: u64, answer: Answer) {
    let line = match answer {
        Ok(ok) => json!({ "id": id, "ok": ok }),
        Err(error) => json!({ "id": id, "error": error }),
    };
    println!("@encore {line}");
}

fn in_the_app(question: impl FnOnce(&mut EncoreApp) + Send + 'static) {
    QUESTIONS.lock().unwrap().push(Box::new(question));
    if let Some(wake) = WAKE.get() {
        wake();
    }
}

/// Called every frame.
pub fn poll(app: &mut EncoreApp) {
    let questions = std::mem::take(&mut *QUESTIONS.lock().unwrap());
    for q in questions {
        q(app);
    }
}

impl Command {
    /// Done by [`act`] in the words of [`crate::drive`], not by the app itself.
    fn is_for_the_screen(&self) -> bool {
        matches!(
            self,
            Self::Press { .. }
                | Self::Move { .. }
                | Self::Click { .. }
                | Self::Wheel { .. }
                | Self::Resize { .. }
                | Self::Front
                | Self::Picture { .. }
                | Self::Screen
                | Self::Parts
        )
    }
}

/// Does what a player does, and sees what they see.
fn act(command: Command) -> Answer {
    let on = &mut Running;
    let nothing = |()| Value::Null;
    let point = |(x, y): (f32, f32)| json!({ "x": x, "y": y });
    match command {
        Command::Press { key } => drive::press(on, &key).map(nothing),
        Command::Move { to } => drive::move_mouse(on, &to).map(point),
        Command::Click { on: target } => drive::click(on, &target).map(point),
        Command::Wheel { over, down } => drive::wheel(on, &over, down).map(nothing),
        Command::Resize { width, height } => {
            let (width, height) = on.resize((width, height))?;
            Ok(json!({ "width": width, "height": height }))
        }
        Command::Front => {
            // A Mac doesn't always do it when asked once
            for _ in 0..5 {
                on.to_front()?;
                if crate::window::gets_focus() {
                    return Ok(Value::Null);
                }
            }
            Err("the window doesn't keep the focus".into())
        }
        Command::Picture { file } => on.picture(&file).map(nothing),
        Command::Parts => value(on.look()?),
        Command::Screen => {
            let (tell, told) = mpsc::channel();
            in_the_app(move |app| {
                let _ = tell.send(json!({
                    "screen": app.shell.route.screen_name(),
                    "overlays": app.shell.overlays.iter().map(|o| format!("{o:?}")).collect::<Vec<_>>(),
                    "dialog": app.dialog.is_some(),
                    "toasts": app.shell.toasts.iter().map(|t| &t.message).collect::<Vec<_>>(),
                }));
            });
            let mut now = told.recv().map_err(text)?;
            let sight = on.look()?;
            now["focused"] = value(sight.focused())?;
            now["text"] = json!(sight.text());
            now["moving"] = json!(sight.moving);
            now["size"] = json!({ "width": sight.size.0, "height": sight.size.1 });
            Ok(now)
        }
        _ => Err("not for the screen".into()),
    }
}

fn text(e: impl ToString) -> String {
    e.to_string()
}

fn value(v: impl serde::Serialize) -> Answer {
    serde_json::to_value(v).map_err(text)
}

/// Asks the app, or does to it what no player's hand does.
fn run(app: &mut EncoreApp, command: Command, reply: Reply) {
    let Some(state) = app.backend.app_state.clone() else {
        return reply(Err("Encore runs with made-up songs".into()));
    };
    let events = app.backend.events.clone();
    #[cfg(debug_assertions)]
    let file = |kind: &str| {
        let dir = crate::paths::app_data_dir().join("debug");
        std::fs::create_dir_all(&dir).map_err(text)?;
        let now = chrono::Local::now().format("%Y%m%d_%H%M%S");
        Ok::<_, String>(dir.join(format!("{kind}_{now}.wav")).display().to_string())
    };
    match command {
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
                        repeat: false,
                        value,
                        family,
                    }));
                    if pressed {
                        std::thread::sleep(Duration::from_millis(hold_ms.unwrap_or(50)));
                    }
                }
                reply(Ok(Value::Null));
            });
        }
        Command::Swipe { dx, dy } => {
            let family = PadFamily::Generic;
            events.emit(AppEvent::PadSwipe(PadSwipeEvent {
                dx,
                dy,
                upright: false,
                stick: false,
                repeat: false,
                family,
            }));
            reply(Ok(Value::Null));
        }
        Command::Thumb { at } => {
            let (x, y) = at.unwrap_or_default();
            events.emit(AppEvent::PadNudge(PadNudgeEvent {
                x,
                y,
                touching: at.is_some(),
                stick: false,
            }));
            reply(Ok(Value::Null));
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
            let hop = encore_audio::PitchHop {
                pitch: Some(pitch),
                timestamp_ms: None,
                captured_at: None,
                level: None,
            };
            state.mic_registry.dispatch_pitch(mic, &hop);
            reply(Ok(Value::Null))
        }
        Command::OutputLoss { lost } => {
            state.audio_engine.simulate_output_loss(lost);
            reply(Ok(Value::Null))
        }
        #[cfg(debug_assertions)]
        Command::RecordVoice { seconds } => reply(file("voice").and_then(|f| {
            encore_audio::start_voice_debug_recording(seconds, &f).map_err(text)?;
            Ok(json!(f))
        })),
        #[cfg(debug_assertions)]
        Command::RecordOutput { seconds } => {
            std::thread::spawn(move || {
                let made = file("output").and_then(|f| {
                    let engine = &state.audio_engine;
                    engine.write_output_debug_wav(seconds, &f).map_err(text)?;
                    Ok(json!(f))
                });
                reply(made);
            });
        }
        Command::State => {
            let Some(runtime) = app.backend.runtime.clone() else {
                return reply(Err("Encore has no backend".into()));
            };
            runtime.spawn(async move {
                let player = state.media_player.lock().await;
                let playback = player.as_ref().map(|p| p.state());
                drop(player);
                let plugins = state.plugin_host.list();
                let paths = state.library_paths.lock().map(|p| p.clone());
                let made = value(json!({
                    "active_mics": state.mic_registry.active_mic_numbers(),
                    "playback_state": playback,
                    "library_paths": paths.unwrap_or_default(),
                    "library_song_count": songs(&state, None, None, 1).map(|r| r.0).unwrap_or_default(),
                    "audio_engine": state.audio_engine.debug_state(),
                    "plugins": plugins,
                    "jobs": state.download_manager.list(),
                }));
                reply(made);
            });
        }
        Command::Library {
            shelf,
            query,
            limit,
        } => reply(songs(&state, shelf, query, limit.unwrap_or(1000)).map(|r| r.1)),
        Command::Devices => reply(value(crate::commands::mics::input_devices_current(&state))),
        Command::Tools => {
            std::thread::spawn(move || {
                let ffmpeg = encore_audio::video::ffmpeg_path();
                let uv = encore_plugins::manifest::bundled_tool_path("uv", cfg!(windows));
                reply(Ok(json!({
                    "version": env!("CARGO_PKG_VERSION"),
                    "ffmpeg": tried(ffmpeg, "-version"),
                    "uv": tried(uv, "--version"),
                })));
            });
        }
        _ => reply(Err("not for the app".into())),
    }
}

/// Where a program is, whether it came with Encore, and the first line it says about itself.
fn tried(program: Option<std::path::PathBuf>, ask: &str) -> Value {
    let Some(program) = program else {
        return Value::Null;
    };
    let mut run = std::process::Command::new(&program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        run.creation_flags(0x0800_0000); // no console window
    }
    let said = match run.arg(ask).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        Ok(out) => format!("ended with {}", out.status),
        Err(e) => e.to_string(),
    };
    let exe = std::env::current_exe().unwrap_or_default();
    json!({
        "file": program,
        "own": program.parent() == exe.parent(),
        "says": said.lines().next(),
    })
}

/// How many songs there are, and the first of them by title.
fn songs(
    state: &crate::state::AppState,
    shelf: Option<String>,
    text_: Option<String>,
    limit: u32,
) -> Result<(u64, Value), String> {
    let args = LibraryQueryArgs {
        shelf: shelf.unwrap_or("all".into()),
        sort: "title".into(),
        text: text_,
        offset: 0,
        limit,
    };
    let found = state.store.library_query(&args).map_err(text)?;
    Ok((found.total as u64, value(found.songs)?))
}
