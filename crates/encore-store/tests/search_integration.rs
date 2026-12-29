use encore_store::{LibraryQueryArgs, SongPrefsRecord, SongRecord, SongStatus, Store};

fn slice_utf16(s: &str, start: usize, end: usize) -> String {
    let utf16: Vec<u16> = s.encode_utf16().collect();
    String::from_utf16_lossy(&utf16[start..end])
}

fn make_song(
    id: &str,
    title: &str,
    artist: &str,
    status: SongStatus,
    broken_reason: Option<&str>,
    duplicate_of: Option<&str>,
) -> SongRecord {
    SongRecord {
        id: id.to_string(),
        notes_fingerprint: format!("fp_{}", id),
        meta_key: format!("meta_{}", id),
        folder: format!("/songs/{}", id),
        txt_path: format!("/songs/{}/song.txt", id),
        title: title.to_string(),
        artist: artist.to_string(),
        year: Some(2000),
        genre: Some("Pop".to_string()),
        language: Some("English".to_string()),
        edition: None,
        duration_ms: 180000.0,
        parts: 1,
        is_duet: false,
        has_video: false,
        has_golden: false,
        has_vocals_stem: false,
        preview_start_ms: None,
        cover_path: None,
        audio_path: format!("/songs/{}/audio.mp3", id),
        video_path: None,
        txt_mtime: 1000,
        added_at: 1000,
        broken_reason: broken_reason.map(str::to_string),
        status,
        missing_since: None,
        duplicate_of: duplicate_of.map(str::to_string),
        creator: None,
        p1_name: None,
        p2_name: None,
        screen_color: None,
        sort_title: Some(title.to_lowercase()),
        sort_artist: Some(artist.to_lowercase()),
        stems_by: None,
        stems_skipped: false,
        stems_bytes: 0,
        stems_vocals_file: None,
        stems_instrumental_file: None,
    }
}

