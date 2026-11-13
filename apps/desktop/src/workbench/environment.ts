import type { Mic, MicStatus, SongSummary } from '../ipc/bindings';
import { mics as micsOf } from './scenarios/party';
import { manySongs } from './scenarios/songs';
import type { Environment, MicOverrides } from './globalOptions';

/*
 * The environment: the general configuration a karaoke night has, set from the top bar and applied to the flow and
 * to every frame. Mics and songs are either as each frame's scenario says ('scenario') or a value set here. The
 * environment lives in the address (e.mics, e.missing, e.identify, e.songs, e.long, e.nocovers) and is remembered
 * per browser, as the global options are (globalOptions.ts reads and writes it).
 */

/** What "As scenario" means in the flow: the Default preset's mics and songs. */
export const FLOW_DEFAULT = { mics: 4, songs: 40 } as const;

/** The singer name the Long option uses: exactly 24 characters, the longest a singer can type. */
export const LONG_NAME = 'Esperanza Marisol Ortega';

export interface Preset {
  id: string;
  label: string;
  /** The menus the preset names. Anything else stays as it is. */
  patch: Partial<Environment>;
}

export const PRESETS: Preset[] = [
  { id: 'default', label: 'Default (40 songs, 4 mics)', patch: { mics: 4, songs: 40 } },
  { id: 'solo', label: 'Solo (1 mic)', patch: { mics: 1 } },
  { id: 'party', label: 'Party (8 mics)', patch: { mics: 8 } },
  { id: 'big', label: 'Big library (10,000 songs)', patch: { songs: 10000 } },
  { id: 'empty', label: 'Empty library', patch: { songs: 0 } },
  {
    id: 'stress',
    label: 'Stress (10,000 songs, 8 mics with one missing, long names)',
    patch: { mics: 8, songs: 10000, statuses: { 2: 'missing' }, long: true },
  },
];

/** The quick choices of the Mics menu. */
export const QUICK_STATUSES: { id: string; label: string; statuses: MicOverrides }[] = [
  { id: 'ready', label: 'All ready', statuses: {} },
  { id: 'missing', label: 'One missing', statuses: { 2: 'missing' } },
  { id: 'identify', label: 'One to identify', statuses: { 3: 'needs_identifying' } },
];

/** The mic count a frame or the flow shows: the environment's, or the scenario's own. */
export function micCountOf(env: Environment, scenarioCount: number): number {
  return env.mics === 'scenario' ? scenarioCount : env.mics;
}

/** The statuses that differ from connected, as overrides. */
export function overridesOf(list: Mic[]): MicOverrides {
  const out: MicOverrides = {};
  for (const m of list) if (m.status !== 'connected') out[m.number] = m.status;
  return out;
}

function withStatus(mic: Mic, status: MicStatus): Mic {
  return { ...mic, status, connected: status !== 'missing' };
}

/**
 * The mics a frame shows. `own` is the scenario's mics. The count comes from the environment, with mics of the
 * default status when the count changes; the statuses set here apply to every mic. The same array comes back when
 * the environment leaves the mics alone, so a frame can tell it was not changed.
 */
export function micsWith(own: Mic[], env: Environment): Mic[] {
  if (env.mics === 'scenario' && env.statuses === 'scenario') return own;
  const list = env.mics === 'scenario' || env.mics === own.length ? own : micsOf(env.mics);
  if (env.statuses === 'scenario') return list;
  return list.map((m) => withStatus(m, env.statuses === 'scenario' ? m.status : (env.statuses[m.number] ?? 'connected')));
}

const songCache = new Map<string, SongSummary[]>();

/** `manySongs`, remembered: a frame and the flow ask for the same library, and 10,000 songs is worth keeping. */
export function libraryOf(count: number, long: boolean, noCovers: boolean): SongSummary[] {
  const key = `${count}|${long}|${noCovers}`;
  let songs = songCache.get(key);
  if (!songs) {
    songs = manySongs(count, { long, noCovers });
    if (songCache.size > 8) songCache.clear();
    songCache.set(key, songs);
  }
  return songs;
}

/**
 * The songs a frame shows: its own, or the library the environment names (the same array when nothing changes).
 */
export function songsWith(own: SongSummary[], env: Environment): SongSummary[] {
  if (env.songs === 'scenario' && !env.long && !env.noCovers) return own;
  const count = env.songs === 'scenario' ? own.length : env.songs;
  if (count === own.length && !env.long && !env.noCovers) return own;
  return libraryOf(count, env.long, env.noCovers);
}
