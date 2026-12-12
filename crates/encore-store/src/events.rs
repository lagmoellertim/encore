//! Events: a get-together (a party, a birthday) whose rounds are collected while it runs. One event runs at a
//! time; every round finished meanwhile is kept with all its numbers, so the event can be looked back on after
//! it ends (leaderboards, highlights) and later features can rank it any way they like. The rounds keep their
//! own copy of the song's title and artist, so an event stays whole when a song leaves the library.

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{Store, StoreError};

/// Longest event name kept (characters).
pub const EVENT_NAME_MAX: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct EventRecord {
    pub id: String,
    pub name: String,
    /// Unix seconds.
    pub started_at: i64,
    /// Unix seconds; `None` while the event runs.
    pub ended_at: Option<i64>,
    /// Rounds sung in the event.
    pub rounds: u32,
    /// Different named singers in the event.
    pub singers: u32,
}

/// One mic of a round, with everything the round's result had.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EventScore {
    pub mic_number: u32,
    pub part: u32,
    /// `None`: sung without a name. Kept, but it counts nowhere in the event.
    pub singer_name: Option<String>,
    pub profile_id: Option<String>,
    pub difficulty: String,
    pub score: u32,
    pub notes_hit: u32,
    pub notes_total: u32,
    pub golden_hit: u32,
    pub golden_total: u32,
    pub max_combo: u32,
    pub accuracy: f64,
    pub rating: String,
    pub best_line_text: Option<String>,
    pub best_line_ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EventRound {
    /// The round's result id.
    pub id: String,
    pub song_id: String,
    pub title: String,
    pub artist: String,
    /// The song's cover, while the song is still in the library.
    pub cover_path: Option<String>,
    pub is_duet: bool,
    pub duration_ms: u32,
    pub key_shift: i32,
    /// Unix seconds.
    pub played_at: i64,
    pub scores: Vec<EventScore>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct EventDetail {
    pub event: EventRecord,
    /// In the order they were sung.
    pub rounds: Vec<EventRound>,
}

/// What a finished round adds to the running event.
#[derive(Debug, Clone, PartialEq)]
pub struct EventRoundInput {
    pub id: String,
    pub song_id: String,
    pub title: String,
    pub artist: String,
    pub is_duet: bool,
    pub duration_ms: u32,
    pub key_shift: i32,
    pub played_at: i64,
    pub scores: Vec<EventScore>,
}

fn now_sec() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

const EVENT_SELECT: &str = "SELECT e.id, e.name, e.started_at, e.ended_at,
        (SELECT count(*) FROM event_rounds r WHERE r.event_id = e.id),
        (SELECT count(DISTINCT s.singer_name) FROM event_scores s JOIN event_rounds r ON r.id = s.round_id
          WHERE r.event_id = e.id AND s.singer_name IS NOT NULL)
     FROM events e";

fn row_to_event(row: &rusqlite::Row<'_>) -> rusqlite::Result<EventRecord> {
    Ok(EventRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        rounds: row.get(4)?,
        singers: row.get(5)?,
    })
}

fn clean_name(name: &str) -> Result<String, StoreError> {
    let name: String = name.trim().chars().take(EVENT_NAME_MAX).collect();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(StoreError::Other("An event needs a name".into()));
    }
    Ok(name)
}

