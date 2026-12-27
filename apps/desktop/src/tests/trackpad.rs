//! The trackpad of a pad as the touch surface of a TV remote, and its left stick with the same look.

use super::{Screen, FULL_HD};
use crate::app::EncoreApp;
use crate::backend::gamepad::{PadButton, PadFamily};
use crate::backend::trackpad::PadSwipeEvent;
use crate::drive::Key;
use crate::screens::library::COLS;

/// The Library with five rows of songs, the last one not full.
fn library() -> Screen {
    let mut app = EncoreApp::new(false);
    let song = app.songs[0].clone();
    let songs = (0..4 * COLS + 3).map(|i| {
        let mut song = song.clone();
        song.id = format!("song-{i:02}");
        song.title = format!("Song {i:02}");
        song
    });
    app.take_songs(songs.collect());
    let mut s = Screen::of(app, FULL_HD);
    s.key(Key::Enter);
    assert_eq!(s.name(), "library");
    s
}

fn at(s: &Screen) -> usize {
    s.seen_app().library.idx
}

/// Where the ring is.
fn ring(s: &Screen) -> [f32; 4] {
    let is_ring = |id: &str| id.starts_with("focus-ring:");
    let rings: Vec<_> = s
        .shown()
        .into_iter()
        .filter(|p| p.id.as_deref().is_some_and(is_ring))
        .collect();
    assert_eq!(rings.len(), 1);
    rings[0].rect
}

#[test]
fn a_swipe_steps_and_stops_at_the_end_of_the_row() {
    let mut s = library();
    s.swipe(2, 0);
    assert_eq!(at(&s), 2);
    s.swipe(1, 1);
    assert_eq!(at(&s), COLS + 3, "a diagonal");
    s.swipe(9, 0);
    assert_eq!(at(&s), 2 * COLS - 1, "the end of the row");
    s.pad(PadButton::Right);
    assert_eq!(at(&s), 2 * COLS, "the D-pad runs on");
    s.swipe(-1, 0);
    assert_eq!(at(&s), 2 * COLS, "the start of the row");
}

#[test]
fn the_focused_cover_looks_the_same_whatever_moved_the_focus() {
    // Places are rounded to parts of a pixel
    let same_size = |a: [f32; 4], b: [f32; 4]| (2..4).all(|i| (a[i] - b[i]).abs() < 0.1);
    let mut s = library();
    let first = ring(&s);
    s.swipe(1, 0);
    let swiped = ring(&s);
    s.swipe(-1, 0);
    assert_eq!(ring(&s), first, "it is up from the start");
    s.key(Key::Right);
    assert_eq!(ring(&s), swiped);
    s.pad(PadButton::Down);
    assert!(same_size(ring(&s), swiped));
    s.key(Key::Text("e".into()));
    assert!(same_size(ring(&s), swiped), "and on another shelf");
}

#[test]
fn a_leaning_cover_is_whole_anywhere_on_the_shelf() {
    let mut s = library();
    s.swipe(0, -1);
    // Down the left side, across, and up the right one
    let mut steps = vec![(0, 0)];
    steps.extend([(0, 1); 4]);
    steps.extend([(2, 0), (0, -1), (4, 0)]);
    steps.extend([(0, -1); 3]);
    for (dx, dy) in steps {
        s.swipe(dx, dy);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            s.thumb(x, y);
            let rings = s.rings();
            assert_eq!(rings.len(), 1);
            let cut = rings[0].iter().any(|side| *side < 0.0);
            assert!(!cut, "song {}, thumb {x} {y}: {rings:?}", at(&s));
        }
    }
    assert_eq!(at(&s), COLS - 1);
}

#[test]
fn a_click_pushes_the_cover_in_and_opens_the_song_when_let_go() {
    let mut s = library();
    s.swipe(1, 0);
    let up = ring(&s);
    s.hold_pad(PadButton::TouchpadClick);
    assert_eq!(s.name(), "library", "nothing happens until it is let go");
    assert!(ring(&s)[2] < up[2] * 0.92);
    s.release_pad(PadButton::TouchpadClick);
    assert_eq!(s.name(), "get-ready");
}

