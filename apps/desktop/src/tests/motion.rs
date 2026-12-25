//! What moves in the controls and over the screens, that it moves for the pad too, and that it comes to rest.

use super::{Screen, FULL_HD};
use crate::backend::events::AppEvent;
use crate::backend::gamepad::{PadButton, PadDevicesEvent};
use crate::design::{dialog, motion};
use crate::drive::Key::{self, Down, Enter, Escape, Left, Right};
use crate::screens::{get_ready::GrFocus, settings};
use crate::shell::{TabRoute, ToastKind};
use encore_core::{difficulty::Difficulty, GetReadySlot};

const FRAME: f64 = 1.0 / 60.0;

fn on(tab: TabRoute) -> Screen {
    let mut s = Screen::demo(FULL_HD);
    s.app().switch_tab(tab);
    s.settle();
    s
}

/// What `of` is in each of the next `n` frames.
fn watch(s: &mut Screen, n: usize, of: impl Fn(&Screen) -> f32) -> Vec<f32> {
    let mut all = vec![of(s)];
    for _ in 0..n {
        s.frame(FRAME);
        all.push(of(s));
    }
    all
}

/// The one value drawn for the control `id`.
#[track_caller]
fn value(s: &Screen, id: &str) -> String {
    let keys = s.shown().into_iter().filter_map(|p| p.key);
    let mut of = keys.filter(|k| k.starts_with(id) && !k.ends_with(":was"));
    of.next()
        .unwrap_or_else(|| panic!("no {id} in:\n{}", s.text()))
}

/// The value that came after `before`, a value of the same control.
#[track_caller]
fn value_after(s: &Screen, before: &str) -> String {
    let (id, n) = before.rsplit_once(':').unwrap();
    let next = format!("{id}:{}", n.parse::<u32>().unwrap() + 1);
    assert!(s.has(&next), "no {next}");
    next
}

/// Opens a dialog, as an event of the app would.
fn ask(s: &mut Screen) {
    dialog::confirm(s.app(), "Really?", "Yes", |_| {});
    let none = AppEvent::PadDevices(PadDevicesEvent { connected: vec![] });
    s.app().backend.events.emit(none);
    s.frame(FRAME);
}

/// Whether some of `all` are truly between `from` and `to`.
#[track_caller]
fn between(all: &[f32], from: f32, to: f32) {
    let (lo, hi) = (from.min(to), from.max(to));
    let gap = (hi - lo) * 0.02;
    let some = all.iter().filter(|v| **v > lo + gap && **v < hi - gap);
    assert!(some.count() >= 3, "{from} to {to}: {all:?}");
}

fn press(s: &mut Screen, pad: bool, key: Key, button: PadButton) {
    if pad {
        s.pad_now(button);
    } else {
        s.key_now(key);
    }
}

fn least(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::INFINITY, f32::min)
}

fn most(all: &[f32]) -> f32 {
    all.iter().copied().fold(f32::NEG_INFINITY, f32::max)
}

#[test]
fn a_slider_glides_for_the_keys_and_the_pad() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Settings);
        s.keys(&[Left, Down, Right, Enter]);
        let x = |s: &Screen| s.drawn("thumb").rect[0];
        let from = x(&s);
        press(&mut s, pad, Left, PadButton::Left);
        let way = watch(&mut s, 12, x);
        s.settle();
        assert!(x(&s) < from, "pad {pad}: {from} to {}", x(&s));
        between(&way, from, x(&s));
    }
}

#[test]
fn a_slider_keeps_its_thumb_on_the_track() {
    let mut s = on(TabRoute::Settings);
    s.app().settings_ui.section = settings::AUDIO;
    s.app().backend.settings.preview_volume = 0.0;
    s.app().backend.settings.music_volume = 1.0;
    s.settle();
    let tracks: Vec<_> = (0..4)
        .flat_map(|i| s.all_drawn(&format!("set_track_{i}")))
        .collect();
    let thumbs = s.all_drawn("thumb");
    assert!(thumbs.len() >= 2 && tracks.len() == thumbs.len());
    for (track, thumb) in tracks.iter().zip(&thumbs) {
        let ([x, _, w, _], [tx, _, tw, _]) = (track.rect, thumb.rect);
        assert!(
            tx >= x - 0.1 && tx + tw <= x + w + 0.1,
            "{thumb:?} {track:?}"
        );
    }
}

