//! The input of keyboard, gamepad (SDL3) and mouse as one set of actions, with the glyphs of their buttons.

use super::Touch;
use crate::backend::events::{PadButton, PadFamily, PadInputEvent};
use crate::backend::trackpad::{PadNudgeEvent, PadSwipeEvent};
use encore_store::ConfirmButton;
use rune::{Key, KeyEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InputDevice {
    Keyboard,
    Pad,
    Mouse,
}

/// Rows from anywhere to the first or the last one.
pub const ALL_ROWS: i32 = i32::MAX / 2;

/// The semantic actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SemanticAction {
    Move(Direction),
    Confirm,
    Back,
    Secondary,
    Search,
    Prev,
    Next,
    JumpPrev,
    JumpNext,
    /// Rows to scroll (negative: up).
    Scroll(i32),
    Options,
    Menu,
    Pause,
    Random,
}

/// The actions a glyph can stand for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GlyphAction {
    Confirm,
    Back,
    Secondary,
    Favorite,
    Search,
    Prev,
    Next,
    JumpPrev,
    JumpNext,
    Options,
    Menu,
    Pause,
    Move,
    Scroll,
    Random,
}

impl GlyphAction {
    /// Parses the names the screens use.
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "confirm" => Self::Confirm,
            "back" => Self::Back,
            "secondary" => Self::Secondary,
            "favorite" => Self::Favorite,
            "search" => Self::Search,
            "prev" => Self::Prev,
            "next" => Self::Next,
            "jumpPrev" => Self::JumpPrev,
            "jumpNext" => Self::JumpNext,
            "options" => Self::Options,
            "menu" => Self::Menu,
            "pause" => Self::Pause,
            "move" => Self::Move,
            "scroll" => Self::Scroll,
            "random" => Self::Random,
            _ => return None,
        })
    }
}

/// Which family's labels a pad shows (Steam pads show Xbox labels).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LabelFamily {
    Xbox,
    Playstation,
    Nintendo,
    Generic,
}

fn pad_glyph(family: LabelFamily, a: GlyphAction) -> &'static str {
    use GlyphAction::*;
    match family {
        LabelFamily::Xbox => match a {
            Confirm => "A",
            Back => "B",
            Secondary | Favorite => "X",
            Search => "Y",
            Prev => "LB",
            Next => "RB",
            JumpPrev => "LT",
            JumpNext => "RT",
            Options => "View",
            Menu | Pause | Random => "Menu",
            Move => "D-pad",
            Scroll => "R-stick",
        },
        LabelFamily::Playstation => match a {
            Confirm => "Cross",
            Back => "Circle",
            Secondary | Favorite => "Square",
            Search => "Triangle",
            Prev => "L1",
            Next => "R1",
            JumpPrev => "L2",
            JumpNext => "R2",
            Options => "Create",
            Menu | Pause | Random => "Options",
            Move => "D-pad",
            Scroll => "R-stick",
        },
        LabelFamily::Nintendo => match a {
            Confirm => "A",
            Back => "B",
            Secondary | Favorite => "Y",
            Search => "X",
            Prev => "L",
            Next => "R",
            JumpPrev => "ZL",
            JumpNext => "ZR",
            Options => "Minus",
            Menu | Pause | Random => "Plus",
            Move => "D-pad",
            Scroll => "R-stick",
        },
        LabelFamily::Generic => match a {
            Confirm => "A",
            Back => "B",
            Secondary | Favorite => "X",
            Search => "Y",
            Prev => "LB",
            Next => "RB",
            JumpPrev => "LT",
            JumpNext => "RT",
            Options => "View",
            Menu | Pause | Random => "Menu",
            Move => "D-pad",
            Scroll => "R-stick",
        },
    }
}

