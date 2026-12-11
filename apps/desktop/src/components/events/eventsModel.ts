import type { EventRecord, EventRound, EventScore } from '../viewTypes';

/*
 * What an event's summary shows, worked out from its stored rounds: the leaderboard (by total, average or best
 * round), the highlights and the numbers. Singers without a name count nowhere: their scores stay stored but are
 * left out here, and a round sung only by them doesn't count as sung.
 */

export type EventSort = 'total' | 'average' | 'best';

export const SORT_LABELS: Record<EventSort, string> = {
  total: 'Total',
  average: 'Average',
  best: 'Best round',
};

export interface Standing {
  name: string;
  /** 1 for the first; singers level on the sorted value share the rank. */
  rank: number;
  total: number;
  /** Rounds sung (a duet counts once). */
  rounds: number;
  /** Points per round, rounded. */
  average: number;
  best: number;
  golden: number;
  notesHit: number;
  notesTotal: number;
}

export interface Highlight {
  id: 'best-round' | 'most-songs' | 'golden' | 'streak' | 'best-line' | 'duet' | 'closest' | 'top-song';
  label: string;
  /** Who it goes to (or the song, for the most sung). */
  who: string;
  /** The number, ready to show. */
  value: string;
  /** A line under it (the song, the rival). */
  detail?: string;
  /** The best line's words. */
  quote?: string;
}

export interface EventNumbers {
  /** Rounds with at least one named singer. */
  songs: number;
  /** Different songs among them. */
  distinctSongs: number;
  singers: number;
  /** Time sung, in ms (the songs' lengths). */
  sungMs: number;
  notesHit: number;
  goldenHit: number;
  /** From the start to the end (or to now while it runs), in seconds. */
  lengthSec: number;
}

type Named = EventScore & { singer_name: string };

const named = (round: EventRound): Named[] =>
  round.scores.filter((s): s is Named => !!s.singer_name && !!s.singer_name.trim());

/** The rounds that count: those with at least one named singer. */
export function countedRounds(rounds: EventRound[]): EventRound[] {
  return rounds.filter((r) => named(r).length > 0);
}

const thousands = (n: number) => Math.round(n).toLocaleString('en-US');

/** Names as one phrase: "Mila", "Mila & Jonas", "Mila, Jonas & Ava". */
export function joinNames(names: string[]): string {
  if (names.length <= 1) return names[0] ?? '';
  return `${names.slice(0, -1).join(', ')} & ${names[names.length - 1]}`;
}

export function standings(rounds: EventRound[], sort: EventSort = 'total'): Standing[] {
  const by = new Map<string, Omit<Standing, 'rank' | 'average'>>();
  for (const round of rounds) {
    // A singer on two mics of one round (rare) counts with their better one.
    const best = new Map<string, Named>();
    for (const s of named(round)) {
      const had = best.get(s.singer_name);
      if (!had || s.score > had.score) best.set(s.singer_name, s);
    }
    for (const s of best.values()) {
      const st = by.get(s.singer_name) ?? {
        name: s.singer_name,
        total: 0,
        rounds: 0,
        best: 0,
        golden: 0,
        notesHit: 0,
        notesTotal: 0,
      };
      st.total += s.score;
      st.rounds += 1;
      st.best = Math.max(st.best, s.score);
      st.golden += s.golden_hit;
      st.notesHit += s.notes_hit;
      st.notesTotal += s.notes_total;
      by.set(s.singer_name, st);
    }
  }
  const list = [...by.values()].map((s) => ({ ...s, rank: 0, average: Math.round(s.total / s.rounds) }));
  const key = (s: Standing) => s[sort];
  list.sort((a, b) => key(b) - key(a) || b.total - a.total || a.name.localeCompare(b.name));
  list.forEach((s, i) => {
    s.rank = i > 0 && key(list[i - 1]) === key(s) ? list[i - 1].rank : i + 1;
  });
  return list;
}

/** The single leader of `pick` (none on a tie for the top, or when the top is 0). */
function leaders<T>(items: T[], value: (t: T) => number): T[] {
  const top = Math.max(0, ...items.map(value));
  if (top <= 0) return [];
  return items.filter((t) => value(t) === top);
}

