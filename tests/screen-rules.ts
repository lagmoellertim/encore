import { withLibrarySize } from '../tools/dev-harness/commands.ts';
import { measureProblems } from '../tools/dev-harness/measure.ts';
import * as tools from '../tools/dev-harness/tools.ts';

/**
 * Rules every screen has to keep:
 *
 * 1. Focus: while walking the screen in every direction, at two window sizes, the focus ring stays
 *    whole, there is one, and nothing runs off the window.
 * 2. Glyphs: moving the mouse leaves the hints on whichever of keyboard or pad was used last.
 * 3. Glyph style: keyboard and pad glyphs differ in shape only.
 * 4. Hover: hovering, even over something partly hidden, never scrolls.
 *
 * Add a screen by adding it to `screens`. All failures are reported together. To check one screen:
 *
 *   just test-app screen-rules [screen]
 */

interface Screen {
  name: string;
  open: () => Promise<unknown>;
  /** A screen without glyphs says so, so losing them elsewhere fails instead of passing unnoticed. */
  hasGlyphs: boolean;
  /** Keys that walk the screen. Defaults to all four directions, enough to reach every edge. */
  walk?: string[];
}

const openTab = (tab: string) => async () => {
  const curScreen = (await tools.readScreen(false)).current_screen;
  if (curScreen === 'sing') {
    await tools.evalJs(`window.__shell.exitSinging?.();`);
    await tools.settle();
  }
  await tools.evalJs(`window.__shell.openTab(${JSON.stringify(tab)});`);
  await tools.settle();
};

const openSing = async () => {
  const curScreen = (await tools.readScreen(false)).current_screen;
  if (curScreen !== 'sing') {
    if (curScreen !== 'library') {
      await tools.evalJs(`window.__shell.openTab('library');`);
      await tools.settle();
    }
    await tools.evalJs(`
      const s = (window.__shell.songs || []).find((x) => x.is_duet) || window.__shell.songs?.[0];
      if (s) {
        window.__shell.openGetReady(s.id, s);
      }
    `);
    await tools.settle();
    if ((await tools.readScreen(false)).current_screen !== 'get-ready') {
      await tools.press({ keys: ['Enter'], delay_ms: 80 });
      await tools.waitFor(
        'get-ready screen',
        async () => (await tools.readScreen(false)).current_screen === 'get-ready',
        5000
      );
    }
    await tools.evalJs(`
      (async () => {
        const curRoute = window.__shell.route;
        if (curRoute.screen === 'get-ready' && curRoute.summary) {
          const res = await window.__TAURI_INTERNALS__.invoke('load_song_file', { filePath: curRoute.summary.path });
          const song = res?.data ?? res;
          window.__shell.startSinging({
            songId: curRoute.songId,
            song,
            summary: curRoute.summary,
            singers: [
              { player: { id: 'p1', name: 'Ana', color: 'cyan' }, mic: { id: 'm1', number: 1, name: 'Mic 1', color: 'cyan', channel: 1, deviceId: '', deviceName: '' }, trackNumber: 1 }
            ]
          });
        }
      })();
    `);
    await tools.waitFor('sing screen', async () => (await tools.readScreen(false)).current_screen === 'sing', 5000);
  }
  const isMenuOpen = await tools.evalJs(`return !!document.querySelector('.encs-pause')`);
  if (!isMenuOpen) {
    await tools.press({ keys: ['p'], delay_ms: 80 });
    await tools.waitFor(
      'sing pause menu',
      async () => await tools.evalJs(`return !!document.querySelector('.encs-pause')`),
      3000
    );
  }
  await tools.settle();
};

