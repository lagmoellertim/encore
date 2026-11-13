import type { LibrarySection, SongSummary } from '../../lib/libraryTypes';
import { SORT_STOPS } from '../../components/library/libraryGrid';

/*
 * The Library's data, as the workbench computes it: the shelves, the sorts and their sections, a random pick,
 * and the search matcher. The app asks Rust (store.rs: build_library_where, get_sort_order_sql, library_sections);
 * this file approximates those rules on the mock songs so the Library and Search screens react to choices.
 * Where it differs from Rust, a comment says so. Pure functions only: the flow and the single frames both use them.
 */

export const LAST_PLAYED = 'Last played';

export const SHELVES = ['All songs', 'Favorites', 'Recently played', 'New', 'Duets', 'Never sung'];

/** What the library is computed from: the songs, the favorite ids and the recently played ids (most recent first). */
export interface LibraryInput {
  songs: SongSummary[];
  favorites: string[];
  recent: string[];
}

/** The sorts a shelf offers. Recently played adds "Last played" first, as the app does. */
export function sortsFor(shelf: string): string[] {
  return shelf === 'Recently played' ? [LAST_PLAYED, ...SORT_STOPS] : SORT_STOPS;
}

/** The sort a shelf starts with when the user has not picked one: Last played on Recently played, Relevance elsewhere. */
export function defaultSort(shelf: string): string {
  return shelf === 'Recently played' ? LAST_PLAYED : 'Relevance';
}

/** The sort a shelf shows after a change of shelf or sort: Recently played never shows Relevance, others never show Last played. */
export function sortFor(shelf: string, sort: string): string {
  if (shelf === 'Recently played') return sortsFor(shelf).includes(sort) && sort !== 'Relevance' ? sort : LAST_PLAYED;
  return sort === LAST_PLAYED ? 'Relevance' : sort;
}

/** Whether a sort groups songs under side labels. Relevance and Last played don't. */
export function isSectioned(sort: string): boolean {
  return sort !== 'Relevance' && sort !== LAST_PLAYED;
}

/** Each song with its favorite flag from the world. */
export function withFavorites(input: LibraryInput): SongSummary[] {
  const favorites = new Set(input.favorites);
  return input.songs.map((s) => (s.is_favorite === favorites.has(s.id) ? s : { ...s, is_favorite: favorites.has(s.id) }));
}

/**
 * The songs a shelf holds, in the order the shelf starts with. Favorites are the world's favorites. Recently played
 * is the world's recent list, most recent first (the app keeps the last 30). New is songs from 2020 on, since the mock
 * songs have no added date; the app uses the songs added in the last 14 days. Never sung is songs not in recent.
 */
export function shelfSongs(input: LibraryInput, shelf: string): SongSummary[] {
  const songs = withFavorites(input);
  const favorites = new Set(input.favorites);
  switch (shelf) {
    case 'Favorites':
      return songs.filter((s) => favorites.has(s.id));
    case 'Recently played': {
      const byId = new Map(songs.map((s) => [s.id, s] as const));
      return input.recent.slice(0, 30).map((id) => byId.get(id)).filter((s): s is SongSummary => !!s);
    }
    case 'New':
      return songs.filter((s) => (s.year ?? 0) >= 2020);
    case 'Duets':
      return songs.filter((s) => s.is_duet);
    case 'Never sung': {
      const recent = new Set(input.recent);
      return songs.filter((s) => !recent.has(s.id));
    }
    default:
      return songs;
  }
}

/** The shelves to show: All songs and Favorites always, the rest when they hold songs or are the active one. */
export function visibleShelves(input: LibraryInput, active: string): string[] {
  return SHELVES.filter((s) => s === 'All songs' || s === 'Favorites' || s === active || shelfSongs(input, s).length > 0);
}

/**
 * Orders a shelf's songs for a sort. Title and artist sort on the whole string (Rust sorts on a normalised title
 * column); years sort on the year with unknown years last; Recently added approximates the added date by the
 * list order, since the mock songs have none; Last played keeps the shelf's own order.
 */
export function orderSongs(songs: SongSummary[], sort: string): SongSummary[] {
  const copy = [...songs];
  switch (sort) {
    case 'Title A–Z':
      return copy.sort((a, b) => a.title.localeCompare(b.title) || a.artist.localeCompare(b.artist));
    case 'Artist A–Z':
      return copy.sort((a, b) => a.artist.localeCompare(b.artist) || a.title.localeCompare(b.title));
    case 'Newest first':
      return copy.sort((a, b) => (b.year ?? -1) - (a.year ?? -1) || a.title.localeCompare(b.title));
    case 'Oldest first':
      return copy.sort((a, b) => (a.year ?? Infinity) - (b.year ?? Infinity) || a.title.localeCompare(b.title));
    case 'Recently added':
      return copy.reverse();
    default:
      return copy;
  }
}

/** The side label of a song for a sectioned sort, as store.rs library_sections writes them. */
function labelOf(song: SongSummary, sort: string): string {
  if (sort === 'Title A–Z' || sort === 'Artist A–Z') {
    const first = (sort === 'Title A–Z' ? song.title : song.artist).charAt(0).toUpperCase();
    return /[A-Z]/.test(first) ? first : '#';
  }
  if (sort === 'Newest first' || sort === 'Oldest first') {
    return song.year === null ? 'Unknown year' : `${Math.floor(song.year / 10) * 10}s`;
  }
  // Recently added: the app's three groups by age. The mock has no age, so the order stands in for it.
  return '';
}

/** Contiguous groups of songs under the same side label, with their offsets. Recently added splits by thirds. */
export function sectionsOf(songs: SongSummary[], sort: string): LibrarySection[] {
  if (!isSectioned(sort)) return [];
  const sections: LibrarySection[] = [];
  songs.forEach((song, i) => {
    const label =
      sort === 'Recently added'
        ? i < songs.length / 3
          ? 'This week'
          : i < (2 * songs.length) / 3
            ? 'This month'
            : 'Earlier'
        : labelOf(song, sort);
    const last = sections[sections.length - 1];
    if (last && last.label === label) {
      last.count += 1;
    } else {
      sections.push({ label, offset: i, count: 1 });
    }
  });
  return sections;
}

/** A random index in a list of `total` songs, other than `current` when there is more than one. */
export function randomIndex(total: number, current: number | null, random: () => number = Math.random): number | null {
  if (total === 0) return null;
  let index = Math.floor(random() * total);
  if (current !== null && index === current && total > 1) index = (index + 1) % total;
  return index;
}

/* Search: the matcher below is the workbench's stand-in for library_query's text search (doc-25). */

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
