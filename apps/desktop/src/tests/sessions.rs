//! Sessions: started, sung in and ended by hand, with only their own people to pick.

use super::{own, Home, Screen, FULL_HD, SMALL};
use crate::backend::gamepad::PadButton;
use crate::design::dialog::Dialog;
use crate::design::pickers::{NameEvent, Picker};
use crate::drive::Key::{Down, Enter, Escape, Left, Right, Up};
use crate::shell::{ScreenRoute, TabRoute};

fn hub(size: (f32, f32)) -> Screen {
    let mut s = Screen::demo(size);
    s.app().switch_tab(TabRoute::Sessions);
    s.settle();
    s
}

fn shown(s: &mut Screen) -> Option<String> {
    match &s.app().shell.route {
        ScreenRoute::Sessions { session_id } => session_id.clone(),
        r => panic!("on {r:?}"),
    }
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
fn the_hub_moves_by_place_and_comes_back_to_where_it_was() {
    let mut s = hub(FULL_HD);
    s.says("Friday Couch Night");
    // Past the two buttons lies the list
    s.keys(&[Right, Right, Down, Enter]);
    assert_eq!(shown(&mut s).as_deref(), Some("summer-rooftop"));
    whole_ring(&s);
    s.key(Escape);
    assert_eq!(shown(&mut s), None);
    whole_ring(&s);
    s.key(Enter);
    assert_eq!(shown(&mut s).as_deref(), Some("summer-rooftop"));
    s.key(Escape);
    // Left goes to the button next to the list, Right back to the row it came from
    s.keys(&[Left, Enter]);
    s.says("Friday Couch Night ends now");
    whole_ring(&s);
    s.keys(&[Escape, Right, Enter]);
    assert_eq!(shown(&mut s).as_deref(), Some("summer-rooftop"));
}

#[test]
fn a_long_list_scrolls_with_the_focus_and_stays_there() {
    let mut s = Screen::demo(SMALL);
    let one = s.app().sessions[1].clone();
    s.app().sessions = (0..30)
        .map(|i| {
            let mut x = one.clone();
            x.id = format!("s{i}");
            x.name = format!("Evening {i:02}");
            x
        })
        .collect();
    s.app().switch_tab(TabRoute::Sessions);
    s.settle();
    s.key(Right);
    for _ in 0..25 {
        s.key(Down);
        whole_ring(&s);
    }
    s.says("Evening 25");
    s.keys(&[Enter, Escape]);
    whole_ring(&s);
    s.says("Evening 25");
}

#[test]
fn a_summary_is_worked_from_its_top_line() {
    let mut s = hub(SMALL);
    s.pad(PadButton::South);
    assert_eq!(shown(&mut s).as_deref(), Some("friday-couch"));
    // The scores scroll under it
    for _ in 0..8 {
        s.pad(PadButton::Down);
        whole_ring(&s);
    }
    s.says("EVERY SONG");
    // Past the last way to sort is the button
    for _ in 0..3 {
        s.pad(PadButton::Right);
        whole_ring(&s);
    }
    s.pad(PadButton::South);
    s.says("ends now");
}

fn picks(s: &mut Screen) -> Vec<String> {
    s.app().backend.names()
}

/// Types a name into the dialog or picker that is open.
fn type_name(s: &mut Screen, name: &str) {
    s.typed(name);
    s.key(Enter);
}

fn start_session(s: &mut Screen, name: &str) {
    s.app().switch_tab(TabRoute::Sessions);
    s.settle();
    s.key(Enter);
    assert!(matches!(s.app().dialog, Some(Dialog::Prompt { .. })));
    type_name(s, name);
}

fn end_session(s: &mut Screen) {
    s.app().switch_tab(TabRoute::Sessions);
    s.settle();
    s.keys(&[Right, Enter, Left, Enter]);
    assert!(shown(s).is_some(), "its summary opens");
    s.key(Escape);
}

#[test]
fn a_session_keeps_to_its_people() {
    let Some(_) = own::run() else {
        let home = Home::of(module_path!(), "a_session_keeps_to_its_people");
        return home.run("party", &[]);
    };
    let mut s = Screen::real();
    let store = s.state().store.clone();
    store.names_add("Anna").unwrap();
    store.names_set_emoji("Anna", Some("🐼")).unwrap();

    // The first session has nobody to take over: it starts right away
    start_session(&mut s, "Office party");
    assert!(s.app().picker.is_none());
    s.says("Office party");
    assert_eq!(s.app().active_session_name(), Some("Office party"));
    assert!(picks(&mut s).is_empty(), "Anna is not at the office");
    s.app().backend.name_used("Kevin");
    s.app().backend.name_set_emoji("Kevin", Some("🦊".into()));
    end_session(&mut s);
    assert_eq!(picks(&mut s), ["Anna"]);
    assert_eq!(s.app().backend.name_emojis()["Anna"], "🐼");

    // The next one asks who is here; Enter in the name field doesn't answer that too
    start_session(&mut s, "Friday");
    s.says("Who’s here?");
    s.says("Kevin");
    s.keys(&[Down, Up, Down, Enter]);
    assert!(s.app().picker.is_none());
    assert_eq!(picks(&mut s), ["Kevin"]);
    assert_eq!(s.app().backend.name_emojis()["Kevin"], "🦊");
    end_session(&mut s);

    // Cancelled, nothing starts
    start_session(&mut s, "Nothing");
    s.key(Escape);
    assert_eq!(s.app().active_session_name(), None);

    // Started empty, a new Kevin has no emoji
    start_session(&mut s, "Empty");
    s.key(Enter);
    assert_eq!(s.app().active_session_name(), Some("Empty"));
    assert!(picks(&mut s).is_empty());
    s.app().backend.name_used("Kevin");
    assert!(s.app().backend.name_emojis().is_empty());
}

#[test]
fn a_forgotten_session_is_asked_about() {
    let Some(run) = own::run() else {
        let home = Home::of(module_path!(), "a_forgotten_session_is_asked_about");
        home.run("start", &[]);
        home.run("continue", &[]);
        home.run("end", &[]);
        return home.run("after", &[]);
    };
    let mut s = Screen::real();
    s.settle();
    match run.as_str() {
        "start" => {
            assert!(s.app().dialog.is_none());
            let store = s.state().store;
            store.session_start("Friday", None).unwrap();
            let late = "UPDATE sessions SET started_at = started_at - 9 * 3600;";
            assert_eq!(store.with_conn(|c| Ok(c.execute(late, [])?)).unwrap(), 1);
        }
        "continue" => {
            s.says("Friday is still running");
            s.key(Enter);
            assert!(s.app().dialog.is_none());
            assert_eq!(s.app().active_session_name(), Some("Friday"));
        }
        "end" => {
            s.says("Friday is still running");
            s.keys(&[Left, Enter]);
            assert_eq!(s.app().active_session_name(), None);
            assert_eq!(s.name(), "main-menu");
        }
        _ => assert!(s.app().dialog.is_none()),
    }
}

/// Gives the open name picker a name, as typing it does.
fn pick(s: &mut Screen, name: &str) {
    let Some(Picker::Names(n)) = s.app().picker.take() else {
        panic!("no name picker")
    };
    (n.on)(s.app(), NameEvent::Pick(Some(name.into())));
    s.settle();
}

#[test]
fn a_name_given_on_results_makes_the_best_score() {
    let Some(_) = own::run() else {
        let home = Home::of(
            module_path!(),
            "a_name_given_on_results_makes_the_best_score",
        );
        home.song("Two Notes", super::rounds::CHART);
        let sound = own::sound();
        return home.run("sing", &[("ENCORE_FAKE_MICS", sound.to_str().unwrap())]);
    };
    let mut s = super::rounds::sing_it(None);
    s.until("result", 5, |s| s.app().results.result.is_some());
    let score = s.app().results.result.as_ref().unwrap().slots[0]
        .stats
        .score;
    assert!(s.app().results.best.is_none(), "a guest's is no best score");
    s.pass(12.0);
    s.key(Up);
    s.key(Up);
    s.key(Enter);
    pick(&mut s, "Ada");
    let best = s.app().results.best.clone();
    assert_eq!(best, Some((score, Some("Ada".into()), true)));
    let id = s.app().songs[0].id.clone();
    let song = s.state().store.library_song(&id).unwrap().unwrap();
    assert_eq!(song.best_score.map(|b| b.score), Some(score));
}