const openGetReady = async () => {
  const curScreen = (await tools.readScreen(false)).current_screen;
  if (curScreen !== 'get-ready') {
    if (curScreen === 'sing') {
      await tools.evalJs(`window.__shell.exitSinging?.();`);
      await tools.settle();
    }
    const screenAfterExit = (await tools.readScreen(false)).current_screen;
    if (screenAfterExit !== 'library') {
      await tools.evalJs(`window.__shell.openTab('library');`);
      await tools.settle();
    }
    await tools.evalJs(`
      const duet = (window.__shell.songs || []).find((s) => s.is_duet) || window.__shell.songs?.[0];
      if (duet) {
        window.__shell.openGetReady(duet.id, duet);
      }
    `);
    await tools.settle();
    if ((await tools.readScreen(false)).current_screen !== 'get-ready') {
      await tools.press({ keys: ['Enter'], delay_ms: 100 });
      await tools.waitFor(
        'get-ready screen',
        async () => (await tools.readScreen(false)).current_screen === 'get-ready',
        5000
      );
    }
  }
  await tools.settle();
};

const screens: Screen[] = [
  { name: 'library', open: openTab('library'), hasGlyphs: true },
  {
    name: 'get-songs',
    open: async () => {
      await openTab('get-songs')();
      await tools.settle(300);
      await tools.waitFor(
        'get-songs screen',
        async () => {
          const s = (await tools.readScreen(false)).current_screen;
          return s === 'get-songs';
        },
        5000
      );
    },
    hasGlyphs: true,
    walk: [
      'ArrowRight',
      'ArrowRight',
      'ArrowDown',
      'ArrowLeft',
      'ArrowDown',
      'ArrowRight',
      'ArrowUp',
      'ArrowLeft',
      'ArrowUp',
    ],
  },
  {
    name: 'settings',
    open: openTab('settings'),
    hasGlyphs: true,
    walk: [
      'ArrowLeft',
      'ArrowDown',
      'ArrowRight',
      'ArrowRight',
      'ArrowDown',
      'ArrowLeft',
      'Escape',
      'ArrowDown',
      'ArrowRight',
      'ArrowDown',
      'ArrowDown',
      'ArrowLeft',
      'ArrowDown',
      'ArrowDown',
      'ArrowDown',
      'ArrowRight',
      'ArrowUp',
    ],
  },
  {
    name: 'sing',
    open: openSing,
    hasGlyphs: true,
    walk: ['ArrowDown', 'ArrowDown', 'ArrowRight', 'ArrowLeft', 'ArrowDown', 'ArrowUp', 'ArrowUp', 'ArrowUp'],
  },
  {
    name: 'get-ready',
    open: openGetReady,
    hasGlyphs: true,
    walk: [
      'ArrowRight',
      'ArrowRight',
      'ArrowDown',
      'ArrowLeft',
      'ArrowLeft',
      'ArrowDown',
      'ArrowRight',
      'ArrowRight',
      'ArrowUp',
      'ArrowLeft',
      'ArrowLeft',
      'ArrowUp',
    ],
  },
];

const repeat = (key: string, times: number) => Array.from({ length: times }, () => key);
const DEFAULT_WALK = [
  ...repeat('ArrowRight', 6),
  ...repeat('ArrowDown', 3),
  ...repeat('ArrowLeft', 6),
  ...repeat('ArrowUp', 5),
];
const SIZES = [
  { width: 1920, height: 1080 },
  { width: 1280, height: 720 },
];
const TITLE_BAR = 32;

const failures: string[] = [];
const fail = (screen: string, rule: string, problem: string) => {
  const line = `${screen}: ${rule}: ${problem}`;
  if (!failures.includes(line)) failures.push(line);
};

async function checkFocus(screen: Screen) {
  for (const { width, height } of SIZES) {
    await tools.resizeWindow(width, height + TITLE_BAR);
    await screen.open();
    for (const key of screen.walk ?? DEFAULT_WALK) {
      await tools.press({ keys: [key], delay_ms: 0 });
      await tools.settle(120);
      for (const problem of await measureProblems())
        fail(screen.name, `focus at ${width}x${height}, after ${key}`, problem);
    }
  }
}

interface Glyph {
  text: string;
  kind: string;
  size: string;
  height: number;
  background: string;
  shadow: string;
  color: string;
  weight: string;
  shape: string;
  inlineStyle: string;
}

