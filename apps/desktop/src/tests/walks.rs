//! What keys, pad and mouse do on each screen, with the made-up songs.

use super::{Screen, FULL_HD, SMALL};
use crate::app::EncoreApp;
use crate::backend::events::AppEvent;
use crate::backend::gamepad::{PadButton, PadFamily};
use crate::drive::Key::{self, Down, End, Enter, Escape, Left, Right, Up};
use crate::input::InputDevice;
use crate::mics::{Mic, MicColor, MicStatus, MicsChangedEvent};
use crate::screens;
use crate::screens::sing::SingSinger;
use crate::shell::{ScreenRoute, TabRoute, ToastKind};
use encore_audio::{AudioOutputStateEvent, AudioOutputStatus};

fn key(c: &str) -> Key {
    Key::Text(c.into())
}

fn on(tab: TabRoute, size: (f32, f32)) -> Screen {
    let mut s = Screen::demo(size);
    s.app().switch_tab(tab);
    s.settle();
    s
}

#[test]
fn settings_go_back_from_the_rows_to_the_sections_to_the_menu() {
    let mut s = on(TabRoute::Settings, SMALL);
    s.says("Settings");
    // It is no tab: the shoulder buttons and Menu do nothing here
    s.keys(&[key("q"), key("e"), key("m")]);
    for b in [PadButton::Lb, PadButton::Rb, PadButton::Menu] {
        s.pad(b);
    }
    assert_eq!(s.name(), "settings");
    assert!(s.app().shell.overlays.is_empty());
    assert!(!s.text().contains("Mic check"));
    s.key(Escape);
    assert_eq!(s.name(), "settings");
    s.key(Escape);
    assert_eq!(s.name(), "main-menu");
}

#[test]
fn shoulder_buttons_walk_the_shelves_and_the_first_one_leads_to_search() {
    let mut s = on(TabRoute::Library, SMALL);
    let first = s.app().library.shelf.clone();
    s.key(key("e"));
    let second = s.app().library.shelf.clone();
    assert_ne!(first, second);
    s.key(key("q"));
    assert_eq!(s.app().library.shelf, first);
    s.pad(PadButton::Rb);
    assert_eq!(s.app().library.shelf, second);
    s.pad(PadButton::Lb);
    assert_eq!(s.app().library.shelf, first);
    s.key(key("q"));
    assert!(screens::library::field_wanted(s.app()), "search is open");
    s.key(Escape);
    assert!(!screens::library::field_wanted(s.app()));
    assert_eq!(s.name(), "library");
}

#[test]
fn letters_that_are_buttons_type_in_the_search_field() {
    let mut s = on(TabRoute::Library, SMALL);
    let hearts = |s: &mut Screen| s.app().songs.iter().filter(|s| s.favorite).count();
    let before = hearts(&mut s);
    s.key(key("/"));
    s.typed("frs qe");
    assert_eq!(s.app().library.search.query, "frs qe");
    assert_eq!(hearts(&mut s), before);
    assert_eq!(s.name(), "library");
}

#[test]
fn hints_name_the_buttons_of_the_pad_used_last() {
    let mut s = on(TabRoute::Library, FULL_HD);
    let names = |s: &Screen| s.glyphs().into_iter().map(|g| g.name).collect::<Vec<_>>();
    let has = |s: &Screen, n: &str| names(s).iter().any(|g| g == n);
    assert!(has(&s, "Enter"), "{:?}", names(&s));
    for (family, bumpers) in [
        (PadFamily::Playstation, "L1 R1"),
        (PadFamily::Xbox, "LB RB"),
        (PadFamily::Nintendo, "L R"),
    ] {
        s.pad_of(family, PadButton::Right);
        assert!(has(&s, bumpers), "{family:?}: {:?}", names(&s));
        assert!(!has(&s, "Enter"));
    }
    s.key(Left);
    assert!(has(&s, "Enter"), "{:?}", names(&s));
}

