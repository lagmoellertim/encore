//! Rules every screen keeps:
//!
//! 1. Focus: walking the screen in every direction, at two window sizes, there is one focus ring and it is whole.
//! 2. Hints: moving the mouse leaves them on whichever of keyboard or pad was used last.
//! 3. Hints keep to the heights of the design, and the main one is the main one on both.
//! 4. Hovering never scrolls, also over something partly hidden.
//!
//! A new screen is added to `SCREENS`. Everything that fails is reported together.

use super::{Screen, FULL_HD, SMALL};
use crate::backend::gamepad::PadButton;
use crate::drive::Key::{self, Down, Escape, Left, Right, Up};
use crate::input::SemanticAction;
use crate::shell::{ScreenRoute, ShellAction, ShellTransition, TabRoute};
use std::collections::HashMap;

struct Rules {
    name: &'static str,
    open: fn(&mut Screen),
    walk: &'static [Key],
}

const EVERYWHERE: &[Key] = &[
    Right, Right, Right, Right, Right, Right, Down, Down, Down, Left, Left, Left, Left, Left, Left,
    Up, Up, Up, Up, Up,
];

const SCREENS: &[Rules] = &[
    Rules {
        name: "main-menu",
        open: |_| {},
        walk: &[Right, Right, Left, Left, Left, Down, Up],
    },
    Rules {
        name: "library",
        open: |s| tab(s, TabRoute::Library),
        walk: EVERYWHERE,
    },
    Rules {
        name: "get-ready",
        open: get_ready,
        walk: EVERYWHERE,
    },
    Rules {
        name: "sing",
        open: |s| {
            get_ready(s);
            s.key(Key::Text("m".into()));
            s.app().handle_action(SemanticAction::Pause);
            s.settle();
        },
        walk: &[Down, Down, Right, Left, Down, Up, Up, Up],
    },
    Rules {
        name: "sessions",
        open: |s| tab(s, TabRoute::Sessions),
        walk: EVERYWHERE,
    },
    Rules {
        name: "session",
        open: |s| {
            tab(s, TabRoute::Sessions);
            s.key(Key::Enter);
        },
        walk: EVERYWHERE,
    },
    Rules {
        name: "settings",
        open: |s| tab(s, TabRoute::Settings),
        walk: &[
            Left, Down, Right, Right, Down, Left, Escape, Down, Right, Down, Down, Left, Down,
            Down, Down, Right, Up,
        ],
    },
];

fn tab(s: &mut Screen, to: TabRoute) {
    s.app().switch_tab(to);
    s.settle();
}

fn get_ready(s: &mut Screen) {
    tab(s, TabRoute::Library);
    let song = s.app().songs.iter().find(|s| s.is_duet).expect("a duet");
    let song_id = song.id.clone();
    s.app()
        .dispatch(ShellAction::Navigate(ShellTransition::OpenGetReady {
            song_id,
            from: None,
        }));
    s.settle();
}

fn report(failed: Vec<String>) {
    assert!(failed.is_empty(), "\n{}\n", failed.join("\n"));
}

#[test]
fn the_focus_ring_is_whole_and_there_is_one() {
    let mut failed = Vec::new();
    for rules in SCREENS {
        for size in [FULL_HD, SMALL] {
            let mut s = Screen::demo(size);
            (rules.open)(&mut s);
            for (i, key) in rules.walk.iter().enumerate() {
                s.key(key.clone());
                let at = format!("{} at {}, key {i} ({key:?})", rules.name, size.0);
                let rings = s.rings();
                if rings.len() != 1 {
                    failed.push(format!("{at}: {} rings", rings.len()));
                }
                for r in rings {
                    if r.iter().any(|side| *side < -0.5) {
                        failed.push(format!("{at}: the ring is cut: {r:?}"));
                    }
                }
            }
        }
    }
    report(failed);
}

#[test]
fn the_focus_ring_stays_whole_under_a_leaning_thumb() {
    let mut failed = Vec::new();
    for rules in SCREENS {
        let mut s = Screen::demo(FULL_HD);
        (rules.open)(&mut s);
        for (i, key) in rules.walk.iter().enumerate() {
            s.key(key.clone());
            for (x, y) in [(-1.0, -1.0), (1.0, 1.0)] {
                s.thumb(x, y);
                let at = format!("{}, key {i} ({key:?}), thumb {x}", rules.name);
                let rings = s.rings();
                if rings.len() != 1 {
                    failed.push(format!("{at}: {} rings", rings.len()));
                }
                for r in rings {
                    if r.iter().any(|side| *side < -0.5) {
                        failed.push(format!("{at}: the ring is cut: {r:?}"));
                    }
                }
            }
        }
    }
    report(failed);
}

