//! Integration and unit tests for the stems queue, song-folder writer, power monitor, and
//! `ready_in_s` calculation.

use super::power::{MockPowerMonitor, PowerMonitor};
use super::*;
use crate::commands::playback::resolve_song_stems;
use crate::stems::queue::{self, estimate_ready_in_s, target_done_s, FIRST_WINDOW_S};
use encore_core::ultrastar::writer::SongWriter;
use encore_stems::{Catalog, ModelEntry, ModelStore};
use encore_store::{SettingsPatch, SongRecord, SongStatus, StemsMode, Store};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Writes a valid 16-bit PCM stereo WAV file at 44.1 kHz of `duration_ms` ms.
fn write_test_wav(path: &Path, duration_ms: u32) {
    let sample_rate = 44_100u32;
    let channels = 2u16;
    let bits_per_sample = 16u16;
    let num_frames = (sample_rate as u64 * duration_ms as u64 / 1000).max(1) as usize;
    let data_bytes = (num_frames * channels as usize * (bits_per_sample as usize / 8)) as u32;
    let riff_size = 36 + data_bytes;

    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * channels as u32 * (bits_per_sample as u32 / 8);
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    let block_align = channels * (bits_per_sample / 8);
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..num_frames {
        let t = i as f32 / sample_rate as f32;
        let l = ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 12000.0) as i16;
        let r = ((2.0 * std::f32::consts::PI * 554.37 * t).sin() * 12000.0) as i16;
        buf.extend_from_slice(&l.to_le_bytes());
        buf.extend_from_slice(&r.to_le_bytes());
    }

    std::fs::write(path, buf).expect("write test wav");
}

struct TestSongFixture {
    folder: PathBuf,
    txt_path: PathBuf,
    audio_path: PathBuf,
}

fn create_song(
    root: &Path,
    store: &Store,
    id: &str,
    title: &str,
    added_at: i64,
    duration_ms: f64,
    own_vocals: bool,
) -> TestSongFixture {
    let folder = root.join(id);
    std::fs::create_dir_all(&folder).expect("create song folder");

    let audio_path = folder.join("song.wav");
    write_test_wav(&audio_path, 400);

    let txt_path = folder.join("notes.txt");
    let mut txt =
        format!("#TITLE:{title}\n#ARTIST:Test Artist\n#MP3:song.wav\n#BPM:120\n#GAP:1000\n");
    if own_vocals {
        write_test_wav(&folder.join("own_vocals.wav"), 400);
        write_test_wav(&folder.join("own_inst.wav"), 400);
        txt.push_str("#VOCALS:own_vocals.wav\n#INSTRUMENTAL:own_inst.wav\n");
    }
    txt.push_str(": 0 4 60 Hel-\n: 4 4 62 lo\nE\n");
    std::fs::write(&txt_path, txt.as_bytes()).expect("write song txt");

    let record = SongRecord {
        id: id.to_string(),
        notes_fingerprint: format!("fp-{id}"),
        meta_key: format!("test artist|{}||1", title.to_lowercase()),
        folder: folder.to_string_lossy().to_string(),
        txt_path: txt_path.to_string_lossy().to_string(),
        title: title.to_string(),
        artist: "Test Artist".to_string(),
        year: Some(2024),
        genre: Some("Pop".to_string()),
        language: Some("English".to_string()),
        edition: None,
        duration_ms,
        parts: 1,
        is_duet: false,
        has_video: false,
        has_golden: false,
        has_vocals_stem: own_vocals,
        preview_start_ms: None,
        cover_path: None,
        audio_path: audio_path.to_string_lossy().to_string(),
        video_path: None,
        txt_mtime: 100,
        added_at,
        broken_reason: None,
        status: SongStatus::Ok,
        missing_since: None,
        duplicate_of: None,
        creator: None,
        p1_name: None,
        p2_name: None,
        screen_color: None,
        sort_title: Some(title.to_lowercase()),
        sort_artist: Some("test artist".to_string()),
        stems_by: None,
        stems_skipped: false,
        stems_bytes: 0,
        stems_vocals_file: None,
        stems_instrumental_file: None,
    };

    store.insert_song(&record).expect("insert song");

    TestSongFixture {
        folder,
        txt_path,
        audio_path,
    }
}

fn mark_added_by_get_songs(store: &Store, song_id: &str, added_at: i64) {
    store
        .add_song_source("fake-source", &format!("res-{song_id}"), song_id, added_at)
        .expect("insert song_source");
}

fn build_fake_model_store(root: &Path) -> Arc<ModelStore> {
    let mut catalog = Catalog::embedded().expect("embedded catalog");
    catalog.models.push(ModelEntry::fake());
    let models_dir = root.join("models");
    std::fs::create_dir_all(models_dir.join("fake")).expect("create fake model dir");
    Arc::new(ModelStore::new(models_dir, catalog))
}

fn wait_until<F>(timeout: Duration, mut pred: F) -> bool
where
    F: FnMut() -> bool,
{
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    pred()
}

fn enable_fake_model(store: &Store, mode: StemsMode, live: bool) {
    store
        .set_stem_model_downloaded("fake", true, 1024)
        .expect("mark fake downloaded");
    store
        .set_stem_model_speed("fake", 2.0, "cpu")
        .expect("set fake speed");
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(Some("fake".to_string())),
            stems_mode: Some(mode),
            stems_live: Some(live),
            ..Default::default()
        })
        .expect("update settings");
}

#[test]
fn ac1_picked_and_new_holding_song_3_splits_it_first_and_writes_stems() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let mut songs = Vec::new();
    for i in 1..=5 {
        songs.push(create_song(
            temp.path(),
            &store,
            &format!("song-{i}"),
            &format!("Song {i}"),
            i * 100,
            180_000.0,
            false,
        ));
    }
    // Songs 3, 4, 5 are ordinary library songs. Songs 1 and 2 came from Get Songs; they are
    // marked after the model is chosen below, since only downloads after that count as new.

    // Configure PickedAndNew without an active model yet so we can enqueue hold("song-3")
    // deterministically before work starts.
    store
        .update_settings(&SettingsPatch {
            stems_mode: Some(StemsMode::PickedAndNew),
            stems_model: Some(None),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    let mut rx = service.subscribe();

    // Pause during Sing while enabling the model and holding song-3 so nothing starts before hold.
    service.set_sing_on_screen(true, None);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);
    service.notify_settings_changed();
    let added_at = encore_store::stems::now_unix_seconds();
    mark_added_by_get_songs(&store, "song-1", added_at);
    mark_added_by_get_songs(&store, "song-2", added_at);

    let held_state = service.hold("song-3");
    assert!(matches!(
        held_state,
        SongStemsState::Waiting {
            split_by_hand: false,
            ..
        }
    ));

    // Resume: song-3 (held) must split BEFORE song-2 and song-1 (Get Songs).
    service.set_sing_on_screen(false, None);

    assert!(
        wait_until(Duration::from_secs(10), || {
            let s1 = store.get_song("song-1").unwrap().unwrap();
            let s2 = store.get_song("song-2").unwrap().unwrap();
            let s3 = store.get_song("song-3").unwrap().unwrap();
            s1.stems_by.is_some() && s2.stems_by.is_some() && s3.stems_by.is_some()
        }),
        "expected song-3, song-2, and song-1 to finish splitting"
    );

    // Verify completion order from broadcast SongChanged(Ready) events.
    let mut ready_order = Vec::new();
    loop {
        // A long split sends more events than the channel keeps; skip past what was dropped.
        let ev = match rx.try_recv() {
            Ok(ev) => ev,
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => continue,
            Err(_) => break,
        };
        if let StemsEvent::SongChanged {
            song_id,
            state: SongStemsState::Ready,
        } = ev
        {
            if !ready_order.contains(&song_id) {
                ready_order.push(song_id);
            }
        }
    }
    assert_eq!(
        ready_order.first().map(String::as_str),
        Some("song-3"),
        "holding song-3 must split it first; got order: {ready_order:?}"
    );

    // Inspect song-3 folder, header lines, and store record.
    let s3 = &songs[2];
    let vocals_path = s3.folder.join("vocals.ogg");
    let inst_path = s3.folder.join("instrumental.ogg");
    assert!(vocals_path.is_file(), "vocals.ogg must exist");
    assert!(inst_path.is_file(), "instrumental.ogg must exist");
    assert_eq!(&std::fs::read(&vocals_path).unwrap()[..4], b"OggS");
    assert_eq!(&std::fs::read(&inst_path).unwrap()[..4], b"OggS");

    let writer = SongWriter::open(&s3.txt_path).unwrap();
    assert_eq!(writer.get_tag("VOCALS"), Some("vocals.ogg"));
    assert_eq!(writer.get_tag("INSTRUMENTAL"), Some("instrumental.ogg"));

    // Verify playback stem resolver finds the new guide vocal + instrumental pair.
    let (backing, vocals) = resolve_song_stems(
        s3.audio_path.to_string_lossy().to_string(),
        writer.get_tag("VOCALS"),
        writer.get_tag("INSTRUMENTAL"),
    );
    assert_eq!(Path::new(&backing), inst_path.as_path());
    assert_eq!(
        vocals.as_deref().map(Path::new),
        Some(vocals_path.as_path())
    );

    let rec3 = store.get_song("song-3").unwrap().unwrap();
    assert_eq!(rec3.stems_by.as_deref(), Some("fake"));
    assert!(rec3.has_vocals_stem);
    assert!(rec3.stems_bytes > 0);
    assert_eq!(service.song_state("song-3"), SongStemsState::Ready);

    // Songs 4 and 5 (neither held nor from Get Songs) remain unsplit in PickedAndNew mode.
    assert_eq!(store.get_song("song-4").unwrap().unwrap().stems_by, None);
    assert_eq!(store.get_song("song-5").unwrap().unwrap().stems_by, None);

    service.shutdown();
}