#[test]
fn a_pad_opens_a_song_and_goes_back() {
    let mut s = on(TabRoute::Library, SMALL);
    s.pad(PadButton::Down);
    s.pad(PadButton::South);
    assert_eq!(s.name(), "get-ready");
    s.pad(PadButton::East);
    assert_eq!(s.name(), "library");
}

#[test]
fn a_toast_shows_and_leaves() {
    let mut s = on(TabRoute::Library, SMALL);
    s.app().push_toast("The kettle is on", ToastKind::Info);
    s.settle();
    s.says("The kettle is on");
    s.pass(12.0);
    assert!(!s.text().contains("The kettle is on"));
}

/// The Library with `n` songs.
fn many(n: usize) -> Screen {
    let mut app = EncoreApp::new(false);
    let some = app.songs.clone();
    app.songs = (0..n)
        .map(|i| {
            let mut song = some[i % some.len()].clone();
            song.id = format!("song-{i:03}");
            song.title = format!("Song {i:03}");
            song
        })
        .collect();
    app.library.refresh(&app.backend, &app.songs);
    app.switch_tab(TabRoute::Library);
    Screen::of(app, FULL_HD)
}

#[track_caller]
fn whole_ring(s: &Screen) {
    let rings = s.rings();
    assert!(
        rings.len() == 1 && rings[0].iter().all(|side| *side > -0.5),
        "{rings:?}"
    );
}

#[test]
fn the_shelf_scrolls_for_keys_and_the_wheel_but_not_for_hovering() {
    let mut s = many(60);
    whole_ring(&s);
    s.keys(&[Right, Right, Right, Right, Right, Right]);
    assert_eq!(s.app().library.idx, 6);
    whole_ring(&s);
    s.keys(&[Down, Down, Down, Down, Down]);
    assert_eq!(s.app().library.idx, 41);
    whole_ring(&s);
    s.keys(&[Up, Up]);
    assert_eq!(s.app().library.idx, 27);
    whole_ring(&s);
    s.keys(&[Up, Up, Up]);
    assert_eq!(s.app().library.idx, 6);

    // A cover the lower edge cuts takes the focus, and stays where it is
    let cut = s
        .shown()
        .into_iter()
        .find(|e| {
            let name = e.key.as_deref().is_some_and(|k| k.starts_with("tile_"));
            name && e.visible[3] > 20.0 && e.visible[3] < e.rect[3] - 10.0
        })
        .expect("a cover cut by the edge");
    let [x, y, w, h] = cut.visible;
    let before = s.app().library.scroll_target;
    s.mouse_to(x + w / 2.0, y - 60.0);
    s.mouse_to(x + w / 2.0, y + h - 10.0);
    let at = s.app().library.idx;
    let id = s.app().library.order[at];
    assert_eq!(format!("tile_{}", s.app().songs[id].id), cut.key.unwrap());
    assert_eq!(s.app().library.scroll_target, before);

    s.wheel(x + w / 2.0, y, 300.0);
    assert!(s.app().library.scroll_target > before);
    s.key(Left);
    whole_ring(&s);
    s.key(End);
    whole_ring(&s);
}

#[test]
fn vocal_splitting_is_a_section_like_the_others() {
    let mut s = on(TabRoute::Settings, FULL_HD);
    s.keys(&[Left, Down, Down]);
    assert_eq!(s.app().settings_ui.section, screens::settings::VOCALS);
    s.says("Split automatically");
    s.says("Splits each song into the singer");
    // Into its rows, into a page of them, and all the way back
    s.keys(&[Right, Down, Enter]);
    s.says("Split while singing");
    s.key(Escape);
    s.says("Split automatically");
    s.key(Left);
    s.key(Down);
    s.says("Line rating messages");
    s.key(Up);
    s.says("Split automatically");
    s.key(Key::PageDown);
    s.says("Line rating messages");
    s.key(Key::PageUp);
    s.says("Split automatically");
    s.keys(&[Escape, Escape]);
    assert_eq!(s.name(), "main-menu");
    s.app().switch_tab(TabRoute::Settings);
    s.settle();
    s.says("Split automatically");
}

