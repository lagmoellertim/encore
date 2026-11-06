#!/usr/bin/env node
import * as fs from 'node:fs';
import * as path from 'node:path';
import { repoRoot, withLibrarySize } from './commands.ts';
import { shrinkPng, stackPngs } from './png.ts';
import * as tools from './tools.ts';

/**
 * Walks a screen through its states with no model involved, so checking how it looks takes a few
 * images instead of many agent steps:
 *
 *   pnpm capture <screen> [--visible]
 *
 * Saves to target/evidence/<worktree>/capture-<screen>/, with report.md listing what to look at.
 * A shot with a reference is stacked under it in one image. The window stays hidden, so it never
 * disturbs anyone. A hidden window doesn't run transitions, so motion is switched off and each shot
 * shows the final state. --visible is only for a person who wants to watch.
 * After each shot it also measures what a script can judge exactly, such as things past the window
 * edge or empty icons, and lists those first in the report.
 * Add a screen by adding its steps to `screens`.
 */

interface Step {
  name: string;
  /** Runs before the screenshot. */
  act?: () => Promise<unknown>;
  /** Image in the screen's reference folder, without .png. */
  reference?: string;
}

interface Screen {
  library_size: number;
  references: string;
  /** Elements that have to cover the whole window. */
  mustFillWindow?: string[];
  steps: Step[];
}

const SETTLE_MS = 1000;
const TITLE_BAR = 32;

const press = (...keys: string[]) => async () => {
  for (const key of keys) await tools.press({ keys: [key], delay_ms: 80 });
};
const size = (width: number, height: number) => () => tools.resizeWindow(width, height + TITLE_BAR);

const screens: Record<string, Screen> = {
  library: {
    library_size: 200,
    references: 'docs/screens/references/library',
    mustFillWindow: ['.ah-screen-color-bg'],
    steps: [
      { name: 'relevance-focus-first', act: size(1920, 1080), reference: '01-relevance-focus-first' },
      { name: 'focus-moved', act: press('ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowDown'), reference: '02-focus-moved-color-follows' },
      { name: 'title-sort', act: press('s'), reference: '03-title-sort-with-side-labels' },
      { name: 'newest-first', act: press('s', 's'), reference: '04-newest-first-decades' },
      {
        name: 'top-line-focus',
        act: async () => {
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await new Promise((r) => setTimeout(r, 300));
          await tools.press({ keys: ['ArrowUp'], delay_ms: 80 });
        },
        reference: '05-top-line-focus',
      },
      { name: 'size-1280x720', act: async () => { await press('ArrowDown')(); await size(1280, 720)(); } },
      { name: 'size-1728x1117', act: size(1728, 1117) },
      { name: 'size-2560x1080', act: size(2560, 1080) },
      { name: 'scrolled-down', act: async () => { await size(1920, 1080)(); await press('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown')(); } },
      { name: 'mouse-hover', act: () => tools.moveMouse({ x: 500, y: 400 }) },
      { name: 'pad-input', act: () => tools.pressPad({ button: 'right' }) },
      {
        name: 'random-song',
        act: async () => {
          await size(1920, 1080)();
          await tools.press({ keys: ['r'], delay_ms: 100 });
        },
      },
      {
        name: 'switch-shelf',
        act: async () => {
          await tools.press({ keys: ['e'], delay_ms: 100 });
        },
      },
      {
        name: 'favorite-toggle',
        act: async () => {
          await tools.press({ keys: ['f'], delay_ms: 100 });
        },
      },
      {
        name: 'get-ready-return',
        act: async () => {
          await tools.press({ keys: ['Enter'], delay_ms: 300 });
          await new Promise((r) => setTimeout(r, 500));
          await tools.press({ keys: ['Escape'], delay_ms: 300 });
        },
      },
    ],
  },
  search: {
    library_size: 200,
    references: 'docs/screens/references/search',
    mustFillWindow: ['.ah-screen-color-bg'],
    steps: [
      {
        name: 'pad-layout-empty',
        act: async () => {
          await size(1920, 1080)();
          await tools.pressPad({ button: 'y' });
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'pad-layout-results',
        act: async () => {
          await tools.pressPad({ button: 'south' }); // press 'A' on on-screen keyboard
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'digits-layer',
        act: async () => {
          await tools.pressPad({ button: 'lt' }); // switch to digits layer
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'kbm-layout-results',
        act: async () => {
          await tools.press({ keys: ['e'], delay_ms: 80 }); // real key switches to kbm layout
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'no-results',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'zzzz');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'typo-query',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'abbba');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'broken-row',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'broken');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
          // Move into results and select the broken song to trigger the toast
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 100));
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'return-from-get-ready',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              inp.focus();
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'abbba');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
          // Enter results and select the first song
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 100));
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready', 5000);
          await new Promise((r) => setTimeout(r, 400));
          // Press Back on Get Ready to return to search
          await tools.press({ keys: ['Escape'], delay_ms: 80 });
          await tools.waitFor('search overlay returned', async () => (await tools.readScreen(false)).current_overlay === 'search', 5000);
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'recently-played',
        act: async () => {
          await tools.evalJs(`
            return (async () => {
              if (window.__simulateSongPlayed && window.__shell?.songs?.[0]) {
                await window.__simulateSongPlayed(window.__shell.songs[0]);
                if (window.__shell.songs[1]) {
                  await window.__simulateSongPlayed(window.__shell.songs[1]);
                }
              }
              const inp = document.querySelector('#search-input');
              if (inp) {
                inp.focus();
                const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                nativeInputValueSetter.call(inp, '');
                inp.dispatchEvent(new Event('input', { bubbles: true }));
              }
            })();
          `);
          await new Promise((r) => setTimeout(r, 800));
        },
      },
    ],
  },
  settings: {
    library_size: 1,
    references: '',
    steps: [
      { name: 'size-1920x1080', act: async () => { await tools.evalJs('window.__shell.openTab("settings")'); await size(1920, 1080)(); } },
      { name: 'size-1280x720', act: size(1280, 720) },
      { name: 'size-1728x1117', act: size(1728, 1117) },
      { name: 'size-2560x1080', act: size(2560, 1080) },
    ],
  },
  gallery: {
    library_size: 10,
    references: '',
    steps: [
      {
        name: 'gallery-components',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            if (window.__setShowGallery) {
              window.__setShowGallery(true);
            }
          `);
        },
      },
      {
        name: 'gallery-mouse',
        act: async () => {
          await tools.moveMouse({ x: 400, y: 400 });
        },
      },
      {
        name: 'gallery-icons',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-icon="gear"]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-searchfield',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-searchfield]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-songrow',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-songrow]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-keyboard',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-keyboard]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-keyboard-nav',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('.ah-osk');
            if (el) el.focus();
          `);
          await tools.press({ keys: ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowDown'], delay_ms: 100 });
        },
      },
      {
        name: 'gallery-keyboard-layer-switch',
        act: async () => {
          await tools.press({ keys: ['['], delay_ms: 100 });
        },
      },
    ],
  },
};

