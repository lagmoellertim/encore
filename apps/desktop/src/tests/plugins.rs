//! Plugins, song sources and vocal splitting with the made-up plugins and model.

use super::{own, Home, Screen};
use crate::backend::gamepad::PadButton::{East as B, South as A};
use crate::commands::{plugins, stems};
use crate::drive::Key::{self, Down, Enter, Escape, Left, Right};
use crate::screens::{settings, vocal_splitting};
use crate::shell::TabRoute;
use encore_store::StemsMode;
use serde_json::{json, Value};

const PLUGIN: &str = "encore-echo-plugin";
const SOURCE: &str = "encore-fake-source-plugin";

fn section(s: &mut Screen, at: usize) {
    s.app().switch_tab(TabRoute::Settings);
    s.app().settings_ui.section = at;
    s.settle();
}

fn option(s: &Screen, key: &str) -> Value {
    let all = plugins::plugins_options_get("echo".into(), &s.state()).unwrap();
    all.get(key).cloned().unwrap_or_default()
}

fn option_is(s: &mut Screen, key: &str, want: Value) {
    s.until(&format!("{key} = {want}"), 5, |s| option(s, key) == want);
}

/// What the plugin says about being ready.
fn echo_is(s: &mut Screen, readiness: Value) {
    let list = &mut s.app().settings_ui.plugins.list;
    let echo = list.iter_mut().find(|p| p.id == "echo").unwrap();
    echo.readiness = Some(serde_json::from_value(readiness).unwrap());
    // Any event draws the screen anew
    let state = encore_audio::AudioOutputStatus::Restored;
    let event = encore_audio::AudioOutputStateEvent { state };
    let events = s.seen_app().backend.events.clone();
    events.emit(crate::backend::events::AppEvent::AudioOutputState(event));
    s.settle();
}

#[test]
fn a_plugins_options_are_changed_and_kept() {
    let Some(_) = own::run() else {
        let home = Home::of(module_path!(), "a_plugins_options_are_changed_and_kept");
        let (echo, source) = (own::plugin(PLUGIN), own::plugin(SOURCE));
        let env = [
            ("ENCORE_FAKE_PLUGINS", "1"),
            (echo.0.as_str(), echo.1.as_str()),
            (source.0.as_str(), source.1.as_str()),
        ];
        return home.run("options", &env);
    };
    let mut s = Screen::real();
    section(&mut s, settings::PLUGINS);
    s.until_said("Echo");
    s.says("Install plugin");
    s.key(Enter);
    let list = &s.app().settings_ui.plugins.list;
    let echo = list.iter().position(|p| p.id == "echo").unwrap();
    for _ in 0..echo {
        s.key(Down);
    }
    s.key(Enter);
    s.says("Turned on");
    s.says("Remove plugin");

    // Turned on, Enabled, Greeting, Password, Format, Features, Remove plugin
    s.keys(&[Down, Enter]);
    option_is(&mut s, "enabled", json!(false));
    s.keys(&[Down, Down, Down, Right]);
    assert_eq!(option(&s, "format"), "json", "Right alone changes nothing");
    s.keys(&[Enter, Down, Right]);
    option_is(&mut s, "format", json!("text"));
    s.key(Escape);
    option_is(&mut s, "format", json!("json"));
    s.keys(&[Enter, Right, Enter]);
    option_is(&mut s, "format", json!("text"));
    s.keys(&[Down, Right, Enter]);
    s.until("features", 5, |s| {
        let on = option(s, "features");
        let has = |f: &str| on.as_array().is_some_and(|l| l.contains(&json!(f)));
        has("logging") && has("metrics")
    });

    // Getting ready, in the list and on the page, once the plugin has said all about its new options
    s.key(Escape);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(1);
    s.until("quiet", 5, |_| std::time::Instant::now() > end);
    s.says("Install plugin");
    let busy = |p: f64| json!({"ready": false, "message": "Getting the song list", "progress": p});
    echo_is(&mut s, busy(0.4));
    s.says("Getting the song list · 40%");
    echo_is(&mut s, busy(0.7));
    s.says("Getting the song list · 70%");
    s.pad(A);
    s.says("Getting the song list");
    s.says("70%");
    s.says("It finishes on its own. You can leave Settings meanwhile.");
    echo_is(&mut s, json!({"ready": true}));
    assert!(!s.text().contains("Getting the song list"));
    s.pad(B);
    s.says("Version 1.0.0");
    let wrong = json!({"ready": false, "message": "Wrong password", "action": "options"});
    echo_is(&mut s, wrong);
    s.pad(A);
    s.says("Wrong password");
    s.says("Fix the setting it names below; it tries again when you save.");
    s.pad(B);
    let silent = json!({"ready": false, "message": "The lights didn't answer", "action": "retry"});
    echo_is(&mut s, silent);
    s.pad(A);
    s.says("Try again asks it once more.");
    s.pad(A);
    echo_is(&mut s, json!({"ready": true}));
    assert!(!s.text().contains("Try again"));
}

