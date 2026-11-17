import type { Scenario } from '../../registry';

/*
 * Vocal splitting (exploration, 2026-11-17, third pass): mock data for Settings › Audio › Vocal splitting. The models
 * are the suitable ones from doc-36 (bd-p3.13), with the size, quality and licence measured there. `speed` is what
 * the speed test measured on this computer (1 = a song is split as fast as it plays); the UI turns it into words and
 * times, and only Performance names hardware.
 */

export interface VsModel {
  id: string;
  name: string;
  /** Vocal SDR from doc-36: shown as a word, never as a number. */
  sdr?: number;
  mb: number;
  /** Keeps the backing singers in the music (lead and backing apart). */
  karaoke?: boolean;
  licence: string;
  /** Set when the weights' licence is unclear or disputed. */
  licenceNote?: string;
  /** What computer it needs, from the spike's measurements (doc-36): a keyword people can choose by before any test. */
  needs: 'Any computer' | 'Fast computer' | 'Very fast computer';
  downloaded: boolean;
  /** Measured on this computer after the download. */
  speed?: number;
}

export type Stage = 'audio' | 'page' | 'models' | 'recommend' | 'performance';

/** Split automatically: which songs join the queue on their own. Splitting a song by hand always works. */
export const MODES = ['Off', 'Picked and new songs', 'All songs'] as const;
export type Mode = (typeof MODES)[number];

/** Vocal splitting › Performance: the only place that names the processor or the graphics card. */
export type RunOn = 'Best' | 'Processor' | 'Graphics card' | 'AI accelerator';
export type Speed = 'Slow' | 'Balanced' | 'Fast';
export interface Performance {
  /** Split while singing: during a song the separator splits the song being sung first (it only starts with the
   * guide vocal when the split can stay ahead to the end), then the others waiting. Off: nothing during a song. */
  live: boolean;
  /** Laptops only: a desktop has no Pause on battery row. */
  battery: boolean;
  pauseOnBattery: boolean;
  /** The options this computer has, Best first. */
  options: RunOn[];
  runOn: RunOn;
  /** Options that don't work with the model in use: not listed, and a saved one falls back to Best. */
  notWithModel: RunOn[];
  speed: Speed;
}

export interface VsScenarioProps {
  scenarioId: string;
  models: VsModel[];
  /** The model in use, if any. */
  active: string | null;
  mode: Mode;
  performance: Performance;
  /** Songs with a guide vocal (their own or split) out of all songs. */
  library: { ready: number; total: number };
  /** What is being split right now, and how many songs wait after it. */
  now?: { title: string; pct: number };
  waiting: number;
  /** Why work waits, if it does. */
  paused?: string;
  /** Songs whose vocals the app split, by which model, and their size. */
  generated: { songs: number; mb: number; by?: string };
  stage: Stage;
  /** A download or speed test in progress (0–1), or the model just tested (recommend). */
  busy?: { id: string; pct: number; step: 'download' | 'test' };
}

// The list people choose from, sorted by what the computer needs, then by quality: the clean-licence models of doc-37.
// Kim Vocal 2 (licence unclear), HTDemucs FT (no better than SCNet and much bigger) and Duality Light (the same as
// Duality Karaoke without the backing singers) are left out.
const catalog = (downloaded: Record<string, number | true>): VsModel[] =>
  [
    { id: 'scnet-base', name: 'SCNet', sdr: 11.89, mb: 13, licence: 'MIT', needs: 'Any computer' as const },
    { id: 'duality-kara2-student', name: 'Duality Karaoke', sdr: 12.84, mb: 242, karaoke: true, licence: 'Apache-2.0', needs: 'Fast computer' as const },
    { id: 'duality', name: 'Duality', sdr: 14.0, mb: 464, licence: 'Apache-2.0', needs: 'Very fast computer' as const },
  ].map((m) => {
    const d = downloaded[m.id];
    return { ...m, downloaded: d !== undefined, speed: d === true ? undefined : d };
  });

const MAC_LAPTOP: Performance = {
  live: true,
  battery: true,
  pauseOnBattery: true,
  options: ['Best', 'Processor', 'Graphics card', 'AI accelerator'],
  runOn: 'Best',
  notWithModel: ['AI accelerator'],
  speed: 'Balanced',
};

const base = {
  mode: 'Picked and new songs' as Mode,
  performance: MAC_LAPTOP,
  library: { ready: 126, total: 312 },
  waiting: 0,
  generated: { songs: 0, mb: 0 },
};

