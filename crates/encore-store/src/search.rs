use crate::StoreError;
use rusqlite::Connection;
use unicode_normalization::UnicodeNormalization;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordToken {
    pub norm: String,
    /// For each character in `norm`, stores `(utf16_start, utf16_end)` in the original string.
    pub map: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub song_id: String,
    pub tier: u8,
    pub dist: usize,
    pub title_matches: Vec<(usize, usize)>,
    pub artist_matches: Vec<(usize, usize)>,
}

pub trait SearchIndex: Send + Sync {
    fn search(&self, conn: &Connection, query: &str) -> Result<Vec<SearchHit>, StoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SqliteSearchIndex;

fn is_combining_mark(c: char) -> bool {
    ('\u{0300}'..='\u{036F}').contains(&c)
        || ('\u{1AB0}'..='\u{1AFF}').contains(&c)
        || ('\u{1DC0}'..='\u{1DFF}').contains(&c)
        || ('\u{20D0}'..='\u{20FF}').contains(&c)
        || ('\u{FE20}'..='\u{FE2F}').contains(&c)
}

fn is_apostrophe(c: char) -> bool {
    c == '\'' || c == '’' || c == '‘' || c == '`' || c == '´'
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || is_apostrophe(c)
}

/// Tokenize string into folded words with maps back to original UTF-16 character ranges.
/// Case, accents and apostrophes are ignored. Other punctuation separates words.
pub fn tokens(s: &str) -> Vec<WordToken> {
    let mut out = Vec::new();
    let mut current_chars: Vec<(char, usize, usize)> = Vec::new();
    let mut utf16_offset = 0;

    for c in s.chars() {
        let len_u16 = c.len_utf16();
        let start = utf16_offset;
        let end = utf16_offset + len_u16;
        utf16_offset = end;

        if is_word_char(c) {
            current_chars.push((c, start, end));
        } else if !current_chars.is_empty() {
            if let Some(token) = build_token(&current_chars) {
                out.push(token);
            }
            current_chars.clear();
        }
    }

    if !current_chars.is_empty() {
        if let Some(token) = build_token(&current_chars) {
            out.push(token);
        }
    }

    out
}

fn build_token(chars: &[(char, usize, usize)]) -> Option<WordToken> {
    let mut norm = String::new();
    let mut map = Vec::new();

    for &(ch, start, end) in chars {
        if is_apostrophe(ch) {
            continue;
        }

        if ch.is_ascii_alphanumeric() {
            norm.push(ch.to_ascii_lowercase());
            map.push((start, end));
        } else if ch.is_alphanumeric() {
            for decomp in ch.nfd() {
                if is_combining_mark(decomp) {
                    continue;
                }
                for lower in decomp.to_lowercase() {
                    norm.push(lower);
                    map.push((start, end));
                }
            }
        }
    }

    if norm.is_empty() {
        None
    } else {
        Some(WordToken { norm, map })
    }
}

pub fn query_words(q: &str) -> Vec<String> {
    tokens(q).into_iter().map(|t| t.norm).collect()
}

pub fn typos_allowed(len: usize) -> usize {
    if len < 4 {
        0
    } else if len < 8 {
        1
    } else {
        2
    }
}

/// Optimal string alignment distance: insert, delete, replace, and neighbor swap.
pub fn distance(a: &str, b: &str, max: usize) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let n = a_chars.len();
    let m = b_chars.len();

    if n.abs_diff(m) > max {
        return max + 1;
    }

    let mut prev2: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=m).collect();
    let mut cur: Vec<usize> = vec![0; m + 1];

    for i in 1..=n {
        cur[0] = i;
        for j in 1..=m {
            let cost = if a_chars[i - 1] == b_chars[j - 1] {
                0
            } else {
                1
            };
            let mut val = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1
                && j > 1
                && a_chars[i - 1] == b_chars[j - 2]
                && a_chars[i - 2] == b_chars[j - 1]
            {
                val = val.min(prev2[j - 2] + 1);
            }
            cur[j] = val;
        }
        prev2 = prev;
        prev = cur.clone();
    }

    prev[m]
}

