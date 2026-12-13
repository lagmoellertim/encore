#!/usr/bin/env node

/**
 * Settings › About in the real app:
 * - the rows: Version (the bare version), What's new, then Credits and Licences after a gap;
 * - What's new opens with Enter on the current version's notes and closes with Escape;
 * - Credits lists who made Encore, the typefaces and UltraStar;
 * - Licences lists the licences, Down picks the next one, and its text is shown;
 * - after an update (the last run's version set older in the store), a toast says so, and a click on it opens
 *   What's new, its heading naming the version it was updated from.
 */

import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import * as tools from '../tools/dev-harness/tools.ts';

const S = '[data-screen="settings"]';

async function keys(...k: string[]) {
  await tools.press({ keys: k, delay_ms: 120 });
  await tools.settle(200);
}

const rowTitles = async () =>
  (await tools.evalJs(
    `return [...document.querySelectorAll('${S} .enck-row')].map((r) => r.querySelector('.enck-row-title')?.textContent.trim() ?? '');`
  )) as string[];

const focusedRow = async () =>
  (await tools.evalJs(
    `return document.querySelector('${S} .enck-row.is-focus .enck-row-title')?.textContent.trim() ?? '';`
  )) as string;

const card = async () =>
  (await tools.evalJs(`
    const c = document.querySelector('.enck-about .abt-card');
    return c ? {
      overline: c.querySelector('.abt-card-overline')?.textContent.trim() ?? '',
      title: c.querySelector('.abt-version')?.textContent.trim() ?? '',
      text: c.textContent,
    } : null;
  `)) as { overline: string; title: string; text: string } | null;

async function openAbout() {
  await tools.evalJs('window.__shell.openTab("settings");');
  await tools.waitFor('settings open', async () => (await tools.readScreen(false)).current_screen === 'settings');
  await tools.evalJs(
    `[...document.querySelectorAll('${S} .enck-nav-item')].find((e) => e.textContent.trim() === 'About').click();`
  );
  await tools.settle(200);
}

/** Moves the row focus to `title` with Down, from the section's first row. */
async function focus(title: string) {
  for (let i = 0; i < 6 && (await focusedRow()) !== title; i++) await keys('ArrowDown');
  const at = await focusedRow();
  if (at !== title) throw new Error(`Expected the focus on ${title}, got "${at}"`);
}

function findDb(dir: string): string {
  for (const f of fs.readdirSync(dir, { recursive: true }) as string[]) {
    const p = path.join(dir, f);
    if (/\.(db|sqlite)$/.test(f) && fs.statSync(p).isFile()) {
      const db = new DatabaseSync(p);
      try {
        db.prepare("SELECT 1 FROM settings WHERE key = 'last_run_version'").get();
        return p;
      } catch {
        // Not the store.
      } finally {
        db.close();
      }
    }
  }
  throw new Error(`No store with last_run_version in ${dir}`);
}

