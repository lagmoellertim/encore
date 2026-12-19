use crate::protocol::SourceResult;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Turns a string into normalized folded words separated by space, using encore-store search tokens.
pub fn normalize_string(s: &str) -> String {
    encore_store::search::tokens(s)
        .into_iter()
        .map(|t| t.norm)
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreVersion {
    pub result_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub golden_notes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreSong {
    pub key: String,
    /// Match tier and typo distance, so later search pages can be merged in order.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_rank: Option<(u8, usize)>,
    pub source_id: String,
    pub source_name: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<String>,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub golden_notes: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub views: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duet: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_video: Option<bool>,
    pub has_preview: bool,
    pub versions: Vec<StoreVersion>,
    pub in_library: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_at: Option<String>,
}

/// Rank a merged page once per song. Keep plugin-only matches (aliases, lyrics,
/// etc.) at the end, preserving the interleaved source order on ties.
pub(super) fn rank_search_results(songs: &mut [StoreSong], query: &str) {
    use encore_store::search::{match_song_candidate, query_words};
    let words = query_words(query);
    if words.is_empty() {
        return;
    }
    for song in &mut *songs {
        song.search_rank = match_song_candidate(&song.key, &song.title, &song.artist, 0, &words)
            .map(|m| {
                let artist = query_words(&song.artist);
                let tier = if artist == words {
                    0
                } else if query_words(&song.title) == words {
                    1
                } else if words
                    .iter()
                    .all(|word| artist.iter().any(|a| a.starts_with(word)))
                {
                    2
                } else {
                    3 + m.tier
                };
                (tier, m.dist)
            });
    }
    songs.sort_by_key(|song| {
        song.search_rank
            .map(|rank| (rank, std::cmp::Reverse(song.views.unwrap_or_default())))
            .unwrap_or(((u8::MAX, 0), std::cmp::Reverse(0)))
    });
}

#[test]
fn search_prefers_artist_then_views_and_keeps_source_only_matches() {
    let results = serde_json::from_value(serde_json::json!([
        {"id":"alias","artist":"Alias","title":"Other","views":9000},
        {"id":"title","artist":"ABBA","title":"Dancing Queen","views":5000},
        {"id":"exact","artist":"Band","title":"Queen","views":4000},
        {"id":"artist","artist":"Queen","title":"One","rating":1.0,"views":1},
        {"id":"alternate","artist":"Queen","title":"One","rating":0.5,"views":200},
        {"id":"popular","artist":"Queen","title":"Two","views":100},
        {"id":"tie","artist":"Queen","title":"Three","views":100}
    ]))
    .unwrap();
    let mut songs = group_versions("source", "Source", results);
    rank_search_results(&mut songs, "queen");
    let ids: Vec<_> = songs
        .iter()
        .map(|s| s.versions[0].result_id.as_str())
        .collect();
    assert_eq!(ids, ["artist", "popular", "tie", "exact", "title", "alias"]);
    assert_eq!(songs[0].views, Some(200));
    assert_eq!(songs[0].versions[0].views, Some(1));
}

/// Groups versions per source by normalized title and artist. Best-rated version leads.
pub fn group_versions(
    source_id: &str,
    source_name: &str,
    results: Vec<SourceResult>,
) -> Vec<StoreSong> {
    // Preserve order of appearance for the first occurrence of each song
    let mut groups: Vec<((String, String), Vec<SourceResult>)> = Vec::new();

    for res in results {
        let norm_artist = normalize_string(&res.artist);
        let norm_title = normalize_string(&res.title);
        let key = (norm_artist, norm_title);

        if let Some((_, list)) = groups.iter_mut().find(|(k, _)| *k == key) {
            list.push(res);
        } else {
            groups.push((key, vec![res]));
        }
    }

    let mut songs = Vec::with_capacity(groups.len());

    for ((norm_artist, norm_title), mut list) in groups {
        // Sort versions best-rated first: rating desc, views desc
        list.sort_by(|a, b| {
            let r_a = a.rating.unwrap_or(0.0);
            let r_b = b.rating.unwrap_or(0.0);
            r_b.partial_cmp(&r_a)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    let v_a = a.views.unwrap_or(0);
                    let v_b = b.views.unwrap_or(0);
                    v_b.cmp(&v_a)
                })
        });

        let leading = &list[0];

        let versions: Vec<StoreVersion> = list
            .iter()
            .map(|r| StoreVersion {
                result_id: r.id.clone(),
                creator: r.creator.clone(),
                edition: r.edition.clone(),
                golden_notes: r.golden_notes,
                rating: r.rating,
                views: r.views,
            })
            .collect();

        let has_preview = list.iter().any(|r| r.preview.is_some());
        let cover = leading
            .cover
            .clone()
            .or_else(|| list.iter().find_map(|r| r.cover.clone()));
        let genre = leading
            .genre
            .clone()
            .or_else(|| list.iter().find_map(|r| r.genre.clone()));
        let year = leading.year.or_else(|| list.iter().find_map(|r| r.year));
        let edition = leading
            .edition
            .clone()
            .or_else(|| list.iter().find_map(|r| r.edition.clone()));
        let golden_notes = leading
            .golden_notes
            .or_else(|| list.iter().find_map(|r| r.golden_notes));
        let languages = leading
            .languages
            .clone()
            .or_else(|| list.iter().find_map(|r| r.languages.clone()));
        let duet = leading.duet.or_else(|| list.iter().find_map(|r| r.duet));
        let duration_ms = leading
            .duration_ms
            .or_else(|| list.iter().find_map(|r| r.duration_ms));
        let has_video = leading
            .has_video
            .or_else(|| list.iter().find_map(|r| r.has_video));
        let added_at = leading
            .added_at
            .clone()
            .or_else(|| list.iter().find_map(|r| r.added_at.clone()));

        songs.push(StoreSong {
            search_rank: None,
            key: format!("{}:{}:{}", source_id, norm_artist, norm_title),
            source_id: source_id.to_string(),
            source_name: source_name.to_string(),
            title: leading.title.clone(),
            artist: leading.artist.clone(),
            cover,
            color: "#3a3430".to_string(), // Neutral fallback until cover loads
            genre,
            year,
            edition,
            golden_notes,
            languages,
            creator: leading.creator.clone(),
            rating: leading.rating,
            // The best-rated chart isn't necessarily the most viewed. Avoid
            // counting the same audience twice by taking the peak, not the sum.
            views: list.iter().filter_map(|r| r.views).max(),
            duet,
            duration_ms,
            has_video,
            has_preview,
            versions,
            in_library: None,
            added_at,
        });
    }

    songs
}