fn token_range(word: &WordToken, start: usize, len: usize) -> (usize, usize) {
    let orig_start = word.map[start].0;
    let orig_end = word.map[start + len - 1].1;
    (orig_start, orig_end)
}

pub struct WordMatchResult {
    pub tier: u8,
    pub dist: usize,
    pub title_hits: Vec<(usize, usize)>,
    pub artist_hits: Vec<(usize, usize)>,
}

pub fn match_word(
    qw: &str,
    title_tokens: &[WordToken],
    artist_tokens: &[WordToken],
) -> Option<WordMatchResult> {
    let mut title_hits = Vec::new();
    let mut artist_hits = Vec::new();
    let mut tier = 9u8;

    let qw_len = qw.chars().count();

    // 1. Starts: title word start (tier 0) or artist word start (tier 1)
    for w in title_tokens {
        if w.norm.starts_with(qw) {
            title_hits.push(token_range(w, 0, qw_len));
            tier = 0;
        }
    }
    for w in artist_tokens {
        if w.norm.starts_with(qw) {
            artist_hits.push(token_range(w, 0, qw_len));
            tier = tier.min(1);
        }
    }
    if tier < 9 {
        return Some(WordMatchResult {
            tier,
            dist: 0,
            title_hits,
            artist_hits,
        });
    }

    // 2. Parts: substring inside a word with index > 0 (tier 2)
    for w in title_tokens {
        if let Some(byte_idx) = w.norm.find(qw) {
            let char_idx = w.norm[..byte_idx].chars().count();
            if char_idx > 0 {
                title_hits.push(token_range(w, char_idx, qw_len));
                tier = 2;
            }
        }
    }
    for w in artist_tokens {
        if let Some(byte_idx) = w.norm.find(qw) {
            let char_idx = w.norm[..byte_idx].chars().count();
            if char_idx > 0 {
                artist_hits.push(token_range(w, char_idx, qw_len));
                tier = 2;
            }
        }
    }
    if tier < 9 {
        return Some(WordMatchResult {
            tier: 2,
            dist: 0,
            title_hits,
            artist_hits,
        });
    }

    // 3. Typo: compared against whole words in title and artist (tier 3)
    let max = typos_allowed(qw_len);
    if max > 0 {
        let mut best = max + 1;
        let mut best_word: Option<&WordToken> = None;
        let mut best_is_title = true;

        for w in title_tokens {
            let d = distance(qw, &w.norm, max);
            if d < best {
                best = d;
                best_word = Some(w);
                best_is_title = true;
            }
        }
        for w in artist_tokens {
            let d = distance(qw, &w.norm, max);
            if d < best {
                best = d;
                best_word = Some(w);
                best_is_title = false;
            }
        }

        if let Some(bw) = best_word {
            if best <= max {
                let r = token_range(bw, 0, bw.norm.chars().count());
                if best_is_title {
                    title_hits.push(r);
                } else {
                    artist_hits.push(r);
                }
                return Some(WordMatchResult {
                    tier: 3,
                    dist: best,
                    title_hits,
                    artist_hits,
                });
            }
        }
    }

    None
}

pub fn merge_ranges(mut ranges: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    if ranges.is_empty() {
        return ranges;
    }
    ranges.sort_by_key(|r| (r.0, r.1));
    let mut merged = Vec::with_capacity(ranges.len());
    let mut cur = ranges[0];

    for r in ranges.into_iter().skip(1) {
        if r.0 <= cur.1 {
            cur.1 = cur.1.max(r.1);
        } else {
            merged.push(cur);
            cur = r;
        }
    }
    merged.push(cur);
    merged
}

pub struct MatchedSongCandidate {
    pub id: String,
    pub title: String,
    pub plays: u32,
    pub tier: u8,
    pub dist: usize,
    pub title_matches: Vec<(usize, usize)>,
    pub artist_matches: Vec<(usize, usize)>,
}