#[test]
fn the_app_rests_once_the_thumb_does() {
    let mut s = library();
    s.app().backend.settings.reduce_motion = false;
    s.swipe(3, 1);
    s.key(Key::Escape);
    s.swipe(1, 0);
    s.thumb(0.5, 0.5);
    s.pass(1.0);
    let app = s.app();
    let t = app.last_t + 1.0;
    app.last_t = t;
    assert!(!app.input.touch.follow(0.05));
    assert!(!crate::screens::library::lift(app, false));
}

#[test]
fn a_held_stick_steps_to_the_end_of_the_row_and_leans_on_there() {
    let mut s = library();
    assert!(s.stick(1, 0, false));
    for _ in 2..COLS {
        assert!(!s.stick(1, 0, true), "only the push is heard");
    }
    assert_eq!(at(&s), COLS - 1);
    let leaning = ring(&s);
    // Held on, and pushed again: nothing is there, so nothing moves or is heard
    for repeat in [true, true, false] {
        let swipe = PadSwipeEvent {
            dx: 1,
            dy: 0,
            upright: false,
            stick: true,
            repeat,
            family: PadFamily::Xbox,
        };
        assert!(!s.app().swipe(&swipe));
        assert_eq!(s.app().input.touch.thumb().x, 1.0);
        s.frame(0.016);
        assert_eq!(ring(&s), leaning);
    }
    assert_eq!(at(&s), COLS - 1);
    assert!(s.stick(0, 1, false));
    assert_eq!(at(&s), 2 * COLS - 1);
}

#[test]
fn a_swipe_at_the_end_of_the_row_is_silent_and_the_cover_leans_on() {
    let mut s = library();
    s.swipe(COLS as i32, 0);
    s.thumb(1.0, 0.0);
    let leaning = ring(&s);
    let swipe = |dx| PadSwipeEvent {
        dx,
        dy: 0,
        upright: false,
        stick: false,
        repeat: false,
        family: PadFamily::Steam,
    };
    assert!(!s.app().swipe(&swipe(1)));
    s.frame(0.016);
    assert_eq!(ring(&s), leaning);
    assert!(s.app().swipe(&swipe(-1)));
    assert_eq!(
        s.app().input.touch.thumb().x,
        0.0,
        "the next one starts upright"
    );
}

#[test]
fn the_ends_of_the_main_menu_are_silent_too() {
    let mut s = Screen::demo(FULL_HD);
    assert!(!s.stick(-1, 0, false));
    assert!(s.stick(1, 0, false));
}

#[test]
fn a_held_stick_skips_only_once_in_a_song() {
    let mut s = library();
    s.keys(&[Key::Enter, Key::Text("m".into())]);
    assert_eq!(s.name(), "sing");
    s.app().sing.duration_ms = 60_000.0;
    let start = s.app().sing.song_ms;
    s.stick(1, 0, false);
    let skipped = s.app().sing.song_ms;
    assert!(skipped >= start + 5000.0, "{start} → {skipped}");
    s.stick(1, 0, true);
    assert!(s.app().sing.song_ms < skipped + 4000.0);
}

#[test]
fn a_held_key_or_direction_goes_on_but_confirms_once() {
    use crate::input::{Direction, SemanticAction};
    let mut s = library();
    let right = SemanticAction::Move(Direction::Right);
    for _ in 0..=COLS {
        s.app().repeat_action(right);
    }
    assert_eq!(at(&s), COLS + 1, "it runs on to the next row");
    s.app().repeat_action(SemanticAction::Confirm);
    s.settle();
    assert_eq!(s.name(), "library");
    s.keys(&[Key::Enter, Key::Text("m".into())]);
    assert_eq!(s.name(), "sing");
    s.app().sing.duration_ms = 60_000.0;
    let start = s.app().sing.song_ms;
    s.app().repeat_action(right);
    assert!(s.app().sing.song_ms < start + 4000.0);
}

