import { countedRounds, highlights, joinNames, numbers, spanLabel, standings } from './eventsModel.ts';
import type { EventRound, EventScore } from '../viewTypes';

/** Unit check for an event's summary: the leaderboard, the highlights and the numbers, without nameless singers. */

function assert(ok: boolean, message: string) {
  if (!ok) throw new Error(message);
}

function score(mic: number, name: string | null, points: number, more: Partial<EventScore> = {}): EventScore {
  return {
    mic_number: mic,
    part: 0,
    singer_name: name,
    profile_id: null,
    difficulty: 'normal',
    score: points,
    notes_hit: 10,
    notes_total: 20,
    golden_hit: 1,
    golden_total: 2,
    max_combo: 5,
    accuracy: 0.5,
    rating: 'Hopeful',
    best_line_text: 'La la la',
    best_line_ratio: 0.5,
    ...more,
  };
}

function round(id: string, song: string, scores: EventScore[], more: Partial<EventRound> = {}): EventRound {
  return {
    id,
    song_id: song,
    title: `Song ${song}`,
    artist: 'Artist',
    cover_path: null,
    is_duet: false,
    duration_ms: 200_000,
    key_shift: 0,
    played_at: 1000,
    scores,
    ...more,
  };
}

const rounds = [
  round('r1', 'a', [score(1, 'Mila', 6000), score(2, 'Jonas', 5990), score(3, null, 9900)]),
  round('r2', 'b', [score(1, 'Mila', 4000, { golden_hit: 5, max_combo: 40 })]),
  round('r3', 'a', [score(1, 'Jonas', 9000, { best_line_text: 'Up high', best_line_ratio: 0.98 })]),
  // Only a nameless singer: doesn't count.
  round('r4', 'c', [score(1, null, 9999)]),
  round('r5', 'd', [score(1, 'Ava', 7000, { part: 0 }), score(2, 'Theo', 8000, { part: 1 })], { is_duet: true }),
];

// Leaderboard: nameless singers left out; each sort ranks its own way.
{
  const total = standings(rounds, 'total');
  assert(total.map((s) => s.name).join() === 'Jonas,Mila,Theo,Ava', `total order: ${total.map((s) => s.name).join()}`);
  assert(total[0].total === 14990 && total[0].rounds === 2 && total[0].average === 7495, 'Jonas adds up');
  const best = standings(rounds, 'best');
  assert(best[0].name === 'Jonas' && best[0].best === 9000, 'best round first');
  const avg = standings(rounds, 'average');
  assert(avg[0].name === 'Theo', 'Theo has the best average');
  const tie = standings([round('x', 'a', [score(1, 'A', 5000), score(2, 'B', 5000)])]);
  assert(tie[0].rank === 1 && tie[1].rank === 1, 'a tie shares the rank');
}

// Rounds: one with only nameless singers doesn't count.
assert(countedRounds(rounds).length === 4, 'r4 is left out');

// Highlights.
{
  const h = new Map(highlights(rounds).map((x) => [x.id, x]));
  assert(
    h.get('best-round')?.who === 'Jonas' && h.get('best-round')?.value === '9,000',
    'best performance: not the nameless 9,999'
  );
  assert(h.get('golden')?.who === 'Mila', 'golden voice');
  assert(h.get('streak')?.who === 'Mila' && h.get('streak')?.value === '40 notes', 'longest streak');
  assert(h.get('best-line')?.quote === 'Up high', 'best line');
  assert(h.get('duet')?.who === 'Ava & Theo' && h.get('duet')?.value === '7,500', 'best duet');
  assert(h.get('closest')?.who === 'Mila' && h.get('closest')?.value === 'by 10', 'closest finish');
  assert(h.get('top-song')?.who === 'Song a' && h.get('top-song')?.value === '2×', 'favourite song');
  assert(h.get('most-songs')?.who === 'Jonas & Mila', 'most songs, shared');
  assert(highlights([round('n', 'a', [score(1, null, 5000)])]).length === 0, 'nothing for nameless rounds');
}

// Numbers.
{
  const n = numbers({ id: 'e', name: 'E', started_at: 0, ended_at: 7200, rounds: 5, singers: 4 }, rounds, 99999);
  assert(n.songs === 4 && n.distinctSongs === 3 && n.singers === 4, 'counts');
  assert(n.sungMs === 800_000 && n.lengthSec === 7200, 'times');
  assert(
    spanLabel(7200) === '2 h' && spanLabel(8100) === '2 h 15 min' && spanLabel(30) === 'less than a minute',
    'spans'
  );
  assert(joinNames(['A', 'B', 'C']) === 'A, B & C', 'names joined');
}