#[test]
fn ac2_mode_all_splits_all_five_and_never_touches_own_vocals_song() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let mut plain = Vec::new();
    for i in 1..=5 {
        plain.push(create_song(
            temp.path(),
            &store,
            &format!("plain-{i}"),
            &format!("Plain {i}"),
            i * 100,
            180_000.0,
            false,
        ));
    }
    let own = create_song(
        temp.path(),
        &store,
        "own-vocals",
        "Own Vocals Song",
        999,
        180_000.0,
        true,
    );

    let own_txt_before = std::fs::read(&own.txt_path).unwrap();
    let own_vocals_before = std::fs::read(own.folder.join("own_vocals.wav")).unwrap();
    let own_inst_before = std::fs::read(own.folder.join("own_inst.wav")).unwrap();

    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    assert!(
        wait_until(Duration::from_secs(15), || {
            (1..=5).all(|i| {
                store
                    .get_song(&format!("plain-{i}"))
                    .unwrap()
                    .unwrap()
                    .stems_by
                    .as_deref()
                    == Some("fake")
            })
        }),
        "all five plain songs must be split in mode All"
    );

    for f in &plain {
        assert!(f.folder.join("vocals.ogg").is_file());
        assert!(f.folder.join("instrumental.ogg").is_file());
        let w = SongWriter::open(&f.txt_path).unwrap();
        assert_eq!(w.get_tag("VOCALS"), Some("vocals.ogg"));
        assert_eq!(w.get_tag("INSTRUMENTAL"), Some("instrumental.ogg"));
    }

    // Own-vocals song must be untouched byte-for-byte.
    assert_eq!(std::fs::read(&own.txt_path).unwrap(), own_txt_before);
    assert_eq!(
        std::fs::read(own.folder.join("own_vocals.wav")).unwrap(),
        own_vocals_before
    );
    assert_eq!(
        std::fs::read(own.folder.join("own_inst.wav")).unwrap(),
        own_inst_before
    );
    assert!(!own.folder.join("vocals.ogg").exists());
    assert!(!own.folder.join("instrumental.ogg").exists());
    let own_rec = store.get_song("own-vocals").unwrap().unwrap();
    assert_eq!(own_rec.stems_by, None);
    assert!(own_rec.has_vocals_stem);
    assert_eq!(service.song_state("own-vocals"), SongStemsState::None);

    // Library counts: 5 generated + 1 own = 6 of 6.
    let status = service.status();
    assert_eq!(status.library.with_vocals, 6);
    assert_eq!(status.library.total, 6);
    assert_eq!(status.waiting_count, 0);

    service.shutdown();
}

#[test]
fn ac3_read_only_song_folder_is_skipped_and_marked_and_next_song_splits() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    // Newer added_at is picked first by next_songs_to_split(All).
    let ro_song = create_song(
        temp.path(),
        &store,
        "ro-song",
        "Read Only Song",
        200,
        180_000.0,
        false,
    );
    let ok_song = create_song(
        temp.path(),
        &store,
        "ok-song",
        "Writable Song",
        100,
        180_000.0,
        false,
    );

    // Make ro_song's folder read-only.
    let mut perms = std::fs::metadata(&ro_song.folder).unwrap().permissions();
    perms.set_readonly(true);
    std::fs::set_permissions(&ro_song.folder, perms).unwrap();

    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    let finished = wait_until(Duration::from_secs(10), || {
        let ro = store.get_song("ro-song").unwrap().unwrap();
        let ok = store.get_song("ok-song").unwrap().unwrap();
        ro.stems_skipped && ok.stems_by.as_deref() == Some("fake")
    });

    // Restore permissions before asserting so tempdir cleanup always succeeds.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&ro_song.folder, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    {
        let mut p = std::fs::metadata(&ro_song.folder).unwrap().permissions();
        p.set_readonly(false);
        let _ = std::fs::set_permissions(&ro_song.folder, p);
    }

    assert!(
        finished,
        "read-only song should be marked stems_skipped and next song should split"
    );

    let ro_rec = store.get_song("ro-song").unwrap().unwrap();
    assert!(ro_rec.stems_skipped);
    assert_eq!(ro_rec.stems_by, None);
    assert!(!ro_song.folder.join("vocals.ogg").exists());
    assert_eq!(service.song_state("ro-song"), SongStemsState::None);

    assert!(ok_song.folder.join("vocals.ogg").is_file());
    assert!(ok_song.folder.join("instrumental.ogg").is_file());
    assert_eq!(service.song_state("ok-song"), SongStemsState::Ready);

    service.shutdown();
}

#[test]
fn ac4_pauses_while_sing_on_screen_without_live_and_resumes_after() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    create_song(
        temp.path(),
        &store,
        "sing-pause-1",
        "Song One",
        100,
        180_000.0,
        false,
    );

    // Start with no model so we can mark Sing on screen before enabling splitting.
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(None),
            stems_mode: Some(StemsMode::All),
            stems_live: Some(false),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    service.set_sing_on_screen(true, Some("sing-pause-1".to_string()));
    enable_fake_model(&store, StemsMode::All, false);
    service.notify_settings_changed();

    let paused_status = service.status();
    assert_eq!(paused_status.paused, Some(PausedReason::Singing));
    assert!(paused_status.current.is_none());

    // Wait briefly and verify no job started during Sing.
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(
        store.get_song("sing-pause-1").unwrap().unwrap().stems_by,
        None,
        "no job may start while Sing is on screen with stems_live = false"
    );

    // End Sing: work must resume and finish splitting.
    service.set_sing_on_screen(false, None);
    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("sing-pause-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
        }),
        "work must resume when Sing ends"
    );
    assert_eq!(service.status().paused, None);

    service.shutdown();
}

#[test]
fn ac5_remove_generated_deletes_only_app_files_and_lines_and_switches_all_to_picked_and_new() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let app1 = create_song(temp.path(), &store, "app-1", "App 1", 100, 180_000.0, false);
    let app2 = create_song(temp.path(), &store, "app-2", "App 2", 200, 180_000.0, false);
    let own = create_song(temp.path(), &store, "own-1", "Own 1", 300, 180_000.0, true);

    let app1_txt_original = std::fs::read(&app1.txt_path).unwrap();
    let own_txt_original = std::fs::read(&own.txt_path).unwrap();
    let own_vocals_original = std::fs::read(own.folder.join("own_vocals.wav")).unwrap();
    let own_inst_original = std::fs::read(own.folder.join("own_inst.wav")).unwrap();

    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("app-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
                && store
                    .get_song("app-2")
                    .unwrap()
                    .unwrap()
                    .stems_by
                    .as_deref()
                    == Some("fake")
        }),
        "both app songs should be split first"
    );

    assert!(app1.folder.join("vocals.ogg").is_file());
    assert!(app2.folder.join("instrumental.ogg").is_file());

    let removed = service.remove_generated().expect("remove_generated");
    assert_eq!(removed.songs_removed, 2);
    assert!(removed.bytes_freed > 0);
    assert!(removed.mode_changed_to_picked_and_new);

    // Mode All must have switched to PickedAndNew so songs aren't immediately re-split.
    assert_eq!(
        store.get_settings().unwrap().stems_mode,
        StemsMode::PickedAndNew
    );

    // App-split songs: files and header lines gone, store cleared, original txt restored.
    for (fixture, id) in [(&app1, "app-1"), (&app2, "app-2")] {
        assert!(!fixture.folder.join("vocals.ogg").exists());
        assert!(!fixture.folder.join("instrumental.ogg").exists());
        let w = SongWriter::open(&fixture.txt_path).unwrap();
        assert!(!w.has_tag("VOCALS"));
        assert!(!w.has_tag("INSTRUMENTAL"));
        let rec = store.get_song(id).unwrap().unwrap();
        assert_eq!(rec.stems_by, None);
        assert!(!rec.has_vocals_stem);
        assert_eq!(rec.stems_bytes, 0);
    }
    assert_eq!(std::fs::read(&app1.txt_path).unwrap(), app1_txt_original);

    // Own-vocals song: completely untouched.
    assert_eq!(std::fs::read(&own.txt_path).unwrap(), own_txt_original);
    assert_eq!(
        std::fs::read(own.folder.join("own_vocals.wav")).unwrap(),
        own_vocals_original
    );
    assert_eq!(
        std::fs::read(own.folder.join("own_inst.wav")).unwrap(),
        own_inst_original
    );
    let own_rec = store.get_song("own-1").unwrap().unwrap();
    assert!(own_rec.has_vocals_stem);
    assert_eq!(own_rec.stems_by, None);

    service.shutdown();
}

/// A song with its own `#INSTRUMENTAL` and no `#VOCALS`: it still needs a guide vocal.
#[test]
fn full_split_of_song_with_own_instrumental_keeps_that_instrumental() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let song = create_song(
        temp.path(),
        &store,
        "inst-1",
        "Inst 1",
        100,
        180_000.0,
        false,
    );
    let own_inst_path = song.folder.join("own_inst.wav");
    write_test_wav(&own_inst_path, 400);
    let own_inst_bytes = std::fs::read(&own_inst_path).unwrap();
    let mut txt = std::fs::read_to_string(&song.txt_path).unwrap();
    txt.insert_str(txt.find(": 0 4").unwrap(), "#INSTRUMENTAL:own_inst.wav\n");
    std::fs::write(&song.txt_path, txt.as_bytes()).unwrap();
    let own_inst_line = "#INSTRUMENTAL:own_inst.wav".to_string();

    enable_fake_model(&store, StemsMode::All, false);
    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("inst-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
        }),
        "the song with its own instrumental should be split"
    );

    let rec = store.get_song("inst-1").unwrap().unwrap();
    assert_eq!(rec.stems_vocals_file.as_deref(), Some("vocals.ogg"));
    assert_eq!(rec.stems_instrumental_file, None);
    assert!(song.folder.join("vocals.ogg").is_file());
    assert!(!song.folder.join("instrumental.ogg").exists());
    assert_eq!(std::fs::read(&own_inst_path).unwrap(), own_inst_bytes);
    let txt_after = std::fs::read_to_string(&song.txt_path).unwrap();
    assert!(txt_after.lines().any(|l| l == own_inst_line));
    assert!(txt_after.lines().any(|l| l == "#VOCALS:vocals.ogg"));

    // Removing the generated stems keeps the song's own instrumental too.
    let removed = service.remove_generated().expect("remove_generated");
    assert_eq!(removed.songs_removed, 1);
    assert_eq!(std::fs::read(&own_inst_path).unwrap(), own_inst_bytes);
    let txt_removed = std::fs::read_to_string(&song.txt_path).unwrap();
    assert!(txt_removed.lines().any(|l| l == own_inst_line));
    assert!(!txt_removed.lines().any(|l| l.starts_with("#VOCALS:")));

    service.shutdown();
}