#[test]
fn about_opens_its_cards_and_escape_closes_them() {
    let mut s = on(TabRoute::Settings, FULL_HD);
    s.app().settings_ui.section = screens::settings::ABOUT;
    s.settle();
    let version = env!("CARGO_PKG_VERSION");
    for row in ["Version", version, "What's new", "Credits", "Licences"] {
        s.says(row);
    }
    s.key(Right);
    // Down the rows until Enter opens the card that has `what`
    let open = |s: &mut Screen, what: &str| {
        for _ in 0..8 {
            s.key(Enter);
            if s.app().about_card.is_some() {
                if s.has(what) || s.text().contains(what) {
                    return;
                }
                s.key(Escape);
            }
            s.key(Down);
        }
        panic!("no card has {what:?}");
    };
    open(&mut s, &format!("Encore {version}"));
    s.key(Escape);
    assert!(s.app().about_card.is_none());
    open(&mut s, "Made by");
    for name in ["Typefaces", "Bricolage Grotesque", "UltraStar"] {
        s.says(name);
    }
    s.key(Escape);
    open(&mut s, "abt_lic_0");
    let first = s.text();
    s.key(Down);
    assert_ne!(s.text(), first, "Down picks the next licence");
    s.key(Escape);
    assert!(s.app().about_card.is_none());
    assert_eq!(s.app().input.device, InputDevice::Keyboard);
}

/// Tells the app how its two mics are, like the registry does.
fn mics_are(s: &mut Screen, blue: bool) {
    let mic = |number, color, connected| Mic {
        number,
        device_id: format!("test:{number}"),
        device_name: "Test mic".into(),
        channel: 1,
        gain: 1.0,
        color,
        connected,
        status: if connected {
            MicStatus::Connected
        } else {
            MicStatus::Missing
        },
        latency_ms: 0,
        calibrated: false,
    };
    let mics = vec![
        mic(1, MicColor::DarkBlue, blue),
        mic(2, MicColor::Pink, true),
    ];
    let event = AppEvent::MicsChanged(MicsChangedEvent { mics });
    s.app().backend.events.emit(event);
    s.settle();
}

fn output_is(s: &mut Screen, state: AudioOutputStatus) {
    let event = AppEvent::AudioOutputState(AudioOutputStateEvent { state });
    s.app().backend.events.emit(event);
    s.settle();
}

/// In a song, with a singer on each of the two mics.
fn singing() -> Screen {
    let mut s = on(TabRoute::Library, FULL_HD);
    s.key(Enter);
    s.key(key("m"));
    assert_eq!(s.name(), "sing");
    mics_are(&mut s, true);
    s.app().sing.singers = [(1, "Ada"), (2, "Ben")]
        .map(|(mic, name)| SingSinger {
            mic,
            part: 0,
            name: name.into(),
            color: crate::design::tokens::mic_color("cyan"),
            emoji: None,
        })
        .into();
    s.settle();
    s
}

#[test]
fn a_mic_that_drops_out_is_said_in_a_toast() {
    let mut s = on(TabRoute::Library, FULL_HD);
    mics_are(&mut s, false);
    assert!(!s.text().contains("disconnected"), "it was never there");
    mics_are(&mut s, true);
    s.says("Dark blue mic is back");
    mics_are(&mut s, false);
    s.says("Dark blue mic disconnected");
    assert_eq!(s.name(), "library");
}

#[test]
fn the_display_stays_on_while_a_song_is_sung() {
    let mut s = on(TabRoute::Library, FULL_HD);
    assert!(!s.keeps_awake());
    s.keys(&[Enter, key("m")]);
    assert_eq!(s.name(), "sing");
    assert!(s.keeps_awake());
    s.key(Escape);
    assert!(s.app().sing.paused_menu);
    assert!(!s.keeps_awake(), "a paused song may wait for long");
    s.key(Escape);
    assert!(s.keeps_awake());
    s.app().shell.route = ScreenRoute::MainMenu;
    s.settle();
    assert!(!s.keeps_awake());
}