pub fn match_song_candidate(
    id: &str,
    title: &str,
    artist: &str,
    plays: u32,
    words: &[String],
) -> Option<MatchedSongCandidate> {
    let title_toks = tokens(title);
    let artist_toks = tokens(artist);

    let mut overall_tier: u8 = 0;
    let mut total_dist: usize = 0;
    let mut title_hits: Vec<(usize, usize)> = Vec::new();
    let mut artist_hits: Vec<(usize, usize)> = Vec::new();

    for qw in words {
        let m = match_word(qw, &title_toks, &artist_toks)?;
        overall_tier = overall_tier.max(m.tier);
        total_dist += m.dist;
        title_hits.extend(m.title_hits);
        artist_hits.extend(m.artist_hits);
    }

    // A whole-field match outranks even a popular song with a matching word.
    let exact = |field: &[WordToken]| field.iter().map(|t| &t.norm).eq(words);
    let tier = if exact(&artist_toks) {
        0
    } else if exact(&title_toks) {
        1
    } else {
        2 + overall_tier
    };
    Some(MatchedSongCandidate {
        id: id.to_string(),
        title: title.to_string(),
        plays,
        tier,
        dist: total_dist,
        title_matches: merge_ranges(title_hits),
        artist_matches: merge_ranges(artist_hits),
    })
}

pub fn search_catalog(conn: &Connection, query: &str) -> Result<Vec<SearchHit>, StoreError> {
    let words = query_words(query);
    if words.is_empty() {
        return Ok(Vec::new());
    }

    let mut stmt = conn.prepare_cached(
        "SELECT
            s.id,
            s.title,
            s.artist,
            COALESCE((SELECT sp.play_count FROM song_prefs sp WHERE sp.song_id = s.id), 0) AS plays
         FROM songs s
         WHERE (s.status = 'ok' OR s.broken_reason IS NOT NULL)
           AND s.duplicate_of IS NULL
           AND s.status NOT IN ('missing', 'pending', 'failed');",
    )?;

    let mut matched: Vec<MatchedSongCandidate> = Vec::new();

    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, u32>(3)?,
        ))
    })?;

    for item in rows {
        let (id, title, artist, plays) = item?;
        if let Some(candidate) = match_song_candidate(&id, &title, &artist, plays, &words) {
            matched.push(candidate);
        }
    }

    // Rank:
    // 1. Exact artist, exact title, then the existing word match tiers
    // 2. Closeness (dist asc, applies to typo tier where dist > 0)
    // 3. Play count desc
    // 4. Title asc
    matched.sort_by(|a, b| {
        a.tier
            .cmp(&b.tier)
            .then_with(|| a.dist.cmp(&b.dist))
            .then_with(|| b.plays.cmp(&a.plays))
            .then_with(|| a.title.cmp(&b.title))
    });

    let hits = matched
        .into_iter()
        .map(|m| SearchHit {
            song_id: m.id,
            tier: m.tier,
            dist: m.dist,
            title_matches: m.title_matches,
            artist_matches: m.artist_matches,
        })
        .collect();

    Ok(hits)
}