#[test]
fn ac6_ready_in_s_for_180s_song_at_speed_0_5_and_2_0_matches_doc_37() {
    // Pure formula checks for a 180 s song:
    // Without Split while singing (live = false): until the song is completely done.
    assert_eq!(
        estimate_ready_in_s(180.0, 0.0, 0.5, false, FIRST_WINDOW_S),
        360
    );
    assert_eq!(
        estimate_ready_in_s(180.0, 0.0, 2.0, false, FIRST_WINDOW_S),
        90
    );
    assert_eq!(
        estimate_ready_in_s(180.0, 90.0, 0.5, false, FIRST_WINDOW_S),
        180
    );

    // With Split while singing (live = true):
    // - speed = 0.5 (< 1.1): done >= 180 * (1 - 0.5) + 10% of 180 = 90 + 18 = 108 s -> 108 / 0.5 = 216 s.
    assert_eq!(target_done_s(180.0, 0.5, true, FIRST_WINDOW_S), 108.0);
    assert_eq!(
        estimate_ready_in_s(180.0, 0.0, 0.5, true, FIRST_WINDOW_S),
        216
    );
    assert_eq!(
        estimate_ready_in_s(180.0, 54.0, 0.5, true, FIRST_WINDOW_S),
        108
    );
    assert_eq!(
        estimate_ready_in_s(180.0, 108.0, 0.5, true, FIRST_WINDOW_S),
        0
    );

    // - speed = 2.0 (>= 1.1): first window (8 s) -> 8 / 2.0 = 4 s.
    assert_eq!(
        target_done_s(180.0, 2.0, true, FIRST_WINDOW_S),
        FIRST_WINDOW_S
    );
    assert_eq!(
        estimate_ready_in_s(180.0, 0.0, 2.0, true, FIRST_WINDOW_S),
        4
    );
    assert_eq!(
        estimate_ready_in_s(180.0, FIRST_WINDOW_S, 2.0, true, FIRST_WINDOW_S),
        0
    );

    // Also verify end-to-end via StemsService::song_state (paused on battery so it stays queued).
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(true));
    create_song(
        temp.path(),
        &store,
        "s180",
        "Three Minute Song",
        100,
        180_000.0,
        false,
    );

    store.set_stem_model_downloaded("fake", true, 1024).unwrap();
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(Some("fake".to_string())),
            stems_mode: Some(StemsMode::All),
            stems_pause_on_battery: Some(true),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    // Speed 0.5, live = false -> 360 s
    store.set_stem_model_speed("fake", 0.5, "cpu").unwrap();
    store
        .update_settings(&SettingsPatch {
            stems_live: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.song_state("s180"),
        SongStemsState::Waiting {
            ready_in_s: 360,
            split_by_hand: false
        }
    );

    // Speed 0.5, live = true -> 216 s
    store
        .update_settings(&SettingsPatch {
            stems_live: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.song_state("s180"),
        SongStemsState::Waiting {
            ready_in_s: 216,
            split_by_hand: false
        }
    );

    // Speed 2.0, live = false -> 90 s
    store.set_stem_model_speed("fake", 2.0, "cpu").unwrap();
    store
        .update_settings(&SettingsPatch {
            stems_live: Some(false),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.song_state("s180"),
        SongStemsState::Waiting {
            ready_in_s: 90,
            split_by_hand: false
        }
    );

    // Speed 2.0, live = true -> 4 s; a song that hasn't started waits at
    // least as long as a job takes to its first separated audio (10 s until measured).
    assert_eq!(
        queue::estimate_ready_in_s(180.0, 0.0, 2.0, true, queue::FIRST_WINDOW_S),
        4
    );
    store
        .update_settings(&SettingsPatch {
            stems_live: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.song_state("s180"),
        SongStemsState::Waiting {
            ready_in_s: 10,
            split_by_hand: false
        }
    );

    service.shutdown();
}

#[test]
fn battery_pause_stops_work_until_plugged_in() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(true));

    create_song(
        temp.path(),
        &store,
        "bat-1",
        "Battery Song",
        100,
        180_000.0,
        false,
    );
    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );

    assert_eq!(service.status().paused, Some(PausedReason::Battery));
    assert!(service.status().power.has_battery);
    assert!(service.status().power.on_battery);

    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(store.get_song("bat-1").unwrap().unwrap().stems_by, None);

    // Plug in the laptop and poll power -> work starts and finishes.
    power.set_on_battery(false);
    let sampled = service.poll_power_now();
    assert!(!sampled.on_battery);

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("bat-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
        }),
        "work must resume once laptop is plugged in"
    );
    assert_eq!(service.status().paused, None);

    service.shutdown();
}

#[test]
fn mode_off_splits_only_held_songs_and_picks_free_numbered_filename_when_taken() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let s1 = create_song(temp.path(), &store, "off-1", "Off 1", 100, 180_000.0, false);
    let _s2 = create_song(temp.path(), &store, "off-2", "Off 2", 200, 180_000.0, false);

    // Pre-existing unrelated vocals.ogg in s1's folder (not referenced in #VOCALS).
    let existing_vocals = s1.folder.join("vocals.ogg");
    std::fs::write(&existing_vocals, b"unrelated-existing-file").unwrap();

    enable_fake_model(&store, StemsMode::Off, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    assert_eq!(service.song_state("off-1"), SongStemsState::NotQueued);
    assert_eq!(service.song_state("off-2"), SongStemsState::NotQueued);

    std::thread::sleep(Duration::from_millis(150));
    assert_eq!(store.get_song("off-1").unwrap().unwrap().stems_by, None);
    assert_eq!(store.get_song("off-2").unwrap().unwrap().stems_by, None);

    // Hold off-1 (Split vocals by hand): only off-1 splits, using vocals-2.ogg.
    let state = service.hold("off-1");
    assert!(matches!(
        state,
        SongStemsState::Waiting {
            split_by_hand: true,
            ..
        } | SongStemsState::Ready
    ));

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("off-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
        }),
        "held song must split in Off mode"
    );

    // Existing vocals.ogg must be untouched; new vocals written as vocals-2.ogg.
    assert_eq!(
        std::fs::read(&existing_vocals).unwrap(),
        b"unrelated-existing-file"
    );
    assert!(s1.folder.join("vocals-2.ogg").is_file());
    assert!(s1.folder.join("instrumental.ogg").is_file());

    let writer = SongWriter::open(&s1.txt_path).unwrap();
    assert_eq!(writer.get_tag("VOCALS"), Some("vocals-2.ogg"));
    assert_eq!(writer.get_tag("INSTRUMENTAL"), Some("instrumental.ogg"));

    // off-2 must remain untouched in Off mode.
    assert_eq!(store.get_song("off-2").unwrap().unwrap().stems_by, None);

    service.shutdown();
}

#[test]
fn resplit_queues_behind_unsplit_songs_and_keeps_old_stems_until_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    let old_song = create_song(
        temp.path(),
        &store,
        "old-1",
        "Old Split",
        100,
        180_000.0,
        false,
    );
    let fresh_song = create_song(
        temp.path(),
        &store,
        "fresh-1",
        "Fresh Song",
        200,
        180_000.0,
        false,
    );

    // Simulate old-1 already split by an older model.
    std::fs::write(old_song.folder.join("vocals.ogg"), b"old-model-vocals").unwrap();
    std::fs::write(old_song.folder.join("instrumental.ogg"), b"old-model-inst").unwrap();
    {
        let mut w = SongWriter::open(&old_song.txt_path).unwrap();
        w.set_tag("VOCALS", "vocals.ogg");
        w.set_tag("INSTRUMENTAL", "instrumental.ogg");
        w.write().unwrap();
    }
    store
        .set_song_stems(
            "old-1",
            "scnet-base",
            30,
            "vocals.ogg",
            Some("instrumental.ogg"),
        )
        .unwrap();

    // Pause during Sing while queuing both fresh-1 (via All) and old-1 (via resplit).
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(None),
            stems_mode: Some(StemsMode::All),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    let mut rx = service.subscribe();

    service.set_sing_on_screen(true, None);
    enable_fake_model(&store, StemsMode::All, false);
    service.notify_settings_changed();

    let queued = service.resplit();
    assert_eq!(queued, 1);

    // Before resplit runs, old stems stay intact and song_state is still Ready!
    assert_eq!(
        std::fs::read(old_song.folder.join("vocals.ogg")).unwrap(),
        b"old-model-vocals"
    );
    assert_eq!(service.song_state("old-1"), SongStemsState::Ready);

    // Resume: fresh-1 must split BEFORE old-1, then old-1 gets replaced with fake's Ogg stems.
    service.set_sing_on_screen(false, None);

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("fresh-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
                && store
                    .get_song("old-1")
                    .unwrap()
                    .unwrap()
                    .stems_by
                    .as_deref()
                    == Some("fake")
        }),
        "both fresh-1 and resplit old-1 must complete"
    );

    // Check order via QueueChanged current.song_id transitions.
    let mut started_order = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        if let StemsEvent::QueueChanged(status) = ev {
            if let Some(cur) = status.current {
                if started_order.last() != Some(&cur.song_id) {
                    started_order.push(cur.song_id);
                }
            }
        }
    }
    assert_eq!(
        started_order,
        vec!["fresh-1".to_string(), "old-1".to_string()],
        "resplit must run strictly behind unsplit songs"
    );

    // Old stems were replaced in place with valid Ogg Vorbis files.
    assert_eq!(
        &std::fs::read(old_song.folder.join("vocals.ogg")).unwrap()[..4],
        b"OggS"
    );
    assert_eq!(
        &std::fs::read(old_song.folder.join("instrumental.ogg")).unwrap()[..4],
        b"OggS"
    );
    assert!(!old_song.folder.join("vocals-2.ogg").exists());
    assert!(fresh_song.folder.join("vocals.ogg").is_file());

    service.shutdown();
}

#[test]
fn no_model_pauses_queue_and_returns_none_for_every_song() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    create_song(
        temp.path(),
        &store,
        "nm-1",
        "No Model Song",
        100,
        180_000.0,
        false,
    );
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(None),
            stems_mode: Some(StemsMode::All),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    let status = service.status();
    assert_eq!(status.paused, Some(PausedReason::NoModel));
    assert_eq!(status.waiting_count, 0);
    assert_eq!(status.time_left_s, 0);
    assert_eq!(service.song_state("nm-1"), SongStemsState::None);
    assert_eq!(service.hold("nm-1"), SongStemsState::None);

    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(store.get_song("nm-1").unwrap().unwrap().stems_by, None);

    service.shutdown();
}