const glyphs = async () =>
  (await tools.evalJs(`
    return Array.from(document.querySelectorAll('.enc-glyph')).filter((g) => g.getBoundingClientRect().width > 1).map((g) => {
      const s = getComputedStyle(g);
      // Encore glyphs say which device they show (data-device); filled ones mark the main action.
      const kind = g.dataset.device || '';
      return {
        text: (g.dataset.glyph || g.textContent).trim(),
        kind,
        size: g.classList.contains('is-filled') ? 'filled' : 'plain',
        height: g.offsetHeight,
        background: s.backgroundColor,
        shadow: s.boxShadow,
        color: s.color,
        weight: s.fontWeight,
        shape: g.classList.contains('is-box') || g.classList.contains('is-small-box') ? 'box' : 'ring',
        inlineStyle: g.getAttribute('style') || '',
      };
    });
  `)) as Glyph[];

const nudgeMouse = async (x: number) => {
  await tools.moveMouse({ x, y: 300 });
  await tools.settle(150);
};

async function checkGlyphs(screen: Screen) {
  await tools.resizeWindow(SIZES[0].width, SIZES[0].height + TITLE_BAR);
  await screen.open();

  await tools.press({ keys: ['ArrowDown'] });
  await tools.settle(150);
  const keys = await glyphs();
  await nudgeMouse(340);
  const keysAfterMouse = await glyphs();

  await tools.pressPad({ button: 'down' });
  await tools.settle(150);
  const pads = await glyphs();
  await nudgeMouse(300);
  const padsAfterMouse = await glyphs();

  const rule = 'glyphs on mouse move';
  if (keys.length === 0 && screen.hasGlyphs) fail(screen.name, rule, 'no glyphs on screen to check');
  const wrongKind = (seen: Glyph[], kind: string) =>
    seen.filter((g) => g.kind !== kind).map((g) => `${g.kind || 'no kind'} "${g.text}"`);
  for (const [seen, kind, when] of [
    [keys, 'key', 'after a key'],
    [keysAfterMouse, 'key', 'after a key, then the mouse'],
    [pads, 'pad', 'after the pad'],
    [padsAfterMouse, 'pad', 'after the pad, then the mouse'],
  ] as const) {
    const wrong = wrongKind(seen, kind);
    if (wrong.length > 0) fail(screen.name, rule, `expected ${kind} ${when}, got ${wrong.join(', ')}`);
  }
  if (keysAfterMouse.length !== keys.length)
    fail(screen.name, rule, `${keys.length} key glyphs became ${keysAfterMouse.length}`);
  if (padsAfterMouse.length !== pads.length)
    fail(screen.name, rule, `${pads.length} pad glyphs became ${padsAfterMouse.length}`);

  // A screen uses the glyph system as it is: Encore's glyph heights, and no inline styling.
  const glyphHeights = new Set([28, 30, 32, 34, 42]);
  for (const g of [...keys, ...pads]) {
    if (g.inlineStyle) fail(screen.name, 'glyph system', `"${g.text}" is styled by the screen: ${g.inlineStyle}`);
    if (!glyphHeights.has(g.height))
      fail(screen.name, 'glyph system', `"${g.text}" is ${g.height} px high, not one of 28, 30, 32, 34 or 42 px`);
  }

  // Only the shape may differ (a key is a box, a face button a ring). The screen is the same between the two reads, so
  // the n-th glyph after a key is the n-th after the pad: compare each with itself on the other device.
  for (const [i, key] of keys.entries()) {
    const pad = pads[i];
    if (!pad || pad.size !== key.size) continue;
    for (const prop of ['color', 'weight'] as const) {
      if (key[prop] !== pad[prop]) {
        fail(
          screen.name,
          'glyph style',
          `${key.size} key and pad glyphs differ in ${prop}: ${key[prop]} and ${pad[prop]}`
        );
      }
    }
  }
}

/** Every scroll offset on screen, including content moved by a plain translate. */
const scrollState = async () =>
  (await tools.evalJs(`
    const parts = [];
    for (const el of document.querySelectorAll('.enc-stage *')) {
      // A marquee slides long text inside its own box; that isn't the screen scrolling.
      if (el.closest('.enc-marquee')) continue;
      if (el.scrollTop || el.scrollLeft) parts.push(el.scrollTop + ',' + el.scrollLeft);
      const parent = el.parentElement;
      // Scrolling content is larger than what clips it, unlike a decoration centred with a translate.
      const scrolls = parent && getComputedStyle(parent).overflow !== 'visible' && (el.offsetHeight > parent.clientHeight || el.offsetWidth > parent.clientWidth);
      const t = scrolls && getComputedStyle(el).transform;
      if (!t || t === 'none') continue;
      const m = new DOMMatrix(t);
      if (m.a === 1 && m.d === 1) parts.push(m.e + ',' + m.f);
    }
    return parts.join(';');
  `)) as string;