impl SearchIndex for SqliteSearchIndex {
    fn search(&self, conn: &Connection, query: &str) -> Result<Vec<SearchHit>, StoreError> {
        search_catalog(conn, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slice_utf16(s: &str, start: usize, end: usize) -> String {
        let utf16: Vec<u16> = s.encode_utf16().collect();
        String::from_utf16_lossy(&utf16[start..end])
    }

    #[test]
    fn test_tokens_accents_and_apostrophes() {
        let t1 = tokens("Beyoncé");
        assert_eq!(t1.len(), 1);
        assert_eq!(t1[0].norm, "beyonce");
        assert_eq!(
            slice_utf16("Beyoncé", t1[0].map[0].0, t1[0].map[6].1),
            "Beyoncé"
        );

        let t2 = tokens("Déjà Vu");
        assert_eq!(t2.len(), 2);
        assert_eq!(t2[0].norm, "deja");
        assert_eq!(t2[1].norm, "vu");
        assert_eq!(
            slice_utf16("Déjà Vu", t2[0].map[0].0, t2[0].map[3].1),
            "Déjà"
        );
        assert_eq!(slice_utf16("Déjà Vu", t2[1].map[0].0, t2[1].map[1].1), "Vu");

        let t3 = tokens("Don't Stop Me Now");
        assert_eq!(t3[0].norm, "dont");
        assert_eq!(
            slice_utf16("Don't Stop Me Now", t3[0].map[0].0, t3[0].map[3].1),
            "Don't"
        );
    }

    #[test]
    fn test_typos_allowed() {
        assert_eq!(typos_allowed(0), 0);
        assert_eq!(typos_allowed(1), 0);
        assert_eq!(typos_allowed(2), 0);
        assert_eq!(typos_allowed(3), 0);
        assert_eq!(typos_allowed(4), 1);
        assert_eq!(typos_allowed(7), 1);
        assert_eq!(typos_allowed(8), 2);
        assert_eq!(typos_allowed(12), 2);
    }

    #[test]
    fn test_distance_and_neighbor_swap() {
        assert_eq!(distance("abbba", "abba", 1), 1);
        assert_eq!(distance("bohemain", "bohemian", 2), 1); // neighbor swap
        assert_eq!(distance("qen", "queen", 0), 1); // exceeds max 0
    }

    #[test]
    fn test_matching_requirements() {
        // 'beyonce' finds Beyoncé
        let bey = tokens("Beyoncé");
        let m_bey = match_word("beyonce", &bey, &[]);
        assert!(m_bey.is_some());
        let hit = m_bey.unwrap();
        assert_eq!(hit.tier, 0);
        assert_eq!(
            slice_utf16("Beyoncé", hit.title_hits[0].0, hit.title_hits[0].1),
            "Beyoncé"
        );

        // 'eja' finds Déjà Vu as a word part
        let deja = tokens("Déjà Vu");
        let m_eja = match_word("eja", &deja, &[]);
        assert!(m_eja.is_some());
        let hit_eja = m_eja.unwrap();
        assert_eq!(hit_eja.tier, 2);
        assert_eq!(
            slice_utf16("Déjà Vu", hit_eja.title_hits[0].0, hit_eja.title_hits[0].1),
            "éjà"
        );

        // 'dont' finds Don't Stop Me Now
        let dont = tokens("Don't Stop Me Now");
        let m_dont = match_word("dont", &dont, &[]);
        assert!(m_dont.is_some());
        let hit_dont = m_dont.unwrap();
        assert_eq!(hit_dont.tier, 0);
        assert_eq!(
            slice_utf16(
                "Don't Stop Me Now",
                hit_dont.title_hits[0].0,
                hit_dont.title_hits[0].1
            ),
            "Don't"
        );

        // 'abbba' finds ABBA
        let abba = tokens("ABBA");
        let m_abba = match_word("abbba", &abba, &[]);
        assert!(m_abba.is_some());
        assert_eq!(m_abba.unwrap().tier, 3);

        // 'bohemain' finds Bohemian Rhapsody
        let bohem = tokens("Bohemian Rhapsody");
        let m_bohem = match_word("bohemain", &bohem, &[]);
        assert!(m_bohem.is_some());
        assert_eq!(m_bohem.unwrap().tier, 3);

        // 'qen' finds no typo match for Queen
        let queen = tokens("Queen");
        let m_queen = match_word("qen", &queen, &[]);
        assert!(m_queen.is_none());
    }

    #[test]
    fn test_multi_word_and_worst_tier() {
        let words_both = query_words("abba dancing");
        let c1 = match_song_candidate("1", "Dancing Queen", "ABBA", 0, &words_both);
        assert!(c1.is_some());
        let res = c1.unwrap();
        // The query spans both fields, so the weaker artist word match decides.
        assert_eq!(res.tier, 3);
        assert_eq!(res.title_matches.len(), 1);
        assert_eq!(res.artist_matches.len(), 1);

        // 'dancing banana' returns nothing
        let words_banana = query_words("dancing banana");
        let c2 = match_song_candidate("1", "Dancing Queen", "ABBA", 0, &words_banana);
        assert!(c2.is_none());
    }

    #[test]
    fn test_tier_ordering_and_ties() {
        let qw = query_words("dance");

        // Song 1: Title word start
        let s1 = match_song_candidate("1", "Dance Queen", "ABBA", 5, &qw).unwrap();
        // Song 2: Artist word start
        let s2 = match_song_candidate("2", "Waterloo", "Dance Crew", 10, &qw).unwrap();
        // Song 3: Word part
        let s3 = match_song_candidate("3", "Sundance", "Band", 20, &qw).unwrap();
        // Song 4: Typo (dist 1: "dacne" -> "dance")
        let s4 = match_song_candidate("4", "Dacne Girl", "Band", 50, &qw).unwrap();

        assert_eq!(s1.tier, 2);
        assert_eq!(s2.tier, 3);
        assert_eq!(s3.tier, 4);
        assert_eq!(s4.tier, 5);

        let mut list = [s4, s3, s2, s1];
        list.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| a.dist.cmp(&b.dist))
                .then_with(|| b.plays.cmp(&a.plays))
                .then_with(|| a.title.cmp(&b.title))
        });

