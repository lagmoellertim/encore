import type { Scenario } from '../../registry';
import type { SingSong, SingSongSummary, SingTimelineModel, SingNote, SingLine, SingPart } from '../../../components/sing/singModel';
import type { LayoutPart, LayoutSinger, LaneMode } from '../../../components/sing/singLayout';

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
  hasVocals: boolean;
  guideVocalVolume: number;
  showRatings: boolean;
}

const SYLLABLES = ['la', 'li', 'lo', 'na', 'ne', 'ra', 'ri', 'ro'];
const LINES_PER_PART = 10;
const NOTES_PER_LINE = 7;
const NOTE_MS = 500;
const NOTE_LEN_MS = 450;
const FIRST_LINE_MS = 12000;
const LINE_STEP_MS = 4000;
const BREAK_START_MS = 31500;
const BREAK_END_MS = 43500;
const SONG_MS = 70000;
const OUTRO_START_MS = 63000;

/** A line's start in song time: a 12 s intro, a 12 s break after the fifth line, then steady lines. */
function lineStart(k: number): number {
  return k < 5 ? FIRST_LINE_MS + k * LINE_STEP_MS : BREAK_END_MS + (k - 5) * LINE_STEP_MS;
}

function buildPart(partIndex: number): SingPart {
  const lines: SingLine[] = [];
  for (let k = 0; k < LINES_PER_PART; k++) {
    const start = lineStart(k);
    const notes: SingNote[] = [];
    for (let i = 0; i < NOTES_PER_LINE; i++) {
      const noteStart = start + i * NOTE_MS;
      const syllable = SYLLABLES[(k + i + partIndex) % SYLLABLES.length];
      notes.push({
        note_type: i === 3 && k % 2 === 0 ? 'Golden' : 'Regular',
        pitch: 60 + Math.round(3 * Math.sin(k * 0.9 + i * 0.6 + partIndex * 2)) + (partIndex ? 4 : 0),
        lyric: i % 3 === 2 ? `${syllable} ` : syllable,
        start_ms: noteStart,
        duration_ms: NOTE_LEN_MS,
        end_ms: noteStart + NOTE_LEN_MS,
      });
    }
    lines.push({ notes, start_ms: start, end_ms: notes[notes.length - 1].end_ms });
  }
  return { name: `Part ${String.fromCharCode(65 + partIndex)}`, lines };
}

/** A song with one part, or two parts that share the same timing (a duet). */
function buildSong(partCount: number): SingSong {
  return {
    parts: Array.from({ length: partCount }, (_, i) => buildPart(i)),
    total_duration_ms: SONG_MS,
  };
}

const TIMELINE: SingTimelineModel = {
  gaps: [
    { kind: 'intro', start_ms: 0, end_ms: FIRST_LINE_MS, landing_ms: FIRST_LINE_MS - 3000 },
    { kind: 'break', start_ms: BREAK_START_MS, end_ms: BREAK_END_MS, landing_ms: BREAK_END_MS - 3000 },
    { kind: 'outro', start_ms: OUTRO_START_MS, end_ms: SONG_MS, landing_ms: null },
  ],
};

const SUMMARY: SingSongSummary = {
  title: 'Sample Song',
  artist: 'Aura Stars',
  cover: null,
  duration_ms: SONG_MS,
};

const SONG_SOLO = buildSong(1);
const SONG_DUET = buildSong(2);

const NAMES = ['Ana', 'Ben', 'Chris', 'Dana'];
const COLORS = ['cyan', 'pink', 'yellow', 'purple'];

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