#[test]
fn a_cover_tilts_under_the_mouse_and_stands_up_as_it_leaves() {
    let mut s = library();
    let [x, y, w, h] = ring(&s);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    s.mouse_to(x, y);
    s.mouse_to(x + w * 0.35, y);
    let thumb = s.app().input.touch.thumb();
    assert!(thumb.x > 0.5 && thumb.y.abs() < 0.2, "{thumb:?}");
    assert_eq!(thumb.rest, 1.0, "it shines");
    s.mouse_to(x, 20.0);
    assert_eq!(s.app().input.touch.thumb(), Default::default());
}

#[test]
fn a_trackpad_scrolls_at_once_and_a_wheel_glides() {
    let mut s = library();
    let lib = &mut s.app().library;
    lib.wheel(-100.0, true, 0.0);
    assert_eq!(lib.scroll_y, 100.0);
    assert!(!lib.tick(1.0 / 60.0, false));
    lib.wheel(-100.0, false, 0.0);
    assert_eq!(lib.scroll_y, 100.0);
    assert!(lib.tick(1.0 / 60.0, false));
    assert!(lib.scroll_y > 100.0 && lib.scroll_y < 200.0);
}

#[test]
fn moving_the_mouse_while_the_shelf_scrolls_takes_no_time_or_focus_from_it() {
    let mut s = library();
    let [x, y, ..] = ring(&s);
    s.mouse_to(x + 40.0, y + 40.0);
    s.mouse_to(x + 60.0, y + 40.0);
    let app = s.app();
    let (song, t) = (app.library.idx, app.last_t);
    app.library.wheel(-300.0, false, t);
    // Input between two frames moves the app's time on
    app.last_t = t + 0.049;
    s.frame(0.05);
    let y = s.app().library.scroll_y;
    assert!(y > 100.0, "three frames' worth: {y}");
    assert_eq!(at(&s), song);
}

#[test]
fn a_cover_tilts_wherever_the_mouse_is_on_its_song() {
    let mut s = library();
    let [x, y, w, h] = ring(&s);
    s.mouse_to(x + w / 2.0, y + h / 2.0);
    // On the cover, its title, beside it and at the ring's edge
    for (across, down) in [(0.9, 0.5), (0.5, 1.15), (1.0, 0.5), (0.02, 0.02)] {
        s.mouse_to(x + w * across, y + h * down);
        let place = format!("{across} {down}");
        assert_eq!(at(&s), 0, "{place}");
        assert_eq!(s.app().input.touch.thumb().rest, 1.0, "{place}");
    }
    // The wheel has nowhere to go up there
    s.wheel(x + w / 2.0, y + h / 2.0, -100.0);
    assert_eq!(s.app().input.touch.thumb().rest, 1.0);
    s.mouse_to(x + w * 1.15, y + h / 2.0);
    assert_eq!(at(&s), 1);
    assert_eq!(s.app().input.touch.thumb().rest, 1.0);
}

#[test]
fn an_open_menu_keeps_its_song_while_the_mouse_crosses_others() {
    let mut s = library();
    let [x, y, w, h] = ring(&s);
    let (x, y) = (x + w / 2.0, y + h / 2.0);
    s.mouse_to(x - 20.0, y);
    s.mouse_to(x, y);
    s.app().library.open_menu_at((x, y));
    s.settle();
    s.mouse_to(x + w * 3.0, y);
    assert_eq!(at(&s), 0);
    assert!(s.app().library.song_menu.is_some());
    // A click over there closes it, and only that
    s.click_at(x + w * 3.0, y);
    assert!(s.app().library.song_menu.is_none());
    assert_eq!((at(&s), s.name()), (0, "library"));
    s.click_at(x + w * 3.0, y);
    assert_ne!(at(&s), 0);
}

