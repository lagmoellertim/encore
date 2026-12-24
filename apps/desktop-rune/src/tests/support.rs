use crate::app::{on_key, poll, setup, view, EncoreApp};
use crate::backend::gamepad::{PadButton, PadFamily, PadInputEvent};
use rune::{ElementInfo, Env, Key, KeyEvent, Runtime};

pub const FULL_HD: (f32, f32) = (1920.0, 1080.0);
pub const SMALL: (f32, f32) = (1280.0, 720.0);

/// Encore as a player sees it, without a window.
pub struct Screen {
    pub rt: Runtime<EncoreApp>,
}

/// A hint's button as it is drawn: `key` or `pad`, `filled` or `plain`, what it says and its height.
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub device: String,
    pub kind: String,
    pub name: String,
    pub height: String,
}

impl Screen {
    /// The app with its made-up songs, no store, no sound, no mics.
    pub fn demo(size: (f32, f32)) -> Self {
        Self::of(EncoreApp::new(false), size)
    }

    pub fn of(app: EncoreApp, size: (f32, f32)) -> Self {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut rt = Runtime::new(app, view, size, env);
        rt.poll = Some(poll);
        rt.on_key = Some(on_key);
        setup(&mut rt.state, std::sync::Arc::new(|| {}));
        let mut s = Self { rt };
        s.settle();
        s
    }

    pub fn app(&mut self) -> &mut EncoreApp {
        &mut self.rt.state
    }

    /// Lets `seconds` of the app's time pass, frame by frame.
    pub fn pass(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.05).ceil() as usize {
            self.rt.frame(0.05);
        }
    }

    /// Lets what is moving come to rest.
    pub fn settle(&mut self) {
        self.pass(0.8);
    }

    pub fn key(&mut self, key: Key) {
        self.rt.key(KeyEvent::from(key));
        self.settle();
    }

    pub fn keys(&mut self, keys: &[Key]) {
        for k in keys {
            self.key(k.clone());
        }
    }

    pub fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.rt.key(KeyEvent::from(Key::Text(c.to_string().into())));
            self.rt.frame(0.05);
        }
        self.settle();
    }

    pub fn pad(&mut self, button: PadButton) {
        self.pad_of(PadFamily::Xbox, button);
    }

    pub fn pad_of(&mut self, family: PadFamily, button: PadButton) {
        for pressed in [true, false] {
            let value = if pressed { 1.0 } else { 0.0 };
            let ev = PadInputEvent {
                button,
                pressed,
                value,
                family,
            };
            let events = self.rt.state.backend.events.clone();
            events.emit(crate::backend::events::AppEvent::PadInput(ev));
            self.rt.frame(0.05);
        }
        self.settle();
    }

    pub fn mouse_to(&mut self, x: f32, y: f32) {
        self.rt.pointer_move(x, y);
        self.settle();
    }

    /// Turns the wheel: `dy` below 0 goes down.
    pub fn wheel(&mut self, x: f32, y: f32, dy: f32) {
        self.rt.wheel_event(rune::WheelEvent::new(0.0, dy).at(x, y));
        self.settle();
    }

    /// Where the part of the screen named `key` is.
    #[track_caller]
    pub fn at(&self, key: &str) -> (f32, f32) {
        self.rt
            .find(key)
            .unwrap_or_else(|| panic!("no {key} on {}", self.name()))
    }

    #[track_caller]
    pub fn click(&mut self, key: &str) {
        let (x, y) = self.at(key);
        self.rt.pointer_move(x, y);
        self.rt.frame(0.05);
        let (x, y) = self.at(key);
        self.rt.pointer_down(x, y);
        self.rt.pointer_up(x, y);
        self.settle();
    }

    pub fn name(&self) -> &'static str {
        self.rt.state.shell.route.screen_name()
    }

    pub fn resize(&mut self, size: (f32, f32)) {
        self.rt.set_viewport(size, 1.0);
        self.settle();
    }

    /// What is on screen and can be seen.
    pub fn shown(&self) -> Vec<ElementInfo> {
        self.rt
            .elements()
            .into_iter()
            .filter(|e| {
                !e.exiting && e.layer_opacity > 0.01 && e.visible[2] > 0.5 && e.visible[3] > 0.5
            })
            .collect()
    }

    /// Every text that can be seen, a line each.
    pub fn text(&self) -> String {
        self.shown()
            .into_iter()
            .filter_map(|e| e.text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[track_caller]
    pub fn says(&self, what: &str) {
        let text = self.text();
        assert!(text.contains(what), "no {what:?} in:\n{text}");
    }

    pub fn glyphs(&self) -> Vec<Glyph> {
        self.shown()
            .into_iter()
            .filter_map(|e| {
                let id = e.test_id?;
                let mut part = id.strip_prefix("glyph:")?.splitn(4, ':').map(String::from);
                Some(Glyph {
                    device: part.next()?,
                    kind: part.next()?,
                    name: part.next()?,
                    height: part.next()?,
                })
            })
            .collect()
    }

    /// The focus rings on screen: how far each is from the edges that cut it (left, top, right, bottom; below 0 it is
    /// cut).
    pub fn rings(&self) -> Vec<[f32; 4]> {
        let all = self.rt.elements();
        all.iter()
            .filter(|e| !e.exiting && e.layer_opacity > 0.01)
            .filter_map(|e| {
                let id = e.test_id.as_deref()?;
                let reach: f32 = id.strip_prefix("focus-ring:")?.parse().ok()?;
                let reach = reach * e.scale;
                let [x, y, w, h] = e.rect;
                let (vw, vh) = self.rt.core().viewport();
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
