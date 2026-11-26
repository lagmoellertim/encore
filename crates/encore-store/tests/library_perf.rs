use encore_store::scan::{collect_scanned_files, parse_song_file_for_rescan};
use encore_store::{execute_rescan, LibraryQueryArgs, Store};
use std::path::Path;
use std::time::Instant;
use tempfile::TempDir;

fn generate_synthetic_library(dir: &Path, count: usize) {
    let dummy_wav =
        b"RIFF$\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0D\xac\0\0\x88X\x01\0\x02\0\x10\0data\0\0\0\0";
    let dummy_cover = b"dummy png content";
    for i in 0..count {
        let dir_name = format!("Song_{:05}", i);
        let song_dir = dir.join(&dir_name);
        std::fs::create_dir_all(&song_dir).unwrap();
        let year = 1970 + (i % 55);
        let genres = ["Rock", "Pop", "Synthpop", "Dance Pop", "Classic Rock"];
        let genre = genres[i % 5];
        let duration = (i % 1000) + 1;
        let content = format!(
            "#VERSION:1.1.0\n#TITLE:Synthetic Track {}\n#ARTIST:Artist {}\n#MP3:audio.wav\n#COVER:cover.png\n#BPM:120.00\n#GAP:1000\n#GENRE:{}\n#YEAR:{}\n#LANGUAGE:English\n: 0 {} 60 Syn- \n: 4 4 62 the- \n: 8 4 64 tic \n- 14\n: 16 4 65 song \n* 20 4 67 star \nE\n",
            i, i % 100, genre, year, duration
        );
        std::fs::write(song_dir.join(format!("{}.txt", dir_name)), content).unwrap();
        std::fs::write(song_dir.join("cover.png"), dummy_cover).unwrap();
        std::fs::write(song_dir.join("audio.wav"), dummy_wav).unwrap();
    }
}

#[test]
fn test_library_perf_10k_songs() {
    let temp_lib = TempDir::new().unwrap();
    let temp_db = TempDir::new().unwrap();
    let db_path = temp_db.path().join("test_encore.db");

    println!("Generating 10,000 synthetic songs in tempdir...");
    let gen_start = Instant::now();
    generate_synthetic_library(temp_lib.path(), 10_000);
    println!("Generated 10,000 songs in {:?}", gen_start.elapsed());

    let store = Store::open(&db_path).unwrap();
    let now = 1700000000;

    // 1. Full scan cold: target < 10 s
    println!("Running full cold scan of 10,000 songs...");
    let cold_start = Instant::now();
    let collect_start = Instant::now();
    let scanned_files = collect_scanned_files(temp_lib.path());
    println!("collect_scanned_files took {:?}", collect_start.elapsed());
    assert_eq!(scanned_files.len(), 10_000);

    let rescan_cold =
        execute_rescan(&store, &scanned_files, now, parse_song_file_for_rescan).unwrap();
    let cold_duration = cold_start.elapsed();
    println!("Full cold scan completed in {:?}", cold_duration);

    assert_eq!(rescan_cold.new_songs, 10_000);
    assert_eq!(rescan_cold.unchanged, 0);
    assert!(
        cold_duration < std::time::Duration::from_secs(10),
        "Cold scan took {:?}, expected < 10s",
        cold_duration
    );

    // 2. Incremental rescan with no changes: target < 1 s
    println!("Running incremental rescan with no changes...");
    let inc_start = Instant::now();
    let scanned_files_second = collect_scanned_files(temp_lib.path());
    let rescan_inc = execute_rescan(
        &store,
        &scanned_files_second,
        now,
        parse_song_file_for_rescan,
    )
    .unwrap();
    let inc_duration = inc_start.elapsed();
    println!("Incremental rescan completed in {:?}", inc_duration);

    assert_eq!(rescan_inc.new_songs, 0);
    assert_eq!(rescan_inc.unchanged, 10_000);
    assert!(
        inc_duration < std::time::Duration::from_secs(1),
        "Incremental rescan took {:?}, expected < 1s",
        inc_duration
    );

    // 3. Any library_query page: target < 50 ms
    let queries = vec![
        LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: None,
            offset: 0,
            limit: 50,
        },
        LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "artist".to_string(),
            text: None,
            offset: 500,
            limit: 50,
        },
        LibraryQueryArgs {
            shelf: "decade:1980".to_string(),
            sort: "year".to_string(),
            text: None,
            offset: 0,
            limit: 50,
        },
        LibraryQueryArgs {
            shelf: "genre:Pop".to_string(),
            sort: "added".to_string(),
            text: None,
            offset: 0,
            limit: 50,
        },
        LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("Track 50".to_string()),
            offset: 0,
            limit: 50,
        },
        // One-letter query on 10,000 songs (< 100 ms in release)
        LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("a".to_string()),
            offset: 0,
            limit: 50,
        },
        // Typo query on 10,000 songs (< 100 ms in release)
        LibraryQueryArgs {
            shelf: "all".to_string(),
            sort: "title".to_string(),
            text: Some("synthetc".to_string()),
            offset: 0,
            limit: 50,
        },
    ];

    for (idx, q) in queries.into_iter().enumerate() {
        let q_start = Instant::now();
        let result = store.library_query(&q).unwrap();
        let q_duration = q_start.elapsed();
        println!(
            "Query {} (text={:?}, returned {} / total {}) took {:?}",
            idx,
            q.text,
            result.songs.len(),
            result.total,
            q_duration
        );
        let max_allowed = if q.text.is_some() {
            std::time::Duration::from_millis(100)
        } else {
            std::time::Duration::from_millis(50)
        };
        assert!(
            q_duration < max_allowed,
            "Query {} (text={:?}) took {:?}, expected < {:?}",
            idx,
            q.text,
            q_duration,
            max_allowed
        );
    }
}
