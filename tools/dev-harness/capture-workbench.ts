import { spawn, type ChildProcess } from 'node:child_process';
import * as fs from 'node:fs';
import * as net from 'node:net';
import * as path from 'node:path';
import { chromium } from 'playwright';
import { repoRoot } from './commands.ts';
import { measureScript } from './measure.ts';
import {
  INPUT_OPTIONS,
  MOTION_OPTIONS,
  WINDOW_OPTIONS,
  WINDOW_SIZES,
  MIC_MAX,
  SONG_COUNTS,
  type GlobalOptions,
} from '../../apps/desktop/src/workbench/globalOptions.ts';

/**
 * Shoots the pinned frames of the prototype workbench, headless, with no model involved:
 *
 *   pnpm capture --workbench [screen]
 *
 * Every pin of the screen in apps/desktop/src/workbench/pins/<screen>.json is opened in focus mode with
 * `?workbench=<screen>&pin=<id>&chrome=0`, so each shot shows only the frame. Each pin is shot at
 * 1920x1080 and 1280x720. Saves to target/evidence/<worktree>/workbench/<screen>/<pin>-<size>.png
 * with report.md listing the measured problems first. With no screen, every screen that has pins.
 *
 * The environment: --mics <0-12> sets the mic count, --songs <0|5|40|10000> the library, and --long turns on
 * the long titles and names. Each one overrides the pin's scenario in every frame.
 *
 * Starts its own Vite dev server on a free port, so a server running for another worktree is never
 * the one that answers, and stops it at the end.
 */

interface PinEntry {
  id: string;
  label: string;
  scenario: string;
  idea: string;
}

const SIZES = [
  { name: '1920x1080', width: 1920, height: 1080 },
  { name: '1280x720', width: 1280, height: 720 },
];
const APP_DIR = path.join(repoRoot, 'apps/desktop');
const PINS_DIR = path.join(APP_DIR, 'src/workbench/pins');
const SETTLE_MS = 1000;
const START_TIMEOUT_MS = 30000;
const PIN_TIMEOUT_MS = 20000;

/** Shows the final state of every transition, which a hidden window would otherwise never reach. */
const NO_MOTION = `
  if (!document.getElementById('capture-no-motion')) {
    const style = document.createElement('style');
    style.id = 'capture-no-motion';
    style.textContent = '*, *::before, *::after { transition: none !important; animation-duration: 0s !important; animation-delay: 0s !important; }';
    document.head.append(style);
  }
`;

function bad(message: string): number {
  console.error(message);
  return 2;
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Every screen's pins, from src/workbench/pins/<screen>.json. */
function readPins(): Record<string, PinEntry[]> {
  const out: Record<string, PinEntry[]> = {};
  if (!fs.existsSync(PINS_DIR)) return out;
  for (const file of fs.readdirSync(PINS_DIR).sort()) {
    if (!file.endsWith('.json')) continue;
    out[file.slice(0, -'.json'.length)] = JSON.parse(fs.readFileSync(path.join(PINS_DIR, file), 'utf8')) as PinEntry[];
  }
  return out;
}

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.on('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address() as net.AddressInfo;
      server.close(() => resolve(port));
    });
  });
}

async function startDevServer(): Promise<{ url: string; child: ChildProcess }> {
  const port = await freePort();
  const child = spawn(
    path.join(APP_DIR, 'node_modules/.bin/vite'),
    ['--port', String(port), '--strictPort', '--host', '127.0.0.1'],
    { cwd: APP_DIR, stdio: ['ignore', 'pipe', 'pipe'] }
  );
  let log = '';
  child.stdout?.on('data', (d) => (log += d));
  child.stderr?.on('data', (d) => (log += d));
  const url = `http://127.0.0.1:${port}`;
  const started = Date.now();
  while (Date.now() - started < START_TIMEOUT_MS) {
    if (child.exitCode !== null) break;
    try {
      const res = await fetch(`${url}/__workbench/pins`);
      if (res.ok) return { url, child };
    } catch {
      // Not listening yet.
    }
    await sleep(300);
  }
  child.kill();
  throw new Error(`The Vite dev server did not start on ${url}.\n${log.slice(-800)}`);
}

/** The value of `--name value`, or undefined. */
function flagValue(args: string[], name: string): string | undefined {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : undefined;
}

