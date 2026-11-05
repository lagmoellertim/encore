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
 *   pnpm capture <screen> [--headless]
 *
 * Saves to target/evidence/<worktree>/capture-<screen>/, with report.md listing what to look at.
 * A shot with a reference is stacked under it in one image. The window is visible by default,
 * because a hidden one doesn't run transitions, so colors and motion would be wrong.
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
    references: 'backlog/docs/screens/references/library',
    steps: [
      { name: 'relevance-focus-first', act: size(1920, 1080), reference: '01-relevance-focus-first' },
      { name: 'focus-moved', act: press('ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowDown'), reference: '02-focus-moved-color-follows' },
      { name: 'title-sort', act: press('s'), reference: '03-title-sort-with-side-labels' },
      { name: 'newest-first', act: press('s', 's'), reference: '04-newest-first-decades' },
      { name: 'top-line-focus', act: press('s', 's', 's', 'ArrowUp', 'ArrowUp', 'ArrowUp', 'ArrowUp'), reference: '05-top-line-focus' },
      { name: 'size-1280x720', act: async () => { await press('ArrowDown')(); await size(1280, 720)(); } },
      { name: 'size-1728x1117', act: size(1728, 1117) },
      { name: 'size-2560x1080', act: size(2560, 1080) },
      { name: 'scrolled-down', act: async () => { await size(1920, 1080)(); await press('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown')(); } },
      { name: 'mouse-hover', act: () => tools.moveMouse({ x: 500, y: 400 }) },
      { name: 'pad-input', act: () => tools.pressPad({ button: 'right' }) },
    ],
  },
};

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const name = args.find((a) => !a.startsWith('--'));
  const screen = name ? screens[name] : undefined;
  if (!screen) {
    console.error(`Usage: pnpm capture <screen> [--headless]\nScreens: ${Object.keys(screens).join(', ')}`);
    process.exit(2);
  }
  process.chdir(repoRoot);

  const started = Date.now();
  const outDir = path.join(repoRoot, 'target/evidence', path.basename(repoRoot), `capture-${name}`);
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  const rows: string[] = [];
  const notes: string[] = [];

  const shot = async (step: Step, index: number) => {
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
    rows.push(`- \`${path.basename(file)}\`: ${step.name}, ${viewport.width}x${viewport.height}${overlay}${hasReference ? ', reference on top, the app below' : ''}`);
  };

  try {
    await tools.appStart({ ...withLibrarySize({ library_size: screen.library_size }), headless: args.includes('--headless'), muted: true });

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

  const report = [`# Capture of ${name}`, '', ...(notes.length ? ['## Noticed by the script', ...notes.map((n) => `- ${n}`), ''] : []), '## Images', ...rows, ''].join('\n');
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
