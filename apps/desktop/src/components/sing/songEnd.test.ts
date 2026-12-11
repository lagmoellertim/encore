import assert from 'node:assert';
import { withSongEnd } from './songEnd.ts';
import type { SingSong, SingTimelineModel } from './singModel.ts';

const line = (start_ms: number, end_ms: number) => ({
  start_ms,
  end_ms,
  notes: [{ note_type: 'Regular' as const, pitch: 0, lyric: 'la', start_ms, duration_ms: end_ms - start_ms, end_ms }],
});
const song: SingSong = {
  total_duration_ms: 60_000,
  parts: [
    { name: 'P1', lines: [line(10_000, 20_000), line(40_000, 60_000)] },
    { name: 'P2', lines: [line(50_000, 55_000)] },
  ],
};
const breakOnly: SingTimelineModel = {
  gaps: [{ kind: 'break', start_ms: 20_000, end_ms: 40_000, landing_ms: 37_000 }],
};

// The audio goes on 30 s after the last note (60 s, the latest across parts): the end is added after the break.
assert.deepStrictEqual(withSongEnd(breakOnly, song, 90_000)?.gaps, [
  ...breakOnly.gaps,
  { kind: 'outro', start_ms: 60_000, end_ms: 90_000, landing_ms: null },
]);

// No timeline yet still gets the end.
assert.deepStrictEqual(withSongEnd(null, song, 70_000)?.gaps, [
  { kind: 'outro', start_ms: 60_000, end_ms: 70_000, landing_ms: null },
]);

// Under 5 s of music after the last note, or no duration yet: nothing to skip.
assert.strictEqual(withSongEnd(breakOnly, song, 64_000), breakOnly);
assert.strictEqual(withSongEnd(breakOnly, song, 0), breakOnly);
assert.strictEqual(withSongEnd(null, song, NaN), null);

// A timeline that has an outro already is kept.
const withOutro: SingTimelineModel = {
  gaps: [{ kind: 'outro', start_ms: 60_000, end_ms: 75_000, landing_ms: null }],
};
assert.strictEqual(withSongEnd(withOutro, song, 90_000), withOutro);

// A song without notes has no end to skip.
assert.strictEqual(withSongEnd(null, { total_duration_ms: 0, parts: [] }, 90_000), null);
