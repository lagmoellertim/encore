import type { SongSummary } from '../../../ipc/bindings';

/*
 * A simple match over the scenario's songs, standing in for the Rust search (doc-25 "Search rules").
 * It is NOT the real ranking, which the app gets from library_query. It follows the same tiers:
 *   1 a title word starts with the query word, 2 an artist word does, 3 part of a word,
 *   4 a typo (bd-m00: none under 4 letters, one for 4 to 7, two for 8 or more; a missing, extra or
 *     wrong letter, or two neighboring letters swapped).
 * Every query word must match, and a song takes the tier of its worst word. Within a tier the
 * songs keep the title order, where the app uses play count. Accents and apostrophes are ignored.
 */

interface Word {
  text: string;
  start: number;
  end: number;
}

interface Hit {
  tier: number;
  field: 'title' | 'artist';
  range: [number, number];
}

function fold(text: string): string {
  return text.normalize('NFD').replace(/\p{M}/gu, '').replace(/'/g, '').toLowerCase();
}

function wordsIn(text: string): Word[] {
  return [...text.matchAll(/[\p{L}\p{N}']+/gu)]
    .map((m) => ({ text: fold(m[0]), start: m.index ?? 0, end: (m.index ?? 0) + m[0].length }))
    .filter((w) => w.text.length > 0);
}

function allowedTypos(length: number): number {
  if (length < 4) return 0;
  return length < 8 ? 1 : 2;
}

/** Optimal string alignment distance, within `max` edits. */
function within(a: string, b: string, max: number): boolean {
  if (Math.abs(a.length - b.length) > max) return false;
  const d: number[][] = [];
  for (let i = 0; i <= a.length; i++) d[i] = [i];
  for (let j = 0; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let best = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) {
        best = Math.min(best, d[i - 2][j - 2] + 1);
      }
      d[i][j] = best;
    }
  }
  return d[a.length][b.length] <= max;
}

/** The best hit for one query word, or null when no word of the song matches it. */
function bestHit(query: string, title: Word[], artist: Word[]): Hit | null {
  let best: Hit | null = null;
  const consider = (hit: Hit) => {
    if (!best || hit.tier < best.tier) best = hit;
  };
  const fields: [Word[], 'title' | 'artist', number][] = [
    [title, 'title', 1],
    [artist, 'artist', 2],
  ];
  for (const [words, field, base] of fields) {
    for (const w of words) {
      if (w.text.startsWith(query)) {
        consider({ tier: base, field, range: [w.start, w.start + query.length] });
      } else {
        const at = w.text.indexOf(query);
        if (at >= 0) consider({ tier: 3, field, range: [w.start + at, w.start + at + query.length] });
      }
    }
  }
  if (best) return best;
  const max = allowedTypos(query.length);
  if (max === 0) return null;
  for (const [words, field] of fields) {
    for (const w of words) {
      if (within(query, w.text, max)) consider({ tier: 4, field, range: [w.start, w.end] });
    }
  }
  return best;
}

/** Songs that match every word of the query, best first, with their match ranges set. */
export function matchSongs(songs: SongSummary[], query: string): SongSummary[] {
  const words = fold(query).match(/[\p{L}\p{N}]+/gu) ?? [];
  if (words.length === 0) return [];

  const ranked: { song: SongSummary; tier: number }[] = [];
  for (const song of songs) {
    const title = wordsIn(song.title);
    const artist = wordsIn(song.artist);
    const titleRanges: [number, number][] = [];
    const artistRanges: [number, number][] = [];
    let worst = 0;
    let matched = true;
    for (const word of words) {
      const hit = bestHit(word, title, artist);
      if (!hit) {
        matched = false;
        break;
      }
      worst = Math.max(worst, hit.tier);
      (hit.field === 'title' ? titleRanges : artistRanges).push(hit.range);
    }
    if (matched) ranked.push({ song: { ...song, title_matches: titleRanges, artist_matches: artistRanges }, tier: worst });
  }

  ranked.sort((a, b) => a.tier - b.tier || a.song.title.localeCompare(b.song.title));
  return ranked.map((r) => r.song);
}
