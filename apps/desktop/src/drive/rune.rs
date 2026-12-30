//! [`Frontend`] with Rune: [`Running`] for the app as it runs, over Rune's inspect socket, and `Runtime` for the app in
//! a test. Nothing else that drives Encore knows about Rune.

use super::{Frontend, Key, Mouse, Part, Sight, Stroke};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The running app. Not from its UI thread, which has to answer.
pub struct Running;

/// Where Rune listens in this process.
fn socket() -> PathBuf {
    let name = format!("encore-{}", std::process::id());
    if cfg!(windows) {
        PathBuf::from(format!(r"\\.\pipe\{name}"))
    } else {
        std::env::temp_dir().join(name + ".sock")
    }
}

/// What to start Rune with, so [`Running`] works.
pub fn start_args(windowless: bool) -> Vec<String> {
    clean_up();
    let socket = socket().display().to_string();
    let args = ["--inspect-socket", &socket, "--size", "1280x720"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    if windowless {
        args.extend(["--scale", "2", "--realtime"].map(String::from));
    } else {
        // It may stay behind the other windows
        args.push("--inspect-background".into());
    }
    args
}

pub fn clean_up() {
    if cfg!(unix) {
        let _ = std::fs::remove_file(socket());
    }
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

fn connect() -> std::io::Result<Box<dyn Stream>> {
    #[cfg(unix)]
    {
        let stream = std::os::unix::net::UnixStream::connect(socket())?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        Ok(Box::new(stream))
    }
    #[cfg(windows)]
    {
        let mut pipe = std::fs::OpenOptions::new();
        Ok(Box::new(pipe.read(true).write(true).open(socket())?))
    }
}

/// Asks Rune's inspector: one line of JSON-RPC each way.
fn ask(method: &str, params: Value) -> Result<Value, String> {
    let start = Instant::now();
    let mut stream = loop {
        match connect() {
            Ok(stream) => break stream,
            // It isn't there right after the start, and a pipe is busy for a moment after each question
            Err(_) if start.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(format!("no inspector: {e}")),
        }
    };
    let failed = |e: std::io::Error| format!("{method}: {e}");
    let question = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    stream
        .write_all(format!("{question}\n").as_bytes())
        .map_err(failed)?;
    let mut answer = Vec::new();
    let mut chunk = vec![0; 1 << 16];
    while answer.last() != Some(&b'\n') {
        match stream.read(&mut chunk).map_err(failed)? {
            0 => return Err(format!("{method}: the inspector hung up")),
            n => answer.extend(&chunk[..n]),
        }
    }
    let mut answer: Value = serde_json::from_slice(&answer).map_err(|e| e.to_string())?;
    match answer["error"]["message"].as_str() {
        Some(e) => Err(format!("{method}: {e}")),
        None => Ok(answer["result"].take()),
    }
}

/// Rune answers when the next frame is drawn. A mouse that moves over nothing changes nothing, and Windows draws no
/// frame for that: the input was taken all the same.
fn input(event: Value) -> Result<(), String> {
    match ask("input", json!({ "events": [event], "timeout": 0.5 })) {
        Err(e) if !e.contains("timed out after") => Err(e),
        _ => Ok(()),
    }
}

impl Frontend for Running {
    fn key(&mut self, s: &Stroke) -> Result<(), String> {
        input(json!({
            "t": 0, "type": "key", "name": s.key.name(),
            "shift": s.shift, "ctrl": s.ctrl, "alt": s.alt, "logo": s.meta,
        }))
    }

    fn mouse(&mut self, does: Mouse) -> Result<(), String> {
        input(match does {
            Mouse::Move(x, y) => json!({ "t": 0, "type": "move", "x": x, "y": y }),
            Mouse::Down(x, y) => json!({ "t": 0, "type": "down", "x": x, "y": y }),
            Mouse::Up(x, y) => json!({ "t": 0, "type": "up", "x": x, "y": y }),
            Mouse::Wheel(x, y, down) => {
                json!({ "t": 0, "type": "wheel", "x": x, "y": y, "dx": 0, "dy": -down })
            }
        })
    }

    /// Rune answers an input when its frame is drawn.
    fn draw(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn look(&mut self) -> Result<Sight, String> {
        let tree = ask("tree", json!({}))?["tree"].take();
        let four = |v: &Value| serde_json::from_value::<[f32; 4]>(v.clone()).unwrap_or_default();
        let size: (f32, f32) =
            serde_json::from_value(tree["viewport"].clone()).map_err(|e| e.to_string())?;
        let text = |v: &Value| v.as_str().map(String::from);
        let part = |e: &Value| {
            let rect = four(&e["rect"]);
            let [x, y, w, h] = rect;
            let (left, top) = (x.max(0.0), y.max(0.0));
            let there = e["layerOpacity"].as_f64().unwrap_or(1.0) > 0.01;
            let visible = [
                left,
                top,
                (x + w).min(size.0) - left,
                (y + h).min(size.1) - top,
            ];
            Part {
                path: text(&e["path"]).unwrap_or_default(),
                key: text(&e["key"]),
                id: text(&e["testId"]),
                text: text(&e["text"]),
                rect,
                visible: if there { visible } else { [0.0; 4] },
            }
        };
        Ok(Sight {
            size,
            moving: tree["animating"] == json!(true),
            parts: tree["elements"]
                .as_array()
                .map(|all| all.iter().map(part).collect())
                .unwrap_or_default(),
        })
    }

    fn picture(&mut self, file: &str) -> Result<(), String> {
        ask("snap", json!({ "path": file })).map(|_| ())
    }

    fn resize(&mut self, (w, h): (f32, f32)) -> Result<(f32, f32), String> {
        let now = ask("window.resize", json!({ "width": w, "height": h }))?;
        let side = |name: &str| now[name].as_f64().map(|v| v as f32);
        side("width")
            .zip(side("height"))
            .ok_or(format!("no size in {now}"))
    }

    fn to_front(&mut self) -> Result<(), String> {
        ask("window.foreground", json!({ "confirm": true })).map(|_| ())
    }
}

impl From<&Stroke> for rune::KeyEvent {
    fn from(s: &Stroke) -> Self {
        use rune::Key as To;
        let mut ev = Self::from(match &s.key {
            Key::Up => To::Up,
            Key::Down => To::Down,
            Key::Left => To::Left,
            Key::Right => To::Right,
            Key::Enter => To::Enter,
            Key::Escape => To::Escape,
            Key::Tab => To::Tab,
            Key::Backspace => To::Backspace,
            Key::Delete => To::Delete,
            Key::Insert => To::Insert,
            Key::Home => To::Home,
            Key::End => To::End,
            Key::PageUp => To::PageUp,
            Key::PageDown => To::PageDown,
            Key::F(n) => To::Function(*n),
            Key::Text(t) => To::Text(t.clone()),
        });
        ev.mods.shift = s.shift;
        ev.mods.ctrl = s.ctrl;
        ev.mods.alt = s.alt;
        ev.mods.logo = s.meta;
        ev
    }
}

#[cfg(test)]
pub use in_a_test::{Drawn, Windowless};

#[cfg(test)]
mod in_a_test {
    use super::*;
    use crate::app::{on_key, poll, setup, view, EncoreApp};
    use rune::{Env, Runtime};

    /// Encore without a window. Time stands still between frames.
    pub struct Windowless(Runtime<EncoreApp>);

    /// How something is drawn right now, on its way or at rest.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Drawn {
        pub rect: [f32; 4],
        pub scale: f32,
        pub opacity: f32,
        pub leaving: bool,
    }

    impl Windowless {
        pub fn new(app: EncoreApp, size: (f32, f32)) -> Self {
            let env = Env {
                system_dark: true,
                scale: 1.0,
            };
            let mut rt = Runtime::new(app, view, size, env);
            rt.poll = Some(poll);
            rt.on_key = Some(on_key);
            // As in a real window, where a change that no input in it asked for lands at once
            rt.core_mut().enable_motion_needs_cause();
            setup(&mut rt.state, std::sync::Arc::new(|| {}));
            Self(rt)
        }

        pub fn app(&self) -> &EncoreApp {
            &self.0.state
        }

        pub fn app_mut(&mut self) -> &mut EncoreApp {
            &mut self.0.state
        }

        /// Whether the window asks the system to leave the display on.
        pub fn keeps_awake(&self) -> bool {
            self.0.core().host.keep_awake
        }

        /// Draws the frame `seconds` after the last.
        pub fn frame(&mut self, seconds: f64) {
            self.0.frame(seconds);
        }

        pub fn sight(&self) -> Sight {
            let all = self.0.elements().into_iter().filter(|e| !e.exiting);
            Sight {
                size: self.0.core().viewport(),
                moving: self.0.animating,
                parts: all
                    .map(|e| Part {
                        path: e.path,
                        key: e.key,
                        id: e.test_id,
                        text: e.text,
                        rect: e.rect,
                        visible: if e.layer_opacity > 0.01 {
                            e.visible
                        } else {
                            [0.0; 4]
                        },
                    })
                    .collect(),
            }
        }

        /// Everything drawn with that key now, or with a test id that starts with it, also what is just leaving.
        pub fn drawn(&self, key: &str) -> Vec<Drawn> {
            let all = self.0.elements().into_iter();
            all.filter(|e| {
                let id = e.test_id.as_deref();
                e.key.as_deref() == Some(key) || id.is_some_and(|id| id.starts_with(key))
            })
            .map(|e| Drawn {
                rect: e.rect,
                scale: e.scale,
                opacity: e.opacity,
                leaving: e.exiting,
            })
            .collect()
        }

        /// The focus rings on screen: how far each is from the edges that cut it (left, top, right, bottom; below 0 it
        /// is cut).
        pub fn rings(&self) -> Vec<[f32; 4]> {
            let all = self.0.elements();
            all.iter()
                .filter(|e| !e.exiting && e.layer_opacity > 0.01)
                .filter_map(|e| {
                    let id = e.test_id.as_deref()?;
                    let reach: f32 = id.strip_prefix("focus-ring:")?.parse().ok()?;
                    let reach = reach * e.scale;
                    let [x, y, w, h] = e.rect;
                    let (vw, vh) = self.0.core().viewport();
                    let mut edge = [0.0, 0.0, vw, vh];
                    let mut up = e.parent;
                    while let Some(p) = up {
                        let p = &all[p];
                        if p.clips {
                            let [cx, cy, cw, ch] = p.rect;
                            edge = [
                                edge[0].max(cx),
                                edge[1].max(cy),
                                edge[2].min(cx + cw),
                                edge[3].min(cy + ch),
                            ];
                        }
                        up = p.parent;
                    }
                    Some([
                        x - reach - edge[0],
                        y - reach - edge[1],
                        edge[2] - (x + w + reach),
                        edge[3] - (y + h + reach),
                    ])
                })
                .collect()
        }
    }

    impl Frontend for Windowless {
        fn key(&mut self, stroke: &Stroke) -> Result<(), String> {
            self.0.key(stroke.into());
            Ok(())
        }

        fn mouse(&mut self, does: Mouse) -> Result<(), String> {
            match does {
                Mouse::Move(x, y) => {
                    self.0.pointer_move(x, y);
                }
                Mouse::Down(x, y) => {
                    self.0.pointer_down(x, y);
                }
                Mouse::Up(x, y) => {
                    self.0.pointer_up(x, y);
                }
                Mouse::Wheel(x, y, down) => {
                    let turn = rune::WheelEvent::new(0.0, -down).at(x, y);
                    self.0.wheel_event(turn);
                }
            }
            Ok(())
        }

        fn draw(&mut self) -> Result<(), String> {
            self.frame(0.05);
            Ok(())
        }

        fn look(&mut self) -> Result<Sight, String> {
            Ok(self.sight())
        }

        fn picture(&mut self, _file: &str) -> Result<(), String> {
            Err("a test has no graphics card to draw with".into())
        }

        fn resize(&mut self, size: (f32, f32)) -> Result<(f32, f32), String> {
            self.0.set_viewport(size, 1.0);
            Ok(size)
        }
    }
}
