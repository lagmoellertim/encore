import assert from 'node:assert';
import { addCredits, filledSeconds, noteKey, type NoteFills } from './noteFills.ts';
import type { SingPitchFrame } from './singModel';

const HOP = 10.7;

/** Frames for a note sung from `fromMs` to `toMs`, every hop, each crediting the time since the last. */
function sung(noteStart: number, noteEnd: number, fromMs: number, toMs: number, partIndex = 0): SingPitchFrame[] {
  const frames: SingPitchFrame[] = [];
  for (let t = fromMs + HOP; t <= toMs; t += HOP) {
    frames.push({
      mic_local_ms: t,
      song_ms: t + 45,
      is_voicing: true,
      is_hit: true,
      active_note: {
        part_index: partIndex,
        line_index: 0,
        note_index: 0,
        note_type: 'Golden',
        start_ms: noteStart,
        end_ms: noteEnd,
        duration_ms: noteEnd - noteStart,
        pitch: 12,
        lyric: 'la',
      },
      projected_pitch: 12,
      display_pitch: 12,
      smoothed_pitch: 12,
      octave_offset: 48,
      raw_midi: 60,
      filtered_midi: 60,
      clarity: 0.9,
      rms: 0.1,
      glitch: null,
      credit: {
        line_index: 0,
        note_index: 0,
        note_start_ms: noteStart,
        from_ms: Math.max(noteStart, t - HOP),
        to_ms: Math.min(noteEnd, t),
      },
    });
  }
  return frames;
}

// A 5 s note sung throughout fills it whole, however the frames are batched into drawn frames.
// The old lane added at most 100 ms per drawn frame, so a window drawing once a second showed 10%.
for (const perDraw of [1, 2, 94]) {
  const fills: NoteFills = new Map();
  const frames = sung(1000, 6000, 1000, 6000);
  for (let i = 0; i < frames.length; i += perDraw) addCredits(fills, 1, frames.slice(i, i + perDraw));
  const filled = filledSeconds(fills, noteKey(0, 0, 0), 1);
  assert.ok(Math.abs(filled - 5) < HOP / 1000, `5 s note filled ${filled.toFixed(3)} s (${perDraw} frames per draw)`);
  assert.strictEqual(fills.get(noteKey(0, 0, 0))?.get(1)?.length, 1, 'one unbroken span');
}

// A 100 ms note credited only in its second half shows its second half, even though the frames
// reach the lane after the note has passed the now line (the old lane dropped them).
{
  const fills: NoteFills = new Map();
  addCredits(fills, 1, sung(2000, 2100, 2050, 2100));
  const spans = fills.get(noteKey(0, 0, 0))?.get(1) ?? [];
  assert.strictEqual(spans.length, 1);
  assert.ok(spans[0][0] >= 2.05 && spans[0][1] <= 2.1 + 1e-9, `span ${JSON.stringify(spans[0])} inside the sung half`);
  assert.ok(filledSeconds(fills, noteKey(0, 0, 0), 1) > 0.04, 'about half the note');
}

// Frames without credit (not singing, missed, freestyle) fill nothing; a miss leaves a gap.
{
  const fills: NoteFills = new Map();
  const frames = [...sung(0, 3000, 0, 1000), ...sung(0, 3000, 2000, 3000)];
  frames.splice(10, 0, { ...frames[10], credit: null, is_hit: false });
  addCredits(fills, 1, frames);
  const spans = fills.get(noteKey(0, 0, 0))?.get(1) ?? [];
  assert.strictEqual(spans.length, 2, 'the missed second is a gap');
  assert.ok(spans[0][1] <= 1.0 + 1e-9 && spans[1][0] >= 2.0, 'gap where nothing scored');
}

// A note sung late: once its fill reaches the end, Rust puts further credit just before the fill.
// Those spans join the fill, so the whole credit shows (issue #2).
{
  const fills: NoteFills = new Map();
  const [first] = sung(1000, 1100, 1089.3, 1100);
  const before = (from: number, to: number): SingPitchFrame => ({
    ...first,
    credit: { ...first.credit!, from_ms: from, to_ms: to },
  });
  addCredits(fills, 1, [first, before(1078.6, 1089.3), before(1067.9, 1078.6), before(1057.2, 1067.9)]);
  const spans = fills.get(noteKey(0, 0, 0))?.get(1) ?? [];
  assert.strictEqual(spans.length, 1, 'one block');
  assert.ok(Math.abs(filledSeconds(fills, noteKey(0, 0, 0), 1) - 0.0428) < 1e-6, 'all four frames show');
}

// Mics and parts keep their own fills.
{
  const fills: NoteFills = new Map();
  addCredits(fills, 1, sung(0, 500, 0, 500, 0));
  addCredits(fills, 2, sung(0, 500, 0, 250, 1));
  assert.ok(filledSeconds(fills, noteKey(0, 0, 0), 1) > 0.48);
  assert.strictEqual(filledSeconds(fills, noteKey(0, 0, 0), 2), 0);
  assert.ok(filledSeconds(fills, noteKey(1, 0, 0), 2) > 0.23);
}

// Rust names the note by line and place, so a start time a bit off after the IPC still finds it.
// Before, 86 of the 487 notes of one song had a start one bit off and never filled.
{
  const fills: NoteFills = new Map();
  const frames = sung(126904.07007891117, 127121.25678708463, 126904.07007891117, 127121.25678708463).map((f) => ({
    ...f,
    credit: { ...f.credit!, line_index: 33, note_index: 3, note_start_ms: 126904.07007891116 },
  }));
  addCredits(fills, 1, frames);
  assert.ok(filledSeconds(fills, noteKey(0, 33, 3), 1) > 0.2, 'the note fills');
}
