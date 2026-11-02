use crate::schema::SearchMatchField;
use crate::StoreError;
use rusqlite::{params, Connection};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub song_id: String,
    pub field: SearchMatchField,
    pub snippet: Option<String>,
    pub rank: f64,
}

pub trait SearchIndex: Send + Sync {
    fn search(
        &self,
        conn: &Connection,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SqliteSearchIndex;

impl SearchIndex for SqliteSearchIndex {
    fn search(
        &self,
        conn: &Connection,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, StoreError> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let clean = trimmed.replace('"', "\"\"");

        let mut hits_by_id: HashMap<String, SearchHit> = HashMap::new();

        // 1. Title match (highest rank: 10.0 for prefix, 8.0 for substring)
        // 1a. FTS5 Title prefix match
        if let Ok(mut stmt) = conn.prepare(
            "SELECT song_id FROM songs_fts WHERE songs_fts MATCH ?1 LIMIT ?2;",
        ) {
            let title_expr = format!("title: \"{}\"*", clean);
            if let Ok(rows) = stmt.query_map(params![title_expr, limit], |r| r.get::<_, String>(0)) {
                for id in rows.flatten() {
                    hits_by_id.insert(
                        id.clone(),
                        SearchHit {
                            song_id: id,
                            field: SearchMatchField::Title,
                            snippet: None,
                            rank: 10.0,
                        },
                    );
                }
            }
        }

        // 1b. Title substring match via LIKE
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id FROM songs WHERE title LIKE ?1 AND status = 'ok' AND duplicate_of IS NULL LIMIT ?2;",
        ) {
            let like_pattern = format!("%{}%", trimmed);
            if let Ok(rows) = stmt.query_map(params![like_pattern, limit], |r| r.get::<_, String>(0)) {
                for id in rows.flatten() {
                    hits_by_id.entry(id.clone()).or_insert_with(|| SearchHit {
                        song_id: id,
                        field: SearchMatchField::Title,
                        snippet: None,
                        rank: 8.0,
                    });
                }
            }
        }

        // 2. Artist match (rank: 6.0 for prefix, 5.0 for substring)
        // 2a. FTS5 Artist prefix match
        if let Ok(mut stmt) = conn.prepare(
            "SELECT song_id FROM songs_fts WHERE songs_fts MATCH ?1 LIMIT ?2;",
        ) {
            let artist_expr = format!("artist: \"{}\"*", clean);
            if let Ok(rows) = stmt.query_map(params![artist_expr, limit], |r| r.get::<_, String>(0)) {
                for id in rows.flatten() {
                    hits_by_id.entry(id.clone()).or_insert_with(|| SearchHit {
                        song_id: id,
                        field: SearchMatchField::Artist,
                        snippet: None,
                        rank: 6.0,
                    });
                }
            }
        }

        // 2b. Artist substring match via LIKE
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id FROM songs WHERE artist LIKE ?1 AND status = 'ok' AND duplicate_of IS NULL LIMIT ?2;",
        ) {
            let like_pattern = format!("%{}%", trimmed);
            if let Ok(rows) = stmt.query_map(params![like_pattern, limit], |r| r.get::<_, String>(0)) {
                for id in rows.flatten() {
                    hits_by_id.entry(id.clone()).or_insert_with(|| SearchHit {
                        song_id: id,
                        field: SearchMatchField::Artist,
                        snippet: None,
                        rank: 5.0,
                    });
                }
            }
        }

        // 3. Lyrics match via FTS5 with snippet extraction (rank: 2.0)
        if let Ok(mut stmt) = conn.prepare(
            "SELECT song_id, snippet(songs_fts, 3, '<b>', '</b>', '...', 10)
             FROM songs_fts WHERE songs_fts MATCH ?1 LIMIT ?2;",
        ) {
            let lyrics_expr = format!("lyrics: \"{}\"*", clean);
            if let Ok(rows) = stmt.query_map(params![lyrics_expr, limit], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            }) {
                for (id, snippet) in rows.flatten() {
                    hits_by_id.entry(id.clone()).or_insert_with(|| SearchHit {
                        song_id: id,
                        field: SearchMatchField::Lyrics,
                        snippet,
                        rank: 2.0,
                    });
                }
            }
        }

        let mut hits: Vec<SearchHit> = hits_by_id.into_values().collect();
        hits.sort_by(|a, b| b.rank.partial_cmp(&a.rank).unwrap_or(std::cmp::Ordering::Equal));
        if hits.len() > limit {
            hits.truncate(limit);
        }

        Ok(hits)
    }
}
