import type { BestLineInfo, Difficulty, MicColor, ScoreStats, Singer } from '../../ipc/bindings';
import type { ActiveSinger } from '../../types';
import { addName, markPlayed, setSlots, slotsOf, type SungRecord, type SungResults, type World } from '../flow/world';
import { ratingOf } from '../prototypes/results/scenarios';
import { rankSlots, type RecordHighlight, type ResultSlot, type ResultsViewProps } from '../prototypes/results/props';
import { songFor } from './session';

/*
 * The results of a song sung in the flow (bd-p2.31.6): the ranks, ratings, stats, duet score, and the records and
 * personal bests against the songs sung earlier in this run. Scores come from Sing. The numbers Rust would derive
 * (stats, best line, ranks, highlights) are computed here from the scores, so the screen can be walked in the flow.
 * Records count named singers only, and only against results saved before this one.
 */

/** The mic number of a sung singer (its mic id is "mic-N"). */
function micNumberOf(singer: ActiveSinger): number {
  return Number(singer.mic.id.replace(/\D/g, ''));
}

/** The scored mics of a sung result, by mic number. */
function scoredOf(sung: SungResults): { mic: number; score: number }[] {
  return Object.entries(sung.scores)
    .map(([mic, score]) => ({ mic: Number(mic), score }))
    .sort((a, b) => a.mic - b.mic);
}

/** The name a mic's Get Ready slot holds, or null while the mic is anonymous. */
function nameOf(world: World, sung: SungResults, mic: number): string | null {
  const slot = slotsOf(world, sung.songId, sung.summary.is_duet).find((s) => s.mic_number === mic);
  return slot?.singer ?? null;
}

/** Saves a song sung in the flow: its scored mics, named or not. Idempotent, and a result nobody scored saves nothing. */
export function recordResult(world: World, sung: SungResults): World {
  if (world.sung.some((r) => r.resultId === sung.resultId)) return world;
  const scored = scoredOf(sung);
  if (scored.length === 0) return world;
  const record: SungRecord = {
    resultId: sung.resultId,
    songId: sung.songId,
    rows: scored.map(({ mic, score }) => ({ mic, score, name: nameOf(world, sung, mic) })),
  };
  return markPlayed({ ...world, sung: [...world.sung, record] }, sung.songId);
}

/**
 * Names an anonymous row of a sung result. The name is kept for Sing again (the mic's Get Ready slot), joins the
 * player list for the next Get Ready, and makes the score count for records from now on.
 */
export function nameResultSlot(world: World, sung: SungResults, mic: number, name: string): World {
  const clean = name.trim();
  if (!clean) return world;
  const slots = slotsOf(world, sung.songId, sung.summary.is_duet).map((s) =>
    s.mic_number === mic ? { ...s, singer: clean } : s
  );
  const next = addName(setSlots(world, sung.songId, slots), clean);
  return {
    ...next,
    sung: next.sung.map((r) =>
      r.resultId === sung.resultId
        ? { ...r, rows: r.rows.map((row) => (row.mic === mic ? { ...row, name: clean } : row)) }
        : r
    ),
  };
}

/** The earlier saved scores of this song: named rows only, from results other than this one. */
function earlierRows(world: World, sung: SungResults): { name: string; score: number }[] {
  return world.sung
    .filter((r) => r.resultId !== sung.resultId && r.songId === sung.songId)
    .flatMap((r) => r.rows)
    .flatMap((row) => (row.name === null ? [] : [{ name: row.name, score: row.score }]));
}

/**
 * The highlights of this result. A song record: the highest named score of this result, if it equals or beats every
 * earlier saved score of the song (and the song had one before); ties with it share it. A personal best: any other
 * named row whose score equals or beats every earlier score of the same name (and that name had one before).
 */
