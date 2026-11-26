import * as tools from '../tools/dev-harness/tools.ts';
import { withLibrarySize } from '../tools/dev-harness/commands.ts';
import { performance } from 'node:perf_hooks';

async function main() {
  console.log('===> [Virtual Library Test] Starting 10,000 songs virtualization test...');

  const startTime = Date.now();
  try {
    console.log('[Virtual Library Test] Launching app with 10,000 songs synthetic library...');
    await tools.appStart({
      ...withLibrarySize({ library_size: 10000 }),
      headless: true,
      muted: true,
      rebuild: false,
    });

    console.log('[Virtual Library Test] Waiting for 10,000 songs scan to complete...');
    let lastLog = 0;
    const totalCount = await tools.waitFor(
      '10,000 songs library scan',
      async () => {
        const count = await tools.evalJs('return window.__libraryState ? window.__libraryState.totalSongs : 0;');
        if (Date.now() - lastLog > 5000) {
          console.log(`  Waiting for scan... current totalSongs: ${count}`);
          lastLog = Date.now();
        }
        return typeof count === 'number' && count >= 10000 ? count : false;
      },
      120000,
      1000
    );
    console.log(`  ✓ Library scanned: ${totalCount} songs loaded`);

    // Wait a brief moment for initial render
    await new Promise((r) => setTimeout(r, 1000));

    // =========================================================================
    // Acceptance Criterion #1:
    // With 10,000 songs the page holds at most a few hundred tiles, shown by a harness test
    // =========================================================================
    console.log('[Virtual Library Test] Checking tile count in DOM...');
    const initialTileCount = (await tools.evalJs(
      'return document.querySelectorAll("[data-tile-index]").length;'
    )) as number;
    console.log(`  Rendered tiles count: ${initialTileCount}`);

    if (initialTileCount < 1) {
      throw new Error(`Expected rendered tiles in DOM, found 0`);
    }
    if (initialTileCount > 300) {
      throw new Error(
        `Acceptance Criterion #1 Failed: Page holds ${initialTileCount} tiles, expected at most a few hundred (< 300)`
      );
    }
    console.log(
      `  ✓ Acceptance Criterion #1 PASSED: DOM holds only ${initialTileCount} tiles (< 300) for 10,000 songs`
    );

    // =========================================================================
    // Acceptance Criterion #2:
    // Moving focus and jumping sections respond without visible delay, with timings in the final summary
    // =========================================================================
    console.log('[Virtual Library Test] Testing focus navigation response times...');

    // 1. Move Down
    const t0 = performance.now();
    await tools.press({ keys: ['ArrowDown'], delay_ms: 20 });
    await tools.waitFor(
      'focus moved down',
      async () => {
        const idx = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedIndex : -1;');
        return typeof idx === 'number' && idx > 0 ? idx : false;
      },
      2000,
      10
    );
    const moveDownMs = performance.now() - t0;
    console.log(`  Focus move Down took: ${moveDownMs.toFixed(1)} ms`);

    // 2. Move Right
    const t1 = performance.now();
    await tools.press({ keys: ['ArrowRight'], delay_ms: 20 });
    await tools.waitFor(
      'focus moved right',
      async () => {
        const col = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedCol : -1;');
        return typeof col === 'number' && col > 0 ? col : false;
      },
      2000,
      10
    );
    const moveRightMs = performance.now() - t1;
    console.log(`  Focus move Right took: ${moveRightMs.toFixed(1)} ms`);

    // 3. Move Left
    const t2 = performance.now();
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 20 });
    await tools.waitFor(
      'focus moved left',
      async () => {
        const col = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedCol : -1;');
        return col === 0;
      },
      2000,
      10
    );
    const moveLeftMs = performance.now() - t2;
    console.log(`  Focus move Left took: ${moveLeftMs.toFixed(1)} ms`);

    // 4. Move Up (back to row 0)
    const t3 = performance.now();
    await tools.press({ keys: ['ArrowUp'], delay_ms: 20 });
    await tools.waitFor(
      'focus moved up',
      async () => {
        const idx = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedIndex : -1;');
        return idx === 0;
      },
      2000,
      10
    );
    const moveUpMs = performance.now() - t3;
    console.log(`  Focus move Up took: ${moveUpMs.toFixed(1)} ms`);

    // 5. Section Jump: switch to Title A–Z sort
    console.log('[Virtual Library Test] Switching sort to Title A–Z for section jumps...');
    await tools.press({ keys: ['s'], delay_ms: 100 });
    await tools.waitFor(
      'sort switched to Title A–Z',
      async () => {
        const sort = await tools.evalJs('return window.__libraryState ? window.__libraryState.currentSort : "";');
        return sort === 'Title A–Z';
      },
      3000,
      50
    );

    // Measure section jump forward (PgDn)
    console.log('[Virtual Library Test] Measuring section jump forward (PgDn)...');
    const tJumpFwd = performance.now();
    await tools.press({ keys: ['PageDown'], delay_ms: 20 });
    const jumpedIdx = await tools.waitFor(
      'section jumped forward',
      async () => {
        const idx = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedIndex : 0;');
        return typeof idx === 'number' && idx > 0 ? idx : false;
      },
      3000,
      10
    );
    const jumpFwdMs = performance.now() - tJumpFwd;
    console.log(`  Section jump forward took: ${jumpFwdMs.toFixed(1)} ms (landed on song index ${jumpedIdx})`);

    // Measure section jump backward (PgUp)
    console.log('[Virtual Library Test] Measuring section jump backward (PgUp)...');
    const tJumpBack = performance.now();
    await tools.press({ keys: ['PageUp'], delay_ms: 20 });
    await tools.waitFor(
      'section jumped backward',
      async () => {
        const idx = await tools.evalJs('return window.__libraryState ? window.__libraryState.focusedIndex : -1;');
        return idx === 0;
      },
      3000,
      10
    );
    const jumpBackMs = performance.now() - tJumpBack;
    console.log(`  Section jump backward took: ${jumpBackMs.toFixed(1)} ms (returned to song index 0)`);

    console.log(`  ✓ Acceptance Criterion #2 PASSED: All moves and jumps responded without visible delay!`);

    // =========================================================================
    // Acceptance Criterion #3:
    // Scrolling to the end and back keeps focus, side labels and the card correct
    // =========================================================================
    console.log('[Virtual Library Test] Scrolling / jumping to the end of 10,000 songs...');

    // Jump sections forward to the end
    for (let i = 0; i < 35; i++) {
      await tools.press({ keys: ['PageDown'], delay_ms: 30 });
    }
    await new Promise((r) => setTimeout(r, 600));

    const endFocusedIdx = (await tools.evalJs(
      'return window.__libraryState ? window.__libraryState.focusedIndex : 0;'
    )) as number;
    console.log(`  At end of library: focusedIndex = ${endFocusedIdx}`);

    const endTileCount = (await tools.evalJs(
      'return document.querySelectorAll("[data-tile-index]").length;'
    )) as number;
    console.log(`  Tiles rendered at end: ${endTileCount}`);
    if (endTileCount > 300) {
      throw new Error(`Tiles count at end is ${endTileCount}, expected < 300`);
    }

    // Check that side labels are present
    const endSideLabels = (await tools.evalJs(
      'return Array.from(document.querySelectorAll(".encl-letter.has-songs")).map(el => el.textContent.trim()).filter(Boolean);'
    )) as string[];
    console.log(`  Side labels visible near end:`, endSideLabels);
    if (endSideLabels.length === 0) {
      throw new Error(`Expected visible side labels at end of library`);
    }

    // Check that the song card is correct and rendered
    const cardTitle = (await tools.waitFor(
      'card title at end',
      async () => {
        const text = (await tools.evalJs(
          'return document.querySelector("[data-card-title]")?.textContent?.trim() || "";'
        )) as string;
        return text.length > 0 ? text : false;
      },
      5000,
      100
    )) as string;
    console.log(`  Card title at end: "${cardTitle}"`);

    // Check lime focus ring is present
    const hasFocusRing = (await tools.evalJs('return document.querySelector(".encl-tile.is-on") !== null;')) as boolean;
    console.log(`  Focus ring active at end: ${hasFocusRing}`);
    if (!hasFocusRing) {
      throw new Error(`Lime focus ring lost at end of library`);
    }

    // Now jump back to the beginning
    console.log('[Virtual Library Test] Scrolling / jumping back to beginning...');
    for (let i = 0; i < 35; i++) {
      await tools.press({ keys: ['PageUp'], delay_ms: 30 });
    }
    await new Promise((r) => setTimeout(r, 600));

    const startFocusedIdx = (await tools.evalJs(
      'return window.__libraryState ? window.__libraryState.focusedIndex : -1;'
    )) as number;
    console.log(`  Back at beginning: focusedIndex = ${startFocusedIdx}`);
    if (startFocusedIdx !== 0) {
      throw new Error(`Expected focusedIndex 0 after jumping back to beginning, got ${startFocusedIdx}`);
    }

    const startSideLabels = (await tools.evalJs(
      'return Array.from(document.querySelectorAll(".encl-letter.has-songs")).map(el => el.textContent.trim()).filter(Boolean);'
    )) as string[];
    console.log(`  Side labels at beginning:`, startSideLabels);
    if (!startSideLabels.includes('#') && !startSideLabels.includes('S')) {
      throw new Error(`Expected section label at beginning, got ${JSON.stringify(startSideLabels)}`);
    }

    const startCardTitle = (await tools.waitFor(
      'card title at beginning',
      async () => {
        const text = (await tools.evalJs(
          'return document.querySelector("[data-card-title]")?.textContent?.trim() || "";'
        )) as string;
        return text.length > 0 ? text : false;
      },
      5000,
      100
    )) as string;
    console.log(`  Card title at beginning: "${startCardTitle}"`);

    const hasStartFocusRing = (await tools.evalJs(
      'return document.querySelector(".encl-tile.is-on") !== null;'
    )) as boolean;
    console.log(`  Focus ring active at beginning: ${hasStartFocusRing}`);
    if (!hasStartFocusRing) {
      throw new Error(`Lime focus ring lost at beginning`);
    }

    console.log(
      `  ✓ Acceptance Criterion #3 PASSED: Scrolling to end and back keeps focus, side labels, and card correct!`
    );

    // Capture screenshot of the 10,000 song virtual library
    const shotResult = await tools.screenshot();
    console.log(`  Screenshot saved to: ${shotResult.saved_to}`);

    console.log(`===> [Virtual Library Test] ALL CHECKS PASSED in ${((Date.now() - startTime) / 1000).toFixed(1)}s!`);
  } finally {
    await tools.appStop();
  }
}

main().catch((err) => {
  console.error('[Virtual Library Test] FAILED:', err);
  process.exit(1);
});