export function highlights(rounds: EventRound[]): Highlight[] {
  const counted = countedRounds(rounds);
  if (!counted.length) return [];
  const out: Highlight[] = [];
  const all = counted.flatMap((r) => named(r).map((s) => ({ s, r })));
  const table = standings(counted);

  // The best single round.
  const bestRound = all.reduce((a, b) => (b.s.score > a.s.score ? b : a));
  out.push({
    id: 'best-round',
    label: 'Best performance',
    who: bestRound.s.singer_name,
    value: thousands(bestRound.s.score),
    detail: bestRound.r.title,
  });

  // The most songs, when someone sang more than once.
  const busiest = leaders(table, (s) => s.rounds);
  if (busiest.length && busiest[0].rounds > 1 && busiest.length < table.length) {
    out.push({
      id: 'most-songs',
      label: 'Most songs',
      who: joinNames(busiest.map((s) => s.name)),
      value: `${busiest[0].rounds} songs`,
    });
  }

  // The most golden notes, over the event.
  const golden = leaders(table, (s) => s.golden);
  if (golden.length && golden.length <= 2) {
    out.push({
      id: 'golden',
      label: 'Golden voice',
      who: joinNames(golden.map((s) => s.name)),
      value: `${golden[0].golden} golden notes`,
    });
  }

  // The longest streak in one round.
  const streak = all.reduce((a, b) => (b.s.max_combo > a.s.max_combo ? b : a));
  if (streak.s.max_combo > 1) {
    out.push({
      id: 'streak',
      label: 'Longest streak',
      who: streak.s.singer_name,
      value: `${streak.s.max_combo} notes`,
      detail: streak.r.title,
    });
  }

  // The best sung line.
  const lines = all.filter((x) => x.s.best_line_text?.trim() && x.s.best_line_ratio != null);
  if (lines.length) {
    const line = lines.reduce((a, b) => ((b.s.best_line_ratio ?? 0) > (a.s.best_line_ratio ?? 0) ? b : a));
    out.push({
      id: 'best-line',
      label: 'Best line',
      who: line.s.singer_name,
      value: `${Math.round((line.s.best_line_ratio ?? 0) * 100)}%`,
      detail: line.r.title,
      quote: line.s.best_line_text?.trim(),
    });
  }

  // The best duet: the parts' best named singers, averaged.
  let duet: { score: number; names: string[]; title: string } | null = null;
  for (const r of counted.filter((x) => x.is_duet)) {
    const parts = new Map<number, Named>();
    for (const s of named(r)) {
      const had = parts.get(s.part);
      if (!had || s.score > had.score) parts.set(s.part, s);
    }
    if (parts.size < 2) continue;
    const best = [...parts.values()];
    const score = Math.round(best.reduce((a, s) => a + s.score, 0) / best.length);
    if (!duet || score > duet.score) duet = { score, names: best.map((s) => s.singer_name), title: r.title };
  }
  if (duet) {
    out.push({
      id: 'duet',
      label: 'Best duet',
      who: joinNames([...new Set(duet.names)]),
      value: thousands(duet.score),
      detail: duet.title,
    });
  }

  // The closest finish between two named singers on the same song.
  let close: { gap: number; win: Named; lose: Named; title: string } | null = null;
  for (const r of counted) {
    const sorted = named(r).sort((a, b) => b.score - a.score);
    if (sorted.length < 2 || sorted[0].singer_name === sorted[1].singer_name) continue;
    const gap = sorted[0].score - sorted[1].score;
    if (!close || gap < close.gap) close = { gap, win: sorted[0], lose: sorted[1], title: r.title };
  }
  if (close && close.gap <= 500) {
    out.push({
      id: 'closest',
      label: 'Closest finish',
      who: close.gap === 0 ? `${close.win.singer_name} & ${close.lose.singer_name}` : close.win.singer_name,
      value: close.gap === 0 ? 'A tie' : `by ${thousands(close.gap)}`,
      detail: close.gap === 0 ? close.title : `over ${close.lose.singer_name} · ${close.title}`,
    });
  }

  // The song sung most often, when one was sung more than once.
  const plays = new Map<string, { title: string; artist: string; count: number }>();
  for (const r of counted) {
    const p = plays.get(r.song_id) ?? { title: r.title, artist: r.artist, count: 0 };
    p.count += 1;
    plays.set(r.song_id, p);
  }
  const topSongs = leaders([...plays.values()], (p) => p.count);
  if (topSongs.length === 1 && topSongs[0].count > 1) {
    out.push({
      id: 'top-song',
      label: 'Favourite song',
      who: topSongs[0].title,
      value: `${topSongs[0].count}×`,
      detail: topSongs[0].artist,
    });
  }

  return out;
}

export function numbers(event: EventRecord, rounds: EventRound[], nowSec: number): EventNumbers {
  const counted = countedRounds(rounds);
  const all = counted.flatMap(named);
  return {
    songs: counted.length,
    distinctSongs: new Set(counted.map((r) => r.song_id)).size,
    singers: new Set(all.map((s) => s.singer_name)).size,
    sungMs: counted.reduce((a, r) => a + r.duration_ms, 0),
    notesHit: all.reduce((a, s) => a + s.notes_hit, 0),
    goldenHit: all.reduce((a, s) => a + s.golden_hit, 0),
    lengthSec: Math.max(0, (event.ended_at ?? nowSec) - event.started_at),
  };
}

/** "2 h 15 min", "45 min", "less than a minute". */
export function spanLabel(sec: number): string {
  const min = Math.floor(sec / 60);
  if (min < 1) return 'less than a minute';
  const h = Math.floor(min / 60);
  const m = min % 60;
  return h ? `${h} h${m ? ` ${m} min` : ''}` : `${m} min`;
}

/** A suggestion for a new event's name: "Event, Dec 11". */
export function suggestName(now: Date): string {
  return `Event, ${now.toLocaleDateString('en-US', { month: 'short', day: 'numeric' })}`;
}