impl Store {
    /// Starts an event. Only one runs at a time: starting another while one runs is refused.
    pub fn event_start(&self, name: &str) -> Result<EventRecord, StoreError> {
        let name = clean_name(name)?;
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            let running: Option<String> = tx
                .query_row(
                    "SELECT id FROM events WHERE ended_at IS NULL LIMIT 1;",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            if running.is_some() {
                return Err(StoreError::Other("An event is already running".into()));
            }
            let id = format!("event-{}", uuid::Uuid::new_v4());
            let started_at = now_sec();
            tx.execute(
                "INSERT INTO events (id, name, started_at, ended_at) VALUES (?1, ?2, ?3, NULL);",
                params![id, name, started_at],
            )?;
            tx.commit()?;
            Ok(EventRecord {
                id,
                name,
                started_at,
                ended_at: None,
                rounds: 0,
                singers: 0,
            })
        })
    }

    /// The event running now, if any.
    pub fn event_active(&self) -> Result<Option<EventRecord>, StoreError> {
        self.with_conn(|conn| {
            let sql = format!(
                "{EVENT_SELECT} WHERE e.ended_at IS NULL ORDER BY e.started_at DESC, e.rowid DESC LIMIT 1;"
            );
            Ok(conn.query_row(&sql, [], row_to_event).optional()?)
        })
    }

    /// Every event, the newest first (the running one included).
    pub fn event_list(&self) -> Result<Vec<EventRecord>, StoreError> {
        self.with_conn(|conn| {
            let sql = format!("{EVENT_SELECT} ORDER BY e.started_at DESC, e.rowid DESC;");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], row_to_event)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    /// Ends an event; ending one that already ended keeps its first end.
    pub fn event_end(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE events SET ended_at = ?2 WHERE id = ?1 AND ended_at IS NULL;",
                params![id, now_sec()],
            )?;
            Ok(())
        })
    }

    pub fn event_rename(&self, id: &str, name: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        let name = clean_name(name)?;
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE events SET name = ?2 WHERE id = ?1;",
                params![id, name],
            )?;
            Ok(())
        })
    }

    /// Deletes an event with all its rounds.
    pub fn event_delete(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM event_scores WHERE round_id IN (SELECT id FROM event_rounds WHERE event_id = ?1);",
                params![id],
            )?;
            tx.execute("DELETE FROM event_rounds WHERE event_id = ?1;", params![id])?;
            tx.execute("DELETE FROM events WHERE id = ?1;", params![id])?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Adds a finished round to the running event. Returns the event's id, or `None` when no event runs (the
    /// round then belongs to none). The same round twice is kept once.
    pub fn event_add_round(&self, round: &EventRoundInput) -> Result<Option<String>, StoreError> {
        let round = round.clone();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            let event: Option<String> = tx
                .query_row(
                    "SELECT id FROM events WHERE ended_at IS NULL ORDER BY started_at DESC LIMIT 1;",
                    [],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(event_id) = event else {
                return Ok(None);
            };
            let added = tx.execute(
                "INSERT OR IGNORE INTO event_rounds
                    (id, event_id, song_id, title, artist, is_duet, duration_ms, key_shift, played_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9);",
                params![
                    round.id,
                    event_id,
                    round.song_id,
                    round.title,
                    round.artist,
                    round.is_duet as i32,
                    round.duration_ms,
                    round.key_shift,
                    round.played_at
                ],
            )?;
            if added > 0 {
                let mut insert = tx.prepare(
                    "INSERT OR REPLACE INTO event_scores
                        (round_id, mic_number, part, singer_name, profile_id, difficulty, score, notes_hit,
                         notes_total, golden_hit, golden_total, max_combo, accuracy, rating, best_line_text,
                         best_line_ratio)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16);",
                )?;
                for s in &round.scores {
                    insert.execute(params![
                        round.id,
                        s.mic_number,
                        s.part,
                        s.singer_name,
                        s.profile_id,
                        s.difficulty,
                        s.score,
                        s.notes_hit,
                        s.notes_total,
                        s.golden_hit,
                        s.golden_total,
                        s.max_combo,
                        s.accuracy,
                        s.rating,
                        s.best_line_text,
                        s.best_line_ratio
                    ])?;
                }
            }
            tx.commit()?;
            Ok(Some(event_id))
        })
    }

    /// Gives a singer of a round a name afterwards (Results' name picker), so the round counts for them.
    /// Returns whether the round belongs to an event.
    pub fn event_name_singer(
        &self,
        round_id: &str,
        mic_number: u32,
        name: &str,
    ) -> Result<bool, StoreError> {
        let round_id = round_id.to_string();
        let name: String = name.trim().chars().take(24).collect();
        self.with_conn(move |conn| {
            let changed = conn.execute(
                "UPDATE event_scores SET singer_name = ?3 WHERE round_id = ?1 AND mic_number = ?2;",
                params![
                    round_id,
                    mic_number,
                    if name.is_empty() { None } else { Some(name) }
                ],
            )?;
            Ok(changed > 0)
        })
    }

    /// An event with all its rounds, in the order they were sung.
    pub fn event_detail(&self, id: &str) -> Result<Option<EventDetail>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let sql = format!("{EVENT_SELECT} WHERE e.id = ?1;");
            let Some(event) = conn.query_row(&sql, params![id], row_to_event).optional()? else {
                return Ok(None);
            };

            let mut scores: HashMap<String, Vec<EventScore>> = HashMap::new();
            {
                let mut stmt = conn.prepare(
                    "SELECT s.round_id, s.mic_number, s.part, s.singer_name, s.profile_id, s.difficulty, s.score,
                            s.notes_hit, s.notes_total, s.golden_hit, s.golden_total, s.max_combo, s.accuracy,
                            s.rating, s.best_line_text, s.best_line_ratio
                     FROM event_scores s JOIN event_rounds r ON r.id = s.round_id
                     WHERE r.event_id = ?1
                     ORDER BY s.round_id, s.mic_number;",
                )?;
                let rows = stmt.query_map(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        EventScore {
                            mic_number: row.get(1)?,
                            part: row.get(2)?,
                            singer_name: row.get(3)?,
                            profile_id: row.get(4)?,
                            difficulty: row.get(5)?,
                            score: row.get(6)?,
                            notes_hit: row.get(7)?,
                            notes_total: row.get(8)?,
                            golden_hit: row.get(9)?,
                            golden_total: row.get(10)?,
                            max_combo: row.get(11)?,
                            accuracy: row.get(12)?,
                            rating: row.get(13)?,
                            best_line_text: row.get(14)?,
                            best_line_ratio: row.get(15)?,
                        },
                    ))
                })?;
                for row in rows {
                    let (round_id, score) = row?;
                    scores.entry(round_id).or_default().push(score);
                }
            }

            let mut stmt = conn.prepare(
                "SELECT r.id, r.song_id, r.title, r.artist, s.cover_path, r.is_duet, r.duration_ms, r.key_shift,
                        r.played_at
                 FROM event_rounds r LEFT JOIN songs s ON s.id = r.song_id
                 WHERE r.event_id = ?1
                 ORDER BY r.played_at ASC, r.id ASC;",
            )?;
            let rows = stmt.query_map(params![id], |row| {
                Ok(EventRound {
                    id: row.get(0)?,
                    song_id: row.get(1)?,
                    title: row.get(2)?,
                    artist: row.get(3)?,
                    cover_path: row.get(4)?,
                    is_duet: row.get::<_, i32>(5)? != 0,
                    duration_ms: row.get(6)?,
                    key_shift: row.get(7)?,
                    played_at: row.get(8)?,
                    scores: Vec::new(),
                })
            })?;
            let mut rounds = Vec::new();
            for row in rows {
                let mut round = row?;
                round.scores = scores.remove(&round.id).unwrap_or_default();
                rounds.push(round);
            }
            Ok(Some(EventDetail { event, rounds }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(mic: u32, name: Option<&str>, points: u32) -> EventScore {
        EventScore {
            mic_number: mic,
            part: 0,
            singer_name: name.map(str::to_string),
            profile_id: None,
            difficulty: "normal".into(),
            score: points,
            notes_hit: 10,
            notes_total: 20,
            golden_hit: 1,
            golden_total: 2,
            max_combo: 5,
            accuracy: 0.5,
            rating: "Hopeful".into(),
            best_line_text: Some("La la".into()),
            best_line_ratio: Some(0.8),
        }
    }

    fn round(id: &str, at: i64, scores: Vec<EventScore>) -> EventRoundInput {
        EventRoundInput {
            id: id.into(),
            song_id: "song-1".into(),
            title: "Song".into(),
            artist: "Artist".into(),
            is_duet: false,
            duration_ms: 180_000,
            key_shift: 0,
            played_at: at,
            scores,
        }
    }

    #[test]
    fn rounds_belong_to_the_running_event_only() {
        let store = Store::open_in_memory().unwrap();
        // No event: the round belongs to none.
        assert_eq!(
            store
                .event_add_round(&round("r0", 1, vec![score(1, Some("Mila"), 5000)]))
                .unwrap(),
            None
        );

        let event = store.event_start("  Birthday  ").unwrap();
        assert_eq!(event.name, "Birthday");
        assert!(store.event_start("Another").is_err(), "one event at a time");
        assert_eq!(
            store.event_active().unwrap().map(|e| e.id),
            Some(event.id.clone())
        );

        let r1 = round(
            "r1",
            10,
            vec![score(1, Some("Mila"), 7000), score(2, None, 3000)],
        );
        assert_eq!(store.event_add_round(&r1).unwrap(), Some(event.id.clone()));
        // The same round again is kept once.
        store.event_add_round(&r1).unwrap();
        store
            .event_add_round(&round("r2", 20, vec![score(1, Some("Jonas"), 8000)]))
            .unwrap();

        let detail = store.event_detail(&event.id).unwrap().unwrap();
        assert_eq!(detail.rounds.len(), 2);
        assert_eq!(detail.rounds[0].id, "r1");
        assert_eq!(detail.rounds[0].scores.len(), 2);
        assert_eq!(detail.event.rounds, 2);
        assert_eq!(detail.event.singers, 2, "named singers only");

        // A name given afterwards counts.
        assert!(store.event_name_singer("r1", 2, "Ava").unwrap());
        assert_eq!(
            store
                .event_detail(&event.id)
                .unwrap()
                .unwrap()
                .event
                .singers,
            3
        );
        assert!(
            !store.event_name_singer("r0", 1, "Ava").unwrap(),
            "r0 belongs to no event"
        );

        store.event_end(&event.id).unwrap();
        assert_eq!(store.event_active().unwrap(), None);
        assert_eq!(
            store.event_add_round(&round("r3", 30, vec![])).unwrap(),
            None
        );
        let ended = store.event_list().unwrap();
        assert_eq!(ended.len(), 1);
        assert!(ended[0].ended_at.is_some());

        // A new event can start once the last one ended; deleting takes the rounds with it.
        let next = store.event_start("Next").unwrap();
        assert_eq!(store.event_list().unwrap()[0].id, next.id);
        store.event_delete(&event.id).unwrap();
        assert!(store.event_detail(&event.id).unwrap().is_none());
        assert_eq!(store.event_list().unwrap().len(), 1);
    }

    #[test]
    fn names_are_trimmed_and_required() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.event_start("   ").is_err());
        let long = "x".repeat(80);
        assert_eq!(
            store.event_start(&long).unwrap().name.chars().count(),
            EVENT_NAME_MAX
        );
    }
}