#[test]
fn status_reports_waiting_count_time_left_and_runs_on_battery_when_pause_disabled() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(true));

    create_song(temp.path(), &store, "w-1", "W1", 100, 180_000.0, false);
    create_song(temp.path(), &store, "w-2", "W2", 200, 120_000.0, false);

    enable_fake_model(&store, StemsMode::All, false);
    // speed is 2.0 -> 300 s of audio takes 150 s wall time.
    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);

    let st = service.status();
    assert_eq!(st.paused, Some(PausedReason::Battery));
    assert_eq!(st.waiting_count, 2);
    assert_eq!(st.time_left_s, 150);
    assert_eq!(st.library.with_vocals, 0);
    assert_eq!(st.library.total, 2);

    // Disable pause-on-battery -> work runs even while discharging.
    store
        .update_settings(&SettingsPatch {
            stems_pause_on_battery: Some(false),
            ..Default::default()
        })
        .unwrap();
    service.notify_settings_changed();

    assert!(
        wait_until(Duration::from_secs(10), || {
            store.get_song("w-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
                && store.get_song("w-2").unwrap().unwrap().stems_by.as_deref() == Some("fake")
        }),
        "disabling pause_on_battery must allow splitting on battery"
    );

    let done_status = service.status();
    assert_eq!(done_status.paused, None);
    assert_eq!(done_status.waiting_count, 0);
    assert_eq!(done_status.time_left_s, 0);
    assert_eq!(done_status.library.with_vocals, 2);
    assert_eq!(done_status.library.total, 2);

    service.shutdown();
}

#[test]
fn sing_on_screen_with_stems_live_prioritizes_sung_song() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());

    create_song(
        temp.path(),
        &store,
        "live-1",
        "Live 1",
        100,
        180_000.0,
        false,
    );
    create_song(
        temp.path(),
        &store,
        "live-2",
        "Live 2",
        300,
        180_000.0,
        false,
    );

    // Start paused on battery so we can set Sing on screen with stems_live = true first.
    let power = Arc::new(MockPowerMonitor::laptop(true));
    enable_fake_model(&store, StemsMode::All, true);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );
    let mut rx = service.subscribe();

    // Mark live-1 (older than live-2) as the song being sung.
    service.set_sing_on_screen(true, Some("live-1".to_string()));
    // Plug in: live-1 must split BEFORE live-2 despite live-2 being newer!
    power.set_on_battery(false);
    service.poll_power_now();

    assert!(
        wait_until(Duration::from_secs(10), || {
            store
                .get_song("live-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
                && store
                    .get_song("live-2")
                    .unwrap()
                    .unwrap()
                    .stems_by
                    .as_deref()
                    == Some("fake")
        }),
        "both songs must split when stems_live = true during Sing"
    );

    let mut started_order = Vec::new();
    while let Ok(ev) = rx.try_recv() {
        if let StemsEvent::QueueChanged(status) = ev {
            if let Some(cur) = status.current {
                if started_order.last() != Some(&cur.song_id) {
                    started_order.push(cur.song_id);
                }
            }
        }
    }
    assert_eq!(
        started_order,
        vec!["live-1".to_string(), "live-2".to_string()],
        "with stems_live = true, the song being sung must split first"
    );

    service.shutdown();
}

#[test]
fn test_live_stems_registered_and_ready_during_sing() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());

    // Long enough that the split is still running when a busy machine looks for it.
    create_long_song(temp.path(), &store, "live-song-1", 180_000);
    let power = Arc::new(MockPowerMonitor::laptop(false));
    enable_fake_model(&store, StemsMode::PickedAndNew, true);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );

    service.hold("live-song-1");

    // Wait until splitting starts and live stems are registered
    assert!(
        wait_until(Duration::from_secs(5), || {
            service.get_live_stems("live-song-1").is_some()
        }),
        "live stems session must be registered in LiveStemsRegistry"
    );

    let live = service.get_live_stems("live-song-1").expect("live stems");
    assert_eq!(
        live.instrumental.samples.read().len(),
        live.total_frames * 2,
        "live buffers cover the whole song from the start"
    );

    // Wait until finished
    assert!(
        wait_until(Duration::from_secs(90), || {
            store
                .get_song("live-song-1")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake")
        }),
        "song must finish splitting and save stems"
    );

    let folder = temp.path().join("live-song-1");
    assert!(folder.join("vocals.ogg").is_file());
    assert!(folder.join("instrumental.ogg").is_file());

    service.shutdown();
}

/// Writes a stereo WAV of `duration_ms` and returns nothing; used for a song long enough that its
/// split is still running when the test needs it to be.
fn create_long_song(root: &Path, store: &Store, id: &str, duration_ms: u32) {
    let fixture = create_song(root, store, id, "Long Song", 100, duration_ms as f64, false);
    write_test_wav(&fixture.audio_path, duration_ms);
}

/// Prioritization: a job running for song B does not keep song A (held
/// on Get Ready) waiting. B is stopped, A splits first, and B splits afterwards from the start.
#[test]
fn hold_preempts_a_running_job_for_another_song_and_resumes_it_after() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    // B is long enough that its split is still running when A is held.
    create_long_song(temp.path(), &store, "song-b", 180_000);
    create_song(temp.path(), &store, "song-a", "Song A", 200, 400.0, false);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    let mut rx = service.subscribe();

    assert!(matches!(
        service.hold("song-b"),
        SongStemsState::Waiting { .. }
    ));
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "song-b" && c.progress > 0.0)
        }),
        "song-b must be splitting before song-a is held"
    );
    assert!(
        store
            .get_song("song-b")
            .unwrap()
            .unwrap()
            .stems_by
            .is_none(),
        "song-b must still be running when song-a is held"
    );

    // The wait shown on Get Ready must not include what was left of song-b, which is stopped.
    match service.hold("song-a") {
        SongStemsState::Waiting { ready_in_s, .. } => assert!(
            ready_in_s <= 5,
            "song-a's wait must not include the stopped song-b, got {ready_in_s} s"
        ),
        SongStemsState::Ready => {}
        other => panic!("unexpected state for song-a: {other:?}"),
    }

    assert!(
        wait_until(Duration::from_secs(90), || {
            ["song-a", "song-b"]
                .iter()
                .all(|id| store.get_song(id).unwrap().unwrap().stems_by.is_some())
        }),
        "both songs must finish splitting"
    );

    let mut ready_order = Vec::new();
    loop {
        // A long split sends more events than the channel keeps; skip past what was dropped.
        let ev = match rx.try_recv() {
            Ok(ev) => ev,
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => continue,
            Err(_) => break,
        };
        if let StemsEvent::SongChanged {
            song_id,
            state: SongStemsState::Ready,
        } = ev
        {
            if !ready_order.contains(&song_id) {
                ready_order.push(song_id);
            }
        }
    }
    // Both finished (checked through the store above). Under load the channel can drop events, so
    // check only the order of the ones that arrived: song-a must be first.
    assert_eq!(
        ready_order.first().map(String::as_str),
        Some("song-a"),
        "song-a (on Get Ready) must finish before the preempted song-b: {ready_order:?}"
    );
    service.shutdown();
}

/// A new song (Get Songs) already splits in the background when Get Ready opens on it. With Split
/// while singing, that split restarts as a live one: the wait is the live one (not the whole song),
/// playback can use it before it finishes, and the song isn't split a second time afterwards.
#[test]
fn get_ready_on_a_new_song_splitting_in_the_background_restarts_it_as_live() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());

    create_long_song(temp.path(), &store, "new", 180_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, true);
    let audio_path = store.get_song("new").unwrap().unwrap().audio_path;

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.enqueue_new_song("new");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "new" && c.progress > 0.0)
        }),
        "the new song must be splitting in the background before Get Ready opens"
    );
    assert!(
        !service.live_ready_for_path(&audio_path),
        "a background split isn't one playback can use"
    );

    // 180 s at the fake model's 2x is 90 s for the whole song; the live wait is its first window.
    match service.hold("new") {
        SongStemsState::Waiting { ready_in_s, .. } => assert!(
            ready_in_s < 60,
            "the wait must be the live one, not the whole song's, got {ready_in_s} s"
        ),
        SongStemsState::Ready => {}
        other => panic!("unexpected state on Get Ready: {other:?}"),
    }

    assert!(
        wait_until(Duration::from_secs(60), || service
            .live_ready_for_path(&audio_path)),
        "the restarted split must become a live split playback can use"
    );
    assert!(
        store.get_song("new").unwrap().unwrap().stems_by.is_none(),
        "the live split must be usable before the whole song is split"
    );

    assert!(
        wait_until(Duration::from_secs(120), || store
            .get_song("new")
            .unwrap()
            .unwrap()
            .stems_by
            .is_some()),
        "the song must finish splitting"
    );
    // Not split again from the new-songs queue.
    std::thread::sleep(Duration::from_millis(500));
    assert!(
        service.status().current.is_none_or(|c| c.song_id != "new"),
        "the song must not be split a second time"
    );
    service.shutdown();
}