/// Results take turns between sources (round-robin).
pub fn interleave_turns(source_results: Vec<Vec<StoreSong>>) -> Vec<StoreSong> {
    let mut out = Vec::new();
    let mut iters: Vec<_> = source_results.into_iter().map(|v| v.into_iter()).collect();

    loop {
        let mut any_added = false;
        for iter in &mut iters {
            if let Some(song) = iter.next() {
                out.push(song);
                any_added = true;
            }
        }
        if !any_added {
            break;
        }
    }

    out
}

/// Checks whether every source provided added_at on all returned results.
pub fn every_result_has_added_at(source_raw: &[(String, Vec<SourceResult>)]) -> bool {
    if source_raw.is_empty() {
        return false;
    }
    source_raw
        .iter()
        .all(|(_, results)| !results.is_empty() && results.iter().all(|r| r.added_at.is_some()))
}

/// Sorts StoreSong rows by added_at descending.
pub fn merge_by_added_at(mut songs: Vec<StoreSong>) -> Vec<StoreSong> {
    songs.sort_by(|a, b| {
        let at_a = a.added_at.as_deref().unwrap_or("");
        let at_b = b.added_at.as_deref().unwrap_or("");
        at_b.cmp(at_a)
    });
    songs
}

/// Matches StoreSong rows against library songs:
/// First checks song_sources row for the same source and result id,
/// otherwise falls back to normalized title and artist match.
pub fn match_in_library(
    songs: &mut [StoreSong],
    library_songs: &[encore_store::SongRecord],
    song_sources: &[encore_store::SongSourceRecord],
) {
    let mut source_map = std::collections::HashMap::new();
    for src in song_sources {
        source_map.insert(
            (src.source_id.clone(), src.result_id.clone()),
            src.song_id.clone(),
        );
    }

    let mut lib_map = std::collections::HashMap::new();
    for lib in library_songs {
        if lib.duplicate_of.is_none() && lib.status != encore_store::SongStatus::Missing {
            let key = (normalize_string(&lib.artist), normalize_string(&lib.title));
            lib_map.entry(key).or_insert_with(|| lib.id.clone());
        }
    }

    for song in songs {
        let mut matched = None;
        for version in &song.versions {
            if let Some(id) = source_map.get(&(song.source_id.clone(), version.result_id.clone())) {
                matched = Some(id.clone());
                break;
            }
        }
        if matched.is_none() {
            let key = (
                normalize_string(&song.artist),
                normalize_string(&song.title),
            );
            if let Some(id) = lib_map.get(&key) {
                matched = Some(id.clone());
            }
        }
        song.in_library = matched;
    }
}