#[test]
fn the_trackpads_rest_while_a_song_is_sung_and_work_in_its_pause() {
    let mut s = library();
    s.keys(&[Key::Enter, Key::Text("m".into())]);
    assert_eq!(s.name(), "sing");
    s.app().sing.duration_ms = 60_000.0;
    let start = s.app().sing.song_ms;
    s.swipe(1, 0);
    assert!(s.app().sing.song_ms < start + 4000.0);
    s.hold_pad(PadButton::TouchpadClick);
    s.release_pad(PadButton::TouchpadClick);
    assert_eq!(s.name(), "sing");
    s.pad(PadButton::Menu);
    assert!(s.app().sing.paused_menu);
    // Resume has the focus
    s.hold_pad(PadButton::TouchpadClick);
    s.release_pad(PadButton::TouchpadClick);
    assert!(!s.app().sing.paused_menu);
}

#[test]
fn the_right_stick_scrolls_the_shelf_and_the_triggers_page_through_it() {
    let mut s = library();
    s.pad(PadButton::Right);
    s.pad(PadButton::RStickDown);
    assert_eq!(at(&s), COLS + 1);
    s.pad(PadButton::Rt);
    assert_eq!(at(&s), 4 * COLS + 1, "a page: this order has no letters");
    s.pad(PadButton::RStickDown);
    assert_eq!(at(&s), 4 * COLS + 1, "the last row");
    s.pad(PadButton::Lt);
    s.pad(PadButton::RStickUp);
    assert_eq!(at(&s), 1);
    s.key(Key::End);
    assert_eq!(at(&s), 4 * COLS + 1);
    s.key(Key::Home);
    assert_eq!(at(&s), 1);
}

#[test]
fn the_right_stick_goes_through_other_lists() {
    let mut s = library();
    s.key(Key::Text("s".into()));
    let from = s.app().library.sort_menu.unwrap();
    s.pad(PadButton::RStickDown);
    assert_eq!(s.app().library.sort_menu, Some(from + 1));
    assert_eq!(at(&s), 0);
}

#[test]
fn a_jump_shows_where_it_went_for_a_moment() {
    use crate::backend::shelves::Section;
    let mut s = library();
    let plain = ring(&s);
    let part = |label: &str, offset| Section {
        label: label.into(),
        offset,
        count: COLS,
    };
    s.app().library.sections = vec![part("2020s", 0), part("2010s", COLS)];
    s.settle();
    assert_eq!(
        ring(&s),
        plain,
        "the covers are where they are in every sort"
    );
    let named = |s: &Screen| s.text().lines().any(|t| t == "2010s");
    s.pad_now(PadButton::Rt);
    s.pass(0.2);
    assert_eq!(at(&s), COLS);
    assert!(named(&s));
    s.pass(1.5);
    assert!(!named(&s));
}

#[test]
fn a_diagonal_goes_both_ways_on_the_shelf_and_one_way_in_lists() {
    let mut s = library();
    s.stick(1, 1, false);
    assert_eq!(at(&s), COLS + 1);
    for _ in 0..COLS {
        s.stick(1, 1, true);
    }
    // On along the last whole row once there is nothing below, to its end
    assert_eq!(at(&s), 4 * COLS - 1);
    s.key(Key::Text("s".into()));
    let from = s.app().library.sort_menu.unwrap();
    s.app().swipe(&PadSwipeEvent {
        dx: 1,
        dy: 1,
        upright: true,
        stick: true,
        repeat: false,
        family: PadFamily::Xbox,
    });
    assert_eq!(s.app().library.sort_menu, Some(from + 1));
}

#[test]
fn a_button_gives_way_where_a_move_leads_on() {
    let mut s = Screen::demo(FULL_HD);
    s.stick(1, 0, false);
    s.thumb(0.0, 0.0);
    let rest = ring(&s);
    let mut moved = |x: f32, y: f32| {
        s.thumb(x, y);
        let at = ring(&s);
        [at[0] - rest[0], at[1] - rest[1]]
    };
    let [on, _] = moved(1.0, 0.0);
    assert!((4.0..8.0).contains(&on), "along the menu: {on}");
    let [_, down] = moved(0.0, 1.0);
    assert!(down > 0.5 && down < on / 2.0, "nothing is below: {down}");
}

#[test]
fn a_key_at_the_end_bumps_and_swings_back() {
    let mut s = library();
    s.app().backend.settings.reduce_motion = false;
    let rest = ring(&s);
    s.key_now(Key::Left);
    s.frame(0.03);
    s.frame(0.03);
    assert!(ring(&s)[0] < rest[0] - 1.0, "toward the edge");
    s.pass(1.0);
    assert_eq!((ring(&s), at(&s)), (rest, 0));
}

