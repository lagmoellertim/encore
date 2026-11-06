import * as tools from './tools.ts';
import { withLibrarySize } from './commands.ts';

const scrollY = async () =>
  (await tools.evalJs(
    `return new DOMMatrix(getComputedStyle(document.getElementById('content')).transform).m42;`
  )) as number;

/** A hidden window doesn't advance transitions, so end them before measuring. */
const settle = async () => {
  await new Promise((r) => setTimeout(r, 300));
  await tools.evalJs('document.getAnimations().filter((a) => a instanceof CSSTransition).forEach((a) => a.finish());');
};

/** Presses keys one by one and checks where focus ended up, so no later check passes by accident. */
const moveTo = async (keys: string[], expectedIndex: number) => {
  // One at a time: a keys array is held down together, and a held key counts as one press.
  for (const key of keys) await tools.press({ keys: [key], delay_ms: 150 });
  await settle();
  const index = await tools.evalJs('return window.__libraryState.focusedIndex;');
  if (index !== expectedIndex) throw new Error(`Expected focus on song ${expectedIndex}, got ${index}`);
};

/** How far the focused ring reaches past the grid on each side, and how far it sits from the fades. */
const ringGeometry = async () =>
  (await tools.evalJs(`
    const cover = document.querySelector('.ah-tile.ah-focused .ah-tile-cover');
    const view = document.getElementById('view');
    if (!cover || !view) return null;
    const scale = view.getBoundingClientRect().width / view.offsetWidth;
    const s = getComputedStyle(cover);
    const out = (parseFloat(s.outlineWidth) + parseFloat(s.outlineOffset)) * scale;
    const r = cover.getBoundingClientRect(), v = view.getBoundingClientRect();
    return {
      left: (r.left - out - v.left) / scale,
      right: (v.right - r.right - out) / scale,
      top: (r.top - out - v.top) / scale,
      bottom: (v.bottom - r.bottom - out) / scale,
    };
  `)) as { left: number; right: number; top: number; bottom: number } | null;

async function main() {
  console.log('===> [Library Mouse Test] Starting...');
  try {
    await tools.appStart({ ...withLibrarySize({ library_size: 60 }), headless: true, muted: true });
    await tools.waitFor(
      'library songs',
      async () => {
        const total = await tools.evalJs('return window.__libraryState ? window.__libraryState.totalSongs : 0;');
        return typeof total === 'number' && total >= 60;
      },
      60000,
      250
    );
    await settle();

    // The ring is whole in the first column and first row.
    const first = await ringGeometry();
    if (!first || first.left < 0 || first.top < 0) {
      throw new Error(`Focus ring is cut off on the first tile: ${JSON.stringify(first)}`);
    }

    // The ring is whole in the last column.
    await moveTo(['ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight'], 5);
    const lastColumn = await ringGeometry();
    if (!lastColumn || lastColumn.right < 0) {
      throw new Error(`Focus ring is cut off in the last column: ${JSON.stringify(lastColumn)}`);
    }

    // Moving down keeps the ring clear of the bottom fade (34 px), and moving back up of the top fade.
    await moveTo(['ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown'], 35);
    const down = await ringGeometry();
    if (!down || down.bottom < 34) {
      throw new Error(`Focus ring reaches the bottom fade: ${JSON.stringify(down)}`);
    }
    await moveTo(['ArrowUp', 'ArrowUp'], 23);
    const up = await ringGeometry();
    if (!up || up.top < 60) {
      throw new Error(`Focus ring reaches the top fade: ${JSON.stringify(up)}`);
    }

    // Hovering a partly hidden tile moves focus but doesn't scroll.
    await moveTo(['ArrowUp', 'ArrowUp', 'ArrowUp'], 5);
    const before = await scrollY();
    const target = (await tools.evalJs(`
      const view = document.getElementById('view').getBoundingClientRect();
      const tile = Array.from(document.querySelectorAll('[data-tile-index]')).find((el) => {
        const r = el.getBoundingClientRect();
        return r.top < view.bottom - 10 && r.bottom > view.bottom;
      });
      if (!tile) return null;
      const r = tile.getBoundingClientRect();
      return { index: Number(tile.getAttribute('data-tile-index')), x: Math.round(r.left + r.width / 2), y: Math.round(view.bottom - 10) };
    `)) as { index: number; x: number; y: number } | null;
    if (!target) throw new Error('No partly hidden tile to hover');
    // A hidden window gets pointermove but never hover, so moving the pointer alone would test nothing.
    // Switch to mouse mode with real moves, then send the event React builds onMouseEnter from.
    await tools.moveMouse({ x: target.x, y: target.y - 60 });
    await tools.moveMouse({ x: target.x, y: target.y });
    await settle();
    await tools.evalJs(`
      const el = document.querySelector('[data-tile-index="${target.index}"] .ah-tile');
      el.dispatchEvent(new MouseEvent('mouseover', { bubbles: true, relatedTarget: document.body }));
    `);
    await settle();
    const hovered = await tools.evalJs('return window.__libraryState.focusedIndex;');
    if (hovered !== target.index) {
      throw new Error(`Expected hover to move focus to ${target.index}, got ${hovered}`);
    }
    const afterHover = await scrollY();
    if (afterHover !== before) {
      throw new Error(`Hover scrolled the grid from ${before} to ${afterHover}`);
    }

    // The wheel scrolls, and focus moving back under the pointer doesn't pull the grid back.
    await tools.wheel({ selector: '#view', delta_y: 300 });
    await settle();
    const afterWheel = await scrollY();
    if (afterWheel >= afterHover) {
      throw new Error(`Expected the wheel to scroll down, went from ${afterHover} to ${afterWheel}`);
    }

    // A key brings the focused song back into view.
    await tools.press({ keys: ['ArrowLeft'] });
    await settle();
    const ring = await ringGeometry();
    if (!ring || ring.top < 0 || ring.bottom < 0) {
      throw new Error(`A key press left focus out of view: ${JSON.stringify(ring)}`);
    }

    console.log('===> [Library Mouse Test] ALL TESTS PASSED!');
  } finally {
    await tools.appStop();
  }
}

main().catch((err) => {
  console.error('[Library Mouse Test] FAILED:', err);
  process.exit(1);
});
