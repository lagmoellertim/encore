//! Unified input router (keyboard, SDL3 gamepad, mouse) with the button glyphs.
//! A port of Encore's `input/InputRouter.tsx` (the key and pad maps) and `design-system/lib.ts` (the glyph tables).

use crate::backend::events::{PadButton, PadFamily, PadInputEvent};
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

/// The semantic actions, exactly the `Action` set of `input/types.ts`.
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

/// The glyph actions of `lib.ts` (`GlyphAction`).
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
    /// Parses the names the screens use (the `lib.ts` names).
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

/// Face buttons draw as a ring; bumpers, triggers, system buttons and every key as a rounded box (`components.tsx`).
pub const FACE_GLYPHS: [&str; 8] = ["A", "B", "X", "Y", "Cross", "Circle", "Square", "Triangle"];

#[derive(Debug, Clone)]
pub struct InputState {
    pub device: InputDevice,
    /// The last device with buttons to show (`glyphDevice`): glyphs stay on it while the mouse is in use.
    pub glyph_device: InputDevice,
    pub pad_family: PadFamily,
    pub confirm_button: ConfirmButton,
    pub last_pointer: Option<(f32, f32)>,
}

/// `InputRouter.tsx`: smaller moves are a bumped table, not a hand on the mouse.
const MOUSE_MOVE_THRESHOLD_PX: f32 = 6.0;

impl Default for InputState {
    fn default() -> Self {
        Self {
            device: InputDevice::Keyboard,
            glyph_device: InputDevice::Keyboard,
            pad_family: PadFamily::Xbox,
            confirm_button: ConfirmButton::Auto,
            last_pointer: None,
        }
    }
}

impl InputState {
    /// Mouse mode hides the ivory focus ring (Encore's `[data-input-device='mouse']` rule).
    pub fn show_focus_ring(&self) -> bool {
        self.device != InputDevice::Mouse
    }

    pub fn on_pointer_move(&mut self) {
        self.device = InputDevice::Mouse;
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
            self.device = InputDevice::Mouse;
            return true;
        }
        false
    }

    fn switch_device(&mut self, d: InputDevice) {
        self.device = d;
        if d != InputDevice::Mouse {
            self.glyph_device = d;
        }
    }

    /// The keyboard map outside a text field (`InputRouter.tsx` handleKeyDown).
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
            Key::Home => SemanticAction::Scroll(-10),
            Key::End => SemanticAction::Scroll(10),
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

    /// The pad map (`InputRouter.tsx` onPadInput).
    pub fn translate_pad(&mut self, ev: &PadInputEvent) -> Option<SemanticAction> {
        self.switch_device(InputDevice::Pad);
        self.pad_family = ev.family;
        if !ev.pressed {
            return None;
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
            PadButton::RStickUp => {
                SemanticAction::Scroll(-(((ev.value as f64).max(1.0) * 3.0).round() as i32).max(1))
            }
            PadButton::RStickDown => {
                SemanticAction::Scroll((((ev.value as f64).max(1.0) * 3.0).round() as i32).max(1))
            }
        })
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

    /// Compatibility helper: the glyph text for an action name and whether it is drawn as a box.
    pub fn glyph_label(&self, action: &str) -> (&'static str, bool) {
        let Some(a) = GlyphAction::parse(action) else {
            return ("?", false);
        };
        let name = self.glyph_name(a);
        let face = !self.glyph_is_key() && FACE_GLYPHS.contains(&name);
        (name, !face)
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
            last_pointer: None,
        };
        let south = PadInputEvent {
            button: PadButton::South,
            pressed: true,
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
        assert_eq!(s.glyph_label("favorite"), ("F", true));
    }
}
