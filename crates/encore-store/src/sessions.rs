//! Sessions: an optional get-together (an evening with friends, an office party), started and ended by hand. One
//! session runs at a time. It has its own people, and while it runs Encore keeps to them: the names to pick, their
//! emojis, Get Ready's setup and a song's best score are the session's. Every round finished meanwhile is kept with
//! all its numbers, so the session can be looked back on after it ends. The rounds keep their own copy of the song's
//! title and artist, so a session stays whole when a song leaves the library.
//!
//! Not to be confused with a sing session (`finish_sing_session`), which is one song being sung.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{Store, StoreError};

/// Longest session name kept (characters).
pub const SESSION_NAME_MAX: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub name: String,
    /// Unix seconds.
    pub started_at: i64,
    /// Unix seconds; `None` while the session runs.
    pub ended_at: Option<i64>,
    /// Rounds sung with at least one named singer.
    pub rounds: u32,
    /// Different named singers in the session.
    pub singers: u32,
    /// Unix seconds; `None` before the first round.
    pub last_round_at: Option<i64>,
    /// Everyone in the session, whoever was picked last first; also those taken out of it.
    pub people: Vec<SessionSinger>,
}

impl SessionRecord {
    /// The people who are still in it.
    pub fn here(&self) -> impl Iterator<Item = &SessionSinger> {
        self.people.iter().filter(|p| p.here)
    }

    /// When something last happened in it (Unix seconds).
    pub fn last_at(&self) -> i64 {
        self.last_round_at.unwrap_or(0).max(self.started_at)
    }

    /// Still running, though its last song is long ago: nobody ended it.
    pub fn forgotten(&self, now_sec: i64) -> bool {
        self.ended_at.is_none() && now_sec - self.last_at() > FORGOTTEN_AFTER
    }
}

/// How long after its last song a session counts as forgotten (seconds).
const FORGOTTEN_AFTER: i64 = 8 * 3600;

/// Someone in a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSinger {
    pub name: String,
    /// Theirs in this session only.
    pub emoji: Option<String>,
    /// False once taken out of the session.
    pub here: bool,
}

/// One mic of a round, with everything the round's result had.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionScore {
    pub mic_number: u32,
    pub part: u32,
    /// `None`: sung without a name. Kept, but it counts nowhere in the session.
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRound {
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
    pub scores: Vec<SessionScore>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDetail {
    pub session: SessionRecord,
    /// In the order they were sung.
    pub rounds: Vec<SessionRound>,
}

/// What a finished round adds to the running session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRoundInput {
    pub id: String,
    pub song_id: String,
    pub title: String,
    pub artist: String,
    pub is_duet: bool,
    pub duration_ms: u32,
    pub key_shift: i32,
    pub played_at: i64,
    pub scores: Vec<SessionScore>,
}

fn now_sec() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

const SESSION_SELECT: &str = "SELECT e.id, e.name, e.started_at, e.ended_at,
        (SELECT count(*) FROM session_rounds r
          WHERE r.session_id = e.id
            AND EXISTS (SELECT 1 FROM session_scores s
                         WHERE s.round_id = r.id AND trim(s.singer_name) != '')),
        (SELECT count(DISTINCT s.singer_name COLLATE NOCASE)
           FROM session_scores s JOIN session_rounds r ON r.id = s.round_id
          WHERE r.session_id = e.id AND s.singer_name IS NOT NULL),
        (SELECT max(r.played_at) FROM session_rounds r WHERE r.session_id = e.id)
     FROM sessions e";

fn row_to_session(row: &rusqlite::Row<'_>) -> rusqlite::Result<SessionRecord> {
    Ok(SessionRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        rounds: row.get(4)?,
        singers: row.get(5)?,
        last_round_at: row.get(6)?,
        people: Vec::new(),
    })
}

fn people_of(conn: &Connection, id: &str) -> rusqlite::Result<Vec<SessionSinger>> {
    let mut stmt = conn.prepare_cached(
        "SELECT name, emoji, is_here FROM session_singers WHERE session_id = ?1
         ORDER BY last_used_at DESC, name;",
    )?;
    let rows = stmt.query_map(params![id], |row| {
        Ok(SessionSinger {
            name: row.get(0)?,
            emoji: row.get(1)?,
            here: row.get(2)?,
        })
    })?;
    rows.collect()
}

fn with_people(conn: &Connection, mut session: SessionRecord) -> rusqlite::Result<SessionRecord> {
    session.people = people_of(conn, &session.id)?;
    Ok(session)
}

