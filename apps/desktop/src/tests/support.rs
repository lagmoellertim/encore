use crate::app::EncoreApp;
use crate::backend::gamepad::{PadButton, PadFamily, PadInputEvent};
use crate::drive::{self, rune::Windowless, Frontend, Key, Mouse, Part, Target};

pub const FULL_HD: (f32, f32) = (1920.0, 1080.0);
pub const SMALL: (f32, f32) = (1280.0, 720.0);

/// Encore as a player sees it, without a window. What it does and sees is in the words of [`crate::drive`].
pub struct Screen(Windowless);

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
        let mut s = Self(Windowless::new(app, size));
        s.settle();
        s
    }

    pub fn app(&mut self) -> &mut EncoreApp {
        self.0.app_mut()
    }

    pub fn seen_app(&self) -> &EncoreApp {
        self.0.app()
    }

    /// Lets `seconds` of the app's time pass, frame by frame.
    pub fn pass(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.05).ceil() as usize {
            self.frame(0.05);
        }
    }

    pub fn frame(&mut self, seconds: f64) {
        self.0.frame(seconds);
    }

    /// Lets what is moving come to rest.
    pub fn settle(&mut self) {
        self.pass(0.8);
    }

    #[track_caller]
    pub fn key(&mut self, key: Key) {
        self.0.key(&key.into()).unwrap();
        self.settle();
    }

    #[track_caller]
    pub fn keys(&mut self, keys: &[Key]) {
        for k in keys {
            self.key(k.clone());
        }
    }

    #[track_caller]
    pub fn typed(&mut self, text: &str) {
        drive::write(&mut self.0, text).unwrap();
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
            let events = self.app().backend.events.clone();
            events.emit(crate::backend::events::AppEvent::PadInput(ev));
            self.frame(0.05);
        }
        self.settle();
    }

    #[track_caller]
    pub fn mouse_to(&mut self, x: f32, y: f32) {
        self.0.mouse(Mouse::Move(x, y)).unwrap();
        self.settle();
    }

    /// Turns the wheel; above 0 goes down the list.
    #[track_caller]
    pub fn wheel(&mut self, x: f32, y: f32, down: f32) {
        self.0.mouse(Mouse::Wheel(x, y, down)).unwrap();
        self.settle();
    }

    #[track_caller]
    pub fn click(&mut self, key: &str) {
        drive::click(&mut self.0, &Target::key(key)).unwrap();
        self.settle();
    }

    #[track_caller]
    pub fn click_at(&mut self, x: f32, y: f32) {
        let point = Target {
            x: Some(x),
            y: Some(y),
            ..Target::default()
        };
        drive::click(&mut self.0, &point).unwrap();
        self.settle();
    }

    pub fn name(&self) -> &'static str {
        self.0.app().shell.route.screen_name()
    }

    #[track_caller]
    pub fn resize(&mut self, size: (f32, f32)) {
        self.0.resize(size).unwrap();
        self.settle();
    }

    /// What is on screen and can be seen.
    pub fn shown(&self) -> Vec<Part> {
        self.0.sight().seen().cloned().collect()
    }

    /// Whether something with that key is there, also where it can't be seen.
    pub fn has(&self, key: &str) -> bool {
        let parts = self.0.sight().parts;
        parts.iter().any(|p| p.key.as_deref() == Some(key))
    }

    /// Every text that can be seen, a line each.
    pub fn text(&self) -> String {
        self.0.sight().text()
    }

    #[track_caller]
    pub fn says(&self, what: &str) {
        let text = self.text();
        assert!(text.contains(what), "no {what:?} in:\n{text}");
    }

    pub fn glyphs(&self) -> Vec<Glyph> {
        self.shown()
            .into_iter()
            .filter_map(|p| {
                let id = p.id?;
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

    /// How far each focus ring is from the edges that cut it (left, top, right, bottom; below 0 it is cut).
    pub fn rings(&self) -> Vec<[f32; 4]> {
        self.0.rings()
    }
}
