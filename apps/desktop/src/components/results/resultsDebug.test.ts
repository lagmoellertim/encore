import { makeDebugRound, ratingOf } from './resultsDebug.ts';
import { bandRuns } from './scoreChartMath.ts';
import { smooth } from './scoreChartMath.ts';

/** Unit check for the debug end screen's made-up round, and for the smoothing that keeps the bars from stepping. */

function assert(ok: boolean, message: string) {
  if (!ok) throw new Error(message);
}

// Every made-up round fits together: the progress climbs and ends on the score, the stats fit the rating.
for (let seed = 1; seed <= 200; seed++) {
  const round = makeDebugRound({ id: 's', is_duet: seed % 2 === 0, duration_ms: 180_000, note_count: 400 }, seed);
  const slots = round.session.slots;
  assert(slots.length >= 1 && slots.length <= 4, `seed ${seed}: one to four singers`);
  for (const slot of slots) {
    const line = round.progress.byMic[slot.mic_number];
    assert(line[line.length - 1][1] === slot.stats.score, `seed ${seed}: the progress ends on the score`);
    assert(
      line.every((p, i) => i === 0 || (p[0] > line[i - 1][0] && p[1] >= line[i - 1][1])),
      `seed ${seed}: the progress climbs`
    );
    assert(line[line.length - 1][0] < round.progress.durationMs, `seed ${seed}: inside the song`);
    assert(slot.stats.rating === ratingOf(slot.stats.score), `seed ${seed}: the rating fits the score`);
    assert(slot.stats.notes_hit <= slot.stats.notes_total, `seed ${seed}: no more hits than notes`);
    assert(slot.stats.golden_hits <= slot.stats.golden_total, `seed ${seed}: no more golden hits than golden notes`);
    assert(round.colors[slot.mic_number] !== undefined, `seed ${seed}: every mic has a colour`);
  }
}
// The same seed makes the same round.
{
  const song = { id: 's', is_duet: false, duration_ms: 180_000, note_count: 400 };
  assert(
    JSON.stringify(makeDebugRound(song, 7)) === JSON.stringify(makeDebugRound(song, 7)),
    'a seed makes the same round again'
  );
}
// Smoothing: a step becomes a ramp, the ends stay put, it never falls.
{
  const steps = [0, 0, 0, 0, 0, 0, 100, 100, 100, 100, 100, 100, 100];
  const s = smooth(steps);
  assert(s[0] === 0 && s[s.length - 1] === 100, 'the ends stay put');
  assert(
    s.every((v, i) => i === 0 || v >= s[i - 1]),
    'never falls'
  );
  assert(s[5] > 0 && s[5] < 100 && s[7] > 0 && s[7] < 100, 'the step becomes a ramp');
}
// Stacked bands: each series fills down to the next lower one, and the bands swap where the lines cross.
{
  const a = [0, 10, 20, 30, 40];
  const b = [0, 5, 25, 35, 45];
  const runs = bandRuns([a, b]);
  const aBelow = runs[0].map((r) => r[2]);
  const bBelow = runs[1].map((r) => r[2]);
  assert(aBelow[0] === 1 && aBelow[aBelow.length - 1] === -1, 'a sits on b first, on the bottom after b overtakes');
  assert(bBelow[0] === -1 && bBelow[bBelow.length - 1] === 0, 'b sits on the bottom first, on a after it overtakes');
  const cols = runs.map((r) => r.reduce((n, [from, to]) => n + to - from, 0));
  assert(cols[0] === 4 && cols[1] === 4, 'the runs cover every column');
}