async function main() {
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'encore-about-ui-'));
  try {
    console.log('[About UI] 1. Starting the app...');
    await tools.appStart({ headless: true, muted: true, data_dir: dataDir });
    const toasts = (await tools.evalJs(
      `return [...document.querySelectorAll('.enck-toast')].map((t) => t.textContent);`
    )) as string[];
    if (toasts.some((t) => t.includes('Encore is updated'))) throw new Error('Updated toast on a first run');
    console.log('  ✓ No "updated" toast on the first run');

    console.log('[About UI] 2. The About rows...');
    await openAbout();
    const titles = await rowTitles();
    const version = (await tools.evalJs(
      `return [...document.querySelectorAll('${S} .enck-row')].find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Version')?.querySelector('.enck-row-sub, .enck-row-detail')?.textContent.trim() ?? '';`
    )) as string;
    for (const t of ['Version', "What's new", 'Credits', 'Licences']) {
      if (!titles.includes(t)) throw new Error(`Expected the ${t} row, got ${JSON.stringify(titles)}`);
    }
    if (!/^\d+\.\d+\.\d+/.test(version))
      throw new Error(`Expected a bare version on the Version row, got "${version}"`);
    const gap = (await tools.evalJs(`return !!document.querySelector('${S} .enck-about-gap');`)) as boolean;
    if (!gap) throw new Error('Expected the gap between the two groups');
    console.log(`  ✓ Version ${version}, What's new, then Credits and Licences after the gap`);

    console.log("[About UI] 3. What's new...");
    await keys('Enter');
    await focus("What's new");
    await keys('Enter');
    let c = await card();
    if (!c || c.title !== `Encore ${version}`)
      throw new Error(`Expected What's new on ${version}, got ${JSON.stringify(c?.title)}`);
    await keys('Escape');
    if (await card()) throw new Error("Escape left What's new open");
    if ((await focusedRow()) !== "What's new") throw new Error("Expected the focus back on What's new");
    console.log(`  ✓ Opens on Encore ${version}, Escape closes it and the focus stays on its row`);

    console.log('[About UI] 4. Credits...');
    await focus('Credits');
    await keys('Enter');
    c = await card();
    for (const t of ['Made by', 'Typefaces', 'Bricolage Grotesque', 'UltraStar']) {
      if (!c?.text.includes(t)) throw new Error(`Expected "${t}" in Credits`);
    }
    await keys('Enter');
    if (await card()) throw new Error('Enter did not close Credits');
    console.log('  ✓ Made by, typefaces and UltraStar; Enter closes it');

    console.log('[About UI] 5. Licences...');
    await focus('Licences');
    await keys('Enter');
    await tools.waitFor(
      'licences read',
      async () => ((await tools.evalJs(`return document.querySelectorAll('.abt-lic-row').length;`)) as number) > 3
    );
    const first = (await tools.evalJs(
      `return document.querySelector('.abt-licence-name')?.firstChild?.textContent ?? '';`
    )) as string;
    await keys('ArrowDown');
    const second = (await tools.evalJs(
      `return document.querySelector('.abt-licence-name')?.firstChild?.textContent ?? '';`
    )) as string;
    const textLen = (await tools.evalJs(
      `return document.querySelector('.abt-licence-text')?.textContent.length ?? 0;`
    )) as number;
    if (!first || first === second) throw new Error(`Down did not pick the next licence (${first} → ${second})`);
    if (textLen < 200) throw new Error(`Expected the licence text, got ${textLen} characters`);
    await keys('Escape');
    if (await card()) throw new Error('Escape left Licences open');
    console.log(`  ✓ ${first} → ${second} with Down, its text shown (${textLen} characters), Escape closes it`);

    console.log('[About UI] 6. After an update...');
    await tools.appStop();
    const db = new DatabaseSync(findDb(dataDir));
    db.prepare("UPDATE settings SET value = ? WHERE key = 'last_run_version'").run(JSON.stringify('0.0.1'));
    db.close();
    await tools.appStart({ headless: true, muted: true, data_dir: dataDir, rebuild: false });
    await tools.waitFor('updated toast', async () =>
      (
        (await tools.evalJs(
          `return [...document.querySelectorAll('.enck-toast')].map((t) => t.textContent);`
        )) as string[]
      ).some((t) => t.includes(`Encore is updated to ${version}`))
    );
    await tools.click({ selector: '.enck-toast' });
    await tools.waitFor("What's new from the toast", async () => (await card()) !== null);
    c = await card();
    if (c?.overline !== 'Updated from 0.0.1' || c.title !== `Encore ${version}`) {
      throw new Error(
        `Expected "Updated from 0.0.1" on Encore ${version}, got ${JSON.stringify(c && { o: c.overline, t: c.title })}`
      );
    }
    await keys('Escape');
    if (await card()) throw new Error("Escape left What's new open");
    console.log(`  ✓ "Encore is updated to ${version}" toast; a click opens What's new, "Updated from 0.0.1"`);

    console.log('===> [About UI] ALL CHECKS PASSED!');
  } finally {
    await tools.appStop().catch(() => {});
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
}

main().catch((e) => {
  console.error('[About UI] FAILED:', e instanceof Error ? e.message : e);
  process.exit(1);
});