fn key_glyph(a: GlyphAction) -> &'static str {
    use GlyphAction::*;
    match a {
        Confirm => "Enter",
        Back => "Esc",
        Secondary | Favorite => "F",
        Search => "/",
        Prev => "Q",
        Next => "E",
        JumpPrev => "PgUp",
        JumpNext => "PgDn",
        Options => "S",
        Menu => "M",
        Pause => "Esc",
        Random => "R",
        Move => "Arrows",
        Scroll => "Home/End",
    }
}

/// Face buttons draw as a ring; bumpers, triggers, system buttons and every key as a rounded box.
pub const FACE_GLYPHS: [&str; 8] = ["A", "B", "X", "Y", "Cross", "Circle", "Square", "Triangle"];

#[derive(Debug, Clone)]
pub struct InputState {
    pub device: InputDevice,
    /// The last device with buttons to show (`glyphDevice`): glyphs stay on it while the mouse is in use.
    pub glyph_device: InputDevice,
    pub pad_family: PadFamily,
    pub confirm_button: ConfirmButton,
    pub last_pointer: Option<(f32, f32)>,
    /// The thumb on a pad's trackpad or left stick.
    pub touch: Touch,
    /// The move being done comes from a swipe or the stick, not from the D-pad or a key.
    pub swiping: bool,
    /// When a held key last repeated.
    pub repeated_at: f64,
}

/// Smaller moves are a bumped table, not a hand on the mouse.
const MOUSE_MOVE_THRESHOLD_PX: f32 = 6.0;

impl Default for InputState {
    fn default() -> Self {
        Self {
            device: InputDevice::Keyboard,
            glyph_device: InputDevice::Keyboard,
            pad_family: PadFamily::Xbox,
            confirm_button: ConfirmButton::Auto,
            last_pointer: None,
            touch: Touch::default(),
            swiping: false,
            repeated_at: f64::NEG_INFINITY,
        }
    }
}

impl InputState {
    /// Mouse mode hides the ivory focus ring (Encore's `[data-input-device='mouse']` rule).
    pub fn show_focus_ring(&self) -> bool {
        self.device != InputDevice::Mouse
    }

    pub fn on_pointer_move(&mut self) {
        self.switch_device(InputDevice::Mouse);
    }

    /// The pointer is at `(x, y)` (design px): a move of 6 px or more brings the mouse back, also a slow one in many
    /// small steps.
    /// Tells whether the device changed.
    pub fn pointer_at(&mut self, x: f32, y: f32) -> bool {
        let (px, py) = *self.last_pointer.get_or_insert((x, y));
        let moved = (x - px).abs() + (y - py).abs() >= MOUSE_MOVE_THRESHOLD_PX;
        if moved || self.device == InputDevice::Mouse {
            self.last_pointer = Some((x, y));
        }
        if moved && self.device != InputDevice::Mouse {
            self.switch_device(InputDevice::Mouse);
            return true;
        }
        false
    }