#[test]
fn a_push_that_changes_nothing_is_silent_on_every_screen() {
    use crate::shell::TabRoute;
    // Down to the end of each, and once more
    for tab in [TabRoute::Settings, TabRoute::Sessions, TabRoute::Library] {
        let mut s = Screen::demo(FULL_HD);
        s.app().switch_tab(tab);
        s.settle();
        let mut pushes = 0;
        while s.stick(0, 1, false) {
            pushes += 1;
            assert!(pushes < 60, "{}: it goes on and on", s.name());
        }
        assert!(!s.stick(0, 1, false), "{}", s.name());
    }
    // The question before a song is deleted has two answers
    let mut s = library();
    s.app().dialog = None;
    s.keys(&[Key::Enter]);
    assert_eq!(s.name(), "get-ready");
    while s.stick(-1, 0, false) {}
    assert!(!s.stick(-1, 0, false));
}

#[test]
fn a_sliders_thumb_goes_ahead_of_the_step_and_stops_at_its_end() {
    use crate::shell::TabRoute;
    let mut s = Screen::demo(FULL_HD);
    s.app().switch_tab(TabRoute::Settings);
    s.app().settings_ui.section = crate::screens::settings::AUDIO;
    s.app().backend.settings.music_volume = 0.5;
    s.key(Key::Right);
    while s.app().settings_ui.row() > 0 {
        s.key(Key::Up);
    }
    while !s.app().settings_ui.adjusts() {
        assert!(s.app().settings_ui.row() < 8);
        s.key(Key::Enter);
        if !s.app().settings_ui.adjusts() {
            s.key(Key::Down);
        }
    }
    let knob = |s: &Screen| {
        let all = s.all_drawn("thumb");
        let at = s.seen_app().settings_ui.row();
        all[at.min(all.len() - 1)].rect[0]
    };
    s.stick(0, 1, false);
    let before = s.app().backend.settings.clone();
    let rest = knob(&s);
    s.push(0.6, 0.0);
    let ahead = knob(&s) - rest;
    assert!((2.0..10.0).contains(&ahead), "{ahead}");
    assert_eq!(s.app().backend.settings, before, "it only leans");
    while s.stick(1, 0, false) {}
    let end = knob(&s);
    assert!(!s.stick(1, 0, true));
    assert_eq!(knob(&s), end);
}

#[test]
fn a_value_at_its_end_gives_way_as_far_and_as_long_as_the_thumb_pulls() {
    use crate::shell::TabRoute;
    let mut s = Screen::demo(FULL_HD);
    s.app().switch_tab(TabRoute::Settings);
    s.app().settings_ui.section = crate::screens::settings::AUDIO;
    for v in ["music", "preview", "singers", "ui"] {
        let all = &mut s.app().backend.settings;
        match v {
            "music" => all.music_volume = 1.0,
            "preview" => all.preview_volume = 1.0,
            "singers" => all.voice_volume = 1.0,
            _ => all.ui_sfx_volume = 1.0,
        }
    }
    s.key(Key::Right);
    while !s.app().settings_ui.adjusts() {
        assert!(s.app().settings_ui.row() < 8);
        s.key(Key::Enter);
        if !s.app().settings_ui.adjusts() {
            s.key(Key::Down);
        }
    }
    let row = s.app().settings_ui.row();
    let track = format!("set_track_{row}");
    let at = |s: &Screen| s.drawn(&track).rect[0];
    let rest = at(&s);
    s.stick(0, 1, false);
    let mut pulled = |x: f32| {
        s.push(x, 0.0);
        s.pass(1.0);
        at(&s) - rest
    };
    let (half, whole) = (pulled(0.5), pulled(1.0));
    assert!(
        half > 4.0 && whole > half + 2.0 && whole < 14.0,
        "{half} {whole}"
    );
    assert!((pulled(1.0) - whole).abs() < 0.1, "it stays there");
    assert!(pulled(0.0).abs() < 0.1);
    // The D-pad too, until it is let go
    s.hold_pad(PadButton::Right);
    s.pass(1.0);
    assert!(at(&s) - rest > 4.0);
    s.release_pad(PadButton::Right);
    s.pass(1.0);
    assert!((at(&s) - rest).abs() < 0.1);
}