#[test]
fn rank_matches_before_play_count_and_paginate_after_ranking() {
    let store = Store::open_in_memory().unwrap();
    for (id, title, artist, plays) in [
        ("partial", "McQueen", "Band", 500),
        ("typo", "Quean", "Band", 600),
        ("title_word", "Dancing Queen", "ABBA", 400),
        ("artist_word", "Go", "Queens of the Stone Age", 300),
        ("title", "Queen", "Band", 200),
        ("artist", "Radio Ga Ga", "Queen", 1),
        ("popular", "We Will Rock You", "Queen", 2),
        ("alpha", "Bohemian Rhapsody", "Queen", 1),
        ("near", "Bohemin Song", "Band", 5),
        ("far", "Bohemia Song", "Band", 100),
    ] {
        store
            .insert_song(&make_song(id, title, artist, SongStatus::Ok, None, None))
            .unwrap();
        store
            .upsert_song_prefs(&SongPrefsRecord {
                song_id: id.into(),
                last_key: 0,
                last_setup: None,
                play_count: plays,
                last_played_at: None,
            })
            .unwrap();
    }
    let ids = |query: &str, offset, limit| {
        store
            .library_query(&LibraryQueryArgs {
                shelf: "all".into(),
                sort: "relevance".into(),
                text: Some(query.into()),
                offset,
                limit,
            })
            .unwrap()
            .songs
            .into_iter()
            .map(|s| s.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("queen", 0, 4), ["popular", "alpha", "artist", "title"]);
    assert_eq!(
        ids("queen", 4, 4),
        ["title_word", "artist_word", "partial", "typo"]
    );
    assert_eq!(ids("bohemain", 0, 5), ["near", "alpha", "far"]);
}

#[test]
fn test_search_all_acceptance_criteria() {
    let store = Store::open_in_memory().unwrap();

    // Setup library
    // s1: Dancing Queen by ABBA
    let s1 = make_song("s1", "Dancing Queen", "ABBA", SongStatus::Ok, None, None);
    store.insert_song(&s1).unwrap();
    store
        .index_song_fts(
            &s1.id,
            &s1.title,
            &s1.artist,
            "Friday night and the lights are low",
        )
        .unwrap();

    // s2: Déjà Vu by Beyoncé
    let s2 = make_song("s2", "Déjà Vu", "Beyoncé", SongStatus::Ok, None, None);
    store.insert_song(&s2).unwrap();
    store
        .index_song_fts(&s2.id, &s2.title, &s2.artist, "Bass high hat 808")
        .unwrap();

    // s3: Don't Stop Me Now by Queen
    let s3 = make_song(
        "s3",
        "Don't Stop Me Now",
        "Queen",
        SongStatus::Ok,
        None,
        None,
    );
    store.insert_song(&s3).unwrap();
    store
        .index_song_fts(
            &s3.id,
            &s3.title,
            &s3.artist,
            "Tonight I'm gonna have myself a real good time",
        )
        .unwrap();

    // s4: Bohemian Rhapsody by Queen
    let s4 = make_song(
        "s4",
        "Bohemian Rhapsody",
        "Queen",
        SongStatus::Ok,
        None,
        None,
    );
    store.insert_song(&s4).unwrap();
    store
        .index_song_fts(
            &s4.id,
            &s4.title,
            &s4.artist,
            "Scaramouche Scaramouche will you do the Fandango",
        )
        .unwrap();

    // s5: Broken Track by Queen (broken song with broken_reason)
    let s5 = make_song(
        "s5",
        "Broken Track",
        "Queen",
        SongStatus::Ok,
        Some("Audio file unreadable"),
        None,
    );
    store.insert_song(&s5).unwrap();

    // s6: Dancing Queen (Duplicate) by ABBA (duplicate of s1)
    let s6 = make_song(
        "s6",
        "Dancing Queen (Dupe)",
        "ABBA",
        SongStatus::Duplicate,
        None,
        Some("s1"),
    );
    store.insert_song(&s6).unwrap();

    // s7: Missing Track by ABBA
    let s7 = make_song(
        "s7",
        "Missing Song",
        "ABBA",
        SongStatus::Missing,
        None,
        None,
    );
    store.insert_song(&s7).unwrap();

    // s8: Waterloo by ABBA (more plays than s1)
    let s8 = make_song("s8", "Waterloo", "ABBA", SongStatus::Ok, None, None);
    store.insert_song(&s8).unwrap();
    store
        .index_song_fts(
            &s8.id,
            &s8.title,
            &s8.artist,
            "My my at Waterloo Napoleon did surrender",
        )
        .unwrap();

    store
        .upsert_song_prefs(&SongPrefsRecord {
            song_id: "s8".to_string(),
            last_key: 0,
            last_setup: None,
            play_count: 50,
            last_played_at: Some(2000),
        })
        .unwrap();

    store
        .upsert_song_prefs(&SongPrefsRecord {
            song_id: "s1".to_string(),
            last_key: 0,
            last_setup: None,
            play_count: 5,
            last_played_at: Some(1000),
        })
        .unwrap();

    // --- Criterion 1 & 6: 'beyonce' finds Beyoncé and 'eja' finds Déjà Vu as a word part; 'dont' finds Don't Stop Me Now
    // Also tests match ranges indexing into original string
    let q_bey = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("beyonce".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_bey.total, 1);
    assert_eq!(q_bey.songs[0].id, "s2");
    assert!(!q_bey.songs[0].artist_matches.is_empty());
    let r_bey = q_bey.songs[0].artist_matches[0];
    assert_eq!(
        slice_utf16(&q_bey.songs[0].artist, r_bey.0, r_bey.1),
        "Beyoncé"
    );

    let q_eja = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("eja".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_eja.total, 1);
    assert_eq!(q_eja.songs[0].id, "s2");
    assert!(!q_eja.songs[0].title_matches.is_empty());
    let r_eja = q_eja.songs[0].title_matches[0];
    assert_eq!(slice_utf16(&q_eja.songs[0].title, r_eja.0, r_eja.1), "éjà");

    let q_dont = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("dont".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_dont.total, 1);
    assert_eq!(q_dont.songs[0].id, "s3");
    let r_dont = q_dont.songs[0].title_matches[0];
    assert_eq!(
        slice_utf16(&q_dont.songs[0].title, r_dont.0, r_dont.1),
        "Don't"
    );

    // --- Criterion 3: typos allowed per query word are 0 under 4 letters, 1 for 4 to 7, 2 for 8 or more,
    // neighbor swap counts as one; 'abbba' finds ABBA and 'bohemain' finds Bohemian Rhapsody, while 'qen' finds no typo match for Queen
    let q_abbba = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("abbba".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    // 'abbba' matches ABBA -> s1 (Dancing Queen) and s8 (Waterloo)
    assert_eq!(q_abbba.total, 2);
    // Exact tie breaker on typo tier: closeness is equal (1), s8 has 50 plays > s1 with 5 plays
    assert_eq!(q_abbba.songs[0].id, "s8");
    assert_eq!(q_abbba.songs[1].id, "s1");

    let q_bohem = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("bohemain".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_bohem.total, 1);
    assert_eq!(q_bohem.songs[0].id, "s4");

    let q_qen = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("qen".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_qen.total, 0);

    // --- Criterion 4: every query word must match, in any order, and a song takes the tier of its worst word;
    // 'dancing banana' returns nothing
    let q_both = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("queen dancing".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_both.total, 1);
    assert_eq!(q_both.songs[0].id, "s1");

    let q_banana = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("dancing banana".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_banana.total, 0);

    // --- Criterion 5: search ignores the shelf, doesn't match lyrics, includes broken songs with broken_reason,
    // and keeps hiding duplicates
    // 5a. search ignores shelf: shelf is "favorites" where s1 is NOT favorited
    let q_shelf = store
        .library_query(&LibraryQueryArgs {
            shelf: "favorites".to_string(),
            sort: "title".to_string(),
            text: Some("dancing".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_shelf.total, 1);
    assert_eq!(q_shelf.songs[0].id, "s1");

    // 5b. doesn't match lyrics: "Scaramouche" is only in s4's lyrics
    let q_lyrics = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("Scaramouche".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_lyrics.total, 0);

    // 5c. includes broken songs with broken_reason
    let q_broken = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("broken".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_broken.total, 1);
    assert_eq!(q_broken.songs[0].id, "s5");
    assert_eq!(
        q_broken.songs[0].broken_reason.as_deref(),
        Some("Audio file unreadable")
    );

    // 5d. keeps hiding duplicates: s6 is a duplicate of s1, so only s1 is returned
    let q_dupe_check = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("queen".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert!(q_dupe_check.songs.iter().all(|s| s.id != "s6"));

    // 5e. missing songs are hidden: s7 is missing
    let q_missing_check = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("missing".to_string()),
            offset: 0,
            limit: 10,
        })
        .unwrap();
    assert_eq!(q_missing_check.total, 0);

    // --- Criterion 6: pagination carries total match count
    let q_page1 = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("abba".to_string()),
            offset: 0,
            limit: 1,
        })
        .unwrap();
    assert_eq!(q_page1.total, 2);
    assert_eq!(q_page1.songs.len(), 1);
    assert_eq!(q_page1.songs[0].id, "s8"); // Waterloo (plays 50)

    let q_page2 = store
        .library_query(&LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("abba".to_string()),
            offset: 1,
            limit: 1,
        })
        .unwrap();
    assert_eq!(q_page2.total, 2);
    assert_eq!(q_page2.songs.len(), 1);
    assert_eq!(q_page2.songs[0].id, "s1"); // Dancing Queen (plays 5)
}
