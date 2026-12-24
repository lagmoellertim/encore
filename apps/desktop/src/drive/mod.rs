//! The words Encore is driven with, by its tests and by `tools/dev-harness`: press, type, click, read, picture. They
//! name keys, places and what is on the screen, and nothing of the UI framework underneath.
//!
//! A [`Frontend`] is what a framework has to do for them. [`rune`] has the two there are: the app in a test, and the
//! running app. Another framework needs those again, and no test changes.
#![cfg_attr(test, allow(dead_code))]

pub mod rune;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
    /// A key that writes something.
    Text(String),
}

const NAMED: [(&str, Key); 14] = [
    ("ArrowUp", Key::Up),
    ("ArrowDown", Key::Down),
    ("ArrowLeft", Key::Left),
    ("ArrowRight", Key::Right),
    ("Enter", Key::Enter),
    ("Escape", Key::Escape),
    ("Tab", Key::Tab),
    ("Backspace", Key::Backspace),
    ("Delete", Key::Delete),
    ("Insert", Key::Insert),
    ("Home", Key::Home),
    ("End", Key::End),
    ("PageUp", Key::PageUp),
    ("PageDown", Key::PageDown),
];

impl Key {
    /// "ArrowUp", "F3", "Space" or one letter; `None` for other words.
    pub fn named(name: &str) -> Option<Self> {
        if let Some((_, key)) = NAMED.iter().find(|(n, _)| *n == name) {
            return Some(key.clone());
        }
        if name == "Space" {
            return Some(Self::Text(" ".into()));
        }
        let f = name.strip_prefix('F').and_then(|n| n.parse().ok());
        if let Some(n @ 1..=24) = f {
            return Some(Self::F(n));
        }
        (name.chars().count() == 1).then(|| Self::Text(name.into()))
    }

    /// Its name in [`NAMED`], or what it writes.
    pub fn name(&self) -> String {
        match self {
            Self::F(n) => format!("F{n}"),
            Self::Text(t) => t.clone(),
            key => {
                let named = NAMED.iter().find(|(_, k)| k == key);
                named.map(|(n, _)| n.to_string()).unwrap_or_default()
            }
        }
    }
}

/// A key and the ones held down with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stroke {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl From<Key> for Stroke {
    fn from(key: Key) -> Self {
        Self {
            key,
            shift: false,
            ctrl: false,
            alt: false,
            meta: false,
        }
    }
}

impl Stroke {
    /// "Enter", or "Control+Shift+f". `None` when the last part is no key.
    fn parse(text: &str) -> Option<Self> {
        if let Some(key) = Key::named(text) {
            return Some(key.into());
        }
        let (held, key) = text.rsplit_once('+')?;
        let mut stroke = Self::from(Key::named(key)?);
        for name in held.split('+') {
            match name {
                "Shift" => stroke.shift = true,
                "Control" => stroke.ctrl = true,
                "Alt" => stroke.alt = true,
                "Meta" => stroke.meta = true,
                _ => return None,
            }
        }
        Some(stroke)
    }
}

/// What the mouse does. Places are in points from the top left of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouse {
    Move(f32, f32),
    Down(f32, f32),
    Up(f32, f32),
    /// Turned at a place, by so much towards the end of the list.
    Wheel(f32, f32, f32),
}

/// Something on the screen. Rects are left, top, width and height.
#[derive(Debug, Clone, Serialize)]
pub struct Part {
    /// Its name and those of everything it is in, with `/` between.
    pub path: String,
    pub key: Option<String>,
    /// What it tells tests, such as `focus-ring:…` and `glyph:…`.
    pub id: Option<String>,
    pub text: Option<String>,
    pub rect: [f32; 4],
    /// The part of it that can be seen; without a width or height, nothing.
    pub visible: [f32; 4],
}

impl Part {
    pub fn seen(&self) -> bool {
        self.visible[2] > 0.5 && self.visible[3] > 0.5
    }

