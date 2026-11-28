use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const COVER_PNG: &[u8] = include_bytes!("../cover.png");

fn generate_wav(duration_secs: f32, sample_rate: u32, freq: f32) -> Vec<u8> {
    let num_samples = (duration_secs * sample_rate as f32) as u32;
    let num_channels: u16 = 2; // stereo
    let bits_per_sample: u16 = 16;
    let byte_rate = sample_rate * num_channels as u32 * (bits_per_sample as u32 / 8);
    let block_align = num_channels * (bits_per_sample / 8);
    let data_chunk_size = num_samples * block_align as u32;
    let file_size = 36 + data_chunk_size;

    let mut out = Vec::with_capacity((44 + data_chunk_size) as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&num_channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_chunk_size.to_le_bytes());

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let sample = (t * freq * 2.0 * std::f32::consts::PI).sin() * 0.25;
        let sample_i16 = (sample * 32767.0) as i16;
        let bytes = sample_i16.to_le_bytes();
        out.extend_from_slice(&bytes); // Left
        out.extend_from_slice(&bytes); // Right
    }

    out
}

fn send_json(stdout: &Arc<Mutex<io::Stdout>>, val: &Value) {
    let lock = stdout.lock().unwrap();
    let mut out = lock;
    let s = serde_json::to_string(val).expect("serialize response");
    let _ = writeln!(out, "{s}");
    let _ = out.flush();
}

#[derive(Clone)]
struct SongData {
    id: String,
    title: String,
    artist: String,
    cover: Option<String>,
    genre: Option<String>,
    year: Option<u32>,
    edition: Option<String>,
    golden_notes: Option<bool>,
    languages: Option<Vec<String>>,
    creator: Option<String>,
    rating: Option<f64>,
    views: Option<u64>,
    preview: Option<String>,
    duet: Option<bool>,
    duration_ms: Option<u64>,
    has_video: Option<bool>,
    added_at: Option<String>,
}