fn turn(s: &Screen, on: bool) {
    let events = s.seen_app().backend.events.clone();
    let id = "fake-source".to_string();
    s.wait(plugins::plugins_set_enabled(events, id, on, &s.state()))
        .unwrap();
}

#[test]
fn search_asks_a_source_that_comes_back_and_gets_a_song() {
    let Some(_) = own::run() else {
        let home = Home::of(
            module_path!(),
            "search_asks_a_source_that_comes_back_and_gets_a_song",
        );
        let (var, exe) = own::plugin(SOURCE);
        return home.run("search", &[("ENCORE_FAKE_SOURCES", "1"), (&var, &exe)]);
    };
    let mut s = Screen::real();
    let ready = |s: &mut Screen| {
        let all = crate::commands::store::store_sources(&s.state()).unwrap();
        all.iter().any(|i| i.id == "fake-source")
    };
    s.until("source", 15, ready);
    turn(&s, false);
    s.until("source off", 15, |s| !ready(s));
    s.app().switch_tab(TabRoute::Library);
    s.settle();
    s.key(Key::Text("/".into()));
    s.typed("Bohemian");
    s.pass(1.0);
    let count = |s: &Screen| s.text().contains("0 yours ·");
    assert!(!count(&s), "{}", s.text());
    turn(&s, true);
    s.until("count of songs to get", 15, |s| count(s));
    s.until("songs to get", 15, |s| {
        !s.app().library.search.src.is_empty()
    });

    let song = s.app().library.search.src[0].clone();
    let id = song.versions[0].result_id.clone();
    let state = s.state();
    s.wait(crate::commands::store::downloads_start(
        &state,
        song.source_id.clone(),
        id,
    ))
    .unwrap();
    s.until("the song in the library", 30, |s| {
        let mut all = s.app().songs.iter();
        all.any(|l| l.title == song.title && !l.pending)
    });
}

#[test]
fn vocal_splitting_is_set_up_used_and_removed() {
    let Some(run) = own::run() else {
        let home = Home::of(module_path!(), "vocal_splitting_is_set_up_used_and_removed");
        home.song(
            "Two Notes",
            "#TITLE:Two Notes\n#ARTIST:Encore\n#MP3:audio.wav\n#BPM:120\n#GAP:500\n: 0 8 21 A\nE\n",
        );
        home.run("set up", &[]);
        return home.run("use", &[]);
    };
    const NONE: &str = "Gives every song a guide vocal you can turn down";
    let mut s = Screen::real();
    let st = s.state();
    let overview = || stems::stems_overview(&st).unwrap();
    section(&mut s, settings::AUDIO);
    if run == "set up" {
        s.until_said(NONE);
        vocal_splitting::open(s.app());
        s.settle();
        s.says("Choose one to give your songs a guide vocal");
        s.key(Enter);
        s.until_said("Fake");
        s.keys(&[Down, Down, Down, Enter]);
        s.until("tested model", 25, |_| {
            let now = overview();
            now.settings.model.as_deref() == Some("fake") && now.busy.is_none()
        });
        let mut set = s.app().backend.settings.clone();
        set.stems_mode = StemsMode::All;
        set.stems_pause_on_battery = false;
        s.app().backend.apply_settings(&set);
        s.pass(0.5);
        return;
    }
    let now = overview();
    assert_eq!(now.settings.model.as_deref(), Some("fake"));
    assert_eq!(
        now.settings.mode,
        stems::SplitMode::AllSongs,
        "kept over a restart"
    );
    s.until_said("Fake · Split automatically: All songs");
    s.until("split song", 25, |_| overview().library.ready == 1);
    vocal_splitting::open(s.app());
    s.keys(&[Enter, Key::Text("f".into())]);
    s.says("Remove Fake?");
    s.keys(&[Left, Enter]);
    s.until("removed model", 10, |_| overview().settings.model.is_none());
    s.keys(&[Escape, Escape]);
    s.until_said(NONE);
}

#[test]
fn an_update_is_said_once_with_what_is_new() {
    let Some(run) = own::run() else {
        let home = Home::of(module_path!(), "an_update_is_said_once_with_what_is_new");
        home.run("first", &[]);
        home.run("updated", &[]);
        return home.run("after", &[]);
    };
    let mut s = Screen::real();
    let said = format!("Encore is updated to {}", env!("CARGO_PKG_VERSION"));
    s.pass(0.5);
    assert_eq!(s.text().contains(&said), run == "updated", "{run}");
    if run == "first" {
        let old = s.state().store.set_setting("last_run_version", "\"0.0.1\"");
        old.unwrap();
    }
}