    fn middle(&self) -> (f32, f32) {
        let [x, y, w, h] = self.rect;
        (x + w / 2.0, y + h / 2.0)
    }

    fn holds(&self, other: &Part) -> bool {
        let rest = other.path.strip_prefix(&self.path);
        rest.is_some_and(|r| r.is_empty() || r.starts_with('/'))
    }
}

/// Everything on the screen, from back to front.
#[derive(Debug, Clone, Serialize)]
pub struct Sight {
    pub size: (f32, f32),
    /// Something still moves by itself.
    pub moving: bool,
    pub parts: Vec<Part>,
}

/// Where: a part by its key or its text, or a point.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Target {
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub x: Option<f32>,
    #[serde(default)]
    pub y: Option<f32>,
}

#[cfg(test)]
impl Target {
    pub fn key(key: &str) -> Self {
        Self {
            selector: Some(key.into()),
            ..Self::default()
        }
    }
}

/// What the focus ring is around: the nearest part with a name, and what it says.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Focused {
    pub key: Option<String>,
    pub text: String,
    pub rect: [f32; 4],
}

impl Sight {
    pub fn seen(&self) -> impl DoubleEndedIterator<Item = &Part> {
        self.parts.iter().filter(|p| p.seen())
    }

    /// Every text that can be seen, a line each.
    pub fn text(&self) -> String {
        says(self.seen())
    }

    pub fn focused(&self) -> Option<Focused> {
        let is_ring = |p: &&Part| {
            p.id.as_deref()
                .is_some_and(|id| id.starts_with("focus-ring:"))
        };
        let ring = self.seen().find(is_ring)?;
        // The ring may be around a piece of the thing, such as a song's cover
        let mut around = self.parts.iter().filter(|p| p.key.is_some());
        let named = around.rfind(|p| p.holds(ring));
        Some(Focused {
            key: named.and_then(|p| p.key.clone()),
            text: named.map_or_else(String::new, |n| says(self.seen().filter(|p| n.holds(p)))),
            rect: ring.rect,
        })
    }

    /// The point to click: the middle of the part with that key, or of the frontmost one that says the text.
    pub fn find(&self, target: &Target) -> Result<(f32, f32), String> {
        if let Some(key) = &target.selector {
            let is = |p: &&Part| p.key.as_ref() == Some(key) || p.id.as_ref() == Some(key);
            let found = self.seen().find(is);
            return found
                .map(Part::middle)
                .ok_or(format!("Nothing on the screen has the key {key:?}"));
        }
        if let Some(text) = &target.text {
            let whole = |p: &&Part| p.text.as_deref().is_some_and(|t| t.trim() == text);
            let within = |p: &&Part| p.text.as_deref().is_some_and(|t| t.contains(text.as_str()));
            let found = self.seen().rfind(whole);
            return found
                .or_else(|| self.seen().rfind(within))
                .map(Part::middle)
                .ok_or(format!("Nothing on the screen says {text:?}"));
        }
        let point = target.x.zip(target.y);
        point.ok_or("Give a selector (the key of a part), a text, or x and y".into())
    }
}