/** The screen named as a positional argument: not a flag, and not the value of one. */
function positional(args: string[]): string | undefined {
  const flags = ['input', 'motion', 'window', 'mics', 'songs'];
  return args.find((a, i) => !a.startsWith('--') && !(i > 0 && args[i - 1].startsWith('--') && flags.includes(args[i - 1].slice(2))));
}

export async function captureWorkbench(args: string[]): Promise<number> {
  const started = Date.now();
  const pins = readPins();
  const requested = positional(args);
  // Global options: the same as the workbench's View options, in the address.
  const globals: Partial<GlobalOptions> = {};
  const input = flagValue(args, 'input');
  const motion = flagValue(args, 'motion');
  const windowShape = flagValue(args, 'window');
  if (input !== undefined) {
    if (!INPUT_OPTIONS.some((o) => o.id === input)) return bad(`--input must be one of ${INPUT_OPTIONS.map((o) => o.id).join(', ')}`);
    globals.input = input as GlobalOptions['input'];
  }
  if (motion !== undefined) {
    if (!MOTION_OPTIONS.some((o) => o.id === motion)) return bad(`--motion must be one of ${MOTION_OPTIONS.map((o) => o.id).join(', ')}`);
    globals.motion = motion as GlobalOptions['motion'];
  }
  if (windowShape !== undefined) {
    if (!WINDOW_OPTIONS.some((o) => o.id === windowShape)) return bad(`--window must be one of ${WINDOW_OPTIONS.map((o) => o.id).join(', ')}`);
    globals.window = windowShape as GlobalOptions['window'];
  }
  // The environment: only what the flags set, so a pin keeps its own mics and songs otherwise.
  const env: string[] = [];
  const mics = flagValue(args, 'mics');
  if (mics !== undefined) {
    const n = Number(mics);
    if (!Number.isInteger(n) || n < 0 || n > MIC_MAX) return bad(`--mics must be a whole number from 0 to ${MIC_MAX}`);
    env.push(`e.mics=${n}`);
  }
  const songs = flagValue(args, 'songs');
  if (songs !== undefined) {
    const n = Number(songs);
    if (!(SONG_COUNTS as readonly number[]).includes(n)) return bad(`--songs must be one of ${SONG_COUNTS.join(', ')}`);
    env.push(`e.songs=${n}`);
  }
  if (args.includes('--long')) env.push('e.long=1');
  const globalQuery = [
    ...Object.entries(globals).map(([k, v]) => `&g.${k}=${encodeURIComponent(String(v))}`),
    ...env.map((p) => `&${p}`),
  ].join('');
  // A window shape gives one size, the window's own; otherwise the usual 16:9 and 720p pair.
  const sizes = windowShape ? [{ name: `${WINDOW_SIZES[windowShape as keyof typeof WINDOW_SIZES].width}x${WINDOW_SIZES[windowShape as keyof typeof WINDOW_SIZES].height}`, ...WINDOW_SIZES[windowShape as keyof typeof WINDOW_SIZES] }] : SIZES;
  const screens = requested ? [requested] : Object.keys(pins).filter((s) => (pins[s] ?? []).length > 0);
  if (screens.length === 0) {
    console.log('No pins in apps/desktop/src/workbench/pins/, so nothing to capture.');
    return 0;
  }
  for (const screen of screens) {
    if (!(pins[screen] ?? []).length) {
      console.error(`No pins for "${screen}" in apps/desktop/src/workbench/pins/${screen}.json.`);
      return 2;
    }
  }

  const worktree = path.basename(repoRoot);
  const server = await startDevServer();
  const browser = await chromium.launch({ headless: true });
  let exitCode = 0;
  try {
    for (const screen of screens) {
      exitCode = Math.max(exitCode, await captureScreen(browser, server.url, screen, pins[screen], worktree, globalQuery, sizes));
    }
  } finally {
    await browser.close();
    server.child.kill();
  }
  console.log(`Took ${Math.round((Date.now() - started) / 1000)}s`);
  return exitCode;
}

