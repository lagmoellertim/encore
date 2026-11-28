//! Songs on their way (doc-33 part 9): pending and failed rows in the library's songs table.

use encore_store::{
    execute_rescan, LibraryPositionArgs, LibraryQueryArgs, LibrarySectionArgs, PendingSong,
    ScannedFileInfo, SongPrefsRecord, SongRecord, SongStatus, Store,
};

fn make_song(id: &str, title: &str, year: u32, added_at: i64) -> SongRecord {
    SongRecord {
        id: id.to_string(),
        notes_fingerprint: format!("fp_{id}"),
        meta_key: format!("meta_{id}"),
        folder: format!("/songs/{id}"),
        txt_path: format!("/songs/{id}/song.txt"),
        title: title.to_string(),
        artist: "Band".to_string(),
        year: Some(year),
        genre: Some("Pop".to_string()),
        language: None,
        edition: None,
        duration_ms: 180000.0,
        parts: 2,
        is_duet: true,
        has_video: false,
        has_golden: false,
        has_vocals_stem: false,
        preview_start_ms: Some(1000.0),
        cover_path: None,
        audio_path: format!("/songs/{id}/audio.mp3"),
        video_path: None,
        txt_mtime: 1000,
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
        sort_artist: Some("band".to_string()),
        stems_by: None,
        stems_skipped: false,
        stems_bytes: 0,
        stems_vocals_file: None,
        stems_instrumental_file: None,
    }
}

fn pending(job: &str, title: &str) -> PendingSong {
    PendingSong {
        job_id: job.to_string(),
        title: title.to_string(),
        artist: "Band".to_string(),
        year: Some(2001),
        genre: Some("Pop".to_string()),
        is_duet: true,
        has_video: true,
        cover_path: Some("/covers/bravo.jpg".to_string()),
    }
}

fn ids(store: &Store, shelf: &str, sort: &str) -> Vec<String> {
    let res = store
        .library_query(&LibraryQueryArgs {
            shelf: shelf.to_string(),
            sort: sort.to_string(),
            text: None,
            offset: 0,
            limit: 100,
        })
        .unwrap();
    assert_eq!(res.total as usize, res.songs.len(), "{shelf} total");
    res.songs.into_iter().map(|s| s.id).collect()
}

fn shelf_count(store: &Store, id: &str) -> Option<u32> {
    store
        .library_shelves()
        .unwrap()
        .into_iter()
        .find(|s| s.id == id)
        .map(|s| s.count)
}

fn search_ids(store: &Store, text: &str) -> Vec<String> {
    store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some(text.to_string()),
            offset: 0,
            limit: 100,
        })
        .unwrap()
        .songs
        .into_iter()
        .map(|s| s.id)
        .collect()
}

const P: &str = "pending:job1";

/// Alpha and Charlie are finished songs, sung and favourited; Bravo is on its way.
fn setup() -> Store {
    let store = Store::open_in_memory().unwrap();
    let now = chrono::Utc::now().timestamp();
    store
        .insert_song(&make_song("a", "Alpha", 1999, 1000))
        .unwrap();
    store
        .insert_song(&make_song("c", "Charlie", 2005, now - 100))
        .unwrap();
    store
        .insert_pending_song(&pending("job1", "Bravo"))
        .unwrap();
    // A pending row can't be a favourite or played, but even if one was, those shelves leave it out.
    for id in ["a", "c", P] {
        store.favorite_set(id, true).unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: id.to_string(),
                last_key: 0,
                last_setup: None,
                play_count: 0,
                last_played_at: Some(now),
            })
            .unwrap();
    }
    // Alpha has been sung, so Never sung holds Charlie and Bravo.
    store
        .upsert_song_prefs(&SongPrefsRecord {
            song_id: "a".to_string(),
            last_key: 0,
            last_setup: None,
            play_count: 3,
            last_played_at: Some(now),
        })
        .unwrap();
    store
}

