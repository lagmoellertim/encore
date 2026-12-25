//! Whole songs, sung by a fake mic that plays a recording in time with the song.

use super::{own, Home, Screen};
use crate::drive::Key::{self, Enter};
use crate::shell::{ScreenRoute, TabRoute};

/// The two notes of the recording: A4 from 0.5 s, C4 from 1.5 s.
pub const CHART: &str =
    "#TITLE:Two Notes\n#ARTIST:Encore Stars\n#MP3:audio.wav\n#BPM:120\n#GAP:500\n\
    : 0 8 21 NoteA\n- 8\n* 8 8 12 NoteC\nE\n";

/// From the start to the results of the only song, with one mic and `singer` on it.
pub fn sing_it(singer: Option<&str>) -> Screen {
    let mut s = Screen::real();
    let st = s.state();
    let mic = crate::commands::mics::mic_add(&st, "fake:1".into(), 1, None);
    assert_eq!(mic.unwrap(), 1);
    s.until("song", 10, |s| {
        s.app().songs.iter().any(|s| s.title == "Two Notes")
    });
    s.app().switch_tab(TabRoute::Library);
    s.settle();
    s.says("Two Notes");
    assert!(
        st.mic_registry.active_mic_numbers().is_empty(),
        "nobody listens in the Library"
    );
    s.key(Enter);
    assert_eq!(s.name(), "get-ready");
    s.app().get_ready.data.slots[0].singer = singer.map(Into::into);
    s.key(Key::Text("m".into()));
    s.until("open mic", 10, |s| {
        s.name() == "sing" && st.mic_registry.active_mic_numbers() == ["1"]
    });
    s.until("results", 30, |s| s.name() == "results");
    s.until("closed mic", 5, |_| {
        st.mic_registry.active_mic_numbers().is_empty()
    });
    s
}

#[test]
fn a_song_sung_right_is_scored_and_kept() {
    let Some(_) = own::run() else {
        let home = Home::of(module_path!(), "a_song_sung_right_is_scored_and_kept");
        home.song("Two Notes", CHART);
        return home.run(
            "sing",
            &[("ENCORE_FAKE_MICS", own::sound().to_str().unwrap())],
        );
    };
    // A guest's score is no best score
    let mut s = sing_it(Some("Ada"));
    s.until("result", 5, |s| s.app().results.result.is_some());
    let result = s.app().results.result.clone().unwrap();
    let slot = &result.slots[0];
    assert!(slot.received_frames);
    assert!(slot.stats.score >= 7000, "{:?}", slot.stats);
    let score = slot.stats.score;
    let id = s.app().songs[0].id.clone();
    let song = s.state().store.library_song(&id).unwrap().unwrap();
    let best = song.best_score.map(|b| b.score);
    assert_eq!((song.play_count, best), (1, Some(score)));
    s.key(Enter);
    s.settle();
    assert!(matches!(
        s.app().shell.route,
        ScreenRoute::Library { .. } | ScreenRoute::Results { .. }
    ));
}

#[test]
fn a_mic_nobody_sings_into_hits_no_note() {
    let Some(_) = own::run() else {
        let home = Home::of(module_path!(), "a_mic_nobody_sings_into_hits_no_note");
        home.song("Two Notes", CHART);
        let silence = home.path("silence.wav");
        own::write_wav(&silence, &[0; 48_000 * 12]);
        return home.run("listen", &[("ENCORE_FAKE_MICS", silence.to_str().unwrap())]);
    };
    let mut s = sing_it(Some("Ada"));
    s.until("result", 5, |s| s.app().results.result.is_some());
    let stats = s.app().results.result.clone().unwrap().slots[0]
        .stats
        .clone();
    assert_eq!(stats.notes_hit, 0, "{stats:?}");
    // The singers are heard at half volume until somebody changes it
    assert_eq!(s.app().backend.settings.voice_volume, 0.5);
}

#[test]
fn the_last_song_can_go_while_it_is_open() {
    let Some(_) = own::run() else {
        let home = Home::of(module_path!(), "the_last_song_can_go_while_it_is_open");
        home.song("Two Notes", CHART);
        return home.run("go", &[]);
    };
    let mut s = Screen::real();
    s.until("song", 10, |s| s.app().songs.len() == 1);
    s.app().switch_tab(TabRoute::Library);
    s.settle();
    s.key(Enter);
    assert_eq!(s.name(), "get-ready");
    let audio = s.app().songs[0].audio_path.clone().unwrap();
    std::fs::remove_dir_all(std::path::Path::new(&audio).parent().unwrap()).unwrap();
    s.app().backend.rescan_library_live();
    s.until("empty library", 10, |s| s.app().songs.is_empty());
    s.says("Two Notes");
    s.key(Key::Escape);
    assert_eq!(s.name(), "library");
}
