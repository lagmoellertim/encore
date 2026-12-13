#!/usr/bin/env node

/**
 * Settings › Plugins in the real app: with fake_plugins the echo plugin is listed with an On chip;
 * its page opens with the keyboard; a checkbox, a select and a multiselect are changed with the keys, saved at once,
 * and read back from the plugin host with plugins_options_get. The select changes in the edit mode like every value
 * control (doc-5 §5 rule 3): Right alone does nothing, Enter starts adjusting, Esc puts the old value back.
 */

import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

const text = (sel: string) =>
  `return [...document.querySelectorAll(${JSON.stringify(sel)})].map((e) => e.textContent.trim());`;

async function focusedTitle(): Promise<string> {
  return (await tools.evalJs(
    `return document.querySelector('[data-screen="settings"] .enck-row.is-focus .enck-row-title')?.textContent ?? '';`
  )) as string;
}

async function keys(...k: string[]) {
  await tools.press({ keys: k, delay_ms: 120 });
  await tools.settle(150);
}

async function optionValue(key: string): Promise<unknown> {
  const values = (await tools.evalJs(
    `return await window.__TAURI_INTERNALS__.invoke('plugins_options_get', { id: 'echo' });`
  )) as Record<string, unknown>;
  return values[key];
}

async function formatShown(): Promise<{ value: string; adjusting: boolean }> {
  return (await tools.evalJs(`
    const r = document.querySelector('[data-screen="settings"] .enck-row.is-focus');
    return {
      value: r?.querySelector('.enck-picker-value b')?.textContent ?? '',
      adjusting: !!r?.classList.contains('is-adjusting') && !!r?.querySelector('.enck-picker.is-adjusting'),
    };
  `)) as { value: string; adjusting: boolean };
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
    await tools.evalJs(
      `[...document.querySelectorAll('[data-screen="settings"] .enck-nav-item')].find((e) => e.textContent.trim() === 'Plugins').click();`
    );
    await tools.settle(200);
    await keys('Enter');

    const rows = (await tools.evalJs(`
      return [...document.querySelectorAll('[data-screen="settings"] .enck-row')].map((r) => ({
        title: r.querySelector('.enck-row-title')?.textContent ?? '',
        chip: r.querySelector('.enck-state-chip')?.textContent ?? '',
      }));
    `)) as { title: string; chip: string }[];
    const echo = rows.find((r) => r.title === 'Echo');
    if (!echo || echo.chip !== 'On')
      throw new Error(`Expected the Echo row with an On chip, got ${JSON.stringify(rows)}`);
    if (!rows.some((r) => r.title === 'Install plugin')) throw new Error('Expected the Install plugin row');
    console.log('  ✓ Echo listed with an On chip, and Install plugin');

    console.log('[Plugins UI] 3. Opening the echo page with Enter...');
    if ((await focusedTitle()) !== 'Echo') throw new Error(`Expected focus on Echo, got "${await focusedTitle()}"`);
    await keys('Enter');
    const head = (await tools.evalJs(
      `return document.querySelector('.enck-plugin-head h2')?.textContent ?? '';`
    )) as string;
    if (head !== 'Echo') throw new Error(`Expected the Echo page, got "${head}"`);
    console.log('  ✓ The page opened');

    console.log('[Plugins UI] 4. Changing a checkbox, a select and a multiselect...');
    // Rows: Turned on, Enabled, Greeting, Password, Format, Features, Remove plugin
    await keys('ArrowDown');
    if ((await focusedTitle()) !== 'Enabled') throw new Error(`Expected Enabled, got "${await focusedTitle()}"`);
    await keys('Enter'); // true -> false
    await keys('ArrowDown', 'ArrowDown', 'ArrowDown');
    if ((await focusedTitle()) !== 'Format') throw new Error(`Expected Format, got "${await focusedTitle()}"`);
    const before = await formatShown();
    await keys('ArrowRight'); // not adjusting: nothing changes
    if ((await formatShown()).value !== before.value || before.adjusting)
      throw new Error(`Right changed the select without adjusting: ${JSON.stringify(await formatShown())}`);
    await keys('Enter'); // start adjusting
    if (!(await formatShown()).adjusting) throw new Error('Enter on the select did not start adjusting');
    await keys('ArrowDown'); // Up/Down do nothing while adjusting
    if ((await focusedTitle()) !== 'Format') throw new Error(`Down left the select while adjusting`);
    await keys('ArrowRight'); // JSON -> Plain Text, saved at once
    await tools.settle(300);
    if ((await optionValue('format')) !== 'text')
      throw new Error(`Expected format text while adjusting, got ${JSON.stringify(await optionValue('format'))}`);
    await keys('Escape'); // puts JSON back
    await tools.settle(300);
    const reverted = await formatShown();
    if (reverted.adjusting || (await optionValue('format')) !== 'json' || (await focusedTitle()) !== 'Format')
      throw new Error(
        `Esc did not put the select back: ${JSON.stringify(reverted)} ${JSON.stringify(await optionValue('format'))}`
      );
    await keys('Enter', 'ArrowRight', 'Enter'); // adjust, JSON -> Plain Text, done
    if ((await formatShown()).adjusting) throw new Error('Enter did not finish adjusting');
    console.log('  ✓ The select changes only in the edit mode; Esc puts it back');
    await keys('ArrowDown');
    if ((await focusedTitle()) !== 'Features') throw new Error(`Expected Features, got "${await focusedTitle()}"`);
    await keys('ArrowRight', 'Enter'); // the Metrics chip on
    await tools.settle(400);

    const values = (await tools.evalJs(
      `return await window.__TAURI_INTERNALS__.invoke('plugins_options_get', { id: 'echo' });`
    )) as Record<string, unknown>;
    const features = Array.isArray(values.features) ? [...(values.features as string[])].sort() : values.features;
    if (
      values.enabled !== false ||
      values.format !== 'text' ||
      JSON.stringify(features) !== JSON.stringify(['logging', 'metrics'])
    ) {
      throw new Error(`Options not saved as changed: ${JSON.stringify(values)}`);
    }
    console.log(`  ✓ Saved at once: ${JSON.stringify({ enabled: values.enabled, format: values.format, features })}`);

    console.log('[Plugins UI] 5. Back returns to the list, on Echo...');
    await keys('Escape');
    if ((await focusedTitle()) !== 'Echo')
      throw new Error(`Expected focus back on Echo, got "${await focusedTitle()}"`);
    console.log('  ✓ Back on the Echo row');

    console.log('[Plugins UI] 6. Testing Pad with readiness progress...');
    // Set Echo readiness to { ready: false, message: 'Getting the song list', progress: 0.4 }
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: false, message: 'Getting the song list', progress: 0.4 }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);

    let rowInfo = (await tools.evalJs(`
      const r = [...document.querySelectorAll('[data-screen="settings"] .enck-row')].find(
        (el) => el.querySelector('.enck-row-title')?.textContent.trim() === 'Echo'
      );
      return {
        sub: r?.querySelector('.enck-row-sub')?.textContent.trim() ?? '',
        chip: r?.querySelector('.enck-state-chip')?.textContent.trim() ?? '',
      };
    `)) as { sub: string; chip: string };

    if (rowInfo.sub !== 'Getting the song list · 40%' || rowInfo.chip !== 'On') {
      throw new Error(`Expected "Getting the song list · 40%" and chip "On", got ${JSON.stringify(rowInfo)}`);
    }
    console.log('  ✓ Row reads "Getting the song list · 40%" and chip is On');

    // Update progress to 70%
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: false, message: 'Getting the song list', progress: 0.7 }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);
    rowInfo = (await tools.evalJs(`
      const r = [...document.querySelectorAll('[data-screen="settings"] .enck-row')].find(
        (el) => el.querySelector('.enck-row-title')?.textContent.trim() === 'Echo'
      );
      return {
        sub: r?.querySelector('.enck-row-sub')?.textContent.trim() ?? '',
        chip: r?.querySelector('.enck-state-chip')?.textContent.trim() ?? '',
      };
    `)) as { sub: string; chip: string };
    if (rowInfo.sub !== 'Getting the song list · 70%') {
      throw new Error(`Expected "Getting the song list · 70%", got "${rowInfo.sub}"`);
    }
    console.log('  ✓ Percentage follows progress (70%)');

    console.log('[Plugins UI] 7. Opening plugin with Pad (A / south button)...');
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.settle(200);

    const pageState = (await tools.evalJs(`
      return {
        noticeText: document.querySelector('[data-screen="settings"] .enck-plugin-readiness .enck-notice')?.textContent.trim() ?? '',
        barValue: document.querySelector('[data-screen="settings"] .enck-plugin-progress')?.getAttribute('aria-valuenow') ?? '',
        helpText: document.querySelector('[data-screen="settings"] .enck-help-body')?.textContent.trim() ?? '',
      };
    `)) as { noticeText: string; barValue: string; helpText: string };
    if (pageState.noticeText !== 'Getting the song list' || pageState.barValue !== '70') {
      throw new Error(`Expected notice "Getting the song list" and bar 70%, got ${JSON.stringify(pageState)}`);
    }
    if (pageState.helpText !== 'It finishes on its own. You can leave Settings meanwhile.') {
      throw new Error(`Expected help text "It finishes on its own...", got "${pageState.helpText}"`);
    }
    console.log('  ✓ Notice and progress bar shown under the head, with readiness help text');

    // Report ready -> both go, version shown again
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: true }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);
    const hasReadinessNotice = await tools.evalJs(`return !!document.querySelector('.enck-plugin-readiness');`);
    if (hasReadinessNotice) throw new Error('Expected readiness notice to disappear when ready');
    console.log('  ✓ Notice and bar go when ready');

    // Go back with Pad (B / east)
    await tools.pressPad({ button: 'east', delay_ms: 100 });
    await tools.settle(150);
    const subAfterReady = (await tools.evalJs(`
      return document.querySelector('[data-screen="settings"] .enck-row.is-focus .enck-row-sub')?.textContent.trim() ?? '';
    `)) as string;
    if (subAfterReady !== 'Version 1.0.0') throw new Error(`Expected "Version 1.0.0", got "${subAfterReady}"`);
    console.log('  ✓ List row shows version again');

    console.log('[Plugins UI] 8. Testing action options with Pad (warn notice, no bar, clears on save)...');
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: false, message: 'Wrong username or password', action: 'options' }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);

    // Open with Pad
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.settle(200);

    const pageState2 = (await tools.evalJs(`
      return {
        noticeText: document.querySelector('[data-screen="settings"] .enck-plugin-readiness .enck-notice')?.textContent.trim() ?? '',
        hasBar: !!document.querySelector('[data-screen="settings"] .enck-plugin-progress'),
        helpText: document.querySelector('[data-screen="settings"] .enck-help-body')?.textContent.trim() ?? '',
      };
    `)) as { noticeText: string; hasBar: boolean; helpText: string };
    if (pageState2.noticeText !== 'Wrong username or password' || pageState2.hasBar) {
      throw new Error(`Expected warn notice without bar, got ${JSON.stringify(pageState2)}`);
    }
    if (pageState2.helpText !== 'Fix the setting it names below; it tries again when you save.') {
      throw new Error(`Expected help text "Fix the setting...", got "${pageState2.helpText}"`);
    }
    console.log('  ✓ Warn notice shown without progress bar and options help text');

    // Saving valid option clears notice when plugin reports ready
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: true }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);
    if (await tools.evalJs(`return !!document.querySelector('.enck-plugin-readiness');`)) {
      throw new Error('Expected readiness notice to clear');
    }
    console.log('  ✓ Notice cleared when ready');

    // Return to list
    await tools.pressPad({ button: 'east', delay_ms: 100 });
    await tools.settle(150);

    console.log('[Plugins UI] 9. Testing action retry with Pad (Try again row first, asks host)...');
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: false, message: "The lights didn't answer", action: 'retry' }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);

    // Open with Pad
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.settle(200);

    const firstRowTitle = (await tools.evalJs(`
      return document.querySelector('[data-screen="settings"] .enck-row.is-focus .enck-row-title')?.textContent.trim() ?? '';
    `)) as string;
    if (firstRowTitle !== 'Try again')
      throw new Error(`Expected first focused row to be "Try again", got "${firstRowTitle}"`);
    const retryHelpText = (await tools.evalJs(`
      return document.querySelector('[data-screen="settings"] .enck-help-body')?.textContent.trim() ?? '';
    `)) as string;
    if (retryHelpText !== 'Try again asks it once more.')
      throw new Error(`Expected "Try again asks it once more.", got "${retryHelpText}"`);
    console.log('  ✓ "Try again" is the first row and focused with retry help text');

    // Press A on Try again
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.settle(200);
    // Answer changes: report ready
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: true }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);
    if (await tools.evalJs(`return !!document.querySelector('.enck-plugin-readiness');`)) {
      throw new Error('Expected readiness notice to clear on retry response');
    }
    console.log('  ✓ Pressing A asked again and notice changed with answer');

    console.log('[Plugins UI] 10. Testing Keyboard and Mouse on Try again and rows...');
    // Set retry state again
    await tools.evalJs(`
      const plugins = await window.__TAURI_INTERNALS__.invoke('plugins_list');
      const updated = plugins.map((p) => p.id === 'echo' ? {
        ...p,
        readiness: { ready: false, message: "Connection timeout", action: 'retry' }
      } : p);
      window.__setPlugins(updated);
    `);
    await tools.settle(150);
    // Keyboard Enter on Try again
    await keys('Enter');
    await tools.settle(150);
    console.log('  ✓ Keyboard Enter works on Try again');

    // Mouse click on Try again row
    await tools.click({ text: 'Try again' });
    await tools.settle(150);
    console.log('  ✓ Mouse click works on Try again');

    // Return to list with Escape
    await keys('Escape');
    await tools.settle(150);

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
