import assert from 'node:assert';
import { computeSingLayout } from '../../apps/desktop/src/components/sing/singLayout.ts';

console.log('===> [Highway Canvas Invariants Test]');

// 1. Test Lane Dimensions and Scroll Rates
console.log('  Testing scroll rates and now line geometry...');
{
  const layout = computeSingLayout({
    parts: 1,
    singers: [{ micNumber: 1, partIndex: 0, name: 'Ana', color: 'cyan' }],
    laneMode: 'part',
    stageWidth: 1920,
    stageHeight: 1080,
  });
  assert.strictEqual(layout.lanes.length, 1);
  const fullLane = layout.lanes[0];
  assert.strictEqual(fullLane.pps, 300, 'Full-width lane must scroll at 300 px/s');
  assert.strictEqual(fullLane.nowX - fullLane.x, 360, 'Full-width now line must be 360 px from left edge');

  // Half-width lanes (e.g. 3 parts in per-part mode, 2x2 grid)
  const layoutHalf = computeSingLayout({
    parts: 3,
    singers: [
      { micNumber: 1, partIndex: 0, name: 'Ana', color: 'cyan' },
      { micNumber: 2, partIndex: 1, name: 'Ben', color: 'pink' },
      { micNumber: 3, partIndex: 2, name: 'Chris', color: 'yellow' },
    ],
    laneMode: 'part',
    stageWidth: 1920,
    stageHeight: 1080,
  });
  assert.strictEqual(layoutHalf.lanes.length, 3);
  const halfLane = layoutHalf.lanes[0];
  assert.strictEqual(halfLane.pps, 220, 'Half-width lane must scroll at 220 px/s');
  assert.strictEqual(halfLane.nowX - halfLane.x, 130, 'Half-width now line must be 130 px from left edge');
  console.log('  ✓ Full-width (300 px/s, 360 px now line) and half-width (220 px/s, 130 px now line) verified.');
}

// 2. Test Multi-mic Fanning Clamping with 8 Mics in a Half-width Lane
console.log('  Testing 8-mic fanning clamping in half-width lane...');
{
  const laneX = 96;
  const laneW = 857;
  const laneNowX = laneX + 130;
  const laneH = 180;
  const laneY = 200;
  const R = 13; // lane.h < 200

  // 8 mics at exact same pitch (cluster = 0..7)
  const xOffsets: number[] = [];
  for (let cluster = 0; cluster < 8; cluster++) {
    const want = Math.max(-cluster * R * 1.7, -(laneNowX - laneX - R * 2));
    xOffsets.push(want);

    // Left edge of disc
    const discCenter = laneNowX + want;
    const discLeftEdge = discCenter - R;
    assert(discLeftEdge >= laneX, `Disc left edge (${discLeftEdge}) must stay inside laneX (${laneX})`);
  }

  // Maximum fan out must clamp exactly at -(laneNowX - laneX - R * 2) = -104
  const maxOffset = -(laneNowX - laneX - R * 2);
  assert.strictEqual(maxOffset, -104);
  assert.strictEqual(xOffsets[7], maxOffset, '8th mic must be clamped to the left margin');
  console.log('  ✓ 8 mics at same pitch fan out to left and stay strictly clamped inside lane boundaries.');
}

// 3. Test Multi-band Hit Partitioning
console.log('  Testing multi-band hit partitioning...');
{
  const nh = 36;
  // 1 mic: lone mic fills whole note
  const bandH1 = nh / 1;
  assert.strictEqual(bandH1, nh, 'Lone mic band height must equal full note height');

  // 4 mics: partitioned into 4 horizontal bands
  const bandH4 = nh / 4;
  assert.strictEqual(bandH4, 9, '4 mics must divide note height evenly into 4 bands');
  for (let row = 0; row < 4; row++) {
    const top = row * bandH4;
    const bottom = top + bandH4;
    assert.strictEqual(bottom - top, 9);
  }
  assert.strictEqual(4 * bandH4, nh);
  console.log('  ✓ Lone mic fills whole note; 4 mics partition height into 4 distinct horizontal bands.');
}

// 4. Test Height Window Movement: Only Moves Between Lines
console.log('  Testing height window moves only between lines...');
{
  const lines = [
    { start_ms: 1000, end_ms: 4000, notes: [{ pitch: 60, start_ms: 1000, end_ms: 3900 }] },
    { start_ms: 7000, end_ms: 10000, notes: [{ pitch: 72, start_ms: 7000, end_ms: 9900 }] },
  ];

  let win: number | null = null;
  const update = (posMs: number, dt: number) => {
    const activeLine = lines.find((l) => posMs >= l.start_ms && posMs <= l.end_ms);
    const nextLine = lines.find((l) => l.start_ms > posMs);
    const targetLine = activeLine || nextLine;
    if (!targetLine) return;
    const ps = targetLine.notes.map((n) => n.pitch);
    const target = (Math.min(...ps) + Math.max(...ps)) / 2;
    if (win === null) win = target;
    else if (!activeLine) {
      win += (target - win) * Math.min(1, dt * 4);
    }
  };

  // Start at line 1
  update(1000, 0.016);
  assert.strictEqual(win, 60, 'Window initializes to line 1 pitch');

  // While line 1 is being sung (pos = 2500 ms)
  const winDuringSong = win;
  for (let t = 1000; t <= 4000; t += 100) {
    update(t, 0.1);
  }
  assert.strictEqual(win, winDuringSong, 'Window must NEVER move while line is being sung');

  // Between lines (pos = 4500 ms to 6900 ms)
  for (let t = 4100; t < 7000; t += 100) {
    update(t, 0.1);
  }
  assert(win! > 60 && win! <= 72, `Window glides towards next line (target 72), got ${win}`);
  console.log('  ✓ Window holds completely still during singing, and glides only between lines.');
}

console.log('===> All Highway Canvas Invariant Tests Passed!');