#[test]
fn only_the_topmost_layer_feels_the_thumb() {
    // A list over the covers
    let mut s = library();
    let rest = ring(&s);
    s.key(Key::Text("s".into()));
    s.thumb(1.0, 1.0);
    let lifted = |s: &Screen| {
        let rings: Vec<_> = s.shown().into_iter().collect();
        rings.iter().any(|p| p.rect == rest)
    };
    assert!(lifted(&s), "the cover behind the sort list stays");
    // A question over the main menu
    let mut s = Screen::demo(FULL_HD);
    let button = |s: &Screen| s.drawn("mm_btn_0").rect;
    s.stick(1, 0, false);
    s.stick(-1, 0, false);
    s.thumb(0.0, 0.0);
    let rest = button(&s);
    s.thumb(1.0, 0.0);
    assert_ne!(button(&s), rest, "it leans without one");
    s.thumb(0.0, 0.0);
    crate::design::dialog::confirm(s.app(), "Sure?", "Yes", |_| {});
    s.settle();
    s.thumb(1.0, 0.0);
    assert_eq!(button(&s), rest);
}

#[test]
fn the_mouse_changes_values_without_getting_hold_of_them() {
    use crate::shell::TabRoute;
    // Presses a slider's track a share of the way along
    let press = |s: &mut Screen, key: &str, at: f32| {
        let [x, y, w, h] = s.drawn(key).rect;
        s.click_at(x + w * at, y + h / 2.0);
    };
    let mut s = Screen::demo(FULL_HD);
    s.app().switch_tab(TabRoute::Settings);
    s.app().settings_ui.section = crate::screens::settings::AUDIO;
    s.settle();
    let track = (0..8)
        .map(|i| format!("set_track_{i}"))
        .find(|k| s.has(k))
        .unwrap();
    let volumes = |s: &mut Screen| {
        let v = &s.app().backend.settings;
        let all = [
            v.music_volume,
            v.preview_volume,
            v.voice_volume,
            v.ui_sfx_volume,
        ];
        all.map(|v| (v * 100.0).round() as i32)
    };
    press(&mut s, &track, 0.37);
    assert!(volumes(&mut s).iter().any(|v| (34..=38).contains(v)));
    assert!(!s.app().settings_ui.adjusts());

    let mut s = library();
    s.key(Key::Enter);
    press(&mut s, "gr_singers_track", 0.75);
    let v = s.app().get_ready.singers_pct;
    assert!((74..=82).contains(&v), "{v}");
    assert!(s.app().get_ready.adjusting.is_none());

    s.key(Key::Text("m".into()));
    assert_eq!(s.name(), "sing");
    s.key(Key::Escape);
    press(&mut s, "sing_Singers_track", 0.0);
    assert_eq!(s.app().sing.pause_singers, 0);
    press(&mut s, "sing_Singers_+", 0.5);
    assert_eq!(s.app().sing.pause_singers, 5);
    assert!(s.app().sing.adjusting.is_none() && s.app().sing.paused_menu);
}

