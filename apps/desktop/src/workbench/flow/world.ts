import type { GetReadySlot, Mic } from '../../ipc/bindings';
import type { ResultsData, SingSetup } from '../../shell/types';
import type { ActiveSinger, MicConfig, Song, SongSummary } from '../../types';
import { manySongs, mics as micsOf } from '../scenarios';
import { FLOW_DEFAULT, micsWith } from '../environment';
import type { Environment } from '../globalOptions';
import { DEFAULT_NAMES, slotsFor, withName } from '../mock/getReady';
import { songFor } from '../mock/session';
import { initialSettingsMemory, type SettingsMemory } from '../mock/settings';

/*
 * The flow's world: one shared mock state that every screen of the flow reads and changes. It is built from the
 * environment (environment.ts), with mock data from scenarios/, so it stays deterministic. Changes go through the
 * named actions below; no screen changes the world any other way.
 */

/** The Sing speed in the flow dock. 16x finishes a song in about five seconds. */
export type FlowSpeed = 1 | 4 | 16;

export interface World {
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
  /** Get Ready's slots and key, kept per song so going back and in again keeps the setup. */
  getReady: Record<string, GetReadyMemory>;
  /** Singer names used before, most recently used first. Get Ready's picker shows them. */
  names: string[];
  /** The guide vocal level, 0 to 100, one for all songs. */
  guideVocalPct: number;
  /** Settings: the preferences, the library folders and the latency calibration. The mics stay in `mics`. */
  settings: SettingsMemory;
  /** The Sing speed. */
  speed: FlowSpeed;
  /** The songs sung in this run, oldest first, with each scored mic's score (for records and personal bests). */
  sung: SungRecord[];
  /** The Results idea the dock picked (an id of RESULTS_IDEAS in flow/screens/results.tsx). */
  resultsIdea: string;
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

export interface GetReadyMemory {
  slots: GetReadySlot[];
  currentKey: number;
}

/** A sung song's result, carried from Sing to Results: the Results data plus each mic's score. */
export interface SungResults extends ResultsData {
  scores: Record<number, number>;
}

/** A song sung in this run: each scored mic's score, and its singer's name (null while the mic is anonymous). */
export interface SungRecord {
  resultId: string;
  songId: string;
  rows: { mic: number; name: string | null; score: number }[];
}

/** The world the environment describes. "As scenario" is the Default preset's mics and songs. */
export function createWorld(env: Environment): World {
  const songCount = env.songs === 'scenario' ? FLOW_DEFAULT.songs : env.songs;
  const micCount = env.mics === 'scenario' ? FLOW_DEFAULT.mics : env.mics;
  const songs = manySongs(songCount, { long: env.long });
  return {
    songs,
    mics: micsWith(micsOf(micCount), env),
    favorites: songs.filter((s, i) => i % 5 === 4).map((s) => s.id),
    recent: [],
    library: { shelf: 'All songs', sort: 'Relevance', focusSongId: null, scrollOffset: 0 },
    search: { query: '', returnSongId: null },
    getReady: {},
    names: DEFAULT_NAMES,
    guideVocalPct: 50,
    settings: initialSettingsMemory(),
    speed: 1,
    sung: [],
    resultsIdea: 'list',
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

/** Saves a song's Get Ready slots. */
export function setSlots(world: World, songId: string, slots: GetReadySlot[]): World {
  const memory = world.getReady[songId] ?? { slots, currentKey: 0 };
  return { ...world, getReady: { ...world.getReady, [songId]: { ...memory, slots } } };
}

/** Saves a song's key. */
export function setKey(world: World, songId: string, currentKey: number): World {
  const memory = world.getReady[songId] ?? { slots: [], currentKey };
  return { ...world, getReady: { ...world.getReady, [songId]: { ...memory, currentKey } } };
}

/** The slots a song's Get Ready shows: the saved ones, or the defaults for its part count. */
export function slotsOf(world: World, songId: string, isDuet: boolean): GetReadySlot[] {
  return slotsFor(world.getReady[songId]?.slots, world.mics, isDuet ? 2 : 1);
}

export function setGuideVocal(world: World, pct: number): World {
  return { ...world, guideVocalPct: Math.max(0, Math.min(100, Math.round(pct))) };
}

export function setVoiceVolume(world: World, vol: number): World {
  return {
    ...world,
    settings: {
      ...world.settings,
      settings: {
        ...world.settings.settings,
        voice_volume: Math.max(0, Math.min(1, vol)),
      },
    },
  };
}

/** Remembers a name the picker used, so it is first next time. */
export function addName(world: World, name: string): World {
  return { ...world, names: withName(world.names, name) };
}

export function setSpeed(world: World, speed: FlowSpeed): World {
  return { ...world, speed };
}

export function setResultsIdea(world: World, resultsIdea: string): World {
  return { ...world, resultsIdea };
}

export function songById(world: World, songId: string): SongSummary | undefined {
  return world.songs.find((s) => s.id === songId);
}

/* Hand-offs to Sing and Results. */

/** The Sing setup a song's Get Ready slots make: one singer per slot, in slot order. Null when the song is not in the world. */
export function setupFor(world: World, songId: string): SingSetup | null {
  const summary = songById(world, songId);
  if (!summary) return null;
  const slots = slotsOf(world, songId, summary.is_duet);
  const singers: ActiveSinger[] = slots.map((slot) => {
    const mic = world.mics.find((m) => m.number === slot.mic_number);
    const name = slot.singer ?? `Guest ${slot.mic_number}`;
    return {
      player: { id: `p-${slot.mic_number}`, name, color: mic?.color ?? 'cyan' },
      mic: toMicConfig(mic ?? fallbackMic(slot.mic_number)),
      trackNumber: slot.part_index + 1,
    };
  });
  return {
    songId,
    song: songFor(summary.is_duet) as unknown as Song,
    summary,
    singers,
    isMultiplayer: singers.length > 1,
    slots: slots.map((slot) => ({
      mic_number: slot.mic_number,
      part_index: slot.part_index,
      difficulty: slot.difficulty,
      singer: slot.singer
        ? { type: 'named', name: slot.singer, profile_id: null, is_guest: false }
        : { type: 'anonymous' },
    })) as SingSetup['slots'],
  };
}

/** The Results data for a song just sung, with the score each mic earned. */
export function resultsFor(setup: SingSetup, scores: Record<number, number>): SungResults {
  const resultId = `${setup.songId}-${Date.now()}`;
  return {
    resultId,
    songId: setup.songId,
    results: { resultId },
    summary: setup.summary,
    singers: setup.singers,
    scores,
  };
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

function fallbackMic(number: number): Mic {
  return {
    number,
    device_id: '',
    device_name: '',
    channel: 1,
    gain: 0.5,
    color: 'cyan',
    connected: false,
    status: 'missing',
    latency_ms: 0,
    calibrated: false,
  } as Mic;
}
