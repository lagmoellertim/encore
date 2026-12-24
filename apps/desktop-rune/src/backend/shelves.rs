//! The Library's shelves, sorts and card details, from the store as the React container loads them
//! (`components/library/LibraryScreen.tsx`).

use super::{AppBackend, LibrarySongItem};
use encore_core::song_difficulty::song_difficulty;
use encore_store::schema::{LibraryPositionArgs, LibraryQueryArgs, LibrarySectionArgs};

/// The shelves in their order (`DEFAULT_SHELVES`).
pub const DEFAULT_SHELVES: [&str; 6] = [
    "All songs",
    "Favorites",
    "Recently played",
    "New",
    "Duets",
    "Never sung",
];

/// The shelf of songs on their way and failed ones; last while it has any.
pub const DOWNLOADS_SHELF: &str = "Downloads";

/// The sort stops in the order View cycles them (`libraryGrid.ts` SORT_STOPS).
pub const SORT_STOPS: [&str; 6] = [
    "Relevance",
    "Title A–Z",
    "Artist A–Z",
    "Newest first",
    "Oldest first",
    "Recently added",
];

pub fn shelf_id(label: &str) -> &'static str {
    match label {
        "Favorites" => "favorites",
        "Recently played" => "recent",
        "New" => "new",
        "Duets" => "duets",
        "Never sung" => "never_sung",
        DOWNLOADS_SHELF => "downloads",
        _ => "all",
    }
}

pub fn sort_id(label: &str) -> &'static str {
    match label {
        "Title A–Z" => "title",
        "Artist A–Z" => "artist",
        "Newest first" => "year_desc",
        "Oldest first" => "year_asc",
        "Recently added" => "added",
        "Last played" => "last_played",
        _ => "relevance",
    }
}

/// The sorts a shelf offers: Recently played adds "Last played" first.
pub fn sorts_for(shelf: &str) -> Vec<&'static str> {
    let mut v = Vec::new();
    if shelf == "Recently played" {
        v.push("Last played");
    }
    v.extend(SORT_STOPS);
    v
}

/// A letter section of an A–Z sort.
#[derive(Debug, Clone)]
pub struct Section {
    pub label: String,
    pub offset: usize,
    pub count: usize,
}

/// What the song card shows beyond the song: its notes for the preview lane (Part A), difficulty 1–5 (0 unknown),
/// best score.
#[derive(Debug, Clone, Default)]
pub struct CardDetail {
    pub notes: Vec<(f64, f64, i32)>,
    pub difficulty: u8,
    pub best: Option<u32>,
}

impl AppBackend {
    /// The song ids on a shelf in a sort, or `None` without a store.
    pub fn shelf_song_ids(
        &self,
        shelf: &str,
        sort: &str,
        text: Option<&str>,
    ) -> Option<Vec<String>> {
        self.shelf_page(shelf, sort, text, 100_000).map(|p| p.0)
    }

    /// The first `limit` song ids on a shelf, and how many songs it has.
    pub fn shelf_page(
        &self,
        shelf: &str,
        sort: &str,
        text: Option<&str>,
        limit: u32,
    ) -> Option<(Vec<String>, usize)> {
        let store = self.store.as_ref()?;
        let res = store
            .library_query(&LibraryQueryArgs {
                shelf: shelf_id(shelf).into(),
                sort: sort_id(sort).into(),
                text: text.map(|t| t.to_string()),
                offset: 0,
                limit,
            })
            .ok()?;
        let total = res.total as usize;
        Some((res.songs.into_iter().map(|s| s.id).collect(), total))
    }

    pub fn shelf_sections(&self, shelf: &str, sort: &str) -> Vec<Section> {
        let Some(store) = &self.store else {
            return Vec::new();
        };
        store
            .library_sections(&LibrarySectionArgs {
                shelf: shelf_id(shelf).into(),
                sort: sort_id(sort).into(),
                text: None,
            })
            .map(|v| {
                v.into_iter()
                    .map(|s| Section {
                        label: s.label,
                        offset: s.offset as usize,
                        count: s.count as usize,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Song counts per shelf label, or empty without a store.
    pub fn shelf_counts(&self) -> Vec<(String, u32)> {
        let Some(store) = &self.store else {
            return Vec::new();
        };
        store
            .library_shelves()
            .map(|v| {
                v.into_iter()
                    .filter_map(|s| {
                        DEFAULT_SHELVES
                            .iter()
                            .find(|l| shelf_id(l) == s.id)
                            .map(|l| (l.to_string(), s.count))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A random song's position on the shelf (`pickRandom`).
    pub fn random_position(
        &self,
        shelf: &str,
        sort: &str,
        current: Option<&str>,
        total: usize,
    ) -> Option<usize> {
        if total == 0 {
            return None;
        }
        if let Some(store) = &self.store {
            if let Ok(Some(id)) = store.library_random_song(shelf_id(shelf), current) {
                if let Ok(Some(pos)) = store.library_song_position(&LibraryPositionArgs {
                    song_id: id,
                    shelf: shelf_id(shelf).into(),
                    sort: sort_id(sort).into(),
                }) {
                    if (pos as usize) < total {
                        return Some(pos as usize);
                    }
                }
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        Some(nanos % total)
    }

    pub fn card_detail(&self, song: &LibrarySongItem) -> CardDetail {
        let chart = self.load_chart(song);
        let notes = chart
            .parts
            .first()
            .map(|p| {
                p.lines
                    .iter()
                    .flat_map(|l| l.notes.iter().map(|n| (n.start_ms, n.end_ms, n.pitch)))
                    .collect()
            })
            .unwrap_or_default();
        let best = self
            .store
            .as_ref()
            .and_then(|s| s.library_song(&song.id).ok().flatten())
            .and_then(|d| d.best_score.map(|b| b.score));
        CardDetail {
            notes,
            difficulty: song_difficulty(&chart),
            best,
        }
    }
}