function highlightsOf(
  world: World,
  sung: SungResults,
  named: { mic: number; name: string; score: number }[]
): Map<number, RecordHighlight> {
  const out = new Map<number, RecordHighlight>();
  if (named.length === 0) return out;
  const earlier = earlierRows(world, sung);
  const top = Math.max(...named.map((r) => r.score));
  if (earlier.length && top >= Math.max(...earlier.map((e) => e.score))) {
    for (const row of named) if (row.score === top) out.set(row.mic, 'record');
  }
  for (const row of named) {
    if (out.has(row.mic)) continue;
    const own = earlier.filter((e) => e.name === row.name);
    if (own.length && row.score >= Math.max(...own.map((e) => e.score))) out.set(row.mic, 'personal_best');
  }
  return out;
}

/** The stats of a score, from the part's notes: hits follow the score, totals follow the chart. */
function statsOf(score: number, scored: boolean, notes: { note_type: string }[]): ScoreStats {
  const notesTotal = notes.length;
  const goldenTotal = notes.filter((n) => n.note_type === 'Golden').length;
  const notesHit = scored ? Math.round((notesTotal * score) / 10000) : 0;
  const goldenHits = scored ? Math.round(goldenTotal * Math.min(1, score / 9800)) : 0;
  return {
    score: scored ? score : 0,
    combo: 0,
    max_combo: 0,
    regular_hits: notesHit - goldenHits,
    regular_total: notesTotal - goldenTotal,
    golden_hits: goldenHits,
    golden_total: goldenTotal,
    notes_hit: notesHit,
    notes_total: notesTotal,
    accuracy: scored ? score / 10000 : 0,
    rating: scored ? ratingOf(score) : 'ToneDeaf',
  };
}

/** The Results screen's props for a song sung in the flow, from the scores and the world as it is now. */
export function resultsViewFor(world: World, sung: SungResults): ResultsViewProps {
  const { summary } = sung;
  const song = songFor(summary.is_duet);
  const saved = slotsOf(world, sung.songId, summary.is_duet);
  const rows: ResultSlot[] = (sung.singers ?? []).map((singer) => {
    const mic = micNumberOf(singer);
    const slot = saved.find((s) => s.mic_number === mic);
    const worldMic = world.mics.find((m) => m.number === mic);
    const part = Math.max(0, singer.trackNumber - 1);
    const scored = sung.scores[mic] !== undefined;
    const score = sung.scores[mic] ?? 0;
    const notes = song.parts[part]?.lines.flatMap((l) => l.notes) ?? [];
    const firstLine = song.parts[part]?.lines[0]?.notes.map((n) => n.lyric).join('').trim() ?? '';
    const singerOf: Singer = slot?.singer
      ? { type: 'named', name: slot.singer, profile_id: null, is_guest: false }
      : { type: 'anonymous' };
    return {
      mic_number: mic,
      part_index: part,
      color: (worldMic?.color ?? singer.player.color ?? 'cyan') as MicColor,
      singer: singerOf,
      difficulty: (slot?.difficulty ?? 'normal') as Difficulty,
      received_frames: scored,
      stats: statsOf(score, scored, notes),
      best_line: scored ? ({ line_index: 0, text: firstLine, hit_ratio: Math.min(1, score / 10000 + 0.05) } as BestLineInfo) : null,
      rank: null,
      highlight: null,
    };
  });

  const named = rows.flatMap((r) =>
    r.received_frames && r.singer.type === 'named' ? [{ mic: r.mic_number, name: r.singer.name, score: r.stats.score }] : []
  );
  const highlights = highlightsOf(world, sung, named);
  const slots = rankSlots(rows).map((s) => ({ ...s, highlight: highlights.get(s.mic_number) ?? null }));

  return {
    song: {
      title: summary.title,
      artist: summary.artist,
      cover: summary.cover,
      screen_color: summary.screen_color,
      part_names: summary.is_duet ? [summary.p1_name ?? '', summary.p2_name ?? ''] : [''],
      is_duet: summary.is_duet,
    },
    key_shift: 0,
    slots,
    players: world.names,
  };
}
