import type { BestLineInfo, Difficulty, MicColor, RatingGrade, ScoreStats, Singer } from '../viewTypes';

/*
 * What the Results screen shows. Each field names the IPC type it comes from. Fields marked
 * "no IPC type yet" are proposed Rust additions,
 * so the prototype carries them as plain props until the bindings have them.
 */

export type RecordHighlight = 'record' | 'personal_best';

/** One mic slot of the song. Built from SingSlotResult, plus the color of its Mic. */
export interface ResultSlot {
  /** SingSlotResult.mic_number */
  mic_number: number;
  /** SingSlotResult.part_index */
  part_index: number;
  /** Mic.color: the mic's color, never the singer's */
  color: MicColor;
  /** SingSlotResult.singer. Anonymous singers show as "Mic N" until named. */
  singer: Singer;
  /** SingSlotResult.difficulty */
  difficulty: Difficulty;
  /** SingSlotResult.received_frames. False is a slot that was not scored. */
  received_frames: boolean;
  /** SingSlotResult.stats: score, notes, golden notes and the RatingGrade */
  stats: ScoreStats;
  /** SingSlotResult.best_line */
  best_line: BestLineInfo | null;
  /** No IPC type yet (SingSlotResult.rank). Competition ranking within the part; null when not scored. */
  rank: number | null;
  /** No IPC type yet (SingSlotResult.highlight). */
  highlight: RecordHighlight | null;
}

/** The song fields the screen shows, from SongRecord and SongPart. */
export interface ResultsSong {
  /** SongRecord.title */
  title: string;
  /** SongRecord.artist */
  artist: string;
  /** SongRecord.cover, as a URL the webview can load, or null */
  cover: string | null;
  /** SongRecord.screen_color, or null for the default screen color */
  screen_color: string | null;
  /** SongPart.name, one per part of the song, in part order */
  part_names: string[];
  /** SongRecord.is_duet */
  is_duet: boolean;
  /** For the song card: what the song file says, where it says it. */
  year?: number | null;
  genre?: string | null;
  language?: string | null;
  edition?: string | null;
  duration_ms?: number;
  /** The notes in the song (all parts). */
  note_count?: number;
  /** How often the song has been sung, this round included; null when not known. */
  play_count?: number | null;
}

export interface ResultsViewProps {
  song: ResultsSong;
  /** SingSessionResult.key_shift. Zero means the song was sung in its original key. */
  key_shift: number;
  /** SingSessionResult.slots */
  slots: ResultSlot[];
  /** No IPC type yet: the player list for the name picker. */
  players: string[];
  /** Stand-ins when absent: the screen shows what the button would do. */
  onBackToLibrary?: () => void;
  onSingAgain?: () => void;
  /** The song's best score ever (the round just sung included), for the song card; null when none is known. */
  best?: { score: number; name: string | null; isNew: boolean } | null;
  /** How each mic's score climbed through the song, for the chart; absent for a result opened later. */
  progress?: { duration_ms: number; by_mic: Record<number, Array<[number, number]>> } | null;
  /** Workbench preview only: hold the race at this point (0 the song's start, 1 its end) instead of running it. */
  raceAt?: number | null;
  /** Called when an anonymous row is named in the name picker. */
  onNamed?: (mic_number: number, name: string) => void;
  /** The event running now: the round counts for it, for every singer with a name. */
  event?: { name: string } | null;
  /** A name was taken off the name list (Delete name in the name picker). */
  onNameDeleted?: (name: string) => void;
  /** Each name's emoji, shown in the singer's mic circle. */
  emojis?: Record<string, string>;
}

/** Competition ranking within each part: equal scores share a rank, so 1, 1, 3. Unscored slots get none. */
export function rankSlots(slots: ResultSlot[]): ResultSlot[] {
  const ranks = new Map<number, number>();
  const parts = new Set(slots.map((s) => s.part_index));
  for (const part of parts) {
    const scored = slots
      .filter((s) => s.part_index === part && s.received_frames)
      .sort((a, b) => b.stats.score - a.stats.score);
    scored.forEach((s, i) => {
      const above = i > 0 && scored[i - 1].stats.score === s.stats.score ? ranks.get(scored[i - 1].mic_number)! : i + 1;
      ranks.set(s.mic_number, above);
    });
  }
  return slots.map((s) => ({ ...s, rank: ranks.get(s.mic_number) ?? null }));
}

/** Duet score: the average of each part's best score, rounded. Null for a song with one part. */
export function duetScore(slots: ResultSlot[]): number | null {
  const parts = new Set(slots.map((s) => s.part_index));
  if (parts.size < 2) return null;
  const bests: number[] = [];
  for (const part of parts) {
    const scores = slots.filter((s) => s.part_index === part && s.received_frames).map((s) => s.stats.score);
    if (scores.length) bests.push(Math.max(...scores));
  }
  if (!bests.length) return null;
  return Math.round(bests.reduce((a, b) => a + b, 0) / bests.length);
}

/* ---- Titles and the headline: what Results says about each singer once the race is over ---- */

/** Each singer's title, by the rating the score earned. */
const TITLES: Record<RatingGrade, string> = {
  Superstar: 'Superstar',
  LeadSinger: 'Amazing',
  RisingStar: 'Great',
  Hopeful: 'Good',
  Wannabe: 'Nice try',
  Amateur: 'Warming up',
  ToneDeaf: 'Brave effort',
};
export const titleOf = (grade: RatingGrade): string => TITLES[grade] ?? 'Good';

const GRADE_ORDER: RatingGrade[] = [
  'ToneDeaf',
  'Amateur',
  'Wannabe',
  'Hopeful',
  'RisingStar',
  'LeadSinger',
  'Superstar',
];

/** The heading once the race is over: a phrase for the best performance of the song (a duet says so). */
export function headlineOf(slots: ResultSlot[], isDuet: boolean): string {
  const scored = slots.filter((s) => s.received_frames);
  if (!scored.length) return 'Results';
  const best = scored.reduce(
    (b, s) => (GRADE_ORDER.indexOf(s.stats.rating) > GRADE_ORDER.indexOf(b) ? s.stats.rating : b),
    scored[0].stats.rating
  );
  const duet = isDuet && new Set(scored.map((s) => s.part_index)).size > 1;
  switch (best) {
    case 'Superstar':
      return duet ? 'Superstar duet!' : 'Superstar performance!';
    case 'LeadSinger':
      return duet ? 'What a duet!' : 'What a performance!';
    case 'RisingStar':
      return 'Great singing!';
    case 'Hopeful':
      return 'Nice one!';
    case 'Wannabe':
    case 'Amateur':
      return 'Good warm-up!';
    default:
      return 'That was brave!';
  }
}