#[test]
fn a_song_waits_for_a_mic_that_drops_out() {
    let mut s = singing();
    mics_are(&mut s, false);
    s.says("Dark blue mic disconnected");
    s.says("Plug it back in or continue without it.");
    s.says("Continue without the dark blue mic");
    s.says("Not scored");
    s.keys(&[key("m"), key(" ")]);
    assert!(s.app().sing.paused_menu, "only a choice goes on");
    mics_are(&mut s, true);
    s.says("Dark blue mic is back");
    s.says("Scoring continues on the dark blue mic.");
    assert!(!s.text().contains("Not scored"));
    s.key(Enter);
    assert!(!s.app().sing.paused_menu);
    // Without it, the song goes on and asks no second time
    mics_are(&mut s, false);
    s.key(Escape);
    assert!(!s.app().sing.paused_menu);
    mics_are(&mut s, false);
    assert!(!s.app().sing.paused_menu);
    s.says("Not scored");
}

#[test]
fn a_song_waits_for_the_speakers() {
    let mut s = singing();
    output_is(&mut s, AudioOutputStatus::Lost);
    s.says("No sound output");
    s.says("End song");
    s.says("Try again");
    s.key(Enter);
    assert!(!s.app().sing.paused_menu);
    // Outside a song nothing waits
    let mut s = on(TabRoute::Library, FULL_HD);
    output_is(&mut s, AudioOutputStatus::Lost);
    assert!(!s.text().contains("No sound output"));
}

#[test]
fn a_click_on_the_overview_jumps_there() {
    let mut s = singing();
    // The song stands still, so only a jump moves it
    s.app().sing.playing = false;
    let song = s.app().sing.duration_ms;
    let mut shown = s.shown().into_iter();
    let strip = shown.find(|p| p.key.as_deref() == Some("encs_overview"));
    let [x, y, w, h] = strip.expect("the overview").rect;
    let is_at = |s: &mut Screen, part: f64| {
        let now = s.app().sing.song_ms / song;
        assert!((now - part).abs() < 0.01, "at {now} instead of {part}");
    };

    s.app().sing.count_until = Some(3000.0);
    s.click_at(x + w * 0.75, y + h / 2.0);
    is_at(&mut s, 0.75);
    assert_eq!(s.app().sing.count_until, None, "a jump ends the count-in");
    // Back, just above the track
    s.click_at(x + w * 0.25, y + 1.0);
    is_at(&mut s, 0.25);
    // The lanes below don't jump
    s.click_at(x + w * 0.75, y + h + 30.0);
    is_at(&mut s, 0.25);
    // The pause menu lies over it
    s.key(Escape);
    assert!(s.app().sing.paused_menu);
    s.click_at(x + w * 0.75, y + h / 2.0);
    is_at(&mut s, 0.25);
    assert!(s.app().sing.paused_menu);
}

#[test]
fn a_smaller_window_keeps_the_screen_and_a_click_opens_a_song() {
    let mut s = on(TabRoute::Library, FULL_HD);
    s.resize(SMALL);
    assert_eq!(s.name(), "library");
    let song = s.app().songs[0].id.clone();
    let key = s
        .shown()
        .into_iter()
        .filter_map(|e| e.key)
        .find(|k| k.contains(&song));
    s.click(&key.expect("the first song's card"));
    assert_eq!(s.name(), "get-ready");
}

#[test]
fn the_open_song_stays_when_it_leaves_the_library() {
    let mut s = on(TabRoute::Library, FULL_HD);
    let app = s.app();
    let second = app.songs[app.library.order[1]].clone();
    s.key(Right);
    s.key(Enter);
    assert_eq!(s.name(), "get-ready");
    s.says(&second.title);
    let mut others = s.app().songs.clone();
    others.retain(|o| o.id != second.id);
    s.app().take_songs(others);
    s.settle();
    s.says(&second.title);

    s.app().take_songs(Vec::new());
    s.settle();
    s.says(&second.title);
    s.key(key("m"));
    assert_eq!(s.name(), "sing");
    assert_eq!(s.app().active_song().id, second.id);
    let ended = ScreenRoute::Results {
        result_id: "r".into(),
        song_id: second.id.clone(),
    };
    s.app().shell.route = ended;
    s.settle();
    assert_eq!(s.app().active_song().title, second.title);
}

