import type { Scenario } from '../../registry';
import {
  SPLIT_MODES,
  type SplitMode,
  type SplitRunOn,
  type SplitSpeed,
  type VocalSplittingBusy,
  type VocalSplittingGenerated,
  type VocalSplittingLibrary,
  type VocalSplittingModel,
  type VocalSplittingNow,
} from '../../../components/settings/VocalSplittingView';

/*
 * Vocal splitting (doc-37): mock data for Settings › Audio › Vocal splitting scenarios. The models are the
 * clean-licence ones from doc-36 / doc-37. `speed` is what the speed test measured on this computer
 * (1 = a song is split as fast as it plays); the View turns it into words and times, and only Performance names hardware.
 */

export type VsModel = VocalSplittingModel;
export type Stage = 'audio' | 'page' | 'models' | 'recommend' | 'performance';

export const MODES = SPLIT_MODES;
export type Mode = SplitMode;
export type RunOn = SplitRunOn;
export type Speed = SplitSpeed;

export interface Performance {
  live: boolean;
  battery: boolean;
  pauseOnBattery: boolean;
  options: RunOn[];
  runOn: RunOn;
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
  library: VocalSplittingLibrary;
  /** What is being split right now, and how many songs wait after it. */
  now?: VocalSplittingNow;
  waiting: number;
  /** Why work waits, if it does. */
  paused?: string;
  /** Songs whose vocals the app split, by which model, and their size. */
  generated: VocalSplittingGenerated;
  stage: Stage;
  /** A download or speed test in progress (0–1), or the model just tested (recommend). */
  busy?: VocalSplittingBusy;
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