/// A song whose first sung line starts at beat 100 (12.5 s at 120 BPM), so its intro is over 10 s
/// and the timeline has a landing point. The audio is `duration_ms` long.
fn create_intro_song(root: &Path, store: &Store, id: &str, duration_ms: u32) -> TestSongFixture {
    let fixture = create_song(
        root,
        store,
        id,
        "Intro Song",
        100,
        duration_ms as f64,
        false,
    );
    write_test_wav(&fixture.audio_path, duration_ms);
    let txt = "#TITLE:Intro Song\n#ARTIST:Test Artist\n#MP3:song.wav\n#BPM:120\n#GAP:0\n\
               : 100 8 60 La-\n: 108 8 62 la\n- 120\n: 200 8 60 La-\n: 208 8 62 la\nE\n";
    std::fs::write(&fixture.txt_path, txt).expect("write intro song txt");
    fixture
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn live_split_starts_at_the_first_sung_line_and_writes_the_whole_song() {
    use encore_core::{compute_timeline, GapKind};

    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let fixture = create_intro_song(temp.path(), &store, "intro-song", 40_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, true);

    // The landing point the timeline gives this song: the live split must start there.
    let (song, _) = encore_core::ultrastar::import(&fixture.txt_path).unwrap();
    let landing_ms = compute_timeline(&song)
        .gaps
        .iter()
        .find(|gap| gap.kind == GapKind::Intro)
        .and_then(|gap| gap.landing_ms)
        .expect("an intro gap with a landing point");
    let expected = (landing_ms / 1000.0 * 44_100.0).round() as usize;
    let total = 40 * 44_100;
    assert!(
        expected > 0 && expected < total,
        "landing at {landing_ms} ms is inside the song"
    );
    assert_eq!(
        queue::live_start_frame_for("intro-song", &fixture.txt_path, total),
        expected,
        "the live split starts at the timeline's landing point"
    );

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    service.hold("intro-song");
    assert!(
        wait_until(Duration::from_secs(10), || {
            service.get_live_stems("intro-song").is_some()
        }),
        "live stems must be registered while the song is split"
    );
    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("intro-song")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "the song must finish splitting"
    );

    // Every frame of the written files comes from the separator, including the intro.
    let vocals =
        encore_stems::separate::decode_stereo_44k(&fixture.folder.join("vocals.ogg")).unwrap();
    let instrumental =
        encore_stems::separate::decode_stereo_44k(&fixture.folder.join("instrumental.ogg"))
            .unwrap();
    let tolerance = 44_100 / 2;
    assert!(
        vocals[0].len().abs_diff(total) < tolerance,
        "vocals cover the song: {} of {total} frames",
        vocals[0].len()
    );
    assert!(instrumental[0].len().abs_diff(total) < tolerance);
    let intro = &instrumental[0][..expected / 2];
    assert!(
        rms(intro) > 0.05,
        "the intro is split too (fake model: instrumental = 0.5 * mix), rms {}",
        rms(intro)
    );
    let last = &instrumental[0][total - 5 * 44_100..total - 44_100];
    assert!(
        rms(last) > 0.05,
        "the end of the song is split, rms {}",
        rms(last)
    );

    assert_eq!(
        service.live_session_opens(),
        1,
        "one model session for the whole job"
    );
    service.shutdown();
}

#[test]
fn live_start_is_zero_for_a_song_without_a_long_intro() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let fixture = create_song(
        temp.path(),
        &store,
        "no-intro",
        "No Intro",
        100,
        400.0,
        false,
    );
    assert_eq!(
        queue::live_start_frame_for("no-intro", &fixture.txt_path, 400 * 44),
        0
    );
}

#[test]
fn live_segments_follow_the_playhead_with_a_lead_and_restart_on_a_seek() {
    use encore_audio::{CoverageMap, COVERAGE_BLOCK_FRAMES};

    let sr = 44_100usize;
    let total = 300 * sr;
    let cov = CoverageMap::new(total);

    // Not playing yet: the split starts at the intro's landing point (12.5 s).
    let landing = 551_250usize;
    let (start, _) =
        queue::next_live_segment(&cov, landing, false, false).expect("a segment to split");
    assert_eq!(
        start % COVERAGE_BLOCK_FRAMES,
        0,
        "segments start on a coverage block"
    );
    assert!(start <= landing && landing - start < COVERAGE_BLOCK_FRAMES);

    // A seek to 150 s with the playhead uncovered: the segment starts 12 s ahead, at 162 s
    // (rounded down to its coverage block, 93 ms at most).
    let seek = 150 * sr;
    let (seek_start, seek_end) =
        queue::next_live_segment(&cov, seek, true, false).expect("a segment");
    let lead = 162 * sr;
    assert_eq!(seek_start % COVERAGE_BLOCK_FRAMES, 0);
    assert!(
        seek_start <= lead && lead - seek_start < COVERAGE_BLOCK_FRAMES,
        "lead start {seek_start}"
    );
    assert!(seek_end > seek_start);

    // Normal playback approaching the segment (playhead 158 s, not yet covered there): no restart.
    assert!(!queue::playhead_left_segment(
        158 * sr,
        seek,
        seek_start,
        seek_end,
        false
    ));
    // The playhead inside the segment, on frames already written: no restart.
    assert!(!queue::playhead_left_segment(
        170 * sr,
        seek,
        seek_start,
        seek_end,
        true
    ));

    // The playhead overtakes the segment start before its frames are written: restart 12 s
    // ahead of the playhead.
    let overtaken = seek_start + sr;
    assert!(queue::playhead_left_segment(
        overtaken, seek, seek_start, seek_end, false
    ));
    let (re_start, _) = queue::next_live_segment(&cov, overtaken, true, false).expect("a restart");
    let re_lead = overtaken + 12 * sr;
    assert!(
        re_start.abs_diff(re_lead) < COVERAGE_BLOCK_FRAMES,
        "restart 12 s ahead: {re_start}"
    );

    // A seek back before the segment's span restarts it. A playhead past its end does too.
    assert!(queue::playhead_left_segment(
        44_100, seek, seek_start, seek_end, false
    ));
    assert!(queue::playhead_left_segment(
        200 * sr,
        seek,
        seek_start,
        seek_end,
        true
    ));

    // Once the playhead is covered, the normal rule applies: continue from the first uncovered
    // block after it.
    let connected = CoverageMap::new(total);
    connected.mark_range(seek_start, seek_end);
    let (next, _) =
        queue::next_live_segment(&connected, 170 * sr, true, false).expect("the next segment");
    assert!(
        next.abs_diff(seek_end / COVERAGE_BLOCK_FRAMES * COVERAGE_BLOCK_FRAMES)
            < COVERAGE_BLOCK_FRAMES
    );

    // Everything from the seek on covered: the fill starts from the beginning of the song.
    let tail = CoverageMap::new(total);
    tail.mark_range(seek_start, total);
    let (fill, _) = queue::next_live_segment(&tail, seek, true, false).expect("the intro is left");
    assert_eq!(
        fill, 0,
        "after the main part, the intro is filled from the start"
    );

    tail.mark_range(0, total);
    assert!(
        queue::next_live_segment(&tail, seek, true, false).is_none(),
        "nothing left once covered"
    );

    // A seek that waits for the split (playback is held at the playhead): the segment starts at the
    // playhead's own block, not 12 s ahead, so the wait point gets covered first.
    let (wait_start, _) = queue::next_live_segment(&cov, seek, true, true).expect("a segment");
    assert!(
        wait_start <= seek && seek - wait_start < COVERAGE_BLOCK_FRAMES,
        "starts at the playhead: {wait_start}"
    );
}

/// Two fake models (`fake` and `fake-b`), both downloaded and tested, for model-change tests.
fn build_two_fake_models(root: &Path) -> Arc<ModelStore> {
    let mut catalog = Catalog::embedded().expect("embedded catalog");
    catalog.models.push(ModelEntry::fake());
    let mut other = ModelEntry::fake();
    other.id = "fake-b".to_string();
    other.name = "Fake B".to_string();
    catalog.models.push(other);
    let models_dir = root.join("models");
    std::fs::create_dir_all(models_dir.join("fake")).expect("create fake model dir");
    std::fs::create_dir_all(models_dir.join("fake-b")).expect("create fake-b model dir");
    Arc::new(ModelStore::new(models_dir, catalog))
}

/// Waits until the job for `id` is splitting with some progress, runs `pause` (which must stop
/// it), and returns the covered seconds of the partial work kept for resume.
fn split_until_paused(
    service: &StemsService,
    id: &str,
    duration_s: f64,
    pause: impl FnOnce(&StemsService),
) -> f64 {
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == id && c.progress > 0.2)
        }),
        "{id} must be splitting, past 20 %, before the pause"
    );
    pause(service);
    assert!(
        wait_until(Duration::from_secs(20), || service
            .status()
            .current
            .is_none()),
        "the paused job must stop"
    );
    let covered_s = service
        .resume_covered_s(id)
        .expect("the partial work must be kept for resume");
    assert!(
        covered_s > 0.0 && covered_s < duration_s,
        "part of the song is covered when paused: {covered_s} of {duration_s} s"
    );
    covered_s
}

/// Runs `resume`, then checks the resumed job starts from the covered part (its first progress is
/// at least the covered share) and that the written files cover the whole song.
fn resume_and_check(
    service: &StemsService,
    store: &Store,
    root: &Path,
    id: &str,
    duration_s: f64,
    covered_s: f64,
    resume: impl FnOnce(&StemsService),
) {
    resume(service);
    let mut first_progress = None;
    assert!(
        wait_until(Duration::from_secs(30), || {
            match service.status().current {
                Some(c) if c.song_id == id && c.progress > 0.0 => {
                    first_progress = Some(c.progress);
                    true
                }
                _ => false,
            }
        }),
        "the resumed job must report progress"
    );
    let first = first_progress.unwrap() as f64;
    let covered_share = 0.95 * covered_s / duration_s;
    assert!(
        first >= covered_share - 1e-3,
        "the resumed split starts at {first:.4}, below the covered share {covered_share:.4}: it restarted"
    );

    assert!(
        wait_until(Duration::from_secs(120), || {
            store.get_song(id).unwrap().unwrap().stems_by.is_some()
        }),
        "the resumed split must finish"
    );
    let folder = root.join(id);
    let total = (duration_s * 44_100.0).round() as usize;
    let vocals = encore_stems::separate::decode_stereo_44k(&folder.join("vocals.ogg")).unwrap();
    let instrumental =
        encore_stems::separate::decode_stereo_44k(&folder.join("instrumental.ogg")).unwrap();
    let tolerance = 44_100 / 2;
    assert!(
        vocals[0].len().abs_diff(total) < tolerance,
        "vocals cover the song: {}",
        vocals[0].len()
    );
    assert!(instrumental[0].len().abs_diff(total) < tolerance);
    let last = &instrumental[0][total - 5 * 44_100..total - 44_100];
    assert!(
        rms(last) > 0.05,
        "the end of the song is split after the resume, rms {}",
        rms(last)
    );
}