/** Runs in the page. Returns one line per problem it can measure. */
const MEASURE = `
  const fill = FILL_SELECTORS;
  const problems = [];
  const W = window.innerWidth, H = window.innerHeight;
  const shown = (el) => {
    const s = getComputedStyle(el), r = el.getBoundingClientRect();
    return s.display !== 'none' && s.visibility !== 'hidden' && Number(s.opacity) > 0 && r.width > 1 && r.height > 1;
  };
  const describe = (el) => {
    const name = el.getAttribute('aria-label') || (el.textContent || '').trim().slice(0, 30);
    const cls = typeof el.className === 'string' ? el.className.split(' ')[0] : el.tagName.toLowerCase();
    return name ? cls + ' "' + name + '"' : cls;
  };
  const isOuter = (el) => el === document.body || el === document.documentElement || el.classList.contains('ah-stage') || el.classList.contains('ah-stage-frame');
  const clipper = (el) => {
    for (let p = el.parentElement; p && !isOuter(p); p = p.parentElement) {
      const s = getComputedStyle(p);
      if (s.overflowX !== 'visible' || s.overflowY !== 'visible') return p;
    }
    return null;
  };
  const root = document.querySelector('.ah-stage') || document.body;
  const stage = root.getBoundingClientRect();
  const left = Math.max(0, stage.left), top = Math.max(0, stage.top), right = Math.min(W, stage.right), bottom = Math.min(H, stage.bottom);

  // Only the outermost element past the edge, and not things a scrolling area clips on purpose.
  for (const el of root.querySelectorAll('*')) {
    if (!shown(el) || clipper(el) || el.closest('svg')) continue;
    const r = el.getBoundingClientRect();
    const out = Math.round(Math.max(left - r.left, r.right - right, top - r.top, r.bottom - bottom));
    if (out <= 1) continue;
    const parent = el.parentElement.getBoundingClientRect();
    if (!isOuter(el.parentElement) && Math.max(left - parent.left, parent.right - right, top - parent.top, parent.bottom - bottom) > 1) continue;
    problems.push('Past the window edge by ' + out + ' px: ' + describe(el));
  }

  // The TV-safe margins, for anything that doesn't deliberately span the whole screen.
  const css = getComputedStyle(root);
  const scale = stage.width / (root.offsetWidth || stage.width);
  const margin = (name) => (parseFloat(css.getPropertyValue(name)) || 0) * scale;
  const sx = margin('--safe-x'), st = margin('--safe-top'), sb = margin('--safe-bottom');
  if (sx || st || sb) {
    const beyond = (r) => Math.round(Math.max(stage.left + sx - r.left, r.right - (stage.right - sx), stage.top + st - r.top, r.bottom - (stage.bottom - sb)) / scale);
    for (const el of root.querySelectorAll('*')) {
      // data-ring-bleed: room for the focus ring around content that itself stays inside the margins.
      if (!shown(el) || clipper(el) || el.closest('svg') || el.hasAttribute('data-ring-bleed')) continue;
      const r = el.getBoundingClientRect();
      if (r.width >= stage.width * 0.95 || fill.some((sel) => el.matches(sel))) continue;
      const out = beyond(r);
      if (out <= 1 || beyond(el.parentElement.getBoundingClientRect()) > 1 && el.parentElement.getBoundingClientRect().width < stage.width * 0.95) continue;
      problems.push('Outside the TV-safe area by ' + out + ' px at 1080p: ' + describe(el));
    }
  }

  for (const svg of root.querySelectorAll('svg')) {
    if (!shown(svg)) continue;
    const paths = [...svg.querySelectorAll('path')];
    if (paths.length && paths.every((p) => !/^\\s*[Mm]/.test(p.getAttribute('d') || ''))) {
      problems.push('Empty icon, invalid path "' + (paths[0].getAttribute('d') || '') + '": ' + describe(svg.parentElement).split(' ')[0]);
    }
  }

  for (const sel of fill) {
    const el = document.querySelector(sel);
    if (!el) { problems.push('Should cover the whole window, but is missing: ' + sel); continue; }
    const r = el.getBoundingClientRect();
    if (r.left > 1 || r.top > 1 || r.right < W - 1 || r.bottom < H - 1) {
      problems.push('Should cover the whole window ' + W + 'x' + H + ', but covers ' + Math.round(r.width) + 'x' + Math.round(r.height) + ': ' + sel);
    }
  }

  const focused = [...root.querySelectorAll('.ah-focused')].filter(shown);
  if (focused.length > 1) problems.push('More than one focus ring: ' + focused.map(describe).join(', '));
  for (const el of focused) {
    // The ring is an outline, often on a child, and bounding boxes leave outlines out.
    for (const ringEl of [el, ...el.querySelectorAll('*')]) {
      const s = getComputedStyle(ringEl);
      const width = s.outlineStyle === 'none' ? 0 : parseFloat(s.outlineWidth) || 0;
      if (!width || s.outlineColor === 'rgba(0, 0, 0, 0)') continue;
      const c = clipper(ringEl);
      if (!c) continue;
      const scale = root.getBoundingClientRect().width / (root.offsetWidth || 1);
      const out = (width + (parseFloat(s.outlineOffset) || 0)) * scale;
      const r = ringEl.getBoundingClientRect(), b = c.getBoundingClientRect();
      if (r.left - out < b.left - 1 || r.right + out > b.right + 1 || r.top - out < b.top - 1 || r.bottom + out > b.bottom + 1) {
        problems.push('Focus ring is cut off: ' + describe(el));
      }
    }
  }

  const clicks = [...root.querySelectorAll('.ah-glyph')].filter((g) => shown(g) && (g.textContent || '').trim() === 'Click');
  if (clicks.length) problems.push('Mouse hints show a "Click" badge instead of plain labels: ' + clicks.length + ' badges');
  return problems;
`;