#[test]
fn a_picker_turns_from_one_option_to_the_next() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Settings);
        s.app().settings_ui.section = settings::GAMEPLAY;
        s.keys(&[Right, Enter]);
        let first = value(&s, "set_0_Per part");
        let dot = |s: &Screen| s.drawn("lit").rect[0];
        let from = dot(&s);
        press(&mut s, pad, Right, PadButton::Right);
        let next = value_after(&s, &first);
        let old = format!("{next}:was");
        let mut way = vec![];
        let mut gone = vec![];
        for _ in 0..14 {
            way.push(dot(&s));
            gone.push(s.drawn(&old).opacity);
            s.frame(FRAME);
        }
        s.settle();
        between(&way, from, dot(&s));
        between(&gone, 1.0, 0.0);
        assert_eq!(s.drawn(&old).opacity, 0.0);
        assert_eq!(s.drawn(&next).opacity, 1.0);
        s.pass(1.0);
        assert!(!s.moving());
    }
}

#[test]
fn a_toggles_knob_slides_across() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Settings);
        s.app().settings_ui.section = settings::DISPLAY;
        s.key(Right);
        let x = |s: &Screen| s.drawn("knob").rect[0];
        let from = x(&s);
        press(&mut s, pad, Enter, PadButton::South);
        let way = watch(&mut s, 12, x);
        s.settle();
        assert_eq!((x(&s) - from).abs(), 64.0);
        between(&way, from, x(&s));
    }
}

#[test]
fn a_cover_lifts_as_the_focus_comes_to_it() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Library);
        let covers = |s: &Screen| {
            s.shown()
                .iter()
                .filter_map(|p| p.key.clone())
                .filter(|k| k.starts_with("cover_"))
                .collect::<Vec<_>>()
        };
        let up = |s: &Screen| {
            covers(s)
                .into_iter()
                .find(|k| s.drawn(k).scale > 1.0)
                .expect("one is lifted")
        };
        let first = up(&s);
        press(&mut s, pad, Right, PadButton::Right);
        let down = watch(&mut s, 12, |s| s.drawn(&first).scale);
        s.settle();
        between(&down, 1.025, 1.0);
        assert_eq!(s.drawn(&first).scale, 1.0);
        assert_eq!(s.drawn(&up(&s)).scale, 1.025);
    }
}

#[test]
fn a_new_singer_arrives_when_the_names_are_closed() {
    let mut s = on(TabRoute::Library);
    s.key(Enter);
    let mic = 1;
    let slots = vec![GetReadySlot {
        mic_number: mic,
        part_index: 0,
        singer: Some("Ada".into()),
        difficulty: Difficulty::Normal,
    }];
    let row = format!("gr_slot_{mic}");
    assert!(s.all_drawn(&row).is_empty());
    s.app().get_ready.data.slots = slots;
    s.app().get_ready.settle();
    let look = |s: &Screen| s.drawn(&row).opacity;
    ask(&mut s);
    s.settle();
    assert!(look(&s) < 0.01, "it waits: {}", look(&s));
    s.pad_now(PadButton::East);
    let way = watch(&mut s, 30, look);
    between(&way, 0.0, 1.0);
    s.pass(1.5);
    assert_eq!(look(&s), 1.0);
}

#[test]
fn a_button_gives_under_confirm_and_comes_back() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Settings);
        s.app().settings_ui.section = settings::ABOUT;
        s.keys(&[Right, Enter]);
        for _ in 0..4 {
            if s.has("abt_older") {
                break;
            }
            s.keys(&[Escape, Down, Enter]);
        }
        s.key(Left);
        assert_eq!(s.drawn("abt_older").scale, 1.0);
        press(&mut s, pad, Enter, PadButton::South);
        let way = watch(&mut s, 5, |s| s.drawn("abt_older").scale);
        assert!(least(&way) < 0.985, "pad {pad}: {way:?}");
        s.settle();
        assert_eq!(s.drawn("abt_older").scale, 1.0);
    }
}

#[test]
fn a_button_gives_under_the_mouse_as_long_as_it_is_held() {
    let mut s = on(TabRoute::Library);
    let fav = s.drawn("lib_fav").rect;
    s.hold_mouse(fav);
    s.pass(0.5);
    let held = s.drawn("lib_fav").scale;
    assert!((held - 0.96).abs() < 0.005, "{held}");
}

#[test]
fn a_stepper_slides_its_value_in_and_bumps_at_the_end() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Library);
        s.key(Enter);
        s.app().get_ready.focus = GrFocus::Key;
        s.key(Enter);
        let first = value(&s, "gr_key:");
        press(&mut s, pad, Right, PadButton::Right);
        let next = value(&s, "gr_key:");
        assert_ne!(first, next);
        let x = |s: &Screen| s.drawn(&next).rect[0];
        let way = watch(&mut s, 12, x);
        s.settle();
        assert!(way[0] > x(&s) + 2.0, "from the right, pad {pad}: {way:?}");
        assert!(s.all_drawn(&first).is_empty());
        let old = s.drawn(&format!("{next}:was"));
        assert_eq!(old.opacity, 0.0, "the old value is gone");

        for _ in 0..8 {
            press(&mut s, pad, Right, PadButton::Right);
        }
        s.settle();
        let last = value(&s, "gr_key:");
        let rest = s.drawn(&last).rect[0];
        press(&mut s, pad, Right, PadButton::Right);
        let way = watch(&mut s, 20, |s| s.drawn(&last).rect[0]);
        assert!(most(&way) > rest + 1.5, "pad {pad}: {rest}, {way:?}");
        s.settle();
        assert!((s.drawn(&last).rect[0] - rest).abs() < 0.1);
    }
}

