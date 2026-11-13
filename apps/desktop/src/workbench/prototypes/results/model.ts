import { micHex } from '../../../design-system';
import type { Knob, KnobValues } from '../../registry';
import { duetScore, rankSlots, type RecordHighlight, type ResultSlot, type ResultsSong, type ResultsViewProps } from './props';
import { duetProgress, motionAt, type Motion } from './timing';

/* The knobs of the Results prototype, and the model the layouts draw from. */

export const RESULT_KNOBS: Knob[] = [
  { id: 'arrival', label: 'Arrival moment (ms, 0 plays it live)', kind: 'number', default: 0, min: 0, max: 6000, step: 100 },
  { id: 'replay', label: 'Replay the arrival (each step plays it again)', kind: 'number', default: 0, min: 0, max: 99, step: 1 },
  { id: 'reduce', label: 'Reduce motion', kind: 'toggle', default: false },
  { id: 'key', label: 'Key shift', kind: 'number', default: -2, min: -12, max: 12, step: 1 },
  { id: 'tie', label: 'Tie for first', kind: 'toggle', default: false },
  { id: 'nobody', label: 'Nobody sang', kind: 'toggle', default: false },
];

export interface ResultsKnobs {
  arrival: number;
  replay: number;
  reduce: boolean;
  key: number;
  tie: boolean;
  nobody: boolean;
}

export function readKnobs(knobs: KnobValues): ResultsKnobs {
  return {
    arrival: Number(knobs.arrival ?? 0),
    replay: Number(knobs.replay ?? 0),
    reduce: !!knobs.reduce,
    key: Number(knobs.key ?? 0),
    tie: !!knobs.tie,
    nobody: !!knobs.nobody,
  };
}

/** The knobs that change the result itself: a tie for first, or nobody singing. */
export function applyKnobs(slots: ResultSlot[], k: ResultsKnobs): ResultSlot[] {
  if (k.nobody) {
    return slots.map((s) => ({ ...s, received_frames: false, stats: { ...s.stats, score: 0 }, best_line: null, rank: null, highlight: null }));
  }
  const out = slots.map((s) => ({ ...s }));
  if (k.tie) {
    const lead = out.filter((s) => s.received_frames).sort((a, b) => b.stats.score - a.stats.score)[0];
    const second = out.find((s) => s.mic_number === 2);
    if (lead && second && second !== lead && second.received_frames) {
      second.stats = { ...second.stats, score: lead.stats.score, rating: lead.stats.rating };
    }
  }
  return rankSlots(out);
}

export interface Entry {
  slot: ResultSlot;
  mic: number;
  /** The mic's color, from tokens.json */
  color: string;
  /** The singer's name, or "Mic N" while anonymous */
  name: string;
  anonymous: boolean;
  scored: boolean;
  rank: number | null;
  highlight: RecordHighlight | null;
  part: number;
  /** Position in the ranking, which is also the order of arrival */
  index: number;
  motion: Motion;
  /** The leader, once its count has ended */
  lit: boolean;
  /** An anonymous row that was scored: it offers Add a name */
  canAdd: boolean;
  /** The score as it is counted so far */
  shown: number;
}

export interface ResultsModel {
  song: ResultsSong;
  keyShift: number;
  parts: number;
  isDuet: boolean;
  /** Every mic slot, ranked: scored rows by score, then the rest */
  ordered: Entry[];
  /** The ranked rows of each part, for songs with more than one part */
  byPart: Entry[][];
  partLabels: string[];
  duet: number | null;
  duetShown: number;
  duetDone: boolean;
  total: number;
  nobody: boolean;
  /** Anonymous, scored rows, in rank order */
  addables: Entry[];
}

export function buildModel(props: ResultsViewProps, slots: ResultSlot[], named: Record<number, string>, elapsed: number, keyShift: number): ResultsModel {
  const total = slots.length;
  const entries: Entry[] = slots.map((slot) => {
    const override = named[slot.mic_number];
    const singer = slot.singer;
    const anonymous = !override && singer.type === 'anonymous';
    const name = override ?? (singer.type === 'named' ? singer.name : `Mic ${slot.mic_number}`);
    const scored = slot.received_frames;
    return {
      slot,
      mic: slot.mic_number,
      color: micHex(slot.color),
      name,
      anonymous,
      scored,
      rank: slot.rank,
      highlight: slot.highlight,
      part: slot.part_index,
      index: 0,
      motion: motionAt(elapsed, 0, total),
      lit: false,
      canAdd: anonymous && scored,
      shown: 0,
    };
  });
  const ordered = [...entries].sort((a, b) => {
    if (a.scored !== b.scored) return a.scored ? -1 : 1;
    return b.slot.stats.score - a.slot.stats.score || a.mic - b.mic;
  });
  ordered.forEach((e, index) => {
    e.index = index;
    e.motion = motionAt(elapsed, index, total);
    e.lit = e.scored && e.rank === 1 && e.motion.done;
    e.shown = Math.round(e.slot.stats.score * e.motion.k);
  });
  const partIndexes = [...new Set(slots.map((s) => s.part_index))].sort((a, b) => a - b);
  const parts = partIndexes.length;
  const duet = parts > 1 ? duetScore(slots) : null;
  return {
    song: props.song,
    keyShift,
    parts,
    isDuet: parts > 1,
    ordered,
    byPart: partIndexes.map((p) => ordered.filter((e) => e.part === p)),
    partLabels: partIndexes.map((p) => {
      const name = props.song.part_names[p];
      return `Part ${'ABCDEFGH'[p]}${name ? ` · ${name}` : ''}`;
    }),
    duet,
    duetShown: duet == null ? 0 : Math.round(duet * duetProgress(elapsed, total)),
    duetDone: duetProgress(elapsed, total) >= 1,
    total,
    nobody: total > 0 && ordered.every((e) => !e.scored),
    addables: ordered.filter((e) => e.canAdd),
  };
}