#[test]
fn hints_follow_the_keys_and_the_pad_but_not_the_mouse() {
    let mut failed = Vec::new();
    for rules in SCREENS {
        let mut s = Screen::demo(FULL_HD);
        (rules.open)(&mut s);
        let mut check = |s: &Screen, device: &str, when: &str| {
            let seen = s.glyphs();
            if seen.is_empty() {
                failed.push(format!("{}: no hints {when}", rules.name));
            }
            for g in &seen {
                if g.device != device {
                    failed.push(format!("{}: {g:?} {when}", rules.name));
                }
                if !["30", "34"].contains(&g.height.as_str()) {
                    failed.push(format!("{}: {g:?} has a height of its own", rules.name));
                }
            }
            seen
        };
        s.key(Down);
        let keys = check(&s, "key", "after a key");
        s.mouse_to(340.0, 300.0);
        s.mouse_to(380.0, 300.0);
        let moused = check(&s, "key", "after a key, then the mouse");
        let kept = keys == moused;
        s.pad(PadButton::Down);
        s.pad(PadButton::Up);
        let pads = check(&s, "pad", "after the pad");
        s.mouse_to(300.0, 300.0);
        s.mouse_to(340.0, 300.0);
        check(&s, "pad", "after the pad, then the mouse");
        if !kept {
            failed.push(format!(
                "{}: moving the mouse changed the hints",
                rules.name
            ));
        }
        let main = |all: &[super::Glyph]| all.iter().filter(|g| g.kind == "filled").count();
        if main(&keys) != main(&pads) {
            failed.push(format!("{}: {keys:?} and {pads:?} differ", rules.name));
        }
    }
    report(failed);
}

#[test]
fn hovering_never_scrolls() {
    /// Where the middle of everything with a name is.
    fn places(s: &Screen) -> HashMap<String, [f32; 2]> {
        let named = |e: crate::drive::Part| {
            let [x, y, w, h] = e.rect;
            Some((e.path, e.key.map(|_| [x + w / 2.0, y + h / 2.0])?))
        };
        s.shown().into_iter().filter_map(named).collect()
    }
    let mut failed = Vec::new();
    for rules in SCREENS.iter().filter(|r| r.name != "main-menu") {
        let mut s = Screen::demo(FULL_HD);
        (rules.open)(&mut s);
        // Off the top, so things are cut at both ends where the screen scrolls
        s.keys(&[Down, Down]);
        s.mouse_to(40.0, 40.0);
        s.mouse_to(60.0, 40.0);
        let mut points: Vec<(f32, f32)> = Vec::new();
        for x in [0.2, 0.5, 0.8] {
            points.extend([0.25, 0.5, 0.75].map(|y| (FULL_HD.0 * x, FULL_HD.1 * y)));
        }
        let cut = s.shown().into_iter().filter(|e| {
            e.key.is_some()
                && e.rect[3] - e.visible[3] > 4.0
                && e.visible[3] > 4.0
                && e.rect[3] < 500.0
        });
        points.extend(cut.take(6).map(|e| {
            let [x, y, w, h] = e.visible;
            (x + w / 2.0, y + h / 2.0)
        }));
        let before = places(&s);
        for (x, y) in points {
            s.mouse_to(x, y);
            for (key, now) in places(&s) {
                let Some(was) = before.get(&key) else {
                    continue;
                };
                if (was[1] - now[1]).abs() > 1.0 {
                    failed.push(format!(
                        "{}: at ({x}, {y}) {key} went {was:?} → {now:?}",
                        rules.name
                    ));
                    break;
                }
            }
        }
    }
    report(failed);
}

#[test]
fn a_round_trip_through_every_screen_comes_back_to_the_menu() {
    let mut s = Screen::demo(SMALL);
    assert!(matches!(s.app().shell.route, ScreenRoute::MainMenu));
    s.key(Key::Enter);
    assert_eq!(s.name(), "library");
    s.key(Key::Enter);
    assert_eq!(s.name(), "get-ready");
    s.key(Escape);
    assert_eq!(s.name(), "library");
    s.key(Escape);
    assert_eq!(s.name(), "main-menu");
    s.key(Escape);
    assert_eq!(s.name(), "main-menu", "the menu is the root");
}