fn says<'a>(parts: impl Iterator<Item = &'a Part>) -> String {
    let texts = parts.filter_map(|p| p.text.as_deref()).map(str::trim);
    texts
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a UI framework does for the words below.
pub trait Frontend {
    fn key(&mut self, stroke: &Stroke) -> Result<(), String>;
    fn mouse(&mut self, does: Mouse) -> Result<(), String>;
    /// Draws the answer to what was done.
    fn draw(&mut self) -> Result<(), String>;
    fn look(&mut self) -> Result<Sight, String>;
    /// Saves a PNG of the window.
    fn picture(&mut self, file: &str) -> Result<(), String>;
    /// The size the window has then.
    fn resize(&mut self, size: (f32, f32)) -> Result<(f32, f32), String>;
    /// Puts the window before the others: some systems don't draw one that is covered.
    fn to_front(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// Presses a key, such as "Enter" or "Control+f"; other words, like "queen", are typed.
pub fn press(on: &mut impl Frontend, text: &str) -> Result<(), String> {
    match Stroke::parse(text) {
        Some(stroke) => {
            on.key(&stroke)?;
            on.draw()
        }
        None => write(on, text),
    }
}

pub fn write(on: &mut impl Frontend, text: &str) -> Result<(), String> {
    for c in text.chars() {
        on.key(&Key::Text(c.into()).into())?;
        on.draw()?;
    }
    Ok(())
}

/// Moves the mouse there as a hand does, so what is under it reacts and the app knows that the mouse is in use.
pub fn move_mouse(on: &mut impl Frontend, target: &Target) -> Result<(f32, f32), String> {
    let (x, y) = on.look()?.find(target)?;
    // The first of two steps tells where it was
    for back in [24.0, 0.0] {
        on.mouse(Mouse::Move((x - back).max(0.0), (y - back).max(0.0)))?;
        on.draw()?;
    }
    Ok((x, y))
}

pub fn click(on: &mut impl Frontend, target: &Target) -> Result<(f32, f32), String> {
    move_mouse(on, target)?;
    // It may have moved under the mouse
    let (x, y) = on.look()?.find(target)?;
    on.mouse(Mouse::Down(x, y))?;
    on.mouse(Mouse::Up(x, y))?;
    on.draw()?;
    Ok((x, y))
}

/// Turns the wheel over something; above 0 goes down the list.
pub fn wheel(on: &mut impl Frontend, target: &Target, down: f32) -> Result<(), String> {
    let (x, y) = on.look()?.find(target)?;
    on.mouse(Mouse::Wheel(x, y, down))?;
    on.draw()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(path: &str, text: Option<&str>, id: Option<&str>) -> Part {
        let rect = [10.0, 20.0, 100.0, 40.0];
        Part {
            path: path.into(),
            key: id
                .is_none()
                .then(|| path.rsplit('/').next().unwrap_or(path).into()),
            id: id.map(String::from),
            text: text.map(String::from),
            rect,
            visible: rect,
        }
    }

    #[test]
    fn keys_are_read_as_people_write_them() {
        assert_eq!(Stroke::parse("ArrowUp"), Some(Key::Up.into()));
        assert_eq!(Stroke::parse("+"), Some(Key::Text("+".into()).into()));
        assert_eq!(Stroke::parse("Space"), Some(Key::Text(" ".into()).into()));
        let find = Stroke::parse("Control+Shift+f").unwrap();
        assert!(find.ctrl && find.shift && !find.alt);
        assert_eq!(find.key, Key::Text("f".into()));
        for word in ["queen", "a+bc", "Fun"] {
            assert_eq!(Stroke::parse(word), None, "{word} is typed");
        }
        for (name, key) in NAMED {
            assert_eq!(key.name(), name);
        }
    }

    #[test]
    fn the_front_one_is_found_and_the_hidden_one_is_not() {
        let mut hidden = part("a/hidden", Some("Play"), None);
        hidden.visible = [0.0; 4];
        let mut front = part("b/front", Some(" Play "), None);
        front.rect[0] = 200.0;
        let sight = Sight {
            size: (800.0, 600.0),
            moving: false,
            parts: vec![
                part("a/back", Some("Play"), None),
                front,
                hidden,
                part("b/row", Some("Row"), None),
                part("b/row/ring", None, Some("focus-ring:3")),
                part("b/rows", Some("Another"), None),
            ],
        };
        let play = Target {
            text: Some("Play".into()),
            ..Target::default()
        };
        assert_eq!(sight.find(&play), Ok((250.0, 40.0)));
        assert_eq!(sight.find(&Target::key("back")), Ok((60.0, 40.0)));
        assert!(sight.find(&Target::key("hidden")).is_err());
        assert!(sight.find(&Target::default()).is_err());
        assert_eq!(sight.text(), "Play\nPlay\nRow\nAnother");
        let focused = sight.focused().unwrap();
        assert_eq!(focused.text, "Row", "not the text of `rows`");
    }
}
