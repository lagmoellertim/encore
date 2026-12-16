use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::tempdir;

use encore_plugins::{
    DownloadManager, DownloadState, PluginHost, PluginPaths, SongAddedEvent, StoreSong,
    StoreVersion,
};
use encore_store::Store;

fn create_test_zip(zip_path: &Path, entries: &[(&str, &[u8])]) {
    let file = fs::File::create(zip_path).expect("create zip file");
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    for (name, content) in entries {
        zip.start_file(*name, options)
            .expect("start zip file entry");
        zip.write_all(content).expect("write zip file entry");
    }
    zip.finish().expect("finish zip file");
}

mod common;
use common::fake_source_plugin_path;

fn package_fake_source(zip_path: &Path, id: &str, name: &str) {
    let fake_bin = fake_source_plugin_path();
    let fake_bin_bytes = fs::read(&fake_bin).expect("read fake source binary");
    let cover_bytes = include_bytes!("../test-plugins/fake-source/cover.png");
    let sample_bytes = include_bytes!("../test-plugins/fake-source/sample.wav");

    let manifest_toml = format!(
        r#"api = 1

[plugin]
id = "{id}"
name = "{name}"
version = "0.1.0"

[run.default]
command = "bin/fake-source"

[source]
sorts = ["newest", "views", "rating"]

[[options]]
key = "delay_search_ms"
type = "text"
label = "Delay"
default = "0"

[[options]]
key = "simulate_readiness"
type = "text"
label = "Simulate Readiness"
default = "ready"
"#
    );

    create_test_zip(
        zip_path,
        &[
            ("plugin.toml", manifest_toml.as_bytes()),
            ("bin/fake-source", &fake_bin_bytes),
            ("cover.png", cover_bytes),
            ("sample.wav", sample_bytes),
        ],
    );
}

fn make_store_song(
    source_id: &str,
    source_name: &str,
    result_id: &str,
    title: &str,
    artist: &str,
) -> StoreSong {
    StoreSong {
        search_rank: None,
        key: format!("{source_id}:{artist}:{title}"),
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        title: title.to_string(),
        artist: artist.to_string(),
        cover: None,
        color: "#111111".to_string(),
        genre: Some("Pop".to_string()),
        year: Some(2024),
        edition: None,
        golden_notes: None,
        languages: Some(vec!["en".to_string()]),
        creator: None,
        rating: Some(0.9),
        views: Some(1000),
        duet: None,
        duration_ms: Some(180000),
        has_video: None,
        has_preview: false,
        versions: vec![StoreVersion {
            result_id: result_id.to_string(),
            creator: None,
            edition: None,
            golden_notes: None,
            rating: Some(0.9),
            views: Some(1000),
        }],
        in_library: None,
        added_at: None,
    }
}

async fn setup_env() -> (
    tempfile::TempDir,
    Store,
    PluginHost,
    DownloadManager,
    PathBuf,
) {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let lib_dir = temp.path().join("library");
    fs::create_dir_all(&lib_dir).unwrap();
    store
        .add_library_folder(&lib_dir.to_string_lossy(), 1000)
        .unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();
    fs::create_dir_all(&paths.cache_root).unwrap();

    let host = PluginHost::new(paths.clone(), store.clone());

    let zip_path = temp.path().join("fake_source.zip");
    package_fake_source(&zip_path, "fake-source", "Fake Source");
    host.install_zip(&zip_path)
        .await
        .expect("install fake-source");
    host.set_enabled("fake-source", true)
        .await
        .expect("enable fake-source");

    let manager = DownloadManager::new(host.clone(), store.clone(), paths.cache_root.clone());
    (temp, store, host, manager, lib_dir)
}