/** Points to hover: a coarse grid, plus up to six things a scrolling area shows only in part. */
const hoverPoints = async () =>
  (await tools.evalJs(`
    const W = innerWidth, H = innerHeight;
    const points = [];
    for (const fx of [0.2, 0.5, 0.8]) for (const fy of [0.25, 0.5, 0.75]) points.push({ x: Math.round(W * fx), y: Math.round(H * fy) });
    const items = document.querySelectorAll('.encl-tile, .enck-row, [data-focus-id], [data-focus]');
    let partial = 0;
    for (const el of items) {
      if (partial === 6) break;
      let clip = el.parentElement;
      while (clip && getComputedStyle(clip).overflow === 'visible') clip = clip.parentElement;
      if (!clip || clip === document.body) continue;
      const r = el.getBoundingClientRect(), c = clip.getBoundingClientRect();
      const top = Math.max(r.top, c.top), bottom = Math.min(r.bottom, c.bottom), left = Math.max(r.left, c.left), right = Math.min(r.right, c.right);
      const whole = top === r.top && bottom === r.bottom;
      if (whole || bottom - top < 4 || right - left < 4) continue;
      // Only what the player can see: a screen kept mounted out of sight (the song stage's Library under Get Ready) is skipped.
      if (right <= 0 || left >= W || bottom <= 0 || top >= H || getComputedStyle(el).visibility === 'hidden') continue;
      points.push({ x: Math.round((left + right) / 2), y: Math.round((top + bottom) / 2) });
      partial++;
    }
    return { points, partial };
  `)) as { points: { x: number; y: number }[]; partial: number };

async function checkHover(screen: Screen) {
  await tools.resizeWindow(SIZES[0].width, SIZES[0].height + TITLE_BAR);
  await screen.open();
  // Off the top, so things are cut off at both ends where the screen scrolls.
  await tools.press({ keys: repeat('ArrowDown', 2), delay_ms: 80 });
  await tools.settle();
  await tools.moveMouse({ x: 40, y: 40 });
  await tools.settle(150);

  const before = await scrollState();
  const { points } = await hoverPoints();
  for (const point of points) {
    const { target } = await tools.hover(point);
    await tools.settle(120);
    const after = await scrollState();
    if (after !== before) {
      fail(
        screen.name,
        'hover',
        `hovering ${target} at (${point.x}, ${point.y}) scrolled the screen, from ${before} to ${after}`
      );
      return;
    }
  }
}

async function main() {
  console.log('===> [Screen Rules] Starting...');
  try {
    await tools.appStart({ ...withLibrarySize({ library_size: 60 }), headless: true, muted: true, fake_sources: true });
    await tools.waitFor('library songs', async () => (await tools.library(undefined, 1)).length > 0, 60000, 250);
    await tools.settle();

    const only = process.argv[2];
    for (const screen of screens.filter((s) => !only || s.name === only)) {
      console.log(`[Screen Rules] ${screen.name}`);
      await checkFocus(screen);
      await checkGlyphs(screen);
      await checkHover(screen);
    }

    const errors = tools.getLogs({ level: 'error', source: 'webview' }).lines;
    if (errors.length > 0) failures.push(`webview errors: ${errors.length}, first: ${errors[0].message.slice(0, 200)}`);
  } finally {
    await tools.appStop();
  }

  if (failures.length > 0) {
    throw new Error(`${failures.length} rule failures:\n${failures.map((f) => `  - ${f}`).join('\n')}`);
  }
  console.log('===> [Screen Rules] ALL RULES HELD!');
}

main().catch((err) => {
  console.error('[Screen Rules] FAILED:', err.message ?? err);
  process.exit(1);
});
