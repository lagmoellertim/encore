import assert from 'node:assert';
import { createScriptedSingSource } from './singSource.ts';
import type { Song } from '../../types.ts';

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

// Two lines of notes at 60 and 64, 400 ms each, sung by mic 1 from part 0.
const timeline = {
  total_duration_ms: 3000,
  parts: [
    {
      lines: [
        {
          start_ms: 0,
          end_ms: 800,
          notes: [
            { note_type: 'Normal', pitch: 60, start_ms: 0, end_ms: 400, duration_ms: 400, lyric: 'la' },
            { note_type: 'Normal', pitch: 64, start_ms: 400, end_ms: 800, duration_ms: 400, lyric: 'la' },
          ],
        },
      ],
    },
  ],
} as unknown as Pick<Song, 'parts' | 'total_duration_ms'>;

// Advances in real time and emits frames that follow the notes.
{
  const source = createScriptedSingSource(timeline, [{ micNumber: 1, partIndex: 0 }]);
  source.play();
  const start = source.clock.now();
  await wait(250);
  const advanced = source.clock.now() - start;
  assert.ok(advanced > 150 && advanced < 600, `clock must advance about 250 ms in real time, got ${advanced}`);

  const frames = source.frames.drain()[1] ?? [];
  assert.ok(frames.length > 0, 'frames must arrive while playing');
  const voiced = frames.filter((f) => f.is_voicing);
  assert.ok(voiced.length > 0, 'some frames must be voiced on a note');
  for (const f of voiced) {
    const note = f.active_note!;
    assert.ok(
      Math.abs(f.display_pitch - note.pitch) <= 3,
      `pitch ${f.display_pitch} must follow note ${note.pitch}`
    );
  }
  source.hold();
}

// Holding keeps the clock and the frames still.
{
  const source = createScriptedSingSource(timeline, [{ micNumber: 1, partIndex: 0 }]);
  source.play();
  await wait(120);
  source.hold();
  const held = source.clock.now();
  source.frames.drain();
  await wait(120);
  assert.strictEqual(source.clock.now(), held, 'a held clock must not move');
  assert.strictEqual(source.frames.drain()[1]?.length ?? 0, 0, 'a held source must send no frames');
  assert.strictEqual(source.paused.get(), true, 'a held source must report paused');
}

console.log('singSource check passed: scripted clock advances, frames follow notes, hold stops both.');
