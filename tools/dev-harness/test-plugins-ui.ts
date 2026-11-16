#!/usr/bin/env node

/**
 * Settings › Plugins in the real app (doc-32, bd-p3.11): with fake_plugins the echo plugin is listed with an On chip;
 * its page opens with the keyboard; a checkbox, a select and a multiselect are changed with the keys, saved at once,
 * and read back from the plugin host with plugins_options_get.
 */

import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as tools from './tools.ts';

const text = (sel: string) => `return [...document.querySelectorAll(${JSON.stringify(sel)})].map((e) => e.textContent.trim());`;

async function focusedTitle(): Promise<string> {
  return (await tools.evalJs(`return document.querySelector('[data-screen="settings"] .enck-row.is-focus .enck-row-title')?.textContent ?? '';`)) as string;
}

async function keys(...k: string[]) {
  await tools.press({ keys: k, delay_ms: 120 });
  await tools.settle(150);
}

async function main() {
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'aura-plugins-ui-'));
  try {
    console.log('[Plugins UI] 1. Starting the app with fake_plugins...');
    await tools.appStart({ headless: true, muted: true, data_dir: dataDir, fake_plugins: true });

    console.log('[Plugins UI] 2. Opening Settings › Plugins...');
    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings open', async () => (await tools.readScreen(false)).current_screen === 'settings');
    const nav = (await tools.evalJs(text('[data-screen="settings"] .enck-nav-item'))) as string[];
    const at = nav.indexOf('Plugins');
    if (at < 0 || nav[at + 1] !== 'About' || nav[at - 1] !== 'Library') {
      throw new Error(`Expected Plugins between Library and About, got ${JSON.stringify(nav)}`);
    }
    await tools.evalJs(`[...document.querySelectorAll('[data-screen="settings"] .enck-nav-item')].find((e) => e.textContent.trim() === 'Plugins').click();`);
    await tools.settle(200);
    await keys('Enter');

    const rows = (await tools.evalJs(`
      return [...document.querySelectorAll('[data-screen="settings"] .enck-row')].map((r) => ({
        title: r.querySelector('.enck-row-title')?.textContent ?? '',
        chip: r.querySelector('.enck-state-chip')?.textContent ?? '',
      }));
    `)) as { title: string; chip: string }[];
    const echo = rows.find((r) => r.title === 'Echo');
    if (!echo || echo.chip !== 'On') throw new Error(`Expected the Echo row with an On chip, got ${JSON.stringify(rows)}`);
    if (!rows.some((r) => r.title === 'Install plugin')) throw new Error('Expected the Install plugin row');
    console.log('  ✓ Echo listed with an On chip, and Install plugin');

    console.log('[Plugins UI] 3. Opening the echo page with Enter...');
    if ((await focusedTitle()) !== 'Echo') throw new Error(`Expected focus on Echo, got "${await focusedTitle()}"`);
    await keys('Enter');
    const head = (await tools.evalJs(`return document.querySelector('.enck-plugin-head h2')?.textContent ?? '';`)) as string;
    if (head !== 'Echo') throw new Error(`Expected the Echo page, got "${head}"`);
    console.log('  ✓ The page opened');

    console.log('[Plugins UI] 4. Changing a checkbox, a select and a multiselect...');
    // Rows: Turned on, Enabled, Greeting, Password, Format, Features, Remove plugin
    await keys('ArrowDown');
    if ((await focusedTitle()) !== 'Enabled') throw new Error(`Expected Enabled, got "${await focusedTitle()}"`);
    await keys('Enter'); // true -> false
    await keys('ArrowDown', 'ArrowDown', 'ArrowDown');
    if ((await focusedTitle()) !== 'Format') throw new Error(`Expected Format, got "${await focusedTitle()}"`);
    await keys('ArrowRight'); // JSON -> Plain Text
    await keys('ArrowDown');
    if ((await focusedTitle()) !== 'Features') throw new Error(`Expected Features, got "${await focusedTitle()}"`);
    await keys('ArrowRight', 'Enter'); // the Metrics chip on
    await tools.settle(400);

    const values = (await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('plugins_options_get', { id: 'echo' });`)) as Record<string, unknown>;
    const features = Array.isArray(values.features) ? [...(values.features as string[])].sort() : values.features;
    if (values.enabled !== false || values.format !== 'text' || JSON.stringify(features) !== JSON.stringify(['logging', 'metrics'])) {
      throw new Error(`Options not saved as changed: ${JSON.stringify(values)}`);
    }
    console.log(`  ✓ Saved at once: ${JSON.stringify({ enabled: values.enabled, format: values.format, features })}`);

    console.log('[Plugins UI] 5. Back returns to the list, on Echo...');
    await keys('Escape');
    if ((await focusedTitle()) !== 'Echo') throw new Error(`Expected focus back on Echo, got "${await focusedTitle()}"`);
    console.log('  ✓ Back on the Echo row');

    console.log('===> [Plugins UI] ALL CHECKS PASSED!');
  } finally {
    await tools.appStop().catch(() => {});
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
}

main().catch((e) => {
  console.error('[Plugins UI] FAILED:', e instanceof Error ? e.message : e);
  process.exit(1);
});