/// The id of the session running now.
pub(crate) fn running(conn: &Connection) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT id FROM sessions WHERE ended_at IS NULL ORDER BY started_at DESC, rowid DESC LIMIT 1;",
        [],
        |r| r.get(0),
    )
    .optional()
}

/// Puts someone in a session, or back in it; their emoji stays.
pub(crate) fn join(
    conn: &Connection,
    session: &str,
    name: &str,
    now_ms: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO session_singers (session_id, name, last_used_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(session_id, name) DO UPDATE SET last_used_at = max(last_used_at, ?3), name = ?2, is_here = 1;",
        params![session, name, now_ms],
    )?;
    Ok(())
}

/// The id a round's score is saved under, for its mic.
pub fn score_id(round_id: &str, mic_number: u32) -> String {
    format!("{round_id}-{mic_number}")
}

fn clean_name(name: &str) -> Result<String, StoreError> {
    let name: String = name.trim().chars().take(SESSION_NAME_MAX).collect();
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(StoreError::Other("A session needs a name".into()));
    }
    Ok(name)
}

impl Store {
    /// Starts a session, with the people of an earlier one (`people_of`) and their emojis, or with nobody yet.
    /// Get Ready keeps its mics and difficulties, without names. Only one session runs at a time: starting another
    /// meanwhile is refused.
    pub fn session_start(
        &self,
        name: &str,
        people_of: Option<&str>,
    ) -> Result<SessionRecord, StoreError> {
        let name = clean_name(name)?;
        let from = people_of.map(str::to_string);
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            if running(&tx)?.is_some() {
                return Err(StoreError::Other("A session is already running".into()));
            }
            let id = format!("session-{}", uuid::Uuid::new_v4());
            tx.execute(
                "INSERT INTO sessions (id, name, started_at, ended_at) VALUES (?1, ?2, ?3, NULL);",
                params![id, name, now_sec()],
            )?;
            if let Some(from) = from {
                tx.execute(
                    "INSERT INTO session_singers (session_id, name, emoji, last_used_at)
                     SELECT ?1, name, emoji, last_used_at FROM session_singers
                     WHERE session_id = ?2 AND is_here = 1;",
                    params![id, from],
                )?;
            }
            tx.execute("DELETE FROM session_setup_slots;", [])?;
            tx.execute(
                "INSERT INTO session_setup_slots (slot_index, mic_number, part_index, singer, difficulty)
                 SELECT slot_index, mic_number, part_index, NULL, difficulty FROM last_setup_slots;",
                [],
            )?;
            let sql = format!("{SESSION_SELECT} WHERE e.id = ?1;");
            let session = tx.query_row(&sql, params![id], row_to_session)?;
            let session = with_people(&tx, session)?;
            tx.commit()?;
            Ok(session)
        })
    }

    /// The session running now, if any.
    pub fn session_active(&self) -> Result<Option<SessionRecord>, StoreError> {
        self.with_conn(|conn| {
            let Some(id) = running(conn)? else {
                return Ok(None);
            };
            let sql = format!("{SESSION_SELECT} WHERE e.id = ?1;");
            let session = conn.query_row(&sql, params![id], row_to_session)?;
            Ok(Some(with_people(conn, session)?))
        })
    }

    /// Every session, the newest first (the running one included).
    pub fn session_list(&self) -> Result<Vec<SessionRecord>, StoreError> {
        self.with_conn(|conn| {
            let sql = format!("{SESSION_SELECT} ORDER BY e.started_at DESC, e.rowid DESC;");
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map([], row_to_session)?;
            let mut out = Vec::new();
            for row in rows {
                out.push(with_people(conn, row?)?);
            }
            Ok(out)
        })
    }

    /// Ends a session; ending one that already ended keeps its first end. One that was forgotten ended with its last
    /// song, not now. Get Ready's setup is again the one from before it.
    pub fn session_end(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            let sql = format!("{SESSION_SELECT} WHERE e.id = ?1 AND e.ended_at IS NULL;");
            let session = tx.query_row(&sql, params![id], row_to_session).optional()?;
            if let Some(s) = session {
                let now = now_sec();
                let ended_at = if s.forgotten(now) { s.last_at() } else { now };
                tx.execute(
                    "UPDATE sessions SET ended_at = ?2 WHERE id = ?1;",
                    params![id, ended_at],
                )?;
                tx.execute("DELETE FROM session_setup_slots;", [])?;
            }
            tx.commit()?;
            Ok(())
        })
    }

    pub fn session_rename(&self, id: &str, name: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        let name = clean_name(name)?;
        self.with_conn(move |conn| {
            conn.execute(
                "UPDATE sessions SET name = ?2 WHERE id = ?1;",
                params![id, name],
            )?;
            Ok(())
        })
    }

    /// Deletes a session with all its rounds.
    pub fn session_delete(&self, id: &str) -> Result<(), StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "DELETE FROM session_scores WHERE round_id IN (SELECT id FROM session_rounds WHERE session_id = ?1);",
                params![id],
            )?;
            tx.execute("DELETE FROM session_rounds WHERE session_id = ?1;", params![id])?;
            tx.execute("DELETE FROM session_singers WHERE session_id = ?1;", params![id])?;
            tx.execute("DELETE FROM sessions WHERE id = ?1;", params![id])?;
            tx.commit()?;
            Ok(())
        })
    }

    /// Adds a finished round to the running session. Returns the session's id, or `None` when no session runs (the
    /// round then belongs to none). The same round twice is kept once.
    pub fn session_add_round(
        &self,
        round: &SessionRoundInput,
    ) -> Result<Option<String>, StoreError> {
        let round = round.clone();
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            let session = running(&tx)?;
            let Some(session_id) = session else {
                return Ok(None);
            };
            let added = tx.execute(
                "INSERT OR IGNORE INTO session_rounds
                    (id, session_id, song_id, title, artist, is_duet, duration_ms, key_shift, played_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9);",
                params![
                    round.id,
                    session_id,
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
                    "INSERT OR REPLACE INTO session_scores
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
                    let name = s.singer_name.as_deref().map(str::trim);
                    if let Some(name) = name.filter(|n| !n.is_empty()) {
                        join(&tx, &session_id, name, round.played_at.saturating_mul(1000))?;
                    }
                }
            }
            tx.commit()?;
            Ok(Some(session_id))
        })
    }

    /// Gives a singer of a round a name afterwards (Results' name picker): the round then counts for them, for the
    /// song's best score and in its session. Returns whether the round belongs to a session.
    pub fn round_name_singer(
        &self,
        round_id: &str,
        mic_number: u32,
        name: &str,
    ) -> Result<bool, StoreError> {
        let round_id = round_id.to_string();
        let name: String = name.trim().chars().take(24).collect();
        let name = Some(name).filter(|n| !n.is_empty());
        self.with_conn(move |conn| {
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "UPDATE scores SET singer_name = ?2, is_guest = ?3 WHERE id = ?1;",
                params![score_id(&round_id, mic_number), name, name.is_none()],
            )?;
            let changed = tx.execute(
                "UPDATE session_scores SET singer_name = ?3 WHERE round_id = ?1 AND mic_number = ?2;",
                params![round_id, mic_number, name],
            )?;
            if let (true, Some(name)) = (changed > 0, &name) {
                let session: String = tx.query_row(
                    "SELECT session_id FROM session_rounds WHERE id = ?1;",
                    params![round_id],
                    |r| r.get(0),
                )?;
                join(&tx, &session, name, now_ms())?;
            }
            tx.commit()?;
            Ok(changed > 0)
        })
    }

    /// A session with all its rounds, in the order they were sung.
    pub fn session_detail(&self, id: &str) -> Result<Option<SessionDetail>, StoreError> {
        let id = id.to_string();
        self.with_conn(move |conn| {
            let sql = format!("{SESSION_SELECT} WHERE e.id = ?1;");
            let Some(session) = conn.query_row(&sql, params![id], row_to_session).optional()? else {
                return Ok(None);
            };

            let session = with_people(conn, session)?;
            let mut scores: HashMap<String, Vec<SessionScore>> = HashMap::new();
            {
                let mut stmt = conn.prepare(
                    "SELECT s.round_id, s.mic_number, s.part, s.singer_name, s.profile_id, s.difficulty, s.score,
                            s.notes_hit, s.notes_total, s.golden_hit, s.golden_total, s.max_combo, s.accuracy,
                            s.rating, s.best_line_text, s.best_line_ratio
                     FROM session_scores s JOIN session_rounds r ON r.id = s.round_id
                     WHERE r.session_id = ?1
                     ORDER BY s.round_id, s.mic_number;",
                )?;
                let rows = stmt.query_map(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        SessionScore {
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
                 FROM session_rounds r LEFT JOIN songs s ON s.id = r.song_id
                 WHERE r.session_id = ?1
                 ORDER BY r.played_at ASC, r.id ASC;",
            )?;
            let rows = stmt.query_map(params![id], |row| {
                Ok(SessionRound {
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
            Ok(Some(SessionDetail { session, rounds }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(mic: u32, name: Option<&str>, points: u32) -> SessionScore {
        SessionScore {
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

    fn round(id: &str, at: i64, scores: Vec<SessionScore>) -> SessionRoundInput {
        SessionRoundInput {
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
        // No session: the round belongs to none.
        assert_eq!(
            store
                .session_add_round(&round("r0", 1, vec![score(1, Some("Mila"), 5000)]))
                .unwrap(),
            None
        );

        let session = store.session_start("  Birthday  ", None).unwrap();
        assert_eq!(session.name, "Birthday");
        assert!(
            store.session_start("Another", None).is_err(),
            "one session at a time"
        );
        assert_eq!(
            store.session_active().unwrap().map(|e| e.id),
            Some(session.id.clone())
        );

        let r1 = round(
            "r1",
            10,
            vec![score(1, Some("Mila"), 7000), score(2, None, 3000)],
        );
        assert_eq!(
            store.session_add_round(&r1).unwrap(),
            Some(session.id.clone())
        );
        // The same round again is kept once.
        store.session_add_round(&r1).unwrap();
        store
            .session_add_round(&round("r2", 20, vec![score(1, Some("Jonas"), 8000)]))
            .unwrap();

        let detail = store.session_detail(&session.id).unwrap().unwrap();
        assert_eq!(detail.rounds.len(), 2);
        assert_eq!(detail.rounds[0].id, "r1");
        assert_eq!(detail.rounds[0].scores.len(), 2);
        assert_eq!(detail.session.rounds, 2);
        assert_eq!(detail.session.singers, 2, "named singers only");

        // A name given afterwards counts.
        assert!(store.round_name_singer("r1", 2, "Ava").unwrap());
        assert_eq!(
            store
                .session_detail(&session.id)
                .unwrap()
                .unwrap()
                .session
                .singers,
            3
        );
        assert!(
            !store.round_name_singer("r0", 1, "Ava").unwrap(),
            "r0 belongs to no session"
        );

        // A round sung only without names is kept for Results, but doesn't count until someone gets a name.
        store
            .session_add_round(&round("r-anon", 25, vec![score(1, None, 5000)]))
            .unwrap();
        let detail = store.session_detail(&session.id).unwrap().unwrap();
        assert_eq!(detail.rounds.len(), 3);
        assert_eq!(
            detail.session.rounds, 2,
            "only rounds with a named singer count"
        );
        assert!(store.round_name_singer("r-anon", 1, "Ben").unwrap());
        assert_eq!(
            store
                .session_detail(&session.id)
                .unwrap()
                .unwrap()
                .session
                .rounds,
            3
        );

        store.session_end(&session.id).unwrap();
        assert_eq!(store.session_active().unwrap(), None);
        assert_eq!(
            store.session_add_round(&round("r3", 30, vec![])).unwrap(),
            None
        );
        let ended = store.session_list().unwrap();
        assert_eq!(ended.len(), 1);
        assert!(ended[0].ended_at.is_some());

        // A new session can start once the last one ended; deleting takes the rounds with it.
        let next = store.session_start("Next", None).unwrap();
        assert_eq!(store.session_list().unwrap()[0].id, next.id);
        store.session_delete(&session.id).unwrap();
        assert!(store.session_detail(&session.id).unwrap().is_none());
        assert_eq!(store.session_list().unwrap().len(), 1);
    }

    #[test]
    fn names_are_trimmed_and_required() {
        let store = Store::open_in_memory().unwrap();
        assert!(store.session_start("   ", None).is_err());
        let long = "x".repeat(80);
        assert_eq!(
            store
                .session_start(&long, None)
                .unwrap()
                .name
                .chars()
                .count(),
            SESSION_NAME_MAX
        );
    }

    fn slot(mic: u32, singer: Option<&str>) -> encore_core::GetReadySlot {
        encore_core::GetReadySlot {
            mic_number: mic,
            part_index: 0,
            singer: singer.map(str::to_string),
            difficulty: encore_core::Difficulty::Hard,
        }
    }

    fn here(s: &SessionRecord) -> Vec<(&str, Option<&str>)> {
        s.here()
            .map(|p| (p.name.as_str(), p.emoji.as_deref()))
            .collect()
    }

    #[test]
    fn a_session_shows_only_its_own_people() {
        let store = Store::open_in_memory().unwrap();
        store.names_add("Anna").unwrap();
        store.names_set_emoji("Anna", Some("🦊")).unwrap();
        store.save_last_setup(&[slot(1, Some("Anna"))]).unwrap();

        // Nobody is there yet, and the mics keep their place and difficulty without a name
        let party = store.session_start("Christmas party", None).unwrap();
        assert!(store.names_list().unwrap().is_empty());
        assert!(store.names_emojis().unwrap().is_empty());
        assert_eq!(store.get_last_setup().unwrap(), Some(vec![slot(1, None)]));

        store.names_add("Kevin").unwrap();
        store.names_set_emoji("Kevin", Some("🐸")).unwrap();
        store.save_last_setup(&[slot(1, Some("Kevin"))]).unwrap();
        assert_eq!(store.names_list().unwrap(), ["Kevin"]);

        // The same name has no emoji here
        store.names_add("Anna").unwrap();
        assert_eq!(
            store.names_emojis().unwrap(),
            [("Kevin".to_string(), "🐸".to_string())]
        );
        store.names_remove("Anna").unwrap();
        assert_eq!(store.names_list().unwrap(), ["Kevin"]);

        // Ended, everything is as it was before
        store.session_end(&party.id).unwrap();
        assert_eq!(store.names_list().unwrap(), ["Anna"]);
        assert_eq!(
            store.names_emojis().unwrap(),
            [("Anna".to_string(), "🦊".to_string())]
        );
        assert_eq!(
            store.get_last_setup().unwrap(),
            Some(vec![slot(1, Some("Anna"))])
        );
    }

    #[test]
    fn a_session_starts_with_the_people_of_another() {
        let store = Store::open_in_memory().unwrap();
        let first = store.session_start("Friday", None).unwrap();
        for name in ["Ben", "Cleo", "Dana"] {
            store.names_add(name).unwrap();
        }
        store.names_set_emoji("Cleo", Some("🌵")).unwrap();
        store.names_remove("Dana").unwrap();
        store.session_end(&first.id).unwrap();

        let next = store
            .session_start("Friday again", Some(&first.id))
            .unwrap();
        let mut people = here(&next);
        people.sort();
        assert_eq!(people, [("Ben", None), ("Cleo", Some("🌵"))]);

        // A change here leaves the first one alone
        store.names_set_emoji("Cleo", Some("🐙")).unwrap();
        let old = store.session_detail(&first.id).unwrap().unwrap().session;
        assert!(here(&old).contains(&("Cleo", Some("🌵"))));
        store.session_end(&next.id).unwrap();

        // An empty one knows nobody
        let empty = store.session_start("Work", None).unwrap();
        assert!(empty.people.is_empty());
        store.names_add("Cleo").unwrap();
        assert!(store.names_emojis().unwrap().is_empty());
    }

    #[test]
    fn whoever_sings_is_in_the_session_and_keeps_the_emoji_when_taken_out() {
        let store = Store::open_in_memory().unwrap();
        let s = store.session_start("Friday", None).unwrap();
        store.names_add("Mila").unwrap();
        store.names_set_emoji("Mila", Some("🐼")).unwrap();
        store
            .session_add_round(&round(
                "r1",
                10,
                vec![score(1, Some("Mila"), 7000), score(2, None, 3000)],
            ))
            .unwrap();
        store.round_name_singer("r1", 2, "Jonas").unwrap();
        assert_eq!(store.names_list().unwrap(), ["Jonas", "Mila"]);

        store.names_remove("Mila").unwrap();
        assert_eq!(store.names_list().unwrap(), ["Jonas"]);
        let detail = store.session_detail(&s.id).unwrap().unwrap();
        assert_eq!(detail.session.singers, 2);
        assert_eq!(detail.session.last_at(), detail.session.started_at);
        let mila = detail.session.people.iter().find(|p| p.name == "Mila");
        assert_eq!(
            mila.map(|p| (p.emoji.as_deref(), p.here)),
            Some((Some("🐼"), false))
        );
    }

    #[test]
    fn a_forgotten_session_ends_with_its_last_song() {
        let store = Store::open_in_memory().unwrap();
        let s = store.session_start("Friday", None).unwrap();
        assert!(!s.forgotten(now_sec()));
        let start = now_sec() - 20 * 3600;
        let set = move |c: &mut Connection| {
            c.execute("UPDATE sessions SET started_at = ?1;", params![start])?;
            Ok(())
        };
        store.with_conn(set).unwrap();
        store
            .session_add_round(&round(
                "r1",
                start + 600,
                vec![score(1, Some("Mila"), 7000)],
            ))
            .unwrap();
        assert!(store
            .session_active()
            .unwrap()
            .unwrap()
            .forgotten(now_sec()));
        store.session_end(&s.id).unwrap();
        let ended = store.session_detail(&s.id).unwrap().unwrap().session;
        assert_eq!(ended.ended_at, Some(start + 600));
    }
}