#[test]
fn a_thumb_slides_a_volume_by_the_percent_and_pulls_past_its_end() {
    use crate::backend::trackpad::PadSlideEvent;
    let mut s = library();
    s.key(Key::Enter);
    s.app().backend.settings.voice_volume = 0.5;
    s.app().get_ready.singers_pct = 50;
    s.app().get_ready.focus = crate::screens::get_ready::GrFocus::Singers;
    s.key(Key::Enter);
    let slide = |s: &mut Screen, dx: f32, touching: bool| {
        let family = PadFamily::Steam;
        s.app().slide(&PadSlideEvent {
            dx,
            touching,
            speed: 0.0,
            family,
        });
        s.settle();
        s.app().get_ready.singers_pct
    };
    // In pieces smaller than a percent
    for _ in 0..10 {
        slide(&mut s, 0.01, true);
    }
    assert_eq!(s.app().get_ready.singers_pct, 54);
    assert_eq!(slide(&mut s, 1.0, true), 94);
    // On past the end, which first has to be gone back
    assert_eq!(slide(&mut s, 0.35, true), 100);
    let over = s.app().input.touch.thumb().x;
    assert!((0.4..0.7).contains(&over), "{over}");
    assert_eq!(slide(&mut s, -0.15, true), 100);
    assert_eq!(slide(&mut s, -0.10, true), 98);
    slide(&mut s, 0.0, false);
    assert_eq!(s.app().input.touch.thumb(), Default::default());
    // Presses go to round numbers, and faster once held
    s.key(Key::Left);
    assert_eq!(s.app().get_ready.singers_pct, 95);
    let mut steps = Vec::new();
    for i in 0..10 {
        let was = s.app().get_ready.singers_pct;
        s.stick(-1, 0, i > 0);
        steps.push(was - s.app().get_ready.singers_pct);
    }
    // 95 90 85 80 70 60 40 20 0
    assert_eq!(steps, [5, 5, 5, 10, 10, 20, 20, 20, 0, 0]);
}

#[test]
fn a_flick_runs_on_and_swings_at_the_end() {
    use crate::backend::trackpad::PadSlideEvent;
    let mut s = library();
    s.key(Key::Enter);
    s.app().get_ready.singers_pct = 30;
    s.app().get_ready.focus = crate::screens::get_ready::GrFocus::Singers;
    s.key(Key::Enter);
    let flick = |s: &mut Screen, speed: f32| {
        s.app().slide(&PadSlideEvent {
            dx: 0.0,
            touching: false,
            speed,
            family: PadFamily::Steam,
        });
    };
    let at = |s: &mut Screen| s.app().get_ready.singers_pct;
    flick(&mut s, 2.0);
    assert_eq!(at(&mut s), 30);
    s.frame(0.05);
    let soon = at(&mut s);
    s.pass(1.5);
    let last = at(&mut s);
    assert!(soon > 30 && last > soon + 3 && last < 55, "{soon} {last}");
    // Too slow to run on
    flick(&mut s, 0.1);
    s.pass(1.0);
    assert_eq!(at(&mut s), last);
    // Into the end
    s.app().get_ready.singers_pct = 95;
    flick(&mut s, 3.0);
    let mut most = 0.0f32;
    for _ in 0..12 {
        s.frame(1.0 / 60.0);
        most = most.max(s.app().input.touch.thumb().x);
    }
    assert_eq!(at(&mut s), 100);
    assert!(most > 0.3, "{most}");
    s.pass(1.0);
    assert_eq!(s.app().input.touch.thumb(), Default::default());
}

#[test]
fn a_touch_at_the_end_of_a_value_is_no_push_against_it() {
    use crate::backend::trackpad::PadSlideEvent;
    let mut s = library();
    s.key(Key::Enter);
    s.app().get_ready.singers_pct = 100;
    s.app().get_ready.focus = crate::screens::get_ready::GrFocus::Singers;
    s.key(Key::Enter);
    let slide = |s: &mut Screen, dx: f32| {
        s.app().slide(&PadSlideEvent {
            dx,
            touching: true,
            speed: 0.0,
            family: PadFamily::Steam,
        });
        s.app().end_due.take().is_some()
    };
    // It lies down and trembles, also back from the end by a percent
    for dx in [0.0, 0.004, -0.004, 0.006, -0.03, 0.03, 0.01] {
        assert!(!slide(&mut s, dx), "{dx}");
    }
    assert!(slide(&mut s, 0.12), "a pull");
    assert!(!slide(&mut s, 0.12), "still the same one");
    // There from afar
    assert!(!slide(&mut s, -0.9));
    assert!(slide(&mut s, 0.9));
    // Another touch, another pull
    assert!(!slide(&mut s, 0.0));
    assert!(slide(&mut s, 0.2));
}