    /// The mouse is at `x` and `y` (-1 to 1) of the focused cover: it tilts like under a thumb.
    pub fn pointer_on(&mut self, x: f32, y: f32) {
        self.touch
            .nudged(x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0), true);
    }

    /// The mouse is no longer on it. Tells whether it was.
    pub fn pointer_left(&mut self) -> bool {
        self.device == InputDevice::Mouse && self.touch.lifted()
    }

    fn switch_device(&mut self, d: InputDevice) {
        let mouse_goes_on = d == InputDevice::Mouse && self.device == d;
        self.device = d;
        if d != InputDevice::Mouse {
            self.glyph_device = d;
        }
        // A click leaves the mouse where it is
        if d != InputDevice::Pad && !mouse_goes_on {
            self.touch.end();
        }
    }

    /// The keyboard map outside a text field.
    pub fn translate_key(&mut self, ev: &KeyEvent) -> Option<SemanticAction> {
        self.switch_device(InputDevice::Keyboard);
        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo {
            return match &ev.key {
                Key::Text(s) if s.eq_ignore_ascii_case("f") => Some(SemanticAction::Search),
                Key::Command(c) if c.eq_ignore_ascii_case(&'f') => Some(SemanticAction::Search),
                _ => None,
            };
        }
        Some(match &ev.key {
            Key::Up => SemanticAction::Move(Direction::Up),
            Key::Down => SemanticAction::Move(Direction::Down),
            Key::Left => SemanticAction::Move(Direction::Left),
            Key::Right => SemanticAction::Move(Direction::Right),
            Key::Enter => SemanticAction::Confirm,
            Key::Escape | Key::Backspace => SemanticAction::Back,
            Key::Delete => SemanticAction::Search,
            Key::PageUp => SemanticAction::JumpPrev,
            Key::PageDown => SemanticAction::JumpNext,
            Key::Home => SemanticAction::Scroll(-ALL_ROWS),
            Key::End => SemanticAction::Scroll(ALL_ROWS),
            Key::Function(1) => SemanticAction::Menu,
            Key::Function(2) => SemanticAction::Options,
            Key::Text(s) => match s.as_str() {
                " " => SemanticAction::Confirm,
                "f" | "F" => SemanticAction::Secondary,
                "r" | "R" => SemanticAction::Random,
                "/" | "y" | "Y" => SemanticAction::Search,
                "q" | "Q" | "[" => SemanticAction::Prev,
                "e" | "E" | "]" => SemanticAction::Next,
                "1" | "-" => SemanticAction::JumpPrev,
                "2" | "=" => SemanticAction::JumpNext,
                "s" | "S" | "`" => SemanticAction::Options,
                "m" | "M" => SemanticAction::Menu,
                "p" | "P" => SemanticAction::Pause,
                _ => return None,
            },
            _ => return None,
        })
    }

    /// The keyboard map while a text field has focus: only these keys act, the rest type.
    pub fn translate_key_in_field(&mut self, ev: &KeyEvent) -> Option<SemanticAction> {
        self.switch_device(InputDevice::Keyboard);
        match &ev.key {
            Key::Escape => Some(SemanticAction::Back),
            Key::Enter => Some(SemanticAction::Confirm),
            Key::Up => Some(SemanticAction::Move(Direction::Up)),
            Key::Down => Some(SemanticAction::Move(Direction::Down)),
            _ => None,
        }
    }

    /// Whether confirm sits on the bottom face button (`auto`: everywhere but Nintendo).
    pub fn confirm_on_bottom(&self) -> bool {
        match self.confirm_button {
            ConfirmButton::Bottom => true,
            ConfirmButton::Right => false,
            ConfirmButton::Auto => self.pad_family != PadFamily::Nintendo,
        }
    }

    /// The pad map.
    pub fn translate_pad(&mut self, ev: &PadInputEvent) -> Option<SemanticAction> {
        self.switch_device(InputDevice::Pad);
        self.pad_family = ev.family;
        // The trackpad's click selects when it is let go, whichever face button confirms
        if ev.button == PadButton::TouchpadClick {
            return self
                .touch
                .clicked(ev.pressed)
                .then_some(SemanticAction::Confirm);
        }
        if !ev.pressed {
            self.touch.let_go();
            return None;
        }
        if !ev.repeat {
            self.touch.end();
        }
        let bottom = self.confirm_on_bottom();
        Some(match ev.button {
            PadButton::Up => SemanticAction::Move(Direction::Up),
            PadButton::Down => SemanticAction::Move(Direction::Down),
            PadButton::Left => SemanticAction::Move(Direction::Left),
            PadButton::Right => SemanticAction::Move(Direction::Right),
            PadButton::South => {
                if bottom {
                    SemanticAction::Confirm
                } else {
                    SemanticAction::Back
                }
            }
            PadButton::East => {
                if bottom {
                    SemanticAction::Back
                } else {
                    SemanticAction::Confirm
                }
            }
            PadButton::West => SemanticAction::Secondary,
            PadButton::North => SemanticAction::Search,
            PadButton::Lb => SemanticAction::Prev,
            PadButton::Rb => SemanticAction::Next,
            PadButton::Lt => SemanticAction::JumpPrev,
            PadButton::Rt => SemanticAction::JumpNext,
            PadButton::View => SemanticAction::Options,
            PadButton::Menu => SemanticAction::Menu,
            PadButton::RStickUp => SemanticAction::Scroll(-1),
            PadButton::RStickDown => SemanticAction::Scroll(1),
            PadButton::TouchpadClick => return None,
        })
    }

    /// The steps of a swipe on a pad's trackpad or of its stick, one after the other: a diagonal goes across, then up or down.
    pub fn translate_swipe(&mut self, ev: &PadSwipeEvent) -> Vec<Direction> {
        if (ev.dx, ev.dy) == (0, 0) {
            return Vec::new();
        }
        self.switch_device(InputDevice::Pad);
        self.pad_family = ev.family;
        let across = if ev.dx > 0 {
            Direction::Right
        } else {
            Direction::Left
        };
        let along = if ev.dy > 0 {
            Direction::Down
        } else {
            Direction::Up
        };
        let times = |d: Direction, n: i32| std::iter::repeat_n(d, n.unsigned_abs() as usize);
        times(across, ev.dx).chain(times(along, ev.dy)).collect()
    }

    /// A thumb rests on a pad's trackpad, or pushes its stick a little. It leaves the mouse in use until it steps or
    /// clicks, and the stick, which may be worn and lean on its own, the keyboard too.
    pub fn on_nudge(&mut self, ev: &PadNudgeEvent) {
        let takes_over = match self.device {
            InputDevice::Pad => true,
            InputDevice::Keyboard => !ev.stick,
            InputDevice::Mouse => false,
        };
        if takes_over {
            self.touch.nudged(ev.x, ev.y, ev.touching);
        }
    }

    /// A thumb slides a value on a pad's trackpad. `over`: how far it is past the end of the values, -1 to 1.
    pub fn on_slide(&mut self, family: PadFamily, over: f32, touching: bool) {
        self.switch_device(InputDevice::Pad);
        self.pad_family = family;
        self.touch.nudged(over, 0.0, touching);
    }

    /// Whether glyphs are drawn for the keyboard (keys are boxes) rather than a pad.
    pub fn glyph_is_key(&self) -> bool {
        self.glyph_device != InputDevice::Pad
    }

    /// The button name for an action on the device used last (`getGlyph`).
    pub fn glyph_name(&self, action: GlyphAction) -> &'static str {
        if self.glyph_is_key() {
            return key_glyph(action);
        }
        let fam = match self.pad_family {
            PadFamily::Xbox | PadFamily::Steam => LabelFamily::Xbox,
            PadFamily::Playstation => LabelFamily::Playstation,
            PadFamily::Nintendo => LabelFamily::Nintendo,
            PadFamily::Generic => LabelFamily::Generic,
        };
        pad_glyph(fam, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_mode_hides_focus_ring_and_key_restores_it() {
        let mut s = InputState::default();
        assert!(s.show_focus_ring());
        s.on_pointer_move();
        assert!(!s.show_focus_ring());
        let ev = KeyEvent {
            key: Key::Right,
            mods: Default::default(),
        };
        assert_eq!(
            s.translate_key(&ev),
            Some(SemanticAction::Move(Direction::Right))
        );
        assert!(s.show_focus_ring());
    }

    #[test]
    fn nintendo_auto_puts_confirm_on_the_right_but_glyphs_keep_their_letters() {
        let mut s = InputState {
            device: InputDevice::Pad,
            glyph_device: InputDevice::Pad,
            pad_family: PadFamily::Nintendo,
            confirm_button: ConfirmButton::Auto,
            ..InputState::default()
        };
        let south = PadInputEvent {
            button: PadButton::South,
            pressed: true,
            repeat: false,
            value: 1.0,
            family: PadFamily::Nintendo,
        };
        assert_eq!(s.translate_pad(&south), Some(SemanticAction::Back));
        assert_eq!(s.glyph_name(GlyphAction::Confirm), "A");
        assert_eq!(s.glyph_name(GlyphAction::Search), "X");
    }

    #[test]
    fn a_slow_move_brings_the_mouse_back_and_a_jolt_does_not() {
        let mut s = InputState::default();
        assert!(!s.pointer_at(100.0, 100.0));
        assert!(!s.pointer_at(102.0, 100.0));
        assert!(!s.pointer_at(100.0, 100.0));
        let back = (1..=10).position(|i| s.pointer_at(100.0 + i as f32, 100.0));
        assert_eq!(back, Some(5));
        assert_eq!(s.device, InputDevice::Mouse);
    }

    #[test]
    fn keyboard_glyphs_follow_lib_ts() {
        let s = InputState::default();
        assert_eq!(s.glyph_name(GlyphAction::Pause), "Esc");
        assert_eq!(s.glyph_name(GlyphAction::Random), "R");
        assert_eq!(s.glyph_name(GlyphAction::Favorite), "F");
    }
    fn swipe(dx: i32, dy: i32) -> PadSwipeEvent {
        PadSwipeEvent {
            dx,
            dy,
            upright: false,
            stick: false,
            repeat: false,
            family: PadFamily::Steam,
        }
    }

    fn pad(button: PadButton, pressed: bool) -> PadInputEvent {
        PadInputEvent {
            button,
            pressed,
            repeat: false,
            value: 1.0,
            family: PadFamily::Steam,
        }
    }

    #[test]
    fn a_swipe_steps_across_then_along_and_takes_over_from_the_mouse() {
        use Direction::*;
        let mut s = InputState::default();
        s.on_pointer_move();
        assert!(s.translate_swipe(&swipe(0, 0)).is_empty());
        assert_eq!(s.device, InputDevice::Mouse);
        assert_eq!(s.translate_swipe(&swipe(-2, 1)), [Left, Left, Down]);
        assert!(s.show_focus_ring());
        assert_eq!(s.glyph_name(GlyphAction::Confirm), "A");
    }

    #[test]
    fn a_worn_stick_leans_nothing_while_the_keyboard_is_in_use() {
        let mut s = InputState::default();
        let lean = PadNudgeEvent {
            x: 0.1,
            y: 0.0,
            touching: true,
            stick: true,
        };
        s.on_nudge(&lean);
        assert!(!s.touch.follow(1.0));
        s.translate_swipe(&swipe(1, 0));
        s.on_nudge(&lean);
        assert!(s.touch.follow(1.0));
    }

    #[test]
    fn the_trackpads_click_selects_when_let_go_whichever_button_confirms() {
        for confirm_button in [ConfirmButton::Bottom, ConfirmButton::Right] {
            let mut s = InputState {
                confirm_button,
                ..InputState::default()
            };
            assert_eq!(s.translate_pad(&pad(PadButton::TouchpadClick, true)), None);
            assert!(s.touch.held());
            assert_eq!(
                s.translate_pad(&pad(PadButton::TouchpadClick, false)),
                Some(SemanticAction::Confirm)
            );
        }
    }

    #[test]
    fn other_input_stands_the_focused_item_up() {
        let leaning = || {
            let mut s = InputState::default();
            s.translate_swipe(&swipe(1, 0));
            s.on_nudge(&PadNudgeEvent {
                x: 1.0,
                y: 0.0,
                touching: true,
                stick: false,
            });
            s.touch.follow(1.0);
            assert_eq!(s.touch.thumb().x, 1.0);
            s
        };
        let acts: [fn(&mut InputState); 3] = [
            |s| {
                s.translate_pad(&pad(PadButton::Down, true));
            },
            InputState::on_pointer_move,
            |s| {
                s.translate_key(&KeyEvent {
                    key: Key::Right,
                    mods: Default::default(),
                });
            },
        ];
        for act in acts {
            let mut s = leaning();
            act(&mut s);
            s.touch.follow(1.0);
            assert_eq!(s.touch.thumb().x, 0.0);
        }
    }
}