#[test]
fn the_heart_pops_only_for_a_new_favorite() {
    for pad in [false, true] {
        let mut s = on(TabRoute::Library);
        let full = value(&s, "heart:");
        if s.drawn(&full).opacity > 0.0 {
            s.pad(PadButton::West);
        }
        assert_eq!(s.drawn(&full).opacity, 0.0);
        press(&mut s, pad, Key::Text("f".into()), PadButton::West);
        let way = watch(&mut s, 20, |s| s.drawn("heart").scale);
        assert!(most(&way) > 1.1, "pad {pad}: {way:?}");
        s.settle();
        assert_eq!((s.drawn("heart").scale, s.drawn(&full).opacity), (1.0, 1.0));

        press(&mut s, pad, Key::Text("f".into()), PadButton::West);
        let way = watch(&mut s, 20, |s| s.drawn("heart").scale);
        assert!(most(&way) < 1.001, "pad {pad}: {way:?}");
        s.settle();
        assert_eq!(s.drawn(&full).opacity, 0.0);
    }
}

#[test]
fn a_dialog_rises_into_place_and_fades_out() {
    let mut s = on(TabRoute::Library);
    ask(&mut s);
    let y = |s: &Screen| s.drawn("panel").rect[1];
    let way = watch(&mut s, 12, y);
    let fade = s.drawn("dialog").opacity;
    s.settle();
    between(&way, y(&s) + 12.0, y(&s));
    assert!(fade < 1.0, "{fade}");
    assert_eq!(s.drawn("panel").opacity, 1.0);

    s.pad_now(PadButton::East);
    assert!(s.app().dialog.is_none());
    let left = s.all_drawn("dialog");
    assert!(
        left.iter().any(|d| d.leaving && d.opacity > 0.1),
        "{left:?}"
    );
    s.settle();
    assert!(s.all_drawn("dialog").is_empty());
}

#[test]
fn a_toast_fades_out_as_it_leaves() {
    let mut s = on(TabRoute::Library);
    s.app().push_toast("The kettle is on", ToastKind::Info);
    let key = format!("toast_{}", s.app().shell.toasts[0].id);
    s.frame(FRAME);
    let way = watch(&mut s, 12, |s| s.drawn(&key).rect[1]);
    s.settle();
    let rest = s.drawn(&key).rect[1];
    between(&way, rest + 16.0, rest);
    s.app().shell.toasts.clear();
    s.frame(FRAME);
    s.frame(FRAME);
    assert!(s.all_drawn(&key).iter().any(|d| d.leaving), "it is leaving");
    s.settle();
    assert!(s.all_drawn(&key).is_empty());
}

#[test]
fn nothing_moves_with_reduced_motion() {
    let mut s = on(TabRoute::Settings);
    s.app().backend.settings.reduce_motion = true;
    s.settle();
    s.keys(&[Left, Down, Right, Enter]);
    s.pad_now(PadButton::Left);
    let x = s.drawn("thumb").rect[0];
    s.settle();
    assert_eq!(s.drawn("thumb").rect[0], x);

    s.keys(&[Escape, Escape]);
    s.app().switch_tab(TabRoute::Library);
    s.settle();
    s.pad_now(PadButton::West);
    assert_eq!(s.drawn("heart").scale, 1.0);
    ask(&mut s);
    let panel = s.drawn("panel");
    assert_eq!(panel.opacity, 1.0);
    s.settle();
    assert_eq!(s.drawn("panel"), panel);
    s.pad_now(PadButton::East);
    assert!(s.all_drawn("dialog").is_empty());
}

#[test]
fn a_control_comes_to_rest() {
    let mut s = on(TabRoute::Settings);
    s.keys(&[Left, Down, Right, Enter]);
    s.pad_now(PadButton::Left);
    assert!(s.moving());
    s.pass(1.5);
    assert!(!s.moving());
}

#[test]
fn a_beat_kicks_and_springs_back() {
    let at = |t: f32| motion::beat(t, 0.35);
    assert_eq!(at(0.0), 1.0);
    let top = (0..60).map(|i| at(i as f32 / 60.0)).fold(0.0, f32::max);
    assert!((top - 1.35).abs() < 0.03, "{top}");
    assert!((at(0.9) - 1.0).abs() < 0.01, "{}", at(0.9));
}
