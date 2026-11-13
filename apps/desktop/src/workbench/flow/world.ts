import type { Mic } from '../../ipc/bindings';
import type { ResultsData, SingSetup } from '../../shell/types';
import type { ActiveSinger, MicConfig, MatchResults, Song, SongSummary } from '../../types';
import { manySongs, mics as mockMics, SONGS } from '../scenarios';

/*
 * The flow's world: one shared mock state that every screen of the flow reads and changes. It is built from the
 * workbench's scenario data (scenarios/), so it stays deterministic. Changes go through the named actions below;
 * later subtasks add theirs here, and no screen changes the world any other way.
 */

export type WorldId = 'default' | 'big' | 'solo' | 'party' | 'empty';

export const WORLDS: { id: WorldId; label: string }[] = [
  { id: 'default', label: 'Default (40 songs, 4 mics)' },
  { id: 'big', label: 'Big library (10,000 songs)' },
  { id: 'solo', label: 'Solo (1 mic)' },
  { id: 'party', label: 'Party (8 mics)' },
  { id: 'empty', label: 'Empty library' },
];

export interface World {
  id: WorldId;
  songs: SongSummary[];
  mics: Mic[];
  /** Song ids marked as favorites. */
  favorites: string[];
  /** Song ids most recently sung first. */
  recent: string[];
  /** The Library's shelf and sort, and the song it focuses, kept across Get Ready and Settings. */
  library: LibraryMemory;
  /** The search query, and the song focus returns to when search reopens after Get Ready. */
  search: SearchMemory;
}

export interface LibraryMemory {
  shelf: string;
  sort: string;
  focusSongId: string | null;
  scrollOffset: number;
}

export interface SearchMemory {
  query: string;
  returnSongId: string | null;
}

const SONG_COUNT: Record<WorldId, number> = { default: 40, big: 10000, solo: 40, party: 40, empty: 0 };
const MIC_COUNT: Record<WorldId, number> = { default: 4, big: 4, solo: 1, party: 8, empty: 4 };

export function createWorld(id: WorldId): World {
  const count = SONG_COUNT[id];
  const songs = count === SONGS.length ? SONGS : manySongs(count);
  return {
    id,
    songs,
    mics: mockMics(MIC_COUNT[id]) as Mic[],
    favorites: songs.filter((s, i) => i % 5 === 4).map((s) => s.id),
    recent: [],
    library: { shelf: 'All songs', sort: 'Relevance', focusSongId: null, scrollOffset: 0 },
    search: { query: '', returnSongId: null },
  };
}

/* Actions. Pure: each returns the next world. */

export function toggleFavorite(world: World, songId: string): World {
  const favorites = world.favorites.includes(songId)
    ? world.favorites.filter((id) => id !== songId)
    : [...world.favorites, songId];
  return { ...world, favorites };
}

/** Puts a song at the front of Recently played after it is sung. */
export function markPlayed(world: World, songId: string): World {
  return { ...world, recent: [songId, ...world.recent.filter((id) => id !== songId)] };
}

/** Keeps the Library's shelf, sort and focused song for the next time it opens. */
export function setLibrary(world: World, patch: Partial<LibraryMemory>): World {
  return { ...world, library: { ...world.library, ...patch } };
}

/** Keeps the search query, and the song focus returns to, for the next time search opens. */
export function setSearch(world: World, patch: Partial<SearchMemory>): World {
  return { ...world, search: { ...world.search, ...patch } };
}

export function songById(world: World, songId: string): SongSummary | undefined {
  return world.songs.find((s) => s.id === songId);
}

/* Hand-offs to Sing and Results. Typed as the app's own shapes; the sing session that uses them is bd-p2.31.5. */

/** One singer per mic in the world, in mic order, as the Get Ready default. */
export function setupFor(world: World, songId: string): SingSetup | null {
  const summary = songById(world, songId);
  if (!summary) return null;
  const singers: ActiveSinger[] = world.mics.map((mic, i) => ({
    player: { id: i + 1, name: `Singer ${mic.number}` },
    mic: toMicConfig(mic),
    trackNumber: i + 1,
  }));
  // Until the scripted session (bd-p2.31.5) builds the full song, Sing gets the summary-shaped song.
  return { songId, song: summary as unknown as Song, summary, singers, isMultiplayer: singers.length > 1 };
}

/** Results for a sung song, with no scores yet. The Results screen (bd-p2.31.6) fills them in. */
export function resultsFor(setup: SingSetup): ResultsData {
  const resultId = `${setup.songId}-${Date.now()}`;
  const results: MatchResults = { resultId };
  return { resultId, songId: setup.songId, results, summary: setup.summary, singers: setup.singers };
}

function toMicConfig(mic: Mic): MicConfig {
  return {
    id: `mic-${mic.number}`,
    name: `Mic ${mic.number}`,
    deviceId: mic.device_id,
    deviceName: mic.device_name,
    channel: mic.channel,
    color: mic.color,
    gain: mic.gain,
  };
}
