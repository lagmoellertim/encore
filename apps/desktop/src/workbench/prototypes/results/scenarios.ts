import type { BestLineInfo, Difficulty, RatingGrade, ScoreStats } from '../../../ipc/bindings';
import { party, SONGS } from '../../scenarios';
import type { Scenario } from '../../registry';
import { rankSlots, type ResultSlot, type ResultsViewProps } from './props';

/* Mock results for the scenarios. Scores, names and records are invented, as the scenario data is elsewhere. */

const SCORES = [9412, 8101, 5230, 7344, 6120, 3980, 8790, 2210];
const DIFFICULTIES: Difficulty[] = ['normal', 'easy', 'hard', 'normal', 'easy', 'normal', 'hard', 'easy'];
const PLAYERS = ['Ana', 'Ben', 'Chris', 'Dee', 'Eli', 'Fay', 'Gus', 'Hana', 'Maximilian', 'Jo'];
const BEST_LINE = 'Is this the real life, is this just fantasy';

/** The rating words and their thresholds stay as they are (doc-28, decision 1). */
const GRADES: [number, RatingGrade][] = [
  [9200, 'Superstar'],
  [8500, 'LeadSinger'],
  [7500, 'RisingStar'],
  [6000, 'Hopeful'],
  [4000, 'Wannabe'],
  [2000, 'Amateur'],
  [0, 'ToneDeaf'],
];

/** The rating word for a score. Rust decides the grade; the duet score's grade is derived here until it has an IPC field. */
export function ratingOf(score: number): RatingGrade {
  return GRADES.find(([threshold]) => score >= threshold)![1];
}

function statsFor(score: number, scored: boolean): ScoreStats {
  const notesTotal = 300;
  const goldenTotal = 14;
  const notesHit = scored ? Math.round((notesTotal * score) / 10800) : 0;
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

function bestLineFor(score: number): BestLineInfo {
  return { line_index: 0, text: BEST_LINE, hit_ratio: Math.min(1, (score / 92 + 4) / 100) };
}

interface Spec {
  mics: number;
  parts?: number;
  song: 'solo' | 'duet' | 'trio';
  anonymous?: boolean;
  silent?: boolean;
  records?: boolean;
}

/** A base song as the Results screen shows it: its cover and the screen color the app computes from it. */
function songOf(index: number, part_names: string[], is_duet: boolean): ResultsViewProps['song'] {
  const s = SONGS[index];
  return { title: s.title, artist: s.artist, cover: s.cover, screen_color: s.screen_color, part_names, is_duet };
}

const SONG_FOR: Record<Spec['song'], ResultsViewProps['song']> = {
  solo: songOf(2, [''], false),
  duet: songOf(11, ['Freddie', 'Choir'], true),
  trio: songOf(6, ['Verse', 'Chorus', 'Bridge'], false),
};

function build(spec: Spec): ResultsViewProps {
  const roster = party(spec.mics);
  const parts = spec.parts ?? 1;
  const lastSilent = spec.silent && spec.mics > 1;
  const base: ResultSlot[] = roster.mics.map((mic, i) => {
    const scored = !(lastSilent && i === spec.mics - 1);
    const anonymous = !!spec.anonymous && i === 2;
    const name = roster.slots[i].singer ?? 'Cleo';
    return {
      mic_number: mic.number,
      part_index: i % parts,
      color: mic.color,
      singer: anonymous ? { type: 'anonymous' } : { type: 'named', name, profile_id: null, is_guest: false },
      difficulty: DIFFICULTIES[i],
      received_frames: scored,
      stats: statsFor(SCORES[i], scored),
      best_line: scored ? bestLineFor(SCORES[i]) : null,
      rank: null,
      highlight: null,
    };
  });
  const slots = rankSlots(base);
  if (spec.records) {
    const named = slots
      .filter((s) => s.received_frames && s.singer.type === 'named')
      .sort((a, b) => b.stats.score - a.stats.score);
    if (named[0]) named[0].highlight = 'record';
    if (named[1]) named[1].highlight = 'personal_best';
  }
  return { song: SONG_FOR[spec.song], key_shift: -2, slots, players: PLAYERS };
}

export const RESULT_SCENARIOS: Scenario<ResultsViewProps>[] = [
  { id: 'solo-1', label: '1 mic', props: build({ mics: 1, song: 'solo' }) },
  { id: 'solo-2', label: '2 mics', props: build({ mics: 2, song: 'solo' }) },
  { id: 'solo-4', label: '4 mics', props: build({ mics: 4, song: 'solo' }) },
  { id: 'solo-6', label: '6 mics', props: build({ mics: 6, song: 'solo' }) },
  { id: 'solo-8', label: '8 mics', props: build({ mics: 8, song: 'solo' }) },
  { id: 'duet-4', label: 'Duet, 4 mics', props: build({ mics: 4, parts: 2, song: 'duet' }) },
  { id: 'trio-6', label: 'Three parts, 6 mics', props: build({ mics: 6, parts: 3, song: 'trio' }) },
  { id: 'anon-4', label: '4 mics, Mic 3 anonymous', props: build({ mics: 4, song: 'solo', anonymous: true }) },
  { id: 'silent-4', label: '4 mics, last mic not scored', props: build({ mics: 4, song: 'solo', silent: true }) },
  { id: 'record-4', label: '4 mics, record and personal best', props: build({ mics: 4, song: 'solo', records: true }) },
];
