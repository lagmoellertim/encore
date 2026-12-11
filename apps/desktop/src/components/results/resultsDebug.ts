import type { Difficulty, MicColor, RatingGrade, SingSessionResult, SingSlotResult } from '../../ipc/bindings';

/*
 * The hidden debug end screen (Ctrl+Shift+E): a made-up round on a real song, so Results can be looked at without
 * singing. One to four singers (or `count`: Ctrl+Alt+Shift+E makes a crowded round of twelve) with their own pace (some start strong, some come late), so the race has overtakes;
 * the stats fit the score; the progress climbs line by line like a sung one. Nothing of it is saved.
 */

export interface DebugRound {
  session: SingSessionResult;
  colors: Record<number, MicColor>;
  progress: { durationMs: number; byMic: Record<number, Array<[number, number]>> };
}

export interface DebugSong {
  id: string;
  is_duet: boolean;
  duration_ms: number;
  note_count: number;
}

const NAMES = [
  'Mila',
  'Jonas',
  'Ava',
  'Theo',
  'Lena',
  'Noah',
  'Ida',
  'Finn',
  'Zoe',
  'Emil',
  'Clara',
  'Leon',
  'Maja',
  'Paul',
  'Nora',
  'Ben',
];
const COLORS: MicColor[] = [
  'red',
  'blue',
  'green',
  'yellow',
  'pink',
  'cyan',
  'purple',
  'orange',
  'mint',
  'magenta',
  'light-blue',
  'dark-red',
  'light-green',
  'dark-yellow',
  'white',
  'grey',
];
const LINES = [
  'We were dancing under neon skies',
  'Hold the light until the morning comes',
  'Every heartbeat sings your name',
  'Turn it up and let the city hear',
  'One more chorus, one more time',
  'Far away but never really gone',
];
const DIFFICULTIES: Difficulty[] = ['easy', 'normal', 'medium', 'hard'];

/** RatingGrade::from_score (encore-core scoring). */
export function ratingOf(score: number): RatingGrade {
  if (score < 2000) return 'ToneDeaf';
  if (score < 4000) return 'Amateur';
  if (score < 6000) return 'Wannabe';
  if (score < 7500) return 'Hopeful';
  if (score < 8500) return 'RisingStar';
  if (score < 9200) return 'LeadSinger';
  return 'Superstar';
}

/** A small seeded generator (mulberry32), so a round can be made again from its seed. */
function rng(seed: number) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export function makeDebugRound(song: DebugSong, seed = Date.now(), singers?: number): DebugRound {
  const r = rng(seed);
  const pick = <T>(list: T[]) => list[Math.floor(r() * list.length)];
  const roll = 1 + Math.floor(r() * 4);
  const count = singers ? Math.max(1, Math.min(NAMES.length, Math.round(singers))) : roll;
  const durationMs = song.duration_ms > 0 ? song.duration_ms : 200_000;
  const parts = song.is_duet ? 2 : 1;
  const notesPerPart = Math.max(40, Math.round((song.note_count || 300) / parts));
  const goldenPerPart = Math.max(2, Math.round(notesPerPart * 0.07));
  const names = [...NAMES].sort(() => r() - 0.5);
  const colors = [...COLORS].sort(() => r() - 0.5);

  // The lines' ends: where a sung round's score moves (a line scores when it ends).
  const ends: number[] = [];
  // Scaled to the song: the first line ends after 3–8% of it, then one every 1.2–3.2%.
  for (let at = durationMs * (0.03 + r() * 0.05); at < durationMs * 0.96; at += durationMs * (0.012 + r() * 0.02))
    ends.push(Math.round(at));
  ends.push(Math.round(durationMs * 0.98));

  const slots: SingSlotResult[] = [];
  const byMic: Record<number, Array<[number, number]>> = {};
  const colorMap: Record<number, MicColor> = {};
  for (let i = 0; i < count; i++) {
    const mic = i + 1;
    // Mostly mid scores, now and then a star or a struggle.
    const skill = Math.min(1, Math.max(0.08, 0.35 + r() * 0.6 + (r() < 0.15 ? 0.2 : 0) - (r() < 0.15 ? 0.25 : 0)));
    const score = Math.round(skill * 9_900);
    const notesHit = Math.round(notesPerPart * Math.min(1, skill * (0.85 + r() * 0.2)));
    const goldenHit = Math.min(goldenPerPart, Math.round(goldenPerPart * skill * (0.6 + r() * 0.6)));
    slots.push({
      singer: r() < 0.2 ? { type: 'anonymous' } : { type: 'named', name: names[i], profile_id: null, is_guest: true },
      mic_number: mic,
      part_index: i % parts,
      difficulty: pick(DIFFICULTIES),
      stats: {
        score,
        combo: 0,
        max_combo: Math.max(1, Math.round(notesHit * (0.1 + r() * 0.35))),
        regular_hits: notesHit - goldenHit,
        regular_total: notesPerPart - goldenPerPart,
        golden_hits: goldenHit,
        golden_total: goldenPerPart,
        notes_hit: notesHit,
        notes_total: notesPerPart,
        accuracy: notesHit / notesPerPart,
        rating: ratingOf(score),
      },
      best_line: { line_index: 0, text: pick(LINES), hit_ratio: Math.min(1, skill + r() * 0.3) },
      received_frames: true,
    });
    colorMap[mic] = colors[i];

    // The pace: weight per line rising or falling over the song, plus some noise; summed up to the score.
    const tilt = (r() - 0.5) * 2.4;
    const weights = ends.map((_, k) => Math.max(0.05, 1 + tilt * (k / ends.length - 0.5) + (r() - 0.5) * 0.8));
    const total = weights.reduce((a, b) => a + b, 0);
    let sum = 0;
    byMic[mic] = ends.map((at, k) => {
      sum += weights[k];
      return [at, k === ends.length - 1 ? score : Math.round((sum / total) * score)];
    });
  }

  return {
    session: { id: `debug-${seed}`, song_id: song.id, key_shift: Math.floor(r() * 5) - 2, slots },
    colors: colorMap,
    progress: { durationMs, byMic },
  };
}
