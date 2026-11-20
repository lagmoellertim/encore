import type { Scenario } from '../../registry';
import type { SingSong, SingSongSummary, SingTimelineModel } from '../../../components/sing/singModel';
import type { LayoutPart, LayoutSinger, LaneMode } from '../../../components/sing/singLayout';
import { buildSong, SONG_MS, TIMELINE } from '../../mock/session';
import { coverAt } from '../../scenarios/covers';
import { CORE_MIC_COLORS } from '../../scenarios/party';

/*
 * Sing scenarios (bd-p2.30.7): the View's props for each state the workbench shows. The song is generated
 * here (no third-party lyrics): invented syllables, a fixed melody per part, and the gaps a real chart has,
 * an intro, a break and an outro. Every scenario names its singers, lanes and moment.
 */

/** The View's data for one scenario, plus the position the song starts from. */
export interface SingWorkbenchProps {
  /** Unique per scenario, so switching scenario mounts the screen fresh. */
  scenarioKey: string;
  summary: SingSongSummary;
  song: SingSong;
  timeline: SingTimelineModel;
  parts: LayoutPart[];
  singers: LayoutSinger[];
  laneMode: LaneMode;
  positionMs: number;
  isPaused: boolean;
  /** A seek is waiting for the live vocal split: the song holds and a spinner shows. */
  waitingForSplit?: boolean;
  hasVocals: boolean;
  guideVocalVolume: number;
  showRatings: boolean;
  /** A song video behind the lanes (a still from /__workbench/videos), or null for the blurred cover. */
  videoUrl: string | null;
}

/** The workbench's song-video stills (one frame each, made by scripts/still-workbench-videos.ts): one per frame shape. */
export const SING_VIDEOS = { wide: '/__workbench/videos/wide.mp4', '4x3': '/__workbench/videos/4x3.mp4', '1x1': '/__workbench/videos/1x1.mp4' } as const;

const SUMMARY: SingSongSummary = {
  title: 'Sample Song',
  artist: 'Encore Stars',
  cover: coverAt(0),
  duration_ms: SONG_MS,
};

const SONG_SOLO = buildSong(1);
const SONG_DUET = buildSong(2);

const NAMES = ['Ana', 'Ben', 'Chris', 'Dana'];
/** The core mic colors in order, so mic 1 has the same color here as on every other screen. */
const COLORS = CORE_MIC_COLORS;

/** A singer on a mic, named and coloured as the setup names them. */
function singer(index: number, partIndex: number): LayoutSinger {
  return { micNumber: index + 1, partIndex, name: NAMES[index], color: COLORS[index] };
}

const ONE_PART: LayoutPart[] = [{ index: 0, name: 'Part A' }];
const TWO_PARTS: LayoutPart[] = [
  { index: 0, name: 'Part A' },
  { index: 1, name: 'Part B' },
];

const base = {
  summary: SUMMARY,
  videoUrl: SING_VIDEOS.wide,
  timeline: TIMELINE,
  laneMode: 'part' as LaneMode,
  isPaused: false,
  hasVocals: false,
  guideVocalVolume: 0.5,
  showRatings: true,
};

export const SING_SCENARIOS: Scenario<SingWorkbenchProps>[] = [
  {
    id: 'one-singer',
    label: 'One singer',
    props: {
      ...base,
      scenarioKey: 'one-singer',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0)],
      positionMs: 24500,
    },
  },
  {
    id: 'two-singers',
    label: 'Two singers',
    props: {
      ...base,
      scenarioKey: 'two-singers',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0), singer(1, 0)],
      positionMs: 25000,
    },
  },
  {
    id: 'four-singers',
    label: 'Four singers',
    props: {
      ...base,
      scenarioKey: 'four-singers',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0), singer(1, 0), singer(2, 0), singer(3, 0)],
      positionMs: 25000,
    },
  },
  {
    id: 'duet',
    label: 'Duet, both parts',
    props: {
      ...base,
      scenarioKey: 'duet',
      song: SONG_DUET,
      parts: TWO_PARTS,
      singers: [singer(0, 0), singer(1, 1)],
      positionMs: 25500,
    },
  },
  {
    id: 'paused-menu',
    label: 'Paused, pause menu open',
    props: {
      ...base,
      scenarioKey: 'paused-menu',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0), singer(1, 0)],
      positionMs: 25000,
      isPaused: true,
      hasVocals: true,
      guideVocalVolume: 0.6,
    },
  },
  {
    id: 'waiting-for-split',
    label: 'Seek waiting for the vocal split',
    props: {
      ...base,
      scenarioKey: 'waiting-for-split',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0), singer(1, 0)],
      positionMs: 40000,
      waitingForSplit: true,
      hasVocals: true,
    },
  },
  {
    id: 'near-end',
    label: 'Near the end',
    props: {
      ...base,
      scenarioKey: 'near-end',
      song: SONG_SOLO,
      parts: ONE_PART,
      singers: [singer(0, 0), singer(1, 0)],
      positionMs: 60200,
    },
  },
  {
    id: 'lanes-per-mic',
    label: 'Lanes: one per mic',
    props: {
      ...base,
      scenarioKey: 'lanes-per-mic',
      song: SONG_DUET,
      parts: TWO_PARTS,
      singers: [singer(0, 0), singer(1, 0), singer(2, 1), singer(3, 1)],
      laneMode: 'mic',
      positionMs: 25000,
    },
  },
];