/// On battery with Pause on battery, the song opened on Get Ready still splits: it is about to be
/// sung. Every other split waits for the cable, and once Sing ends the pause applies again.
#[test]
fn battery_pause_lets_the_get_ready_song_split() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(true));
    create_long_song(temp.path(), &store, "picked", 20_000);
    create_long_song(temp.path(), &store, "other", 180_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, true);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );
    service.enqueue_new_song("other");
    assert_eq!(service.status().paused, Some(PausedReason::Battery));

    assert!(matches!(
        service.hold("picked"),
        SongStemsState::Waiting { .. }
    ));
    assert!(
        wait_until(Duration::from_secs(30), || store
            .get_song("picked")
            .unwrap()
            .unwrap()
            .stems_by
            .is_some()),
        "the Get Ready song must split on battery"
    );
    // The rest waits for the cable.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(service.status().paused, Some(PausedReason::Battery));
    assert!(store.get_song("other").unwrap().unwrap().stems_by.is_none());
    assert!(service.status().current.is_none());

    // Sung and left: a split of that song no longer runs on battery.
    service.hold("other");
    assert!(
        wait_until(Duration::from_secs(20), || service
            .status()
            .current
            .is_some_and(|c| c.song_id == "other")),
        "the next Get Ready song splits on battery too"
    );
    service.set_sing_on_screen(true, Some("other".to_string()));
    service.set_sing_on_screen(false, None);
    assert!(
        wait_until(Duration::from_secs(20), || service
            .status()
            .current
            .is_none()),
        "after Sing, the battery pause stops the split"
    );
    assert_eq!(service.status().paused, Some(PausedReason::Battery));
    service.shutdown();
}

#[test]
fn battery_pause_resumes_the_split_from_the_covered_part() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(false));
    create_long_song(temp.path(), &store, "resume-battery", 180_000);
    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );
    let covered_s = split_until_paused(&service, "resume-battery", 180.0, |s| {
        power.set_on_battery(true);
        s.poll_power_now();
    });
    assert_eq!(service.status().paused, Some(PausedReason::Battery));

    resume_and_check(
        &service,
        &store,
        temp.path(),
        "resume-battery",
        180.0,
        covered_s,
        |s| {
            power.set_on_battery(false);
            s.poll_power_now();
        },
    );
    service.shutdown();
}

#[test]
fn sing_pause_resumes_the_split_from_the_covered_part() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "resume-sing", 180_000);
    enable_fake_model(&store, StemsMode::All, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    let covered_s = split_until_paused(&service, "resume-sing", 180.0, |s| {
        s.set_sing_on_screen(true, Some("resume-sing".to_string()));
    });
    assert_eq!(service.status().paused, Some(PausedReason::Singing));

    resume_and_check(
        &service,
        &store,
        temp.path(),
        "resume-sing",
        180.0,
        covered_s,
        |s| {
            s.set_sing_on_screen(false, None);
        },
    );
    service.shutdown();
}

#[test]
fn a_split_paused_for_another_model_starts_from_zero() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_two_fake_models(temp.path());
    create_long_song(temp.path(), &store, "resume-model", 180_000);
    enable_fake_model(&store, StemsMode::All, false);
    store
        .set_stem_model_downloaded("fake-b", true, 1024)
        .unwrap();
    store.set_stem_model_speed("fake-b", 2.0, "cpu").unwrap();

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    let covered_s = split_until_paused(&service, "resume-model", 180.0, |s| {
        s.set_sing_on_screen(true, Some("resume-model".to_string()));
    });

    // Another model is chosen before the split goes on: the partial work is dropped.
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(Some("fake-b".to_string())),
            ..Default::default()
        })
        .unwrap();
    service.notify_settings_changed();
    service.set_sing_on_screen(false, None);

    assert!(
        wait_until(Duration::from_secs(30), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "resume-model" && c.progress > 0.0)
        }),
        "the split must start again with the new model"
    );
    assert_eq!(
        service.resume_covered_s("resume-model"),
        None,
        "the partial work made with the other model must be dropped"
    );
    let first = service.status().current.unwrap().progress as f64;
    assert!(
        first < 0.95 * covered_s / 180.0,
        "a new model starts from zero, not from {covered_s} s: first progress {first:.4}"
    );

    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("resume-model")
                .unwrap()
                .unwrap()
                .stems_by
                .as_deref()
                == Some("fake-b")
        }),
        "the song must be split by the new model"
    );
    service.shutdown();
}

/// Split while singing turned on while the Get Ready song splits without it: the job restarts as
/// a live split that playback can use, and keeps what it had split.
#[test]
fn turning_on_split_while_singing_makes_the_running_split_playable() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "goes-live", 180_000);
    enable_fake_model(&store, StemsMode::Off, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    service.hold("goes-live");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "goes-live" && c.progress > 0.2)
        }),
        "the song must be splitting, past 20 %"
    );
    assert!(
        service.get_live_stems("goes-live").is_none(),
        "without Split while singing the split isn't playable"
    );
    let before = service.status().current.unwrap().progress;

    store
        .update_settings(&SettingsPatch {
            stems_live: Some(true),
            ..Default::default()
        })
        .unwrap();
    service.notify_settings_changed();

    assert!(
        wait_until(Duration::from_secs(20), || service
            .get_live_stems("goes-live")
            .is_some()),
        "the running split must become playable once Split while singing is on"
    );
    // The restarted job reads 0 % until its first progress report, so compare with that report.
    let after = first_progress_of(&service, "goes-live", Duration::from_secs(20)) as f32;
    assert!(
        after + 0.01 >= before,
        "the split goes on from what it had ({before:.3}), not from zero ({after:.3})"
    );
    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("goes-live")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "the split must finish and write the files"
    );
    service.shutdown();
}

/// Playback starts for a song whose live split was paused by another song's split: the paused
/// split goes first again and is ready for playback within moments, so the song plays with the
/// guide vocal Get Ready showed.
#[test]
fn playback_brings_back_a_paused_live_split() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "sung", 180_000);
    create_long_song(temp.path(), &store, "other", 180_000);
    enable_fake_model(&store, StemsMode::Off, true);
    let sung_path = store.get_song("sung").unwrap().unwrap().audio_path;

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    service.hold("sung");
    assert!(
        wait_until(Duration::from_secs(20), || service
            .live_ready_for_path(&sung_path)),
        "the sung song's live split must become ready"
    );

    // Another song goes first: the sung song's split pauses, and playback couldn't use it.
    service.hold("other");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "other")
        }),
        "the other song must take over"
    );
    assert!(!service.live_ready_for_path(&sung_path));

    assert!(
        service.prepare_live_playback(&sung_path),
        "playback must bring the paused live split back"
    );
    // 3 s on a dev machine. On CI's shared runner the resume first waits for the interrupted song's
    // 127 MB partial save, which takes about 2 s on its disk.
    let ready_within = if std::env::var_os("CI").is_some() {
        10
    } else {
        3
    };
    assert!(
        wait_until(Duration::from_secs(ready_within), || service
            .live_ready_for_path(&sung_path)),
        "the paused live split must be ready for playback within {ready_within} s"
    );
    assert!(
        !service.prepare_live_playback(&sung_path),
        "nothing to do once the song's split is the running one"
    );
    service.shutdown();
}

/// Folder of a song's partial work in the test cache (see `StemsService::new` in these tests).
fn partial_folder(temp: &Path, id: &str) -> PathBuf {
    crate::stems::partial::entry_dir(&temp.join("cache"), id)
}

/// Waits until `id` is the song splitting and returns its first progress above 0: a resumed split
/// starts from its covered share, a split from zero.
fn first_progress_of(service: &StemsService, id: &str, timeout: Duration) -> f64 {
    let mut first = None;
    assert!(
        wait_until(timeout, || match service.status().current {
            Some(c) if c.song_id == id && c.progress > 0.0 => {
                first = Some(c.progress);
                true
            }
            _ => false,
        }),
        "{id} must report progress"
    );
    first.unwrap() as f64
}

/// Split by hand (Split automatically Off) and sung with Split while singing on. A Speed change
/// stops the sung split; it goes back in the queue, so it is still split to the end once Sing is
/// off.
#[test]
fn a_sung_split_stopped_by_a_settings_change_is_split_later() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "sung-requeue", 180_000);
    enable_fake_model(&store, StemsMode::Off, true);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    // Sing on screen first, so the split runs as a sung (live) one.
    service.set_sing_on_screen(true, Some("sung-requeue".to_string()));
    service.hold("sung-requeue");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "sung-requeue" && c.progress > 0.2)
        }),
        "the sung song must be splitting, past 20 %"
    );

    store
        .update_settings(&SettingsPatch {
            stems_speed: Some(encore_store::StemsSpeed::Fast),
            ..Default::default()
        })
        .unwrap();
    service.notify_settings_changed();
    service.set_sing_on_screen(false, None);

    assert!(
        wait_until(Duration::from_secs(90), || {
            store
                .get_song("sung-requeue")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "the stopped sung song must be split to the end once Sing is off"
    );
    service.shutdown();
}

/// Song A is interrupted by B, then B by A. Each keeps its own partial work on disk, and each
/// resumes from it: A's work is not lost when B splits.
#[test]
fn two_songs_each_resume_from_their_own_partial_work() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "two-a", 180_000);
    create_long_song(temp.path(), &store, "two-b", 180_000);
    enable_fake_model(&store, StemsMode::Off, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );

    service.hold("two-a");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "two-a" && c.progress > 0.2)
        }),
        "two-a must be splitting, past 20 %"
    );
    service.hold("two-b");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "two-b" && c.progress > 0.2)
        }),
        "two-b must be splitting, past 20 %"
    );
    // Back to A before reading A's covered share: the read waits for A's save, and on a slow disk
    // a fast split of B would finish meanwhile and leave nothing to resume.
    service.hold("two-a");
    let covered_a = service
        .resume_covered_s("two-a")
        .expect("two-a's partial work must be kept while two-b splits");
    let first_a = first_progress_of(&service, "two-a", Duration::from_secs(30));
    assert!(
        first_a >= 0.95 * covered_a / 180.0 - 1e-3,
        "two-a resumes at {first_a:.4}, below its covered share {covered_a} s: it restarted"
    );
    let covered_b = service
        .resume_covered_s("two-b")
        .expect("two-b's partial work must be kept while two-a splits");

    assert!(
        wait_until(Duration::from_secs(90), || {
            store.get_song("two-a").unwrap().unwrap().stems_by.is_some()
        }),
        "two-a must finish"
    );
    let first_b = first_progress_of(&service, "two-b", Duration::from_secs(30));
    assert!(
        first_b >= 0.95 * covered_b / 180.0 - 1e-3,
        "two-b resumes at {first_b:.4}, below its covered share {covered_b} s: it restarted"
    );
    assert!(
        wait_until(Duration::from_secs(90), || {
            store.get_song("two-b").unwrap().unwrap().stems_by.is_some()
        }),
        "two-b must finish"
    );
    service.shutdown();
}