#[tokio::test]
async fn test_ac1_five_fake_songs_queue_concurrency_and_steps() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    // Track steps seen per job
    let observed_steps: Arc<Mutex<HashMap<String, Vec<String>>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let obs_clone = Arc::clone(&observed_steps);
    manager.on_downloads_changed(move |jobs| {
        let mut map = obs_clone.lock().unwrap();
        for j in jobs {
            let entry = map.entry(j.id.clone()).or_default();
            if entry.last() != Some(&j.step) {
                entry.push(j.step.clone());
            }
        }
    });

    let songs = [
        make_store_song("fake-source", "Fake Source", "fake-1", "Song 1", "Artist 1"),
        make_store_song("fake-source", "Fake Source", "fake-2", "Song 2", "Artist 2"),
        make_store_song("fake-source", "Fake Source", "fake-3", "Song 3", "Artist 3"),
        make_store_song("fake-source", "Fake Source", "fake-4", "Song 4", "Artist 4"),
        make_store_song("fake-source", "Fake Source", "fake-5", "Song 5", "Artist 5"),
    ];

    let mut job_ids = Vec::new();
    for s in songs {
        job_ids.push(manager.start(s, None));
    }

    // Immediately verify: at most 3 are running, other 2 are waiting
    let snapshot = manager.list();
    let running_count = snapshot
        .iter()
        .filter(|j| j.state == DownloadState::Running)
        .count();
    let waiting_count = snapshot
        .iter()
        .filter(|j| j.state == DownloadState::Waiting)
        .count();
    assert_eq!(
        running_count, 3,
        "Expected exactly 3 jobs running simultaneously"
    );
    assert_eq!(waiting_count, 2, "Expected exactly 2 jobs waiting");

    // Wait until all 5 jobs finish
    let start = std::time::Instant::now();
    loop {
        let current = manager.list();
        let all_done = current.len() == 5 && current.iter().all(|j| j.state == DownloadState::Done);
        if all_done {
            break;
        }
        if start.elapsed() > Duration::from_secs(15) {
            panic!(
                "Timed out waiting for 5 downloads to complete: {:?}",
                current
            );
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Verify observed steps for all 5 jobs:
    // "each job's steps are Waiting, the fake source's steps, Checking, Adding to library"
    {
        let steps_map = observed_steps.lock().unwrap();
        for id in &job_ids {
            let steps = steps_map.get(id).expect("job must have recorded steps");
            assert!(
                steps.contains(&"Waiting".to_string()),
                "Must have had Waiting step: {steps:?}"
            );
            assert!(
                steps.contains(&"Checking".to_string()),
                "Must have had Checking step: {steps:?}"
            );
            assert!(
                steps.contains(&"Adding to library".to_string()),
                "Must have had Adding to library step: {steps:?}"
            );
        }
    }

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac2_finished_song_in_library_unique_name_and_song_sources() {
    let (_temp, store, host, manager, lib_dir) = setup_env().await;

    let added_events = Arc::new(Mutex::new(Vec::<SongAddedEvent>::new()));
    let ae_clone = Arc::clone(&added_events);
    manager.on_song_added(move |evt| {
        ae_clone.lock().unwrap().push(evt);
    });

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-1",
        "Dancing Queen",
        "ABBA",
    );

    // 1. Download first time
    let id1 = manager.start(song.clone(), None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&id1).unwrap();
        if j.state == DownloadState::Done {
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for first download");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Verify first folder exists as "Artist - Title"
    let folder1 = lib_dir.join("ABBA - Dancing Queen");
    assert!(
        folder1.is_dir(),
        "First download must be at ABBA - Dancing Queen"
    );

    // Verify found by library search
    let search_res = store.search_songs_fts("dancing").unwrap();
    assert_eq!(
        search_res.len(),
        1,
        "Must find Dancing Queen in library search"
    );
    let song_id1 = &search_res[0];

    // Verify song_sources row
    let src_row = store.get_song_source("fake-source", "fake-1").unwrap();
    assert_eq!(
        src_row.as_deref(),
        Some(song_id1.as_str()),
        "song_sources row must match song_id"
    );

    // Verify song_added event was emitted
    {
        let evts = added_events.lock().unwrap();
        assert_eq!(evts.len(), 1);
        assert_eq!(evts[0].song_id, *song_id1);
        assert_eq!(evts[0].title, "Dancing Queen");
    }

    // 2. Download second time (getting it again makes "Artist - Title (2)")
    let id2 = manager.start(song, None);

    let start2 = std::time::Instant::now();
    loop {
        let j = manager.get(&id2).unwrap();
        if j.state == DownloadState::Done {
            break;
        }
        if start2.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for second download");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let folder2 = lib_dir.join("ABBA - Dancing Queen (2)");
    assert!(
        folder2.is_dir(),
        "Second download must be at ABBA - Dancing Queen (2)"
    );

    let search_res2 = store.search_songs_fts("dancing").unwrap();
    assert_eq!(
        search_res2.len(),
        2,
        "Must find both copies in library search"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac3_m4a_song_fails_audio_cant_be_played_and_staging_deleted() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-m4a",
        "M4A Song",
        "Test Artist",
    );
    let job_id = manager.start(song, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&job_id).unwrap();
        if j.state == DownloadState::Failed {
            assert_eq!(
                j.message.as_deref(),
                Some("Audio: can't be played"),
                "Must fail with 'Audio: can't be played'"
            );
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for m4a download to fail");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Verify staging directory is gone
    let staging_dir = manager.cache_root().join("staging").join(&job_id);
    assert!(
        !staging_dir.exists(),
        "Staging folder must be deleted after failure"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac4_broken_video_song_added_without_video_line() {
    let (_temp, _store, host, manager, lib_dir) = setup_env().await;

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-broken-video",
        "Broken Video Song",
        "Test Artist",
    );
    let job_id = manager.start(song, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&job_id).unwrap();
        if j.state == DownloadState::Done {
            assert!(
                j.warnings.contains(&"Added without video".to_string()),
                "Must have warning 'Added without video': {:?}",
                j.warnings
            );
            break;
        }
        if j.state == DownloadState::Failed {
            panic!("Job unexpectedly failed: {:?}", j.message);
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for broken video download");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Verify the file was added without its #VIDEO line
    let song_folder = lib_dir.join("Test Artist - Broken Video Song");
    let txt_path = song_folder.join("Broken Video Song.txt");
    assert!(txt_path.is_file(), "Song txt must exist in destination");

    let txt_content = fs::read_to_string(&txt_path).unwrap();
    assert!(
        !txt_content.contains("#VIDEO"),
        "#VIDEO tag must have been removed: {txt_content}"
    );
    assert!(
        txt_content.contains("#TITLE:Broken Video Song"),
        "TITLE must be intact"
    );
    assert!(
        txt_content.contains("#AUDIO:audio.wav"),
        "AUDIO must be intact"
    );
    assert!(
        txt_content.contains(": 0 4 60 Hello"),
        "Notes must be intact"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac5_vocals_and_instrumental_song_plays_guide_vocal() {
    let (_temp, store, host, manager, lib_dir) = setup_env().await;

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-vocals",
        "Vocals Song",
        "Test Artist",
    );
    let job_id = manager.start(song, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&job_id).unwrap();
        if j.state == DownloadState::Done {
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for vocals download");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let song_folder = lib_dir.join("Test Artist - Vocals Song");
    assert!(
        song_folder.join("vocals.wav").is_file(),
        "vocals.wav must exist"
    );
    assert!(
        song_folder.join("instrumental.wav").is_file(),
        "instrumental.wav must exist"
    );

    let job = manager.get(&job_id).unwrap();
    let song_id = job.song_id.unwrap();
    let record = store
        .get_song(&song_id)
        .unwrap()
        .expect("song must exist in db");
    assert!(
        record.has_vocals_stem,
        "has_vocals_stem must be true for guide vocal on Get Ready"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac6_cancel_and_retry() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    // 1. Cancel running job
    let song_hang = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-hang",
        "Hanging Song",
        "Test Artist",
    );
    let job_id1 = manager.start(song_hang, None);

    // Wait until it is Running
    let start = std::time::Instant::now();
    loop {
        if let Some(j) = manager.get(&job_id1) {
            if j.state == DownloadState::Running {
                break;
            }
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("Timed out waiting for hanging job to enter Running");
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let staging_dir = manager.cache_root().join("staging").join(&job_id1);
    assert!(
        staging_dir.exists(),
        "Staging dir should exist while running"
    );

    let cancelled = manager.cancel(&job_id1).await;
    assert!(cancelled, "cancel() must return true for running job");
    assert!(
        manager.get(&job_id1).is_none(),
        "Job must be removed from list"
    );
    assert!(
        !staging_dir.exists(),
        "Staging dir must be deleted on cancel"
    );

    // 2. Retry failed job from start
    let song_fail = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-m4a",
        "M4A Fail",
        "Test Artist",
    );
    let job_id2 = manager.start(song_fail, None);

    let start = std::time::Instant::now();
    loop {
        if let Some(j) = manager.get(&job_id2) {
            if j.state == DownloadState::Failed {
                break;
            }
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for job to fail");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let retried = manager.retry(&job_id2);
    assert!(retried, "retry() must return true for failed job");

    let job_retried = manager.get(&job_id2).unwrap();
    assert!(
        job_retried.state == DownloadState::Waiting || job_retried.state == DownloadState::Running,
        "Job must reset to Waiting or Running"
    );
    assert_eq!(
        job_retried.message, None,
        "Failed message must be cleared on retry"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_ac7_fail_notes_slow_hang_crash_messages() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    // A. slow -> succeeds
    let song_slow = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-slow",
        "Slow Song",
        "Artist",
    );
    let id_slow = manager.start(song_slow, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&id_slow).unwrap();
        if j.state == DownloadState::Done {
            break;
        }
        if j.state == DownloadState::Failed {
            panic!("Slow song should succeed but failed: {:?}", j.message);
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for slow song");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // B. fail:notes -> "Notes: Failed to download notes"
    let song_notes = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-fail:notes",
        "Fail Notes",
        "Artist",
    );
    let id_notes = manager.start(song_notes, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&id_notes).unwrap();
        if j.state == DownloadState::Failed {
            assert_eq!(
                j.message.as_deref(),
                Some("Notes: Failed to download notes")
            );
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("Timed out waiting for fail:notes");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // C. hang -> watchdog timeout "<source> stopped responding"
    // Use short timeout for test
    manager.set_progress_timeout(Duration::from_millis(200));
    let song_hang = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-hang",
        "Hang Song",
        "Artist",
    );
    let id_hang = manager.start(song_hang, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&id_hang).unwrap();
        if j.state == DownloadState::Failed {
            assert_eq!(j.message.as_deref(), Some("Fake Source stopped responding"));
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("Timed out waiting for hang watchdog timeout");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // D. crash -> "<source> stopped responding"
    let song_crash = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-crash",
        "Crash Song",
        "Artist",
    );
    let id_crash = manager.start(song_crash, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&id_crash).unwrap();
        if j.state == DownloadState::Failed {
            assert_eq!(j.message.as_deref(), Some("Fake Source stopped responding"));
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("Timed out waiting for crash");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_remove_and_clear_finished() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    let s1 = make_store_song("fake-source", "Fake Source", "fake-1", "Song 1", "Artist");
    let s2 = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-m4a",
        "M4A Fail",
        "Artist",
    );

    let id1 = manager.start(s1, None);
    let id2 = manager.start(s2, None);

    let start = std::time::Instant::now();
    loop {
        let j1 = manager.get(&id1).unwrap();
        let j2 = manager.get(&id2).unwrap();
        if j1.state == DownloadState::Done && j2.state == DownloadState::Failed {
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            panic!("Timed out waiting for jobs");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Remove failed job
    assert!(manager.remove(&id2));
    assert!(manager.get(&id2).is_none());

    // Clear finished jobs
    assert!(manager.get(&id1).is_some());
    manager.clear_finished();
    assert!(manager.get(&id1).is_none());

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_download_outlives_default_request_timeout() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;
    // Other requests keep their default, so this shows the download alone escapes it: the source takes ~3 s.
    host.set_default_request_timeout(Duration::from_secs(1));

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-long-download",
        "Long Download",
        "Artist",
    );
    let job_id = manager.start(song, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&job_id).unwrap();
        if j.state == DownloadState::Done {
            break;
        }
        if j.state == DownloadState::Failed {
            panic!(
                "Download must outlive the default request timeout, but failed: {:?}",
                j.message
            );
        }
        if start.elapsed() > Duration::from_secs(15) {
            panic!("Timed out waiting for long download");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        start.elapsed() > Duration::from_secs(1),
        "The download must run past the 1 s default"
    );

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_silent_download_still_ends_on_progress_watchdog() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;
    host.set_default_request_timeout(Duration::from_secs(1));
    manager.set_progress_timeout(Duration::from_millis(300));

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-hang",
        "Hang Song",
        "Artist",
    );
    let job_id = manager.start(song, None);

    let start = std::time::Instant::now();
    loop {
        let j = manager.get(&job_id).unwrap();
        if j.state == DownloadState::Failed {
            assert_eq!(j.message.as_deref(), Some("Fake Source stopped responding"));
            break;
        }
        if start.elapsed() > Duration::from_secs(5) {
            panic!("Timed out waiting for the progress watchdog");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_other_requests_still_time_out_at_default() {
    let (_temp, _store, host, _manager, _lib) = setup_env().await;
    host.set_default_request_timeout(Duration::from_secs(1));

    // The fake source answers "slow" searches after 2 s, past the 1 s default.
    let res = host
        .request(
            "fake-source",
            "search",
            serde_json::json!({ "query": "slow" }),
            None,
        )
        .await;
    assert_eq!(res, Err(encore_plugins::PluginError::Timeout));

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_fraction_is_one_progress_that_never_goes_down() {
    let (_temp, _store, host, manager, _lib) = setup_env().await;

    // (state, step, fraction) at every downloads_changed
    type Sample = (DownloadState, String, Option<f64>);
    let samples: Arc<Mutex<Vec<Sample>>> = Arc::new(Mutex::new(Vec::new()));
    let samples_clone = Arc::clone(&samples);
    manager.on_downloads_changed(move |jobs| {
        if let Some(j) = jobs.first() {
            samples_clone
                .lock()
                .unwrap()
                .push((j.state, j.step.clone(), j.fraction));
        }
    });

    let id = manager.start(
        make_store_song("fake-source", "Fake Source", "fake-1", "Song 1", "Artist 1"),
        None,
    );
    let start = std::time::Instant::now();
    while manager.get(&id).map(|j| j.state) != Some(DownloadState::Done) {
        assert!(start.elapsed() < Duration::from_secs(15), "timed out");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let samples = samples.lock().unwrap().clone();
    let fractions: Vec<(String, f64)> = samples
        .iter()
        .filter(|(state, _, _)| *state != DownloadState::Waiting)
        .filter_map(|(_, step, f)| f.map(|f| (step.clone(), f)))
        .collect();
    assert!(!fractions.is_empty(), "{samples:?}");
    assert!(fractions[0].1 < 0.05, "starts near 0: {samples:?}");
    for w in fractions.windows(2) {
        assert!(w[1].1 >= w[0].1, "fraction went down: {samples:?}");
    }
    for (step, f) in &fractions {
        if step != "Checking" && step != "Adding to library" {
            assert!(*f <= 0.9 + 1e-9, "plugin part above 0.9: {samples:?}");
        }
    }
    let checking = fractions
        .iter()
        .find(|(s, _)| s == "Checking")
        .expect("a Checking sample");
    assert!(checking.1 >= 0.9 - 1e-9, "{samples:?}");
    let steps: Vec<&str> = fractions.iter().map(|(s, _)| s.as_str()).collect();
    let audio = steps
        .iter()
        .position(|s| *s == "Audio")
        .expect("Audio step");
    let check = steps.iter().position(|s| *s == "Checking").unwrap();
    assert!(audio < check, "{steps:?}");
    let first_done = samples
        .iter()
        .position(|(state, _, _)| *state == DownloadState::Done)
        .expect("a Done sample");
    assert!(
        samples[..first_done]
            .iter()
            .any(|(_, _, f)| *f == Some(1.0)),
        "reaches 1 before Done: {samples:?}"
    );

    let _ = host.stop_all().await;
}

fn shelf_rows(store: &Store, shelf: &str) -> Vec<encore_store::SongSummary> {
    store
        .library_query(&encore_store::LibraryQueryArgs {
            shelf: shelf.to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 200,
        })
        .unwrap()
        .songs
}

async fn wait_for_state(manager: &DownloadManager, id: &str, state: DownloadState) {
    let start = std::time::Instant::now();
    while manager.get(id).map(|j| j.state) != Some(state) {
        if start.elapsed() > Duration::from_secs(15) {
            panic!("Timed out waiting for {state:?}: {:?}", manager.get(id));
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn test_pending_row_from_start_until_the_song_is_added() {
    let (_temp, store, host, manager, _lib) = setup_env().await;
    let added = Arc::new(Mutex::new(Vec::<SongAddedEvent>::new()));
    let added_c = Arc::clone(&added);
    manager.on_song_added(move |e| added_c.lock().unwrap().push(e));

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-1",
        "Pending Song",
        "Artist P",
    );
    let job_id = manager.start(song, None);

    for shelf in ["all", "new"] {
        let rows = shelf_rows(&store, shelf);
        let row = rows
            .iter()
            .find(|r| r.download_job_id.as_deref() == Some(job_id.as_str()))
            .unwrap_or_else(|| panic!("{shelf} must hold the pending row: {rows:?}"));
        assert_eq!(row.title, "Pending Song");
        assert!(row.pending);
        assert_eq!(row.id, format!("pending:{job_id}"));
    }

    wait_for_state(&manager, &job_id, DownloadState::Done).await;
    let song_id = manager.get(&job_id).unwrap().song_id.unwrap();
    for shelf in ["all", "new", "downloads"] {
        let rows = shelf_rows(&store, shelf);
        assert!(
            rows.iter().all(|r| r.download_job_id.is_none()),
            "{shelf} must hold no pending row after Done: {rows:?}"
        );
        if shelf != "downloads" {
            assert!(
                rows.iter().any(|r| r.id == song_id),
                "{shelf} must hold the real song"
            );
        }
    }

    let events = added.lock().unwrap().clone();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].job_id, job_id);
    assert_eq!(events[0].pending_id, format!("pending:{job_id}"));
    assert_eq!(events[0].song_id, song_id);

    let _ = host.stop_all().await;
}

#[tokio::test]
async fn test_failed_row_moves_to_downloads_retry_remove_and_cancel() {
    let (_temp, store, host, manager, _lib) = setup_env().await;
    let row_in = |shelf: &str, id: &str| {
        shelf_rows(&store, shelf)
            .into_iter()
            .find(|r| r.download_job_id.as_deref() == Some(id))
    };

    let song = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-m4a",
        "M4A Fail",
        "Artist F",
    );
    let job_id = manager.start(song, None);
    wait_for_state(&manager, &job_id, DownloadState::Failed).await;

    let failed = row_in("downloads", &job_id).expect("failed row in Downloads");
    assert!(!failed.pending);
    assert!(
        failed.broken_reason.is_some(),
        "failed row carries the message"
    );
    assert!(
        row_in("all", &job_id).is_none(),
        "failed row only in Downloads"
    );

    assert!(manager.retry(&job_id));
    let back = row_in("all", &job_id).expect("retry brings the row back as pending");
    assert!(back.pending);

    wait_for_state(&manager, &job_id, DownloadState::Failed).await;
    assert!(manager.remove(&job_id));
    assert!(
        row_in("downloads", &job_id).is_none(),
        "remove deletes the row"
    );

    let hang = make_store_song(
        "fake-source",
        "Fake Source",
        "fake-hang",
        "Hang",
        "Artist H",
    );
    let hang_id = manager.start(hang, None);
    assert!(row_in("all", &hang_id).is_some());
    assert!(manager.cancel(&hang_id).await);
    assert!(
        row_in("downloads", &hang_id).is_none(),
        "cancel deletes the row"
    );
    assert!(row_in("all", &hang_id).is_none(), "cancel deletes the row");

    let _ = host.stop_all().await;
}

#[test]
fn test_app_start_clears_leftover_pending_rows() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    {
        let store = Store::open(&db_path).unwrap();
        for job in ["leftover-1", "leftover-2"] {
            store
                .insert_pending_song(&encore_store::PendingSong {
                    job_id: job.to_string(),
                    title: "Left".to_string(),
                    artist: "Over".to_string(),
                    year: None,
                    genre: None,
                    is_duet: false,
                    has_video: false,
                    cover_path: None,
                })
                .unwrap();
        }
        store.set_pending_failed("leftover-2", "boom").unwrap();
        assert_eq!(shelf_rows(&store, "downloads").len(), 2);
    }
    // The app's store setup (lib.rs) opens the store and clears what jobs left behind.
    let store = Store::open(&db_path).unwrap();
    assert_eq!(store.clear_pending().unwrap(), 2);
    assert!(shelf_rows(&store, "downloads").is_empty());
    assert!(shelf_rows(&store, "all").is_empty());
}