#[test]
fn pending_row_shows_where_a_finished_song_would() {
    let store = setup();

    assert_eq!(ids(&store, "all", "title"), vec!["a", P, "c"]);
    assert_eq!(ids(&store, "new", "added")[0], P);
    assert_eq!(ids(&store, "all", "added")[0], P);
    assert!(ids(&store, "never_sung", "title").contains(&P.to_string()));
    assert!(ids(&store, "duets", "title").contains(&P.to_string()));
    assert!(ids(&store, "decade:2000", "title").contains(&P.to_string()));
    assert_eq!(ids(&store, "all", "year_desc"), vec!["c", P, "a"]);

    let song = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 1,
            limit: 1,
        })
        .unwrap()
        .songs
        .remove(0);
    assert_eq!(song.id, P);
    assert!(song.pending);
    assert_eq!(song.download_job_id.as_deref(), Some("job1"));
    assert_eq!(song.year, Some(2001));
    assert!(song.is_duet && song.has_video);
    assert_eq!(song.cover.as_deref(), Some("/covers/bravo.jpg"));
    let finished = &store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 1,
        })
        .unwrap()
        .songs[0];
    assert!(!finished.pending && finished.download_job_id.is_none());

    assert_eq!(shelf_count(&store, "all"), Some(3));
    assert_eq!(shelf_count(&store, "new"), Some(2));
    assert_eq!(shelf_count(&store, "duets"), Some(3));
    assert_eq!(shelf_count(&store, "never_sung"), Some(2));
    assert_eq!(shelf_count(&store, "decade:2000"), Some(2));
    assert_eq!(shelf_count(&store, "genre:Pop"), Some(3));
    assert_eq!(shelf_count(&store, "downloads"), Some(1));

    let sections = store
        .library_sections(&LibrarySectionArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
        })
        .unwrap();
    let labels: Vec<(String, u32, u32)> = sections
        .into_iter()
        .map(|s| (s.label, s.offset, s.count))
        .collect();
    assert_eq!(
        labels,
        vec![("A".into(), 0, 1), ("B".into(), 1, 1), ("C".into(), 2, 1)]
    );
    assert_eq!(
        store.library_letters("all", "title").unwrap(),
        vec!["A", "B", "C"]
    );

    let pos = |shelf: &str, sort: &str| {
        store
            .library_song_position(&LibraryPositionArgs {
                song_id: P.to_string(),
                shelf: shelf.to_string(),
                sort: sort.to_string(),
            })
            .unwrap()
    };
    assert_eq!(pos("all", "title"), Some(1));
    assert_eq!(pos("new", "added"), Some(0));
}

#[test]
fn pending_row_stays_out_of_favorites_recent_search_and_random() {
    let store = setup();

    assert_eq!(ids(&store, "favorites", "title"), vec!["a", "c"]);
    assert_eq!(ids(&store, "recent", "title"), vec!["a", "c"]);
    assert_eq!(shelf_count(&store, "favorites"), Some(2));
    assert_eq!(shelf_count(&store, "recent"), Some(2));
    assert!(search_ids(&store, "Bravo").is_empty());
    assert_eq!(search_ids(&store, "Alpha"), vec!["a"]);
    for _ in 0..50 {
        let pick = store.library_random_song("all", None).unwrap().unwrap();
        assert_ne!(pick, P);
    }
    assert_eq!(store.library_random_song("downloads", None).unwrap(), None);
}