/// A split is stopped by shutdown (the app quits). A new service on the same store and cache
/// folder resumes it from the covered amount, and the written files cover the whole song.
#[test]
fn a_partial_split_resumes_after_a_restart() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "restart", 180_000);
    enable_fake_model(&store, StemsMode::Off, false);

    let first = StemsService::new(
        store.clone(),
        Arc::clone(&models),
        temp.path().join("cache"),
        Arc::clone(&power) as Arc<dyn PowerMonitor>,
    );
    first.hold("restart");
    assert!(
        wait_until(Duration::from_secs(20), || {
            first
                .status()
                .current
                .is_some_and(|c| c.song_id == "restart" && c.progress > 0.2)
        }),
        "the song must be splitting, past 20 %"
    );
    first.shutdown();
    let covered_s = first
        .resume_covered_s("restart")
        .expect("the partial work must be on disk after shutdown");
    assert!(
        covered_s > 0.0 && covered_s < 180.0,
        "part of the song is covered at shutdown: {covered_s} s"
    );

    let second = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power as Arc<dyn PowerMonitor>,
    );
    resume_and_check(
        &second,
        &store,
        temp.path(),
        "restart",
        180.0,
        covered_s,
        |s| {
            s.hold("restart");
        },
    );
    second.shutdown();
}

/// The audio file's modified time changes between runs: the partial work no longer matches it, so
/// the song starts from zero and the entry is deleted.
#[test]
fn partial_work_is_dropped_when_the_audio_file_changes() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "stale", 180_000);
    enable_fake_model(&store, StemsMode::Off, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    service.hold("stale");
    let covered_s = split_until_paused(&service, "stale", 180.0, |s| {
        s.set_sing_on_screen(true, Some("stale".to_string()));
    });

    let audio = temp.path().join("stale").join("song.wav");
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&audio)
        .expect("open audio");
    file.set_modified(std::time::SystemTime::now() + Duration::from_secs(3600))
        .expect("move the audio file's modified time");
    drop(file);
    assert!(partial_folder(temp.path(), "stale").exists());

    service.set_sing_on_screen(false, None);
    let first = first_progress_of(&service, "stale", Duration::from_secs(30));
    assert!(
        first < 0.95 * covered_s / 180.0,
        "a changed audio file starts from zero, not from {covered_s} s: first progress {first:.4}"
    );
    assert!(
        !partial_folder(temp.path(), "stale").exists(),
        "the entry for the changed audio file must be deleted"
    );
    service.shutdown();
}

/// With room for about one and a half entries, the second entry evicts the first (the least
/// recently written one).
#[test]
fn the_least_recently_written_partial_work_goes_over_the_cap() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "cap-a", 180_000);
    create_long_song(temp.path(), &store, "cap-b", 180_000);
    enable_fake_model(&store, StemsMode::Off, false);

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()) as Arc<dyn PowerMonitor>,
    );
    let entry = crate::stems::partial::estimated_bytes(180 * 44_100);
    service.set_partial_cap_bytes(entry + entry / 2);

    service.hold("cap-a");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "cap-a" && c.progress > 0.2)
        }),
        "cap-a must be splitting, past 20 %"
    );
    service.hold("cap-b");
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "cap-b" && c.progress > 0.2)
        }),
        "cap-b must be splitting, past 20 %"
    );

    // Sing comes on screen and cap-b stops: its entry needs room, so the older cap-a entry goes.
    // Nothing splits while Sing is on screen, so neither song goes on and uses up its entry before
    // the checks (cap-a interrupting cap-b raced that way: cap-a finished, cap-b resumed and ended).
    // cap-b stops before any read: a read waits for cap-a's save, and on a slow disk a fast split
    // of cap-b would finish meanwhile and leave nothing to keep.
    service.set_sing_on_screen(true, Some("cap-b".to_string()));
    assert!(
        wait_until(Duration::from_secs(20), || service
            .status()
            .current
            .is_none()),
        "cap-b must stop while Sing is on screen"
    );
    // The read waits for cap-b's save, which is written in the background.
    assert!(
        service.resume_covered_s("cap-b").is_some(),
        "the newest entry is kept"
    );
    assert!(
        partial_folder(temp.path(), "cap-b").exists(),
        "the newest entry is kept"
    );
    assert!(
        !partial_folder(temp.path(), "cap-a").exists(),
        "the least recently written entry is deleted to stay under the cap"
    );
    service.shutdown();
}

// -------------------------------------------------------------------------------------------------
// Speed test, choose a model and the queue pause.
// -------------------------------------------------------------------------------------------------

use crate::commands::stems::{SpeedRunner, StemsController};
use encore_stems::providers::{Provider, Speed};
use encore_store::StemsRunOn;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runs `work` in a runtime that lives on, for what the controller starts in the background.
fn block_on<T>(work: impl std::future::Future<Output = T>) -> T {
    static RUNTIME: std::sync::LazyLock<tokio::runtime::Runtime> =
        std::sync::LazyLock::new(|| tokio::runtime::Runtime::new().unwrap());
    RUNTIME.block_on(work)
}

/// Measures each option from a script: `None` fails that option (as a lost GPU device would).
/// While `hold` is set, every measurement waits (until cancelled), so a test can be paused.
struct ScriptedRunner {
    options: Vec<(Provider, Option<f64>)>,
    hold: Option<Arc<AtomicBool>>,
}

impl SpeedRunner for ScriptedRunner {
    fn providers(&self, _model: &ModelEntry) -> Vec<Provider> {
        self.options.iter().map(|(p, _)| *p).collect()
    }

    fn measure(
        &self,
        _model: &ModelEntry,
        _model_dir: &Path,
        provider: Provider,
        _speed: Speed,
        cancel: Arc<AtomicBool>,
    ) -> encore_stems::Result<f64> {
        if let Some(hold) = &self.hold {
            while hold.load(Ordering::SeqCst) && !cancel.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if cancel.load(Ordering::SeqCst) {
            return Err(encore_stems::Error::Cancelled);
        }
        match self
            .options
            .iter()
            .find(|(p, _)| *p == provider)
            .and_then(|(_, s)| *s)
        {
            Some(speed) => Ok(speed),
            None => Err(encore_stems::Error::Onnx("WebGPU device lost".to_string())),
        }
    }
}

fn controller_with(service: &StemsService, runner: Arc<dyn SpeedRunner>) -> StemsController {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    StemsController::with_runner(Arc::new(service.clone()), tx, runner)
}

/// Fake store whose model folders do not exist yet, so the model is not downloaded.
fn build_fake_store_without_model_dirs(root: &Path) -> Arc<ModelStore> {
    let mut catalog = Catalog::embedded().expect("embedded catalog");
    catalog.models.push(ModelEntry::fake());
    let models_dir = root.join("models");
    std::fs::create_dir_all(&models_dir).expect("create models dir");
    Arc::new(ModelStore::new(models_dir, catalog))
}

fn fake_model_error(controller: &StemsController) -> Option<String> {
    controller
        .overview()
        .models
        .iter()
        .find(|m| m.id == "fake")
        .and_then(|m| m.error.clone())
}

const FAKE_TEST_FAILED: &str =
    "Couldn't test Fake on this computer. Try again, or choose another model.";

#[test]
fn a_speed_test_stores_every_option_and_best_uses_the_fastest() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    enable_fake_model(&store, StemsMode::Off, false);
    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, Some(1.0)), (Provider::WebGpu, Some(2.5))],
            hold: None,
        }),
    );

    block_on(controller.test_speed("fake")).expect("the test starts");
    assert!(
        wait_until(Duration::from_secs(10), || controller
            .overview()
            .test_result
            .is_some()),
        "the speed test must finish"
    );

    let rec = store.get_stem_model("fake").unwrap().unwrap();
    assert_eq!(
        rec.provider_speeds,
        BTreeMap::from([("cpu".to_string(), 1.0), ("webgpu".to_string(), 2.5)])
    );
    assert_eq!(
        rec.tested_on.as_deref(),
        Some("webgpu"),
        "tested_on is the fastest"
    );
    assert_eq!(rec.speed, Some(2.5));

    // Best uses the fastest; a specific Run on uses its own measured speed.
    assert_eq!(service.speed_in_effect("fake", StemsRunOn::Best), Some(2.5));
    assert_eq!(
        service.speed_in_effect("fake", StemsRunOn::Processor),
        Some(1.0)
    );
    // The fake model runs on the CPU only: Graphics card does not work with it and falls back to Best.
    assert_eq!(
        service.speed_in_effect("fake", StemsRunOn::GraphicsCard),
        Some(2.5)
    );
    // The overview shows the speed of the option in effect (Best by default).
    let shown = controller
        .overview()
        .models
        .into_iter()
        .find(|m| m.id == "fake")
        .and_then(|m| m.speed);
    assert_eq!(shown, Some(2.5));
    service.shutdown();
}

#[test]
fn a_test_with_every_option_failing_sets_the_models_error() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    enable_fake_model(&store, StemsMode::Off, false);
    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, None), (Provider::WebGpu, None)],
            hold: None,
        }),
    );

    block_on(controller.test_speed("fake")).expect("the test starts");
    assert!(
        wait_until(Duration::from_secs(10), || {
            let ov = controller.overview();
            ov.busy.is_none() && fake_model_error(&controller).is_some()
        }),
        "the failed test must end with the model's error"
    );
    assert_eq!(
        fake_model_error(&controller).as_deref(),
        Some(FAKE_TEST_FAILED)
    );
    assert!(
        controller.overview().test_result.is_none(),
        "a failed test is not a result"
    );
    assert!(store
        .get_stem_model("fake")
        .unwrap()
        .unwrap()
        .provider_speeds
        .is_empty());
    assert_eq!(
        store.get_settings().unwrap().stems_model.as_deref(),
        Some("fake"),
        "the model in use is kept"
    );

    // Starting a new test clears the notice.
    block_on(controller.test_speed("fake")).expect("the test starts again");
    assert!(
        wait_until(Duration::from_secs(10), || controller
            .overview()
            .busy
            .is_none()),
        "the second test must end"
    );
    assert_eq!(
        fake_model_error(&controller).as_deref(),
        Some(FAKE_TEST_FAILED)
    );
    service.shutdown();
}

