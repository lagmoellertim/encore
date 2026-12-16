use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tempfile::tempdir;

use encore_plugins::sources::StoreFilters;
use encore_plugins::{PluginHost, PluginPaths, SourceManager, StoreCover};
use encore_store::{SongRecord, SongStatus, Store};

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

fn package_fake_source(
    zip_path: &Path,
    id: &str,
    name: &str,
    delay_search_ms: u64,
    simulate_readiness: &str,
) {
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
default = "{delay_search_ms}"

[[options]]
key = "simulate_readiness"
type = "text"
label = "Simulate Readiness"
default = "{simulate_readiness}"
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

#[tokio::test]
async fn test_fake_source_newest_pagination_query_and_versions() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    let host = PluginHost::new(paths.clone(), store.clone());
    let source_mgr = SourceManager::new(host.clone(), store.clone(), &paths.cache_root);

    // Install and enable fake-source plugin
    let zip_path = temp.path().join("fake_source.zip");
    package_fake_source(&zip_path, "fake-source", "Fake Source", 0, "ready");
    host.install_zip(&zip_path)
        .await
        .expect("install fake-source");
    host.set_enabled("fake-source", true)
        .await
        .expect("enable fake-source");

    // Acceptance criterion 1:
    // With the fake source ready, search(sort: newest) returns its newest 30 with a next cursor;
    // the next page continues without repeats.
    let page1 = source_mgr
        .search(
            None,
            Some("newest"),
            None,
            Some(30),
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .expect("search page 1");

    assert_eq!(page1.songs.len(), 30, "first page must return 30 songs");
    assert!(page1.more, "first page must indicate more items available");
    assert!(
        page1.next_cursor.is_some(),
        "first page must have a next cursor"
    );

    let cursor = page1.next_cursor.as_deref().unwrap();
    let shelf = source_mgr
        .shelf("newest", None, None::<fn(Vec<StoreCover>)>)
        .await
        .unwrap();
    assert_eq!(shelf.next_cursor, page1.next_cursor);
    let decade = source_mgr
        .filtered_page(
            &StoreFilters {
                decade: Some(1970),
                ..Default::default()
            },
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .unwrap();
    assert!(!decade.more, "fallback scan reached the end of the catalog");
    let rock = source_mgr
        .filtered_page(
            &StoreFilters {
                language: Some("en".into()),
                genre: Some("Rock".into()),
                ..Default::default()
            },
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .unwrap();
    assert!(!rock.more, "fallback scan should finish in one page");
    assert!(!rock.songs.is_empty());
    assert!(rock
        .songs
        .iter()
        .all(|song| song.genre.as_deref() == Some("Rock")));
    assert!(decade
        .songs
        .iter()
        .any(|song| song.title == "Dancing Queen"));
    assert!(decade
        .songs
        .iter()
        .all(|song| song.year.is_some_and(|year| (1970..1980).contains(&year))));
    let page2 = source_mgr
        .search(
            None,
            Some("newest"),
            Some(cursor),
            Some(30),
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .expect("search page 2");

    assert_eq!(
        page2.songs.len(),
        9,
        "second page returns remaining songs (39 grouped songs out of 40 uploads)"
    );
    assert!(!page2.more, "second page must indicate no more items");
    assert!(
        page2.next_cursor.is_none(),
        "second page must have no next cursor"
    );

    // Check no repeats across page 1 and page 2
    let mut seen_keys = std::collections::HashSet::new();
    for s in &page1.songs {
        assert!(
            seen_keys.insert(s.key.clone()),
            "duplicate song key in page 1: {}",
            s.key
        );
    }
    for s in &page2.songs {
        assert!(
            seen_keys.insert(s.key.clone()),
            "repeat song key in page 2: {}",
            s.key
        );
    }

    // Acceptance criterion 2:
    // search(query: "queen") finds "Bohemian Rhapsody" by Queen when the fake source matches it,
    // and a not-ready source is never asked.
    let queen_res = source_mgr
        .search(Some("queen"), None, None, None, None::<fn(Vec<StoreCover>)>)
        .await
        .expect("search queen");

    assert!(!queen_res.songs.is_empty(), "must find queen songs");
    let bohemian = queen_res
        .songs
        .iter()
        .find(|s| s.title == "Bohemian Rhapsody" && s.artist == "Queen");
    assert!(bohemian.is_some(), "must find Bohemian Rhapsody by Queen");

    // Acceptance criterion 3:
    // Two uploads of one song on one source come back as one row with two versions, best-rated first.
    let bohemian_song = bohemian.unwrap();
    assert_eq!(
        bohemian_song.versions.len(),
        2,
        "must group two uploads into one row with two versions"
    );
    assert_eq!(bohemian_song.versions[0].result_id, "fake-queen-1");
    assert_eq!(bohemian_song.versions[0].rating, Some(0.95));
    assert_eq!(bohemian_song.versions[1].result_id, "fake-queen-2");
    assert_eq!(bohemian_song.versions[1].rating, Some(0.65));
    assert!(
        bohemian_song.versions[0].rating > bohemian_song.versions[1].rating,
        "best-rated version must lead"
    );

    // Verify not-ready source is never asked
    // Install a second source that reports not ready
    let unready_zip = temp.path().join("unready.zip");
    package_fake_source(
        &unready_zip,
        "unready-source",
        "Unready Source",
        0,
        "not_ready",
    );
    host.install_zip(&unready_zip)
        .await
        .expect("install unready");
    host.set_enabled("unready-source", true)
        .await
        .expect("enable unready");

    // Trigger process start so readiness is loaded from initialize response
    let _ = host
        .request(
            "unready-source",
            "search",
            serde_json::json!({"limit": 1}),
            None,
        )
        .await;

    let ready_list = source_mgr.ready_sources();
    assert!(
        !ready_list.iter().any(|s| s.id == "unready-source"),
        "not ready source must be excluded from ready_sources"
    );
}

#[tokio::test]
async fn test_in_library_matching() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    // Insert a song into the library with title "Bohemian Rhapsody" and artist "Queen"
    let lib_song = SongRecord {
        id: "lib-queen-song-123".to_string(),
        notes_fingerprint: "fp123".to_string(),
        meta_key: "queen:bohemian_rhapsody:1".to_string(),
        folder: "Queen - Bohemian Rhapsody".to_string(),
        txt_path: "song.txt".to_string(),
        title: "Bohemian Rhapsody".to_string(),
        artist: "Queen".to_string(),
        year: Some(1975),
        genre: Some("Rock".to_string()),
        language: Some("en".to_string()),
        edition: None,
        duration_ms: 354000.0,
        parts: 1,
        is_duet: false,
        has_video: true,
        has_golden: true,
        has_vocals_stem: false,
        preview_start_ms: Some(0.0),
        cover_path: None,
        audio_path: "audio.mp3".to_string(),
        video_path: None,
        txt_mtime: 123456,
        added_at: 123456,
        broken_reason: None,
        status: SongStatus::Ok,
        missing_since: None,
        duplicate_of: None,
        creator: Some("SsX".to_string()),
        p1_name: None,
        p2_name: None,
        screen_color: None,
        sort_title: Some("bohemian rhapsody".to_string()),
        sort_artist: Some("queen".to_string()),
        stems_by: None,
        stems_skipped: false,
        stems_bytes: 0,
        stems_vocals_file: None,
        stems_instrumental_file: None,
    };
    store.insert_song(&lib_song).expect("insert library song");

    let host = PluginHost::new(paths.clone(), store.clone());
    let source_mgr = SourceManager::new(host.clone(), store.clone(), &paths.cache_root);

    let zip_path = temp.path().join("fake_source.zip");
    package_fake_source(&zip_path, "fake-source", "Fake Source", 0, "ready");
    host.install_zip(&zip_path).await.expect("install");
    host.set_enabled("fake-source", true).await.expect("enable");

    // Acceptance criterion 4:
    // A song whose normalised title and artist match a library song has inLibrary set to that song's id
    let search_res = source_mgr
        .search(Some("queen"), None, None, None, None::<fn(Vec<StoreCover>)>)
        .await
        .expect("search queen");

    let bohemian = search_res
        .songs
        .iter()
        .find(|s| s.title == "Bohemian Rhapsody")
        .expect("found bohemian");
    assert_eq!(
        bohemian.in_library,
        Some("lib-queen-song-123".to_string()),
        "inLibrary must be set to the matching library song id"
    );

    // Another song not in library
    let other_search = source_mgr
        .search(
            Some("dancing"),
            None,
            None,
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .expect("search abba");
    let dancing_queen = other_search
        .songs
        .iter()
        .find(|s| s.title == "Dancing Queen")
        .expect("found dancing queen");
    assert_eq!(
        dancing_queen.in_library, None,
        "song not in library must have inLibrary as None"
    );
}

#[tokio::test]
async fn test_cover_caching_and_color_callback() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    let host = PluginHost::new(paths.clone(), store.clone());
    let source_mgr = SourceManager::new(host.clone(), store.clone(), &paths.cache_root);

    let zip_path = temp.path().join("fake_source.zip");
    package_fake_source(&zip_path, "fake-source", "Fake Source", 0, "ready");
    host.install_zip(&zip_path).await.expect("install");
    host.set_enabled("fake-source", true).await.expect("enable");

    // Acceptance criterion 6:
    // Covers of a page arrive through the callback with their colour;
    // a second request for the same page reads them from the cache without fetching.
    let delivered_covers: Arc<Mutex<Vec<StoreCover>>> = Arc::new(Mutex::new(Vec::new()));
    let delivered_clone = Arc::clone(&delivered_covers);

    let page1 = source_mgr
        .search(
            None,
            Some("newest"),
            None,
            Some(30),
            Some(move |covers: Vec<StoreCover>| {
                delivered_clone.lock().unwrap().extend(covers);
            }),
        )
        .await
        .expect("search page 1");

    assert!(!page1.songs.is_empty());

    // Wait for async cover processing
    let start_wait = Instant::now();
    while delivered_covers.lock().unwrap().is_empty()
        && start_wait.elapsed() < Duration::from_secs(5)
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let first_covers = delivered_covers.lock().unwrap().clone();
    assert!(
        !first_covers.is_empty(),
        "covers must arrive through the callback"
    );
    for c in &first_covers {
        assert!(
            c.color.starts_with('#'),
            "cover color must be hex format, got {}",
            c.color
        );
    }

    let initial_fetch_count = source_mgr.covers().fetch_count();
    assert!(
        initial_fetch_count > 0,
        "covers must have been fetched on first request"
    );

    // Second request for the same page
    let delivered_second: Arc<Mutex<Vec<StoreCover>>> = Arc::new(Mutex::new(Vec::new()));
    let delivered_second_clone = Arc::clone(&delivered_second);

    let _page1_second = source_mgr
        .search(
            None,
            Some("newest"),
            None,
            Some(30),
            Some(move |covers: Vec<StoreCover>| {
                delivered_second_clone.lock().unwrap().extend(covers);
            }),
        )
        .await
        .expect("search page 1 second time");

    let start_wait2 = Instant::now();
    while delivered_second.lock().unwrap().is_empty()
        && start_wait2.elapsed() < Duration::from_secs(5)
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let second_covers = delivered_second.lock().unwrap().clone();
    assert_eq!(second_covers.len(), first_covers.len());

    let second_fetch_count = source_mgr.covers().fetch_count();
    assert_eq!(
        second_fetch_count, initial_fetch_count,
        "second request for same page must read from cache without fetching (fetch count must not increase)"
    );
}

#[tokio::test]
async fn test_slow_source_left_out_at_15s_timeout() {
    let temp = tempdir().unwrap();
    let db_path = temp.path().join("encore.db");
    let store = Store::open(&db_path).unwrap();

    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();

    let host = PluginHost::new(paths.clone(), store.clone());
    let source_mgr = SourceManager::new(host.clone(), store.clone(), &paths.cache_root);

    // Source 1: fast source (0ms delay)
    let zip1 = temp.path().join("fast.zip");
    package_fake_source(&zip1, "fake-fast", "Fast Source", 0, "ready");
    host.install_zip(&zip1).await.expect("install fast");
    host.set_enabled("fake-fast", true)
        .await
        .expect("enable fast");

    // Source 2: slow source (answers after 20 s delay)
    let zip2 = temp.path().join("slow.zip");
    package_fake_source(&zip2, "fake-slow", "Slow Source", 20000, "ready");
    host.install_zip(&zip2).await.expect("install slow");
    host.set_enabled("fake-slow", true)
        .await
        .expect("enable slow");

    // Acceptance criterion 5:
    // A second fake source that answers after 20 s is left out of that search,
    // and the first source's results still arrive at 15 s.
    let start = Instant::now();
    let res = source_mgr
        .search(
            None,
            Some("newest"),
            None,
            Some(30),
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .expect("search with slow source");
    let elapsed = start.elapsed();

    assert!(
        elapsed >= Duration::from_millis(14500) && elapsed <= Duration::from_millis(18000),
        "search must return at ~15s timeout, took {:?}",
        elapsed
    );

    assert!(!res.songs.is_empty(), "first source results must arrive");
    assert!(
        res.songs.iter().all(|s| s.source_id == "fake-fast"),
        "slow source must be left out, all songs should be from fast source"
    );
}

#[tokio::test]
async fn test_search_excluding_in_library_keeps_paging() {
    let temp = tempdir().unwrap();
    let store = Store::open(temp.path().join("encore.db")).unwrap();
    let paths = PluginPaths {
        plugins_root: temp.path().join("plugins"),
        data_root: temp.path().join("data"),
        cache_root: temp.path().join("cache"),
        logs_root: temp.path().join("logs"),
    };
    fs::create_dir_all(&paths.plugins_root).unwrap();
    let host = PluginHost::new(paths.clone(), store.clone());
    let source_mgr = SourceManager::new(host.clone(), store.clone(), &paths.cache_root);
    let zip_path = temp.path().join("fake_source.zip");
    package_fake_source(&zip_path, "fake-source", "Fake Source", 0, "ready");
    host.install_zip(&zip_path).await.expect("install");
    host.set_enabled("fake-source", true).await.expect("enable");

    // Put the first song of the first page in the library.
    let plain = source_mgr
        .search_excluding(
            None,
            None,
            Some(10),
            false,
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .expect("search");
    assert!(plain.more, "the fake source has more than one page");
    let first = plain.songs[0].clone();
    let mut record = library_record("lib-1", &first.title, &first.artist);
    record.txt_path = "a.txt".to_string();
    store.insert_song(&record).expect("insert library song");

    let with = source_mgr
        .search_excluding(
            None,
            None,
            Some(10),
            false,
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .unwrap();
    assert_eq!(with.songs[0].in_library.as_deref(), Some("lib-1"));

    let without = source_mgr
        .search_excluding(
            None,
            None,
            Some(10),
            true,
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .unwrap();
    assert!(
        without.songs.iter().all(|s| s.key != first.key),
        "the song in the library is left out"
    );
    assert_eq!(without.songs.len(), with.songs.len() - 1);
    assert!(without.more, "paging still goes on");
    let cursor = without.next_cursor.clone().expect("a next cursor");
    let page2 = source_mgr
        .search_excluding(
            None,
            Some(&cursor),
            Some(10),
            true,
            None,
            None::<fn(Vec<StoreCover>)>,
        )
        .await
        .unwrap();
    assert!(!page2.songs.is_empty(), "the next page still comes");
    assert!(page2.songs.iter().all(|s| s.in_library.is_none()));
}

fn library_record(id: &str, title: &str, artist: &str) -> SongRecord {
    SongRecord {
        id: id.to_string(),
        notes_fingerprint: format!("fp-{id}"),
        meta_key: format!("meta-{id}"),
        folder: id.to_string(),
        txt_path: format!("{id}.txt"),
        title: title.to_string(),
        artist: artist.to_string(),
        year: None,
        genre: None,
        language: None,
        edition: None,
        duration_ms: 1000.0,
        parts: 1,
        is_duet: false,
        has_video: false,
        has_golden: false,
        has_vocals_stem: false,
        preview_start_ms: None,
        cover_path: None,
        audio_path: "audio.mp3".to_string(),
        video_path: None,
        txt_mtime: 1,
        added_at: 1,
        broken_reason: None,
        status: SongStatus::Ok,
        missing_since: None,
        duplicate_of: None,
        creator: None,
        p1_name: None,
        p2_name: None,
        screen_color: None,
        sort_title: None,
        sort_artist: None,
        stems_by: None,
        stems_skipped: false,
        stems_bytes: 0,
        stems_vocals_file: None,
        stems_instrumental_file: None,
    }
}