export const VS_SCENARIOS: Scenario<VsScenarioProps>[] = [
  {
    id: 'not-set-up',
    label: 'Not set up yet',
    props: { scenarioId: 'not-set-up', ...base, models: catalog({}), active: null, library: { ready: 40, total: 312 }, stage: 'audio' },
  },
  {
    id: 'first-setup',
    label: 'First time: no model yet',
    props: { scenarioId: 'first-setup', ...base, models: catalog({}), active: null, library: { ready: 40, total: 312 }, stage: 'page' },
  },
  {
    id: 'fast',
    label: 'Fast computer, splitting a download',
    props: {
      scenarioId: 'fast',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6 }),
      active: 'duality-kara2-student',
      now: { title: 'Numb', pct: 0.4 },
      waiting: 2,
      generated: { songs: 86, mb: 540, by: 'Duality Karaoke' },
      stage: 'page',
    },
  },
  {
    id: 'all-songs',
    label: 'All songs, library being split',
    props: {
      scenarioId: 'all-songs',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6, duality: 2.3 }),
      active: 'duality',
      mode: 'All songs',
      library: { ready: 212, total: 312 },
      now: { title: 'Video Games', pct: 0.75 },
      waiting: 99,
      generated: { songs: 172, mb: 1080, by: 'Duality' },
      stage: 'page',
    },
  },
  {
    id: 'when-i-ask',
    label: 'Split automatically off',
    props: {
      scenarioId: 'when-i-ask',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6 }),
      active: 'duality-kara2-student',
      mode: 'Off',
      library: { ready: 52, total: 312 },
      generated: { songs: 12, mb: 75, by: 'Duality Karaoke' },
      stage: 'page',
    },
  },
  {
    id: 'slow',
    label: 'Slow computer, split while singing turned on by hand',
    props: {
      scenarioId: 'slow',
      ...base,
      models: catalog({ 'duality-kara2-student': 0.7 }),
      active: 'duality-kara2-student',
      performance: { ...MAC_LAPTOP, live: true },
      generated: { songs: 12, mb: 75, by: 'Duality Karaoke' },
      stage: 'performance',
    },
  },
  {
    id: 'very-slow',
    label: 'Very slow, all songs, on battery',
    props: {
      scenarioId: 'very-slow',
      ...base,
      models: catalog({ duality: 0.4 }),
      active: 'duality',
      mode: 'All songs',
      performance: { ...MAC_LAPTOP, live: false, speed: 'Slow' },
      library: { ready: 44, total: 312 },
      now: { title: 'Pompeii', pct: 0.1 },
      waiting: 267,
      paused: 'Waiting until the laptop is plugged in',
      generated: { songs: 4, mb: 25, by: 'Duality' },
      stage: 'page',
    },
  },
  {
    id: 'performance-desktop',
    label: 'Performance, desktop with a graphics card',
    props: {
      scenarioId: 'performance-desktop',
      ...base,
      models: catalog({ duality: 2.3 }),
      active: 'duality',
      performance: { ...MAC_LAPTOP, battery: false, options: ['Best', 'Processor', 'Graphics card'], notWithModel: [], speed: 'Fast' },
      stage: 'performance',
    },
  },
  {
    id: 'performance-fallback',
    label: 'Performance, saved option doesn’t work with the model',
    props: {
      scenarioId: 'performance-fallback',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6 }),
      active: 'duality-kara2-student',
      performance: { ...MAC_LAPTOP, runOn: 'AI accelerator' },
      stage: 'performance',
    },
  },
  {
    id: 'choose',
    label: 'Choosing a model',
    props: {
      scenarioId: 'choose',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6, duality: 2.3 }),
      active: 'duality-kara2-student',
      generated: { songs: 126, mb: 790, by: 'Duality Karaoke' },
      stage: 'models',
    },
  },
  {
    id: 'downloading',
    label: 'Downloading a model',
    props: {
      scenarioId: 'downloading',
      ...base,
      models: catalog({ 'duality-kara2-student': 1.6 }),
      active: 'duality-kara2-student',
      stage: 'models',
      busy: { id: 'duality', pct: 0.35, step: 'download' },
    },
  },
  {
    id: 'recommend',
    label: 'Suggestion, fast',
    props: {
      scenarioId: 'recommend',
      ...base,
      performance: { ...MAC_LAPTOP, live: false },
      models: catalog({ 'duality-kara2-student': 1.6, duality: 2.3 }),
      active: 'duality-kara2-student',
      stage: 'recommend',
      busy: { id: 'duality', pct: 1, step: 'test' },
    },
  },
  {
    id: 'recommend-slow',
    label: 'Suggestion, slow',
    props: {
      scenarioId: 'recommend-slow',
      ...base,
      models: catalog({ duality: 0.3 }),
      active: null,
      stage: 'recommend',
      busy: { id: 'duality', pct: 1, step: 'test' },
    },
  },
];
