import { createScriptedSingSource, type ScriptedSingSource } from '../../components/sing/singSource';
import type { SingLine, SingNote, SingPart, SingSong, SingTimelineModel } from '../../components/sing/singModel';

/*
 * The Sing session's data in the workbench (bd-p2.31.5): the generated song (no third-party lyrics: invented
 * syllables, a fixed melody per part, and the gaps a real chart has), the scripted source that sings it, and the
 * scores it produces. The Sing prototype and the flow's Sing both use it, so a song sung in the flow looks the
 * same as the one on the canvas.
 */

const SYLLABLES = ['la', 'li', 'lo', 'na', 'ne', 'ra', 'ri', 'ro'];
const LINES_PER_PART = 10;
const NOTES_PER_LINE = 7;
const NOTE_MS = 500;
const NOTE_LEN_MS = 450;
const FIRST_LINE_MS = 12000;
const LINE_STEP_MS = 4000;
const BREAK_START_MS = 31500;
const BREAK_END_MS = 43500;
export const SONG_MS = 70000;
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
export function buildSong(partCount: number): SingSong {
  return {
    parts: Array.from({ length: partCount }, (_, i) => buildPart(i)),
    total_duration_ms: SONG_MS,
  };
}

export const TIMELINE: SingTimelineModel = {
  gaps: [
    { kind: 'intro', start_ms: 0, end_ms: FIRST_LINE_MS, landing_ms: FIRST_LINE_MS - 3000 },
    { kind: 'break', start_ms: BREAK_START_MS, end_ms: BREAK_END_MS, landing_ms: BREAK_END_MS - 3000 },
    { kind: 'outro', start_ms: OUTRO_START_MS, end_ms: SONG_MS, landing_ms: null },
  ],
};


/** A singer's skill from their name: a number of notes missed every so often, 4 to 8, the same for the same name. */
export function missEveryFor(name: string): number {
  let hash = 0;
  for (const ch of name) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return 4 + (hash % 5);
}

export interface SessionSinger {
  micNumber: number;
  partIndex: number;
  name: string;
}

/** The scripted source for a song and its singers. Each singer's skill comes from their name, so scores differ but repeat. */
export function createSessionSource(song: SingSong, singers: SessionSinger[]): ScriptedSingSource {
  return createScriptedSingSource(
    song,
    singers.map((s) => ({ micNumber: s.micNumber, partIndex: s.partIndex, missEvery: missEveryFor(s.name) }))
  );
}

/** The score each singer has, by mic number, as the source reports it. */
export function scoresOf(source: { scores: { get(): Record<number, { score: number }> } }): Record<number, number> {
  const out: Record<number, number> = {};
  for (const [mic, value] of Object.entries(source.scores.get())) out[Number(mic)] = value.score;
  return out;
}

/** Song data by duet: one part, or two parts with the same timing. */
export function songFor(isDuet: boolean): SingSong {
  return buildSong(isDuet ? 2 : 1);
}