/** Writes apps/desktop/.workbench/thumbs/<screen>/<pin>.webp, 480 px wide, encoded by the browser. Gitignored. */
async function writeThumb(page: Awaited<ReturnType<Awaited<ReturnType<typeof chromium.launch>>['newPage']>>, png: string, screen: string, pinId: string) {
  const dataUrl = `data:image/png;base64,${fs.readFileSync(png).toString('base64')}`;
  const webp = (await page.evaluate(`(async () => {
    const img = new Image();
    img.src = ${JSON.stringify(dataUrl)};
    await img.decode();
    const w = 480;
    const h = Math.round((480 * img.naturalHeight) / img.naturalWidth);
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    canvas.getContext('2d').drawImage(img, 0, 0, w, h);
    return canvas.toDataURL('image/webp', 0.85);
  })()`)) as string;
  const dir = path.join(APP_DIR, '.workbench/thumbs', screen);
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, `${pinId}.webp`), Buffer.from(webp.split(',')[1], 'base64'));
}

async function captureScreen(
  browser: Awaited<ReturnType<typeof chromium.launch>>,
  base: string,
  screen: string,
  list: PinEntry[],
  worktree: string,
  globalQuery: string,
  sizes: { name: string; width: number; height: number }[]
): Promise<number> {
  const outDir = path.join(repoRoot, 'target/evidence', worktree, 'workbench', screen);
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  const problems = new Map<string, string[]>();
  const add = (problem: string, file?: string) => {
    problems.set(problem, [...(problems.get(problem) ?? []), ...(file ? [file] : [])]);
  };
  const rows: string[] = [];
  const context = await browser.newContext({ reducedMotion: 'reduce', viewport: sizes[0] });
  const page = await context.newPage();
  page.on('pageerror', (err) => add(`Page error: ${err.message.slice(0, 200)}`));
  let exitCode = 0;

  try {
    for (const pin of list) {
      const url = `${base}/?workbench=${encodeURIComponent(screen)}&pin=${encodeURIComponent(pin.id)}&chrome=0${globalQuery}`;
      for (const [index, size] of sizes.entries()) {
        await page.setViewportSize({ width: size.width, height: size.height });
        await page.goto(url, { waitUntil: 'domcontentloaded' });
        try {
          await page.waitForFunction(
            () => {
              const state = document.querySelector('[data-workbench]')?.getAttribute('data-pin-state');
              return state === 'found' || state === 'missing';
            },
            undefined,
            { timeout: PIN_TIMEOUT_MS }
          );
        } catch {
          add(`Pin "${pin.id}" did not open: pins could not be loaded from the dev server`);
          exitCode = 1;
          break;
        }
        const opened = await page.evaluate(() => {
          const root = document.querySelector('[data-workbench]');
          return { state: root?.getAttribute('data-pin-state'), warnings: root?.getAttribute('data-pin-warnings') ?? '' };
        });
        // Reported once per pin, under its first size. Each warning already names the pin.
        if (index === 0 && opened.warnings) for (const warning of opened.warnings.split('; ')) add(warning);
        if (opened.state === 'missing') {
          exitCode = 1;
          break;
        }

        await page.waitForFunction(() => !!document.querySelector('[data-workbench-frame]'), undefined, { timeout: PIN_TIMEOUT_MS });
        await page.evaluate(`(() => { ${NO_MOTION} })()`);
        await sleep(SETTLE_MS);
        const file = `${pin.id}-${size.name}.png`;
        await page.screenshot({ path: path.join(outDir, file) });
        // The canvas shows this still for a small frame: the first size, scaled to 480 px wide, as WebP.
        if (index === 0) await writeThumb(page, path.join(outDir, file), screen, pin.id);
        const found = (await page.evaluate(`(() => { ${measureScript()} })()`)) as string[];
        for (const problem of found) add(problem, file);
        rows.push(`- \`${file}\`: pin "${pin.label || pin.idea}" (${pin.scenario}, ${pin.idea}), ${size.name}`);
      }
    }
  } finally {
    await context.close();
  }

  const lines = [...problems].map(([problem, files]) => {
    if (files.length === 0) return `- ${problem}`;
    return `- ${problem} (in ${files.length === 1 ? files[0] : `${files.length} shots, first ${files[0]}`})`;
  });
  const report = [
    `# Workbench capture of ${screen}`,
    '',
    '## Measured problems',
    'These were measured, so they are facts. An empty list only means none of these checks failed.',
    ...(lines.length ? lines : ['- None']),
    '',
    '## Images',
    ...(rows.length ? rows : ['- None']),
    '',
  ].join('\n');
  fs.writeFileSync(path.join(outDir, 'report.md'), report);
  console.log(report);
  console.log(`Folder: ${outDir}`);
  return exitCode;
}