#[test]
fn failed_waiting_remove_and_clear() {
    let store = setup();

    assert!(store
        .set_pending_failed("job1", "Audio: No audio found")
        .unwrap());
    for shelf in ["all", "new", "never_sung", "duets", "favorites", "recent"] {
        assert!(
            !ids(&store, shelf, "title").contains(&P.to_string()),
            "{shelf}"
        );
    }
    assert_eq!(shelf_count(&store, "all"), Some(2));
    assert!(search_ids(&store, "Bravo").is_empty());
    let downloads = store
        .library_query(&LibraryQueryArgs {
            shelf: "downloads".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(downloads.total, 1);
    assert_eq!(downloads.songs[0].id, P);
    assert!(!downloads.songs[0].pending);
    assert_eq!(downloads.songs[0].download_job_id.as_deref(), Some("job1"));
    assert_eq!(
        downloads.songs[0].broken_reason.as_deref(),
        Some("Audio: No audio found")
    );
    assert_eq!(
        store.get_song(P).unwrap().unwrap().status,
        SongStatus::Failed
    );

    assert!(store.set_pending_waiting("job1").unwrap());
    assert_eq!(ids(&store, "all", "title"), vec!["a", P, "c"]);
    assert_eq!(store.get_song(P).unwrap().unwrap().broken_reason, None);

    assert!(store.remove_pending("job1").unwrap());
    assert!(store.get_song(P).unwrap().is_none());
    assert_eq!(shelf_count(&store, "downloads"), None);

    store
        .insert_pending_song(&pending("job2", "Delta"))
        .unwrap();
    store.insert_pending_song(&pending("job3", "Echo")).unwrap();
    store.set_pending_failed("job3", "Failed").unwrap();
    assert_eq!(store.clear_pending().unwrap(), 2);
    assert_eq!(ids(&store, "all", "title"), vec!["a", "c"]);
    assert_eq!(shelf_count(&store, "downloads"), None);
    // Finished songs survive.
    assert!(store.get_song("a").unwrap().is_some());
}

#[test]
fn downloads_lists_pending_before_failed_in_added_order() {
    let store = Store::open_in_memory().unwrap();
    assert_eq!(shelf_count(&store, "downloads"), None);
    store
        .insert_song(&make_song("a", "Alpha", 1999, 1000))
        .unwrap();
    assert_eq!(shelf_count(&store, "downloads"), None);

    for (job, title) in [
        ("j1", "Zulu"),
        ("j2", "Yankee"),
        ("j3", "Xray"),
        ("j4", "Whiskey"),
    ] {
        store.insert_pending_song(&pending(job, title)).unwrap();
    }
    // Same-second inserts: give each its own added_at so the order is the add order.
    store
        .with_conn(|conn| {
            for (i, job) in ["j1", "j2", "j3", "j4"].iter().enumerate() {
                conn.execute(
                    "UPDATE songs SET added_at = ?1 WHERE download_job_id = ?2;",
                    rusqlite::params![2000 + i as i64, job],
                )?;
            }
            Ok(())
        })
        .unwrap();
    store.set_pending_failed("j1", "Failed").unwrap();
    store.set_pending_failed("j3", "Failed").unwrap();

    assert_eq!(
        ids(&store, "downloads", "title"),
        vec!["pending:j2", "pending:j4", "pending:j1", "pending:j3"]
    );
    assert_eq!(shelf_count(&store, "downloads"), Some(4));
    let shelves = store.library_shelves().unwrap();
    assert_eq!(
        shelves.last().unwrap().id,
        "downloads",
        "Downloads is the last shelf"
    );
    assert!(store
        .library_sections(&LibrarySectionArgs {
            shelf: "downloads".to_string(),
            sort: "title".to_string(),
            text: None,
        })
        .unwrap()
        .is_empty());
    assert_eq!(
        store
            .library_song_position(&LibraryPositionArgs {
                song_id: "pending:j1".to_string(),
                shelf: "downloads".to_string(),
                sort: "title".to_string(),
            })
            .unwrap(),
        Some(2)
    );
}

#[test]
fn rescan_leaves_pending_and_failed_rows_alone() {
    let store = Store::open_in_memory().unwrap();
    store.insert_pending_song(&pending("j1", "Bravo")).unwrap();
    store.insert_pending_song(&pending("j2", "Delta")).unwrap();
    store.set_pending_failed("j2", "Failed").unwrap();
    let before = store.get_all_songs().unwrap();

    let scanned: Vec<ScannedFileInfo> = Vec::new();
    let result = execute_rescan(&store, &scanned, chrono::Utc::now().timestamp(), |_| {
        Err("no files".to_string())
    })
    .unwrap();
    assert_eq!(result.missing, 0);
    assert_eq!(result.pruned, 0);
    assert!(result.actions.is_empty(), "{:?}", result.actions);

    assert_eq!(store.get_all_songs().unwrap(), before);
}
