import assert from 'node:assert';
import { computeSingLayout, type LaneMode, type LayoutSinger } from './singLayout.ts';

function createSingers(count: number, numParts: number): LayoutSinger[] {
  return Array.from({ length: count }, (_, i) => ({
    micNumber: i + 1,
    partIndex: i % numParts,
    name: `Singer ${i + 1}`,
    color: 'cyan',
  }));
}

function runTests() {
  console.log('Testing singLayout...');

  const partCounts = [1, 2, 3];
  const micCounts = [1, 2, 4, 8];
  const laneModes: LaneMode[] = ['part', 'mic'];
  const testWindowSizes = [
    { w: 1920, h: 1080 },
    { w: 1280, h: 720 },
    { w: 2560, h: 1080 },
    { w: 1728, h: 1117 },
  ];

  // Test 1: For all parts, mics, modes, and window sizes:
  // - Nothing leaves the safe area
  // - Lanes and lyrics do not overlap
  for (const numParts of partCounts) {
    for (const micCount of micCounts) {
      for (const mode of laneModes) {
        for (const size of testWindowSizes) {
          const singers = createSingers(micCount, numParts);
          const layout = computeSingLayout({
            parts: numParts,
            singers,
            laneMode: mode,
            stageWidth: size.w,
            stageHeight: size.h,
          });

          const { safeArea } = layout;

          // Check ScoreBar within safe area
          assert(layout.scoreBar.x >= safeArea.left, 'ScoreBar x left bounds');
          assert(layout.scoreBar.x + layout.scoreBar.w <= safeArea.right + 0.1, 'ScoreBar x right bounds');
          assert(layout.scoreBar.y >= safeArea.top, 'ScoreBar y top bounds');
          assert(layout.scoreBar.y + layout.scoreBar.h <= safeArea.bottom, 'ScoreBar y bottom bounds');

          // Check Overview within safe area
          assert(layout.overview.x >= safeArea.left, 'Overview x left bounds');
          assert(layout.overview.x + layout.overview.w <= safeArea.right + 0.1, 'Overview x right bounds');
          assert(layout.overview.y >= layout.scoreBar.y + layout.scoreBar.h, 'Overview below ScoreBar');
          assert(layout.overview.y + layout.overview.h <= safeArea.bottom, 'Overview y bottom bounds');

          // Check all lanes
          for (const lane of layout.lanes) {
            assert(lane.x >= safeArea.left - 0.1, `Lane x < safeLeft: ${lane.x} < ${safeArea.left}`);
            assert(
              lane.x + lane.w <= safeArea.right + 0.1,
              `Lane right > safeRight: ${lane.x + lane.w} > ${safeArea.right}`
            );
            assert(lane.y >= layout.overview.y + layout.overview.h, `Lane y above Overview: ${lane.y}`);
            assert(
              lane.y + lane.h <= safeArea.bottom + 0.1,
              `Lane bottom > safeBottom: ${lane.y + lane.h} > ${safeArea.bottom}`
            );
            assert(lane.h > 20, `Lane height too small: ${lane.h}`);
          }

          // Check all lyrics
          for (const lyric of layout.lyrics) {
            assert(lyric.x >= safeArea.left - 0.1, `Lyric x < safeLeft: ${lyric.x} < ${safeArea.left}`);
            assert(
              lyric.x + lyric.w <= safeArea.right + 0.1,
              `Lyric right > safeRight: ${lyric.x + lyric.w} > ${safeArea.right}`
            );
            assert(
              lyric.y + lyric.h <= safeArea.bottom + 0.1,
              `Lyric bottom > safeBottom: ${lyric.y + lyric.h} > ${safeArea.bottom}`
            );
            assert(lyric.h > 20, `Lyric height too small: ${lyric.h}`);
          }

          // Check non-overlap between lanes in the same column
          for (let i = 0; i < layout.lanes.length; i++) {
            for (let j = i + 1; j < layout.lanes.length; j++) {
              const a = layout.lanes[i];
              const b = layout.lanes[j];
              // If horizontal overlap exists, vertical overlap must not exist
              const hOverlap = a.x < b.x + b.w && a.x + a.w > b.x;
              if (hOverlap) {
                const vOverlap = a.y < b.y + b.h && a.y + a.h > b.y;
                assert(!vOverlap, `Lanes ${i} and ${j} overlap vertically`);
              }
            }
          }

          // Check non-overlap between lanes and lyrics
          for (const lane of layout.lanes) {
            for (const lyric of layout.lyrics) {
              const hOverlap = lane.x < lyric.x + lyric.w && lane.x + lane.w > lyric.x;
              if (hOverlap) {
                const vOverlap = lane.y < lyric.y + lyric.h && lane.y + lane.h > lyric.y;
                assert(!vOverlap, `Lane at y=${lane.y} overlaps lyric at y=${lyric.y}`);
              }
            }
          }
        }
      }
    }
  }

  // Test 2: With 3 lanes in Per part, the layout is 2x2 with one empty cell.
  {
    const layout = computeSingLayout({
      parts: 3,
      singers: createSingers(3, 3),
      laneMode: 'part',
    });
    assert.strictEqual(layout.lanes.length, 3, 'Expected 3 lanes in Per part');
    assert.strictEqual(layout.lyrics.length, 3, 'Expected 3 lyrics in Per part');
    // Check that lanes are half width
    assert(layout.lanes[0].isHalfWidth, 'Lane 0 should be half width');
    assert(layout.lanes[1].isHalfWidth, 'Lane 1 should be half width');
    assert(layout.lanes[2].isHalfWidth, 'Lane 2 should be half width');
    // Lane 0 is col 0, Lane 1 is col 1, Lane 2 is col 0 row 1
    assert.strictEqual(layout.lanes[0].x, layout.safeArea.left, 'Lane 0 in col 0');
    assert(layout.lanes[1].x > layout.lanes[0].x, 'Lane 1 in col 1');
    assert.strictEqual(layout.lanes[2].x, layout.safeArea.left, 'Lane 2 in col 0');
    assert(layout.lanes[2].y > layout.lanes[0].y, 'Lane 2 in row 1');
    // Fourth cell (col 1, row 1) is empty (no lane has col 1 in row 1)
    const hasCell4 = layout.lanes.some((l) => l.x > layout.safeArea.left && l.y === layout.lanes[2].y);
    assert(!hasCell4, 'Expected fourth cell in 2x2 to be empty');
    console.log('✓ Test 2 passed: 3 lanes in Per part is 2x2 with one empty cell');
  }

  // Test 3: With 4 mics on one part in Per mic, it's 2x2 with lyrics full width below
  {
    const layout = computeSingLayout({
      parts: 1,
      singers: [
        { micNumber: 1, partIndex: 0, name: 'S1' },
        { micNumber: 2, partIndex: 0, name: 'S2' },
        { micNumber: 3, partIndex: 0, name: 'S3' },
        { micNumber: 4, partIndex: 0, name: 'S4' },
      ],
      laneMode: 'mic',
    });
    assert.strictEqual(layout.lanes.length, 4, 'Expected 4 lanes');
    assert(
      layout.lanes.every((l) => l.isHalfWidth),
      'All 4 lanes should be half width'
    );
    // Row 0: lanes 0 and 1
    assert.strictEqual(layout.lanes[0].y, layout.lanes[1].y, 'Lanes 0 and 1 in same row');
    // Row 1: lanes 2 and 3
    assert.strictEqual(layout.lanes[2].y, layout.lanes[3].y, 'Lanes 2 and 3 in same row');
    assert(layout.lanes[2].y > layout.lanes[0].y, 'Row 1 below row 0');
    // Lyrics full width below
    assert.strictEqual(layout.lyrics.length, 1, 'Expected 1 lyric block');
    assert.strictEqual(layout.lyrics[0].w, layout.safeArea.width, 'Lyrics block must be full width');
    assert(layout.lyrics[0].y >= layout.lanes[2].y + layout.lanes[2].h, 'Lyrics must be below all lanes');
    console.log('✓ Test 3 passed: 4 mics in Per mic is 2x2 with lyrics full width below');
  }

  // Test 4: With 1 part and 2 mics in Per mic, the two lanes are full width and stacked
  {
    const layout = computeSingLayout({
      parts: 1,
      singers: [
        { micNumber: 1, partIndex: 0, name: 'S1' },
        { micNumber: 2, partIndex: 0, name: 'S2' },
      ],
      laneMode: 'mic',
    });
    assert.strictEqual(layout.lanes.length, 2, 'Expected 2 lanes');
    assert(!layout.lanes[0].isHalfWidth, 'Lane 0 should be full width');
    assert(!layout.lanes[1].isHalfWidth, 'Lane 1 should be full width');
    assert.strictEqual(layout.lanes[0].w, layout.safeArea.width, 'Lane 0 width equals safe width');
    assert.strictEqual(layout.lanes[1].w, layout.safeArea.width, 'Lane 1 width equals safe width');
    assert(layout.lanes[1].y > layout.lanes[0].y, 'Lane 1 stacked below Lane 0');
    console.log('✓ Test 4 passed: 1 part and 2 mics in Per mic has full width stacked lanes');
  }

  // Test 5: A part with no mic is marked dim, and still has a lane and lyrics
  {
    const layout = computeSingLayout({
      parts: 2,
      singers: [
        { micNumber: 1, partIndex: 0, name: 'S1' },
        // Part 1 has no mic
      ],
      laneMode: 'part',
    });
    assert.strictEqual(layout.lanes.length, 2, 'Expected 2 lanes');
    assert.strictEqual(layout.lanes[0].kind, 'lane', 'Part 0 has mic -> kind "lane"');
    assert.strictEqual(layout.lanes[1].kind, 'dim', 'Part 1 has no mic -> kind "dim"');
    assert.strictEqual(layout.lyrics.length, 2, 'Expected 2 lyric blocks');
    assert.strictEqual(layout.lyrics[1].kind, 'dim', 'Part 1 lyrics -> kind "dim"');
    console.log('✓ Test 5 passed: part with no mic is marked dim, has lane and lyrics');
  }

  // Test 6: Per-mic lane mode scaling for 1..8 mics:
  // - 1 mic: 1 full-width lane
  // - 2 mics: 2 stacked full-width lanes
  // - 3 or 4 mics: 2 columns x 2 rows (2x2 grid) of half-width lanes
  // - 5 to 8 mics: 2 columns x rows (3 rows for 5-6, 4 rows for 7-8)
  for (let micCount = 1; micCount <= 8; micCount++) {
    const singers = Array.from({ length: micCount }, (_, i) => ({
      micNumber: i + 1,
      partIndex: 0,
      name: `Singer ${i + 1}`,
      color: 'cyan',
    }));
    const layout = computeSingLayout({
      parts: 1,
      singers,
      laneMode: 'mic',
      stageWidth: 1920,
      stageHeight: 1080,
    });
    assert.strictEqual(
      layout.lanes.length,
      micCount,
      `Expected ${micCount} lanes for ${micCount} mics in per-mic mode`
    );
    if (micCount === 1) {
      assert(!layout.lanes[0].isHalfWidth, '1 mic should be full width');
      assert.strictEqual(layout.lanes[0].w, layout.safeArea.width, '1 mic lane width should match safe area');
    } else if (micCount === 2) {
      assert(!layout.lanes[0].isHalfWidth, 'Mic 1 should be full width');
      assert(!layout.lanes[1].isHalfWidth, 'Mic 2 should be full width');
      assert.strictEqual(layout.lanes[0].w, layout.safeArea.width);
      assert.strictEqual(layout.lanes[1].w, layout.safeArea.width);
      assert(layout.lanes[1].y > layout.lanes[0].y, 'Mic 2 should be stacked below Mic 1');
    } else if (micCount <= 4) {
      assert(
        layout.lanes.every((l) => l.isHalfWidth),
        `${micCount} mics should be half width (2x2 grid)`
      );
      assert.strictEqual(layout.lanes[0].y, layout.lanes[1].y, 'Row 0 lanes should align');
      if (micCount >= 3) {
        assert(layout.lanes[2].y > layout.lanes[0].y, 'Row 1 should be below row 0');
      }
      if (micCount === 4) {
        assert.strictEqual(layout.lanes[2].y, layout.lanes[3].y, 'Row 1 lanes should align');
      }
    } else if (micCount <= 6) {
      assert(
        layout.lanes.every((l) => l.isHalfWidth),
        `${micCount} mics should be half width (2 cols x 3 rows)`
      );
      const rowTops = Array.from(new Set(layout.lanes.map((l) => Math.round(l.y))));
      assert.strictEqual(rowTops.length, 3, `Expected 3 rows for ${micCount} mics`);
    } else {
      assert(
        layout.lanes.every((l) => l.isHalfWidth),
        `${micCount} mics should be half width (2 cols x 4 rows)`
      );
      const rowTops = Array.from(new Set(layout.lanes.map((l) => Math.round(l.y))));
      assert.strictEqual(rowTops.length, 4, `Expected 4 rows for ${micCount} mics`);
    }

    // Verify safe area bounds
    for (const lane of layout.lanes) {
      assert(lane.y >= layout.safeArea.top, `Lane top inside safeArea`);
      assert(lane.y + lane.h <= layout.safeArea.bottom, `Lane bottom inside safeArea`);
    }
  }
  console.log('✓ Test 6 passed: per-mic lane scaling for 1..8 mics');

  console.log('All singLayout tests passed successfully!');
}

runTests();
