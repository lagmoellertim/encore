//! Integration and unit tests for the stems queue, song-folder writer, power monitor, and
//! `ready_in_s` calculation (bd-p3.15.9 acceptance criteria).

use super::*;
use crate::commands::playback::resolve_song_stems;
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
    let mut txt = format!(
        "#TITLE:{title}\n#ARTIST:Test Artist\n#MP3:song.wav\n#BPM:120\n#GAP:1000\n"
    );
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
    // Songs 1 and 2 came from Get Songs; songs 3, 4, 5 are ordinary library songs.
    mark_added_by_get_songs(&store, "song-1", 1000);
    mark_added_by_get_songs(&store, "song-2", 2000);

    // Configure PickedAndNew without an active model yet so we can enqueue hold("song-3")
    // deterministically before work starts.
    store
        .update_settings(&SettingsPatch {
            stems_mode: Some(StemsMode::PickedAndNew),
            stems_model: Some(None),
            ..Default::default()
        })
        .unwrap();

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power,
    );
    let mut rx = service.subscribe();

    // Pause during Sing while enabling the model and holding song-3 so nothing starts before hold.
    service.set_sing_on_screen(true, None);
    enable_fake_model(&store, StemsMode::PickedAndNew, false);
    service.notify_settings_changed();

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
    while let Ok(ev) = rx.try_recv() {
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
    assert_eq!(vocals.as_deref().map(Path::new), Some(vocals_path.as_path()));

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

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power,
    );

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

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power,
    );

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

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power,
    );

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

    let service = StemsService::new(
        store.clone(),
        models,
        temp.path().join("cache"),
        power,
    );

    assert!(
        wait_until(Duration::from_secs(10), || {
            store.get_song("app-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
                && store.get_song("app-2").unwrap().unwrap().stems_by.as_deref() == Some("fake")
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

#[test]
fn ac6_ready_in_s_for_180s_song_at_speed_0_5_and_2_0_matches_doc_37() {
    // Pure formula checks for a 180 s song:
    // Without Split while singing (live = false): until the song is completely done.
    assert_eq!(estimate_ready_in_s(180.0, 0.0, 0.5, false, FIRST_WINDOW_S), 360);
    assert_eq!(estimate_ready_in_s(180.0, 0.0, 2.0, false, FIRST_WINDOW_S), 90);
    assert_eq!(estimate_ready_in_s(180.0, 90.0, 0.5, false, FIRST_WINDOW_S), 180);

    // With Split while singing (live = true):
    // - speed = 0.5 (< 1.1): done >= 180 * (1 - 0.5) + 10% of 180 = 90 + 18 = 108 s -> 108 / 0.5 = 216 s.
    assert_eq!(target_done_s(180.0, 0.5, true, FIRST_WINDOW_S), 108.0);
    assert_eq!(estimate_ready_in_s(180.0, 0.0, 0.5, true, FIRST_WINDOW_S), 216);
    assert_eq!(estimate_ready_in_s(180.0, 54.0, 0.5, true, FIRST_WINDOW_S), 108);
    assert_eq!(estimate_ready_in_s(180.0, 108.0, 0.5, true, FIRST_WINDOW_S), 0);

    // - speed = 2.0 (>= 1.1): first window (8 s) -> 8 / 2.0 = 4 s.
    assert_eq!(target_done_s(180.0, 2.0, true, FIRST_WINDOW_S), FIRST_WINDOW_S);
    assert_eq!(estimate_ready_in_s(180.0, 0.0, 2.0, true, FIRST_WINDOW_S), 4);
    assert_eq!(estimate_ready_in_s(180.0, FIRST_WINDOW_S, 2.0, true, FIRST_WINDOW_S), 0);

    // Also verify end-to-end via StemsService::song_state (paused on battery so it stays queued).
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open_in_memory().unwrap();
    let models = build_fake_model_store(temp.path());
    let power = Arc::new(MockPowerMonitor::laptop(true));
    create_song(temp.path(), &store, "s180", "Three Minute Song", 100, 180_000.0, false);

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

    // Speed 2.0, live = true -> 4 s
    store
        .update_settings(&SettingsPatch {
            stems_live: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(
        service.song_state("s180"),
        SongStemsState::Waiting {
            ready_in_s: 4,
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

    create_song(temp.path(), &store, "bat-1", "Battery Song", 100, 180_000.0, false);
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
            store.get_song("bat-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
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
            store.get_song("off-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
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

    let old_song = create_song(temp.path(), &store, "old-1", "Old Split", 100, 180_000.0, false);
    let fresh_song = create_song(temp.path(), &store, "fresh-1", "Fresh Song", 200, 180_000.0, false);

    // Simulate old-1 already split by an older model.
    std::fs::write(old_song.folder.join("vocals.ogg"), b"old-model-vocals").unwrap();
    std::fs::write(old_song.folder.join("instrumental.ogg"), b"old-model-inst").unwrap();
    {
        let mut w = SongWriter::open(&old_song.txt_path).unwrap();
        w.set_tag("VOCALS", "vocals.ogg");
        w.set_tag("INSTRUMENTAL", "instrumental.ogg");
        w.write().unwrap();
    }
    store.set_song_stems("old-1", "scnet-base", 30).unwrap();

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
            store.get_song("fresh-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
                && store.get_song("old-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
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

    create_song(temp.path(), &store, "nm-1", "No Model Song", 100, 180_000.0, false);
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

    create_song(temp.path(), &store, "live-1", "Live 1", 100, 180_000.0, false);
    create_song(temp.path(), &store, "live-2", "Live 2", 300, 180_000.0, false);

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
            store.get_song("live-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
                && store.get_song("live-2").unwrap().unwrap().stems_by.as_deref() == Some("fake")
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

    create_song(temp.path(), &store, "live-song-1", "Live Song", 100, 200.0, false);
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
    assert!(
        service.is_live_ready("live-song-1") || live.is_ready_for_playback(0),
        "live stems must be ready for playback"
    );

    // Wait until finished
    assert!(
        wait_until(Duration::from_secs(5), || {
            store.get_song("live-song-1").unwrap().unwrap().stems_by.as_deref() == Some("fake")
        }),
        "song must finish splitting and save stems"
    );

    let folder = temp.path().join("live-song-1");
    assert!(folder.join("vocals.ogg").is_file());
    assert!(folder.join("instrumental.ogg").is_file());

    service.shutdown();
}