fn build_catalog(plugin_dir: &Option<PathBuf>) -> Vec<SongData> {
    let cover_url = plugin_dir.as_ref().map(|p| {
        let path = p.join("cover.png");
        format!("file://{}", path.to_string_lossy())
    });
    let sample_url = plugin_dir.as_ref().map(|p| {
        let path = p.join("sample.wav");
        format!("file://{}", path.to_string_lossy())
    });

    let mut songs = Vec::with_capacity(42);

    let artists_and_titles = [
        (
            "ABBA",
            "Dancing Queen",
            Some("Pop"),
            Some(1976),
            Some(0.92),
            Some(48000),
        ),
        (
            "ABBA",
            "Waterloo",
            Some("Pop"),
            Some(1974),
            Some(0.88),
            Some(32000),
        ),
        (
            "Michael Jackson",
            "Billie Jean",
            Some("Pop"),
            Some(1982),
            Some(0.96),
            Some(75000),
        ),
        (
            "Michael Jackson",
            "Beat It",
            Some("Rock"),
            Some(1982),
            Some(0.90),
            Some(51000),
        ),
        (
            "The Beatles",
            "Hey Jude",
            Some("Rock"),
            Some(1968),
            Some(0.94),
            Some(62000),
        ),
        (
            "The Beatles",
            "Let It Be",
            Some("Rock"),
            Some(1970),
            Some(0.91),
            Some(44000),
        ),
        (
            "Elton John",
            "Rocket Man",
            Some("Rock"),
            Some(1972),
            Some(0.89),
            Some(38000),
        ),
        (
            "Elton John",
            "Your Song",
            Some("Pop"),
            Some(1970),
            Some(0.87),
            Some(31000),
        ),
        (
            "David Bowie",
            "Heroes",
            Some("Rock"),
            Some(1977),
            Some(0.93),
            Some(49000),
        ),
        (
            "David Bowie",
            "Starman",
            Some("Rock"),
            Some(1972),
            Some(0.86),
            Some(29000),
        ),
        (
            "Madonna",
            "Like a Prayer",
            Some("Pop"),
            Some(1989),
            Some(0.85),
            Some(35000),
        ),
        (
            "Madonna",
            "Material Girl",
            Some("Pop"),
            Some(1984),
            Some(0.82),
            Some(27000),
        ),
        (
            "Prince",
            "Purple Rain",
            Some("Rock"),
            Some(1984),
            Some(0.95),
            Some(58000),
        ),
        (
            "Prince",
            "1999",
            Some("Pop"),
            Some(1982),
            Some(0.84),
            Some(26000),
        ),
        (
            "Fleetwood Mac",
            "Dreams",
            Some("Rock"),
            Some(1977),
            Some(0.91),
            Some(47000),
        ),
        (
            "Fleetwood Mac",
            "Go Your Own Way",
            Some("Rock"),
            Some(1977),
            Some(0.89),
            Some(41000),
        ),
        (
            "Stevie Wonder",
            "Superstition",
            Some("Funk"),
            Some(1972),
            Some(0.93),
            Some(52000),
        ),
        (
            "Stevie Wonder",
            "Sir Duke",
            Some("Funk"),
            Some(1976),
            Some(0.88),
            Some(33000),
        ),
        (
            "A-ha",
            "Take On Me",
            Some("Synthpop"),
            Some(1985),
            Some(0.94),
            Some(67000),
        ),
        (
            "Bon Jovi",
            "Livin' on a Prayer",
            Some("Rock"),
            Some(1986),
            Some(0.92),
            Some(61000),
        ),
        (
            "Toto",
            "Africa",
            Some("Rock"),
            Some(1982),
            Some(0.93),
            Some(59000),
        ),
        (
            "Cyndi Lauper",
            "Girls Just Want to Have Fun",
            Some("Pop"),
            Some(1983),
            Some(0.88),
            Some(39000),
        ),
        (
            "Whitney Houston",
            "I Wanna Dance with Somebody",
            Some("Pop"),
            Some(1987),
            Some(0.92),
            Some(54000),
        ),
        (
            "Wham!",
            "Wake Me Up Before You Go-Go",
            Some("Pop"),
            Some(1984),
            Some(0.87),
            Some(36000),
        ),
        (
            "Rick Astley",
            "Never Gonna Give You Up",
            Some("Pop"),
            Some(1987),
            Some(0.95),
            Some(88000),
        ),
        (
            "The Police",
            "Every Breath You Take",
            Some("Rock"),
            Some(1983),
            Some(0.90),
            Some(49000),
        ),
        (
            "U2",
            "With or Without You",
            Some("Rock"),
            Some(1987),
            Some(0.89),
            Some(43000),
        ),
        (
            "Guns N' Roses",
            "Sweet Child O' Mine",
            Some("Rock"),
            Some(1987),
            Some(0.93),
            Some(65000),
        ),
        (
            "Nirvana",
            "Smells Like Teen Spirit",
            Some("Grunge"),
            Some(1991),
            Some(0.96),
            Some(78000),
        ),
        (
            "Oasis",
            "Wonderwall",
            Some("Britpop"),
            Some(1995),
            Some(0.91),
            Some(53000),
        ),
    ];

    for (idx, (artist, title, genre, year, rating, views)) in artists_and_titles.iter().enumerate()
    {
        let i = idx + 1;
        let day = 45 - idx;
        let day_str = if day < 10 {
            format!("0{day}")
        } else {
            format!("{day}")
        };
        let has_cover = i % 4 != 0;
        let has_preview = i % 3 != 0;
        let has_golden = if i % 2 == 0 { Some(true) } else { None };
        let edition = if i % 5 == 0 {
            Some(format!("SingStar Vol {i}"))
        } else {
            None
        };
        let creator = if i % 3 == 0 {
            Some(format!("Creator{i}"))
        } else {
            None
        };

        songs.push(SongData {
            id: format!("fake-{i}"),
            title: title.to_string(),
            artist: artist.to_string(),
            cover: if has_cover { cover_url.clone() } else { None },
            genre: genre.map(|g| g.to_string()),
            year: *year,
            edition,
            golden_notes: has_golden,
            languages: Some(vec!["en".to_string()]),
            creator,
            rating: *rating,
            views: *views,
            preview: if has_preview {
                sample_url.clone()
            } else {
                None
            },
            duet: if i % 7 == 0 { Some(true) } else { None },
            duration_ms: Some(210000 + (i as u64 * 3000)),
            has_video: Some(i % 2 != 0),
            added_at: Some(format!("2024-03-{day_str}T12:00:00Z")),
        });
    }

    // 31 & 32: Bohemian Rhapsody (two uploads, best-rated first)
    songs.push(SongData {
        id: "fake-queen-1".to_string(),
        title: "Bohemian Rhapsody".to_string(),
        artist: "Queen".to_string(),
        cover: cover_url.clone(),
        genre: Some("Rock".to_string()),
        year: Some(1975),
        edition: Some("SingStar Queen".to_string()),
        golden_notes: Some(true),
        languages: Some(vec!["en".to_string()]),
        creator: Some("SsX".to_string()),
        rating: Some(0.95),
        views: Some(54000),
        preview: sample_url.clone(),
        duet: Some(false),
        duration_ms: Some(354000),
        has_video: Some(true),
        added_at: Some("2024-03-12T12:00:00Z".to_string()),
    });

    songs.push(SongData {
        id: "fake-queen-2".to_string(),
        title: "Bohemian Rhapsody".to_string(),
        artist: "Queen".to_string(),
        cover: cover_url.clone(),
        genre: Some("Rock".to_string()),
        year: Some(1975),
        edition: None,
        golden_notes: Some(false),
        languages: Some(vec!["en".to_string()]),
        creator: Some("Canni".to_string()),
        rating: Some(0.65),
        views: Some(3200),
        preview: None,
        duet: None,
        duration_ms: None,
        has_video: None,
        added_at: Some("2024-03-11T12:00:00Z".to_string()),
    });

    let extra_songs = [
        (
            "R.E.M.",
            "Losing My Religion",
            Some("Rock"),
            Some(1991),
            Some(0.89),
            Some(42000),
        ),
        (
            "Red Hot Chili Peppers",
            "Under the Bridge",
            Some("Rock"),
            Some(1991),
            Some(0.90),
            Some(46000),
        ),
        (
            "Radiohead",
            "Creep",
            Some("Alternative"),
            Some(1992),
            Some(0.92),
            Some(57000),
        ),
        (
            "The Cranberries",
            "Zombie",
            Some("Rock"),
            Some(1994),
            Some(0.93),
            Some(63000),
        ),
        (
            "No Doubt",
            "Don't Speak",
            Some("Pop Rock"),
            Some(1995),
            Some(0.88),
            Some(38000),
        ),
        (
            "Alanis Morissette",
            "Ironic",
            Some("Alternative"),
            Some(1995),
            Some(0.87),
            Some(34000),
        ),
        (
            "Green Day",
            "Basket Case",
            Some("Punk Rock"),
            Some(1994),
            Some(0.90),
            Some(47000),
        ),
        (
            "Blink-182",
            "All the Small Things",
            Some("Pop Punk"),
            Some(1999),
            Some(0.89),
            Some(45000),
        ),
    ];

    for (idx, (artist, title, genre, year, rating, views)) in extra_songs.iter().enumerate() {
        let i = idx + 33;
        let day = 10 - idx;
        let day_str = if day < 10 {
            format!("0{day}")
        } else {
            format!("{day}")
        };
        let has_cover = i % 4 != 0;
        let has_preview = i % 3 != 0;
        let has_golden = if i % 2 == 0 { Some(true) } else { None };
        let edition = if i % 5 == 0 {
            Some(format!("SingStar Vol {i}"))
        } else {
            None
        };
        let creator = if i % 3 == 0 {
            Some(format!("Creator{i}"))
        } else {
            None
        };

        songs.push(SongData {
            id: format!("fake-{i}"),
            title: title.to_string(),
            artist: artist.to_string(),
            cover: if has_cover { cover_url.clone() } else { None },
            genre: genre.map(|g| g.to_string()),
            year: *year,
            edition,
            golden_notes: has_golden,
            languages: Some(vec!["en".to_string()]),
            creator,
            rating: *rating,
            views: *views,
            preview: if has_preview {
                sample_url.clone()
            } else {
                None
            },
            duet: if i % 7 == 0 { Some(true) } else { None },
            duration_ms: Some(210000 + (i as u64 * 3000)),
            has_video: Some(i % 2 != 0),
            added_at: Some(format!("2024-03-{day_str}T12:00:00Z")),
        });
    }

    songs
}