/// The place of the song card named `on`, of its cover and of its words, after checking that all in it has room.
#[track_caller]
fn song_card(s: &Screen, on: &str) -> [[f32; 4]; 3] {
    let at = |what: &str| s.drawn(&format!("song_card{what}:{on}")).rect;
    let all = [at(""), at("_cover"), at("_words")];
    let [x, y, w, h] = all[0];
    let pad = screens::song_card::PAD * w / screens::song_card::W;
    let foot = y + h - pad;
    let name = format!("song_card:{on}");
    for p in s.shown() {
        if p.path.contains(&name) && p.key.as_deref() != Some(&name) {
            let [px, py, pw, ph] = p.rect;
            let inside =
                px >= x + pad - 0.5 && px + pw <= x + w - pad + 0.5 && py + ph <= foot + 0.5;
            // A long title runs along behind its edge
            let runs = p.path.contains("_title:") || p.path.contains("_artist:");
            assert!(
                inside || runs,
                "{on}: {:?} {:?} {:?}",
                p.path,
                p.text,
                p.rect
            );
        }
    }
    all
}

#[test]
fn the_song_card_is_the_same_on_every_screen() {
    for size in [FULL_HD, SMALL, (1440.0, 932.0), (2560.0, 1080.0)] {
        let mut s = Screen::demo(size);
        for song in &mut s.app().songs {
            song.genre = "Singer-Songwriter and Alternative Rock".into();
            song.is_duet = true;
        }
        s.app().switch_tab(TabRoute::Library);
        s.settle();
        let library = song_card(&s, "library");
        s.says("DUET");
        s.key(Enter);
        assert_eq!(s.name(), "get-ready");
        // With every row it can have
        s.app().get_ready.data.has_vocal_track = true;
        s.resize((size.0 + 1.0, size.1));
        s.resize(size);
        assert!(s.has("gr_vocals_track"));
        let get_ready = song_card(&s, "get_ready");
        s.says("DUET");
        screens::results::show_debug_round(s.app(), Some(4));
        s.app().results.skipped = true;
        s.app().results.best = Some((10_000, Some("Bartholomew".into()), true));
        s.settle();
        s.says("NEW TOP SCORE");
        let results = song_card(&s, "results");
        s.says("DUET");

        assert_eq!(get_ready, results, "at {size:?}");
        // The Library has it on the other side
        let left = library[0][0] - get_ready[0][0];
        let moved = library.map(|[x, y, w, h]| [x - left, y, w, h]);
        for (a, b) in moved.iter().flatten().zip(get_ready.iter().flatten()) {
            assert!((a - b).abs() < 0.1, "{moved:?} {get_ready:?} at {size:?}");
        }
    }
}

#[test]
fn results_has_sing_again_on_the_card_and_goes_back_to_the_song_it_shows() {
    use screens::results::ResFocus;
    let mut s = on(TabRoute::Library, FULL_HD);
    screens::results::show_debug_round(s.app(), Some(2));
    s.app().results.skipped = true;
    s.settle();
    s.app().results.focus = ResFocus::Back;
    s.key(Left);
    assert_eq!(s.app().results.focus, ResFocus::Again);
    let (card, again) = (s.drawn("song_card:results"), s.drawn("res_again"));
    assert!(
        again.rect[0] > card.rect[0] && again.rect[0] + again.rect[2] < card.rect[0] + card.rect[2]
    );
    s.key(Right);
    assert_eq!(s.app().results.focus, ResFocus::Back);

    let sung = s.app().active_song_id.clone();
    s.app().library.idx = usize::from(s.app().library.ids[0] == sung);
    s.pass(1.0);
    let since = s.app().results.music.expect("the song plays on");
    s.key(Enter);
    assert_eq!(s.name(), "library");
    // It isn't started anew: the Library goes on with it, also once focus has rested
    s.pass(1.0);
    assert_eq!(s.app().library.preview, Some((sung.clone(), since)));
    let i = s.app().library.idx;
    assert_eq!(s.app().library.ids[i], sung);
}