        assert_eq!(list[0].id, "1");
        assert_eq!(list[1].id, "2");
        assert_eq!(list[2].id, "3");
        assert_eq!(list[3].id, "4");

        // Ties in exact tier: play count desc, then title asc
        let t1 = match_song_candidate("a", "Dance A", "Artist", 10, &qw).unwrap();
        let t2 = match_song_candidate("b", "Dance B", "Artist", 20, &qw).unwrap();
        let t3 = match_song_candidate("c", "Dance C", "Artist", 10, &qw).unwrap();
        let mut exact_ties = [t1, t2, t3];
        exact_ties.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| a.dist.cmp(&b.dist))
                .then_with(|| b.plays.cmp(&a.plays))
                .then_with(|| a.title.cmp(&b.title))
        });
        assert_eq!(exact_ties[0].id, "b"); // plays: 20
        assert_eq!(exact_ties[1].id, "a"); // plays: 10, title: "Dance A"
        assert_eq!(exact_ties[2].id, "c"); // plays: 10, title: "Dance C"

        // Ties in typo tier: closeness (dist asc), then play count desc, then title asc
        let qw_typo = query_words("bohemain"); // length 8
                                               // Bohemian: dist 1 (swap), plays 5
        let typo1 = match_song_candidate("t1", "Bohemian Song", "Artist", 5, &qw_typo).unwrap();
        // Bohemin: dist 1 (extra 'a'), plays 10
        let typo2 = match_song_candidate("t2", "Bohemin Song", "Artist", 10, &qw_typo).unwrap();
        // Bohemia: dist 2 (swap + missing 'n'), plays 100
        let typo3 = match_song_candidate("t3", "Bohemia Song", "Artist", 100, &qw_typo).unwrap();

        assert_eq!(typo1.dist, 1);
        assert_eq!(typo2.dist, 1);
        assert_eq!(typo3.dist, 2);

        let mut typo_list = [typo3, typo1, typo2];
        typo_list.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| a.dist.cmp(&b.dist))
                .then_with(|| b.plays.cmp(&a.plays))
                .then_with(|| a.title.cmp(&b.title))
        });

        assert_eq!(typo_list[0].id, "t2"); // dist 1, plays 10
        assert_eq!(typo_list[1].id, "t1"); // dist 1, plays 5
        assert_eq!(typo_list[2].id, "t3"); // dist 2, plays 100
    }
}