fn song_to_json(s: &SongData) -> Value {
    let mut obj = json!({
        "id": s.id,
        "title": s.title,
        "artist": s.artist,
    });
    if let Some(c) = &s.cover {
        obj["cover"] = json!(c);
    }
    if let Some(g) = &s.genre {
        obj["genre"] = json!(g);
    }
    if let Some(y) = s.year {
        obj["year"] = json!(y);
    }
    if let Some(e) = &s.edition {
        obj["edition"] = json!(e);
    }
    if let Some(gn) = s.golden_notes {
        obj["goldenNotes"] = json!(gn);
    }
    if let Some(l) = &s.languages {
        obj["languages"] = json!(l);
    }
    if let Some(cr) = &s.creator {
        obj["creator"] = json!(cr);
    }
    if let Some(r) = s.rating {
        obj["rating"] = json!(r);
    }
    if let Some(v) = s.views {
        obj["views"] = json!(v);
    }
    if let Some(p) = &s.preview {
        obj["preview"] = json!(p);
    }
    if let Some(d) = s.duet {
        obj["duet"] = json!(d);
    }
    if let Some(dur) = s.duration_ms {
        obj["durationMs"] = json!(dur);
    }
    if let Some(hv) = s.has_video {
        obj["hasVideo"] = json!(hv);
    }
    if let Some(at) = &s.added_at {
        obj["addedAt"] = json!(at);
    }
    obj
}