/** Shows the final state of every transition, which a hidden window would otherwise never reach. */
const NO_MOTION = `
  if (!document.getElementById('capture-no-motion')) {
    const style = document.createElement('style');
    style.id = 'capture-no-motion';
    style.textContent = '*, *::before, *::after { transition: none !important; animation-duration: 0s !important; animation-delay: 0s !important; }';
    document.head.append(style);
  }
`;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const name = args.find((a) => !a.startsWith('--'));
  const screen = name ? screens[name] : undefined;
  if (!screen) {
    console.error(`Usage: pnpm capture <screen> [--visible] [--size <count>]\nScreens: ${Object.keys(screens).join(', ')}`);
    process.exit(2);
  }
  const sizeIdx = args.indexOf('--size');
  if (sizeIdx !== -1 && args[sizeIdx + 1]) {
    const customSize = parseInt(args[sizeIdx + 1], 10);
    if (!isNaN(customSize) && customSize > 0) {
      screen.library_size = customSize;
    }
  }
  process.chdir(repoRoot);

  const started = Date.now();
  const outDir = path.join(repoRoot, 'target/evidence', path.basename(repoRoot), `capture-${name}`);
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  const rows: string[] = [];
  const notes: string[] = [];
  const measured = new Map<string, string[]>();

  const shot = async (step: Step, index: number) => {
    await tools.evalJs(NO_MOTION);
    await sleep(SETTLE_MS);
    const file = path.join(outDir, `${String(index).padStart(2, '0')}-${step.name}.png`);
    const { saved_to } = await tools.screenshot(`${file}.full`);
    const full = fs.readFileSync(saved_to);
    fs.rmSync(saved_to);
    const reference = step.reference ? path.join(screen.references, 'screens', `${step.reference}.png`) : null;
    const hasReference = reference !== null && fs.existsSync(reference);
    fs.writeFileSync(file, hasReference ? stackPngs(fs.readFileSync(reference!), full, 1280) : shrinkPng(full, 1600));
    const { viewport, current_overlay } = await tools.readScreen(false);
    const overlay = current_overlay ? `, overlay ${current_overlay}` : '';
    const found = (await tools.evalJs(MEASURE.replace('FILL_SELECTORS', JSON.stringify(screen.mustFillWindow ?? [])))) as string[];
    for (const problem of found) measured.set(problem, [...(measured.get(problem) ?? []), path.basename(file)]);
    rows.push(`- \`${path.basename(file)}\`: ${step.name}, ${viewport.width}x${viewport.height}${overlay}${hasReference ? ', reference on top, the app below' : ''}`);
  };

  try {
    await tools.appStart({ ...withLibrarySize({ library_size: screen.library_size }), headless: !args.includes('--visible'), muted: true });

    await shot({ name: 'first-launch' }, 0);
    const songs = await tools.waitFor('library scan', async () => {
      const found = await tools.library(undefined, 1);
      return found.length > 0 ? found : false;
    }, 60000, 500);
    await sleep(SETTLE_MS);
    const { visible_text } = await tools.readScreen(true);
    if (!visible_text?.includes(songs[0].title)) {
      notes.push('The screen showed no songs after the scan finished, until it was reloaded. A real user would see this.');
      await tools.evalJs('location.reload()');
      await sleep(3000);
    }

    let index = 1;
    for (const step of screen.steps) {
      await step.act?.();
      await shot(step, index++);
    }

    const errors = tools.getLogs({ level: 'error', source: 'webview' }).lines;
    if (errors.length > 0) notes.push(`${errors.length} webview errors, first: ${errors[0].message.slice(0, 200)}`);
  } finally {
    await tools.appStop();
  }

  const problems = [...notes, ...[...measured].map(([problem, files]) => `${problem} (in ${files.length === 1 ? files[0] : `${files.length} shots, first ${files[0]}`})`)];
  const report = [
    `# Capture of ${name}`,
    '',
    '## Measured problems',
    'These were measured, so they are facts. An empty list only means none of these checks failed.',
    ...(problems.length ? problems.map((p) => `- ${p}`) : ['- None']),
    '',
    '## Images',
    ...rows,
    '',
  ].join('\n');
  fs.writeFileSync(path.join(outDir, 'report.md'), report);
  console.log(report);
  console.log(`Folder: ${outDir}`);
  console.log(`Took ${Math.round((Date.now() - started) / 1000)}s`);
  process.exit(0);
}

main().catch((err) => {
  console.error(`Capture failed: ${err?.message ?? err}`);
  process.exit(1);
});