#[test]
fn a_test_is_refused_while_the_song_being_sung_splits_live() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    enable_fake_model(&store, StemsMode::Off, true);
    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    service.set_sing_on_screen(true, Some("sung".to_string()));
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, Some(1.0))],
            hold: None,
        }),
    );

    assert!(
        block_on(controller.test_speed("fake")).is_err(),
        "refused with an error"
    );
    assert_eq!(
        fake_model_error(&controller).as_deref(),
        Some(FAKE_TEST_FAILED)
    );
    assert!(
        controller.overview().busy.is_none(),
        "nothing is left running"
    );
    service.set_sing_on_screen(false, None);
    service.shutdown();
}

#[test]
fn a_running_split_pauses_for_a_speed_test_and_continues_after() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    create_long_song(temp.path(), &store, "pause-test-1", 180_000);
    enable_fake_model(&store, StemsMode::All, false);
    let service = StemsService::new(
        store.clone(),
        Arc::clone(&models),
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    let hold = Arc::new(AtomicBool::new(true));
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, Some(1.0)), (Provider::WebGpu, Some(2.0))],
            hold: Some(Arc::clone(&hold)),
        }),
    );

    let covered_s = split_until_paused(&service, "pause-test-1", 180.0, |svc| {
        block_on(controller.test_speed("fake")).expect("the test starts");
        assert!(
            wait_until(Duration::from_secs(10), || {
                svc.status().paused == Some(PausedReason::SpeedTest)
            }),
            "the queue reports the speed test as its pause"
        );
    });
    // While the test runs, no split starts, even though the song is still waiting.
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        service.status().current.is_none(),
        "no split starts during the test"
    );
    assert!(store
        .get_song("pause-test-1")
        .unwrap()
        .unwrap()
        .stems_by
        .is_none());

    // The test ends: the split resumes from its kept work and finishes.
    resume_and_check(
        &service,
        &store,
        temp.path(),
        "pause-test-1",
        180.0,
        covered_s,
        |_| hold.store(false, Ordering::SeqCst),
    );
    assert!(
        wait_until(Duration::from_secs(10), || controller
            .overview()
            .busy
            .is_none()),
        "the test is over"
    );
    assert_eq!(
        store
            .get_stem_model("fake")
            .unwrap()
            .unwrap()
            .provider_speeds
            .len(),
        2
    );
    service.shutdown();
}

#[test]
fn choosing_a_model_downloads_tests_and_uses_it_without_the_page() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_store_without_model_dirs(temp.path());
    store
        .update_settings(&SettingsPatch {
            stems_model: Some(None),
            stems_mode: Some(StemsMode::Off),
            stems_live: Some(false),
            ..Default::default()
        })
        .unwrap();
    let service = StemsService::new(
        store.clone(),
        Arc::clone(&models),
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, Some(1.5))],
            hold: None,
        }),
    );
    assert!(!models.is_downloaded("fake"));

    // No frontend is involved: the controller downloads, tests, and makes the model in use.
    block_on(controller.choose_model("fake")).expect("choose starts");
    let done = wait_until(Duration::from_secs(30), || {
        controller.overview().test_result.is_some()
    });
    assert!(
        done,
        "download then test must finish: busy {:?} error {:?}",
        controller.overview().busy,
        fake_model_error(&controller)
    );
    assert!(models.is_downloaded("fake"));
    assert!(store.get_stem_model("fake").unwrap().unwrap().downloaded);
    assert_eq!(
        store.get_stem_model("fake").unwrap().unwrap().speed,
        Some(1.5)
    );
    assert_eq!(
        store.get_settings().unwrap().stems_model.as_deref(),
        Some("fake"),
        "no model was in use, so the tested model is used"
    );
    assert!(controller.overview().busy.is_none());
    service.shutdown();
}

#[test]
fn testing_a_model_that_is_not_in_use_does_not_switch_models() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_two_fake_models(temp.path());
    enable_fake_model(&store, StemsMode::Off, false);
    store
        .set_stem_model_downloaded("fake-b", true, 1024)
        .unwrap();
    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        Arc::new(MockPowerMonitor::desktop()),
    );
    let controller = controller_with(
        &service,
        Arc::new(ScriptedRunner {
            options: vec![(Provider::Cpu, Some(3.0))],
            hold: None,
        }),
    );

    block_on(controller.test_speed("fake-b")).expect("the test starts");
    assert!(
        wait_until(Duration::from_secs(10), || {
            controller
                .overview()
                .test_result
                .is_some_and(|r| r.model_id == "fake-b")
        }),
        "the test of fake-b must finish"
    );
    assert_eq!(
        store.get_settings().unwrap().stems_model.as_deref(),
        Some("fake"),
        "the model in use stays"
    );
    assert_eq!(
        store.get_stem_model("fake-b").unwrap().unwrap().speed,
        Some(3.0)
    );
    service.shutdown();
}

/// Two songs split one after another with the same model open the model session once: the second
/// job reuses the session the first one left open.
#[test]
fn two_songs_split_one_after_another_open_the_model_session_once() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "song-a", 12_000);
    create_long_song(temp.path(), &store, "song-b", 12_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.hold("song-a");
    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("song-a")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "song-a must finish"
    );
    service.hold("song-b");
    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("song-b")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "song-b must finish"
    );
    assert_eq!(
        service.live_session_opens(),
        1,
        "the second song reuses the session of the first"
    );
    service.shutdown();
}

/// A split stopped by another song resumes from memory when its song is held again before the
/// other song starts: no disk read, and the entry on disk is the same work.
#[test]
fn a_split_stopped_by_another_song_resumes_from_memory_when_switched_straight_back() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "song-a", 180_000);
    create_long_song(temp.path(), &store, "song-b", 60_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.hold("song-a");
    first_progress_of(&service, "song-a", Duration::from_secs(20));

    // The speed test holds the queue: song-a stops, and nothing starts until it ends.
    assert!(
        service.begin_speed_test(),
        "the speed test must stop the split"
    );
    assert!(
        wait_until(Duration::from_secs(20), || service
            .status()
            .current
            .is_none()),
        "song-a must stop"
    );
    service.hold("song-b");
    service.hold("song-a");
    let before = service.memory_resumes();
    service.end_speed_test();

    first_progress_of(&service, "song-a", Duration::from_secs(30));
    assert_eq!(
        service.memory_resumes(),
        before + 1,
        "song-a must resume from the copy in memory"
    );
    assert!(
        wait_until(Duration::from_secs(120), || {
            store
                .get_song("song-a")
                .unwrap()
                .unwrap()
                .stems_by
                .is_some()
        }),
        "song-a must finish"
    );
    service.shutdown();
}

/// A -> B -> A: B's partial work is saved to disk when A is held again, and A resumes (B's copy
/// replaced A's in memory, so A reads its own work back from disk).
#[test]
fn switching_a_to_b_to_a_saves_b_to_disk_and_a_resumes() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "song-a", 180_000);
    create_long_song(temp.path(), &store, "song-b", 180_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.hold("song-a");
    first_progress_of(&service, "song-a", Duration::from_secs(20));
    service.hold("song-b");
    first_progress_of(&service, "song-b", Duration::from_secs(20));
    service.hold("song-a");
    // song-a runs again only once song-b has stopped, and its save is started before that.
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "song-a")
        }),
        "song-a must start once song-b stops"
    );

    let covered_s = service
        .resume_covered_s("song-b")
        .expect("song-b's partial work must be saved to disk");
    assert!(
        covered_s > 0.0,
        "song-b has covered audio saved: {covered_s}"
    );
    assert!(
        wait_until(Duration::from_secs(120), || {
            ["song-a", "song-b"]
                .iter()
                .all(|id| store.get_song(id).unwrap().unwrap().stems_by.is_some())
        }),
        "both songs must finish"
    );
    service.shutdown();
}

/// Removing the generated stems while a stopped split is still being saved in the background
/// leaves no partial folder behind: the removal waits for the save and then deletes it.
#[test]
fn remove_generated_while_a_stopped_split_is_saving_leaves_no_partial_folder() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "song-a", 180_000);
    create_long_song(temp.path(), &store, "song-b", 60_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.hold("song-a");
    first_progress_of(&service, "song-a", Duration::from_secs(20));
    service.hold("song-b");
    service.remove_generated().expect("remove_generated");

    assert!(
        !partial_folder(temp.path(), "song-a").exists(),
        "no partial folder of song-a may remain after the removal"
    );
    service.shutdown();
}

/// A held song behind a preempted job reports a wait that does not drop below what its own job
/// reports once it starts, minus the time that passed. The wait is a deadline, so it counts down
/// rather than jumping. The tolerance is generous: the check is about direction, not exact values.
#[test]
fn a_held_song_behind_a_preempted_job_counts_down_into_its_own_start() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::desktop());
    create_long_song(temp.path(), &store, "song-a", 180_000);
    create_long_song(temp.path(), &store, "song-b", 60_000);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);

    let service = StemsService::new(store.clone(), models, temp.path().join("cache"), power);
    service.hold("song-a");
    first_progress_of(&service, "song-a", Duration::from_secs(20));

    let asked_at = Instant::now();
    let held_wait = match service.hold("song-b") {
        SongStemsState::Waiting { ready_in_s, .. } => ready_in_s as f64,
        other => panic!("song-b must wait behind song-a, got {other:?}"),
    };
    assert!(
        wait_until(Duration::from_secs(20), || {
            service
                .status()
                .current
                .is_some_and(|c| c.song_id == "song-b")
        }),
        "song-b must start once song-a stops"
    );
    let start_wait = match service.song_state("song-b") {
        SongStemsState::Waiting { ready_in_s, .. } => ready_in_s as f64,
        other => panic!("song-b must still be waiting as it starts, got {other:?}"),
    };
    let elapsed_s = asked_at.elapsed().as_secs_f64();
    let tolerance_s = 5.0;
    assert!(
        start_wait + tolerance_s >= held_wait - elapsed_s,
        "the wait at the start ({start_wait} s) must not drop below the held wait ({held_wait} s) \
         minus the {elapsed_s:.2} s that passed"
    );
    service.shutdown();
}