fn main() {
    if std::env::args().any(|a| a == "--setup") {
        std::process::exit(0);
    }

    let stdout = Arc::new(Mutex::new(io::stdout()));
    let (tx, rx) = mpsc::channel::<Value>();

    std::thread::spawn(move || {
        let stdin = io::stdin();
        for line in stdin.lock().lines() {
            let line = match line {
                Ok(l) => l,
                Err(_) => break,
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });

    let mut stored_options = Value::Object(Default::default());
    let mut plugin_dir: Option<PathBuf> = None;

    while let Ok(msg) = rx.recv() {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);

        match method {
            "initialize" => {
                if let Some(p_dir) = params
                    .get("plugin_dir")
                    .or_else(|| params.get("pluginDir"))
                    .and_then(|p| p.as_str())
                {
                    let pb = PathBuf::from(p_dir);
                    let _ = std::fs::create_dir_all(&pb);
                    let cover_path = pb.join("cover.png");
                    if !cover_path.exists() {
                        let _ = std::fs::write(&cover_path, COVER_PNG);
                    }
                    let sample_path = pb.join("sample.wav");
                    if !sample_path.exists() {
                        let wav = generate_wav(5.0, 44100, 440.0);
                        let _ = std::fs::write(&sample_path, &wav);
                    }
                    plugin_dir = Some(pb);
                }
                if let Some(opts) = params.get("options") {
                    stored_options = opts.clone();
                }

                let sim = stored_options
                    .get("simulate_readiness")
                    .and_then(|v| v.as_str())
                    .unwrap_or("ready");
                let readiness = if sim == "not_ready" {
                    Some(json!({
                        "ready": false,
                        "message": "Getting the song list",
                        "progress": 0.4
                    }))
                } else if sim == "wrong_password" {
                    Some(json!({
                        "ready": false,
                        "message": "Wrong username or password",
                        "action": "options"
                    }))
                } else if sim == "scripted" {
                    let tx_notif = Arc::clone(&stdout);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(50));
                        let notif1 = json!({
                            "jsonrpc": "2.0",
                            "method": "readiness/changed",
                            "params": {
                                "ready": false,
                                "message": "Getting the song list",
                                "progress": 0.5
                            }
                        });
                        send_json(&tx_notif, &notif1);

                        std::thread::sleep(Duration::from_millis(50));
                        let notif2 = json!({
                            "jsonrpc": "2.0",
                            "method": "readiness/changed",
                            "params": {
                                "ready": true
                            }
                        });
                        send_json(&tx_notif, &notif2);
                    });
                    Some(json!({
                        "ready": false,
                        "message": "Getting the song list",
                        "progress": 0.2
                    }))
                } else {
                    Some(json!({ "ready": true }))
                };

                if let Some(id) = id {
                    let mut result = json!({ "api": 1 });
                    if let Some(r) = readiness {
                        result["readiness"] = r;
                    }
                    let resp = json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": result
                    });
                    send_json(&stdout, &resp);
                }
            }
            "readiness" => {
                let notif1 = json!({
                    "jsonrpc": "2.0",
                    "method": "readiness/changed",
                    "params": {
                        "ready": false,
                        "message": "Getting the song list",
                        "progress": 0.5
                    }
                });
                send_json(&stdout, &notif1);

                std::thread::sleep(Duration::from_millis(50));

                let notif2 = json!({
                    "jsonrpc": "2.0",
                    "method": "readiness/changed",
                    "params": {
                        "ready": true
                    }
                });
                send_json(&stdout, &notif2);

                if let Some(id) = id {
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": null
                        }),
                    );
                }
            }
            "search" => {
                // Check delay_search_ms option
                let delay_ms = stored_options
                    .get("delay_search_ms")
                    .and_then(|v| {
                        if let Some(n) = v.as_u64() {
                            Some(n)
                        } else if let Some(s) = v.as_str() {
                            s.parse::<u64>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);

                let query = params.get("query").and_then(|q| q.as_str());
                let sort = params.get("sort").and_then(|s| s.as_str());
                let cursor_str = params.get("cursor").and_then(|c| c.as_str());
                let limit = params.get("limit").and_then(|l| l.as_u64()).unwrap_or(30) as usize;

                if let Some(q) = query {
                    if q == "crash" {
                        std::process::exit(1);
                    } else if q == "slow" {
                        std::thread::sleep(Duration::from_millis(2000));
                    } else if q == "hang" {
                        std::thread::sleep(Duration::from_secs(3600));
                    }
                }

                if delay_ms > 0 {
                    std::thread::sleep(Duration::from_millis(delay_ms));
                }

                let all_songs = build_catalog(&plugin_dir);

                // Filter by query if present
                let mut filtered: Vec<SongData> = if let Some(q) = query {
                    let q_lower = q.to_lowercase();
                    all_songs
                        .into_iter()
                        .filter(|s| {
                            s.title.to_lowercase().contains(&q_lower)
                                || s.artist.to_lowercase().contains(&q_lower)
                        })
                        .collect()
                } else {
                    all_songs
                };

                // Sort
                match sort {
                    Some("newest") => {
                        filtered.sort_by(|a, b| {
                            let at_a = a.added_at.as_deref().unwrap_or("");
                            let at_b = b.added_at.as_deref().unwrap_or("");
                            at_b.cmp(at_a)
                        });
                    }
                    Some("views") => {
                        filtered.sort_by(|a, b| {
                            let v_a = a.views.unwrap_or(0);
                            let v_b = b.views.unwrap_or(0);
                            v_b.cmp(&v_a)
                        });
                    }
                    Some("rating") => {
                        filtered.sort_by(|a, b| {
                            let r_a = a.rating.unwrap_or(0.0);
                            let r_b = b.rating.unwrap_or(0.0);
                            r_b.partial_cmp(&r_a).unwrap_or(std::cmp::Ordering::Equal)
                        });
                    }
                    _ => {}
                }

                let total = filtered.len();
                let start = cursor_str
                    .and_then(|c| c.parse::<usize>().ok())
                    .unwrap_or(0);

                let slice: Vec<Value> = if start < total {
                    let end = (start + limit).min(total);
                    filtered[start..end].iter().map(song_to_json).collect()
                } else {
                    Vec::new()
                };

                let next_cursor = if start + limit < total {
                    Some((start + limit).to_string())
                } else {
                    None
                };

                if let Some(id) = id {
                    let mut res_obj = json!({
                        "results": slice,
                        "total": total
                    });
                    if let Some(nc) = next_cursor {
                        res_obj["nextCursor"] = json!(nc);
                    }
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": res_obj
                        }),
                    );
                }
            }
            "download" => {
                let stdout = Arc::clone(&stdout);
                let plugin_dir = plugin_dir.clone();
                let id = id.clone();
                let params = params.clone();

                std::thread::spawn(move || {
                    let result_id = params
                        .get("result_id")
                        .or_else(|| params.get("resultId"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let staging_dir = params
                        .get("staging_dir")
                        .or_else(|| params.get("stagingDir"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    if result_id.contains("fail:notes") {
                        if let Some(req_id) = &id {
                            send_json(
                                &stdout,
                                &json!({
                                    "jsonrpc": "2.0",
                                    "method": "download/progress",
                                    "params": {
                                        "requestId": req_id,
                                        "step": { "id": "notes", "name": "Notes" },
                                        "overall": 0.0
                                    }
                                }),
                            );
                            send_json(
                                &stdout,
                                &json!({
                                    "jsonrpc": "2.0",
                                    "id": req_id,
                                    "error": { "code": 1, "message": "Failed to download notes" }
                                }),
                            );
                        }
                        return;
                    }

                    if result_id.contains("crash") {
                        std::process::exit(1);
                    }

                    if result_id.contains("hang") {
                        std::thread::sleep(Duration::from_secs(3600));
                        return;
                    }

                    if result_id.contains("long-download") {
                        // Opt-in: progress every 0.5 s for 3 s, then the normal finish. Outlives a short request timeout.
                        if let Some(req_id) = &id {
                            for _ in 0..6 {
                                send_json(
                                    &stdout,
                                    &json!({
                                        "jsonrpc": "2.0",
                                        "method": "download/progress",
                                        "params": {
                                            "requestId": req_id,
                                            "step": { "id": "video", "name": "Video" },
                                            "fraction": 0.5,
                                            "overall": 0.8
                                        }
                                    }),
                                );
                                std::thread::sleep(Duration::from_millis(500));
                            }
                        }
                    } else if result_id.contains("slow") {
                        if let Some(req_id) = &id {
                            send_json(
                                &stdout,
                                &json!({
                                    "jsonrpc": "2.0",
                                    "method": "download/progress",
                                    "params": {
                                        "requestId": req_id,
                                        "step": { "id": "notes", "name": "Notes" },
                                        "overall": 0.0
                                    }
                                }),
                            );
                            std::thread::sleep(Duration::from_millis(50));
                            send_json(
                                &stdout,
                                &json!({
                                    "jsonrpc": "2.0",
                                    "method": "download/progress",
                                    "params": {
                                        "requestId": req_id,
                                        "step": { "id": "audio", "name": "Audio" },
                                        "fraction": 0.5,
                                        "overall": 0.35
                                    }
                                }),
                            );
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    } else if let Some(req_id) = &id {
                        send_json(
                            &stdout,
                            &json!({
                                "jsonrpc": "2.0",
                                "method": "download/progress",
                                "params": {
                                    "requestId": req_id,
                                    "step": { "id": "notes", "name": "Notes" },
                                        "overall": 0.0
                                }
                            }),
                        );
                        send_json(
                            &stdout,
                            &json!({
                                "jsonrpc": "2.0",
                                "method": "download/progress",
                                "params": {
                                    "requestId": req_id,
                                    "step": { "id": "audio", "name": "Audio" },
                                    "fraction": 0.5,
                                    "overall": 0.35
                                }
                            }),
                        );
                        send_json(
                            &stdout,
                            &json!({
                                "jsonrpc": "2.0",
                                "method": "download/progress",
                                "params": {
                                    "requestId": req_id,
                                    "step": { "id": "video", "name": "Video" },
                                    "fraction": 1.0,
                                    "overall": 1.0
                                }
                            }),
                        );
                    }

                    let staging_path = PathBuf::from(staging_dir);
                    let _ = std::fs::create_dir_all(&staging_path);

                    let wav_bytes = generate_wav(5.0, 44100, 440.0);
                    let cover_bytes = COVER_PNG;

                    let notes_filename = if result_id.contains("m4a") {
                        let _ =
                            std::fs::write(staging_path.join("audio.m4a"), b"dummy m4a content");
                        let txt = "#TITLE:M4A Song\n#ARTIST:Test Artist\n#AUDIO:audio.m4a\n#BPM:120\n: 0 4 60 Hello\nE\n";
                        let fname = "M4A Song.txt";
                        let _ = std::fs::write(staging_path.join(fname), txt);
                        fname.to_string()
                    } else if result_id.contains("broken-video")
                        || result_id.contains("broken_video")
                    {
                        let _ = std::fs::write(staging_path.join("audio.wav"), &wav_bytes);
                        let _ = std::fs::write(
                            staging_path.join("video.mp4"),
                            b"not a valid video file",
                        );
                        let _ = std::fs::write(staging_path.join("cover.png"), cover_bytes);
                        let txt = "#TITLE:Broken Video Song\n#ARTIST:Test Artist\n#AUDIO:audio.wav\n#VIDEO:video.mp4\n#COVER:cover.png\n#BPM:120\n: 0 4 60 Hello\nE\n";
                        let fname = "Broken Video Song.txt";
                        let _ = std::fs::write(staging_path.join(fname), txt);
                        fname.to_string()
                    } else if result_id.contains("vocals") {
                        let vocals_wav = generate_wav(5.0, 44100, 880.0);
                        let _ = std::fs::write(staging_path.join("audio.wav"), &wav_bytes);
                        let _ = std::fs::write(staging_path.join("vocals.wav"), &vocals_wav);
                        let _ = std::fs::write(staging_path.join("instrumental.wav"), &wav_bytes);
                        let _ = std::fs::write(staging_path.join("cover.png"), cover_bytes);
                        let txt = "#TITLE:Vocals Song\n#ARTIST:Test Artist\n#AUDIO:audio.wav\n#VOCALS:vocals.wav\n#INSTRUMENTAL:instrumental.wav\n#COVER:cover.png\n#BPM:120\n: 0 4 60 Hello\nE\n";
                        let fname = "Vocals Song.txt";
                        let _ = std::fs::write(staging_path.join(fname), txt);
                        fname.to_string()
                    } else if result_id == "fake-queen-1" || result_id == "fake-queen-2" {
                        let vocals_wav = generate_wav(5.0, 44100, 880.0);
                        let _ = std::fs::write(staging_path.join("audio.wav"), &wav_bytes);
                        let _ = std::fs::write(staging_path.join("vocals.wav"), &vocals_wav);
                        let _ = std::fs::write(staging_path.join("instrumental.wav"), &wav_bytes);
                        let _ = std::fs::write(staging_path.join("cover.png"), cover_bytes);
                        let txt = "#TITLE:Bohemian Rhapsody\n#ARTIST:Queen\n#AUDIO:audio.wav\n#VOCALS:vocals.wav\n#INSTRUMENTAL:instrumental.wav\n#COVER:cover.png\n#BPM:120\n: 0 4 60 Mama\nE\n";
                        let fname = "Queen - Bohemian Rhapsody.txt";
                        let _ = std::fs::write(staging_path.join(fname), txt);
                        fname.to_string()
                    } else {
                        let all_songs = build_catalog(&plugin_dir);
                        let song =
                            all_songs
                                .into_iter()
                                .find(|s| s.id == result_id)
                                .unwrap_or(SongData {
                                    id: result_id.to_string(),
                                    title: "Dancing Queen".to_string(),
                                    artist: "ABBA".to_string(),
                                    cover: None,
                                    genre: None,
                                    year: Some(1976),
                                    edition: None,
                                    golden_notes: None,
                                    languages: None,
                                    creator: None,
                                    rating: Some(0.9),
                                    views: Some(1000),
                                    preview: None,
                                    duet: None,
                                    duration_ms: Some(180000),
                                    has_video: None,
                                    added_at: None,
                                });

                        let _ = std::fs::write(staging_path.join("audio.wav"), &wav_bytes);
                        let _ = std::fs::write(staging_path.join("cover.png"), cover_bytes);
                        let txt = format!(
                            "#TITLE:{}\n#ARTIST:{}\n#AUDIO:audio.wav\n#COVER:cover.png\n#BPM:120\n: 0 4 60 Hel-\n: 4 4 62 lo \nE\n",
                            song.title, song.artist
                        );
                        let fname = format!("{} - {}.txt", song.artist, song.title);
                        let _ = std::fs::write(staging_path.join(&fname), txt);
                        fname
                    };

                    if let Some(id) = id {
                        send_json(
                            &stdout,
                            &json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": { "notes": notes_filename }
                            }),
                        );
                    }
                });
            }
            "options/apply" => {
                if let Some(opts) = params.get("options") {
                    stored_options = opts.clone();
                }
                if let Some(id) = id {
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": null
                        }),
                    );
                }
            }
            "$/cancel" => {
                let cancel_id = params.get("id").cloned();
                if let Some(target_id) = cancel_id {
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": target_id,
                            "error": {
                                "code": -32800,
                                "message": "Cancelled"
                            }
                        }),
                    );
                }
            }
            "shutdown" => {
                if let Some(id) = id {
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": null
                        }),
                    );
                }
                break;
            }
            _ => {
                if let Some(id) = id {
                    send_json(
                        &stdout,
                        &json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {
                                "code": -32601,
                                "message": format!("Method not found: {method}")
                            }
                        }),
                    );
                }
            }
        }
    }
}
