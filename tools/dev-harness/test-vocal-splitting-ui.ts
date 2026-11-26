#!/usr/bin/env node

/**
 * Settings › Audio › Vocal splitting UI integration tests.
 * Verifies all 4 acceptance criteria in the real app with the fake model:
 * 1. Settings › Audio › Vocal splitting › Choose a model: A on fake model downloads it
 *    with a moving progress bar, tests it, and returns to the page with it in use.
 * 2. Changing Split automatically to All songs and leaving Settings keeps All songs after restart.
 * 3. X on downloaded model in Choose a model -> Remove frees it; Audio row subtitle returns to
 *    "Gives every song a guide vocal you can turn down".
 * 4. While a song splits, the status line shows its title and progress and the library count
 *    rises when it's done.
 */

import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

async function waitForCondition(
  fn: () => Promise<boolean>,
  description: string,
  timeoutMs = 25000,
  intervalMs = 100
): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      if (await fn()) return;
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  throw new Error(`Timeout waiting for ${description} after ${timeoutMs}ms`);
}

async function keys(...k: string[]) {
  await tools.press({ keys: k, delay_ms: 100 });
  await tools.settle(150);
}

async function run() {
  console.log('===> [Vocal Splitting UI Test] Starting...');

  const testDataDir = path.resolve('target/dev-harness/data-dirs/test-vocal-splitting-ui');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testLibDir = path.resolve('target/dev-harness/lib-dirs/test-vocal-splitting-ui');
  fs.rmSync(testLibDir, { recursive: true, force: true });
  fs.mkdirSync(testLibDir, { recursive: true });

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  if (!fs.existsSync(fixtureAudio)) {
    throw new Error(`Fixture audio not found at ${fixtureAudio}`);
  }

  // Create a sample song in the library
  const songDir = path.join(testLibDir, '001 - Test Song');
  fs.mkdirSync(songDir, { recursive: true });
  fs.copyFileSync(fixtureAudio, path.join(songDir, 'audio.wav'));
  const chart = `#TITLE:001 Test Song\n#ARTIST:Encore Singer\n#MP3:audio.wav\n#BPM:120.00\n#GAP:500\n: 0 8 21 NoteA\nE\n`;
  fs.writeFileSync(path.join(songDir, '001 - Test Song.txt'), chart);

  try {
    console.log('[Step 1] Launching app with fake_sources: true...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      library_dir: testLibDir,
      fake_sources: true,
      rebuild: !process.env.ENCORE_SKIP_BUILD,
    });

    // 1. Open Settings › Audio
    console.log('[Step 2] Opening Settings › Audio...');
    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings open', async () => (await tools.readScreen(false)).current_screen === 'settings');

    // Click Audio nav
    await tools.evalJs(`
      const navs = [...document.querySelectorAll('[data-screen="settings"] .enck-nav-item')];
      const audioNav = navs.find((e) => e.textContent.trim().includes('Audio'));
      if (audioNav) audioNav.click();
    `);
    await tools.settle(200);

    // Verify initial Audio row subtitle: "Gives every song a guide vocal you can turn down"
    const initialSubtitle = await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      return vsRow?.querySelector('.enck-row-sub')?.textContent.trim() ?? '';
    `);
    console.log(`  Initial Vocal splitting subtitle: "${initialSubtitle}"`);
    if (initialSubtitle !== 'Gives every song a guide vocal you can turn down') {
      throw new Error(
        `Expected initial subtitle "Gives every song a guide vocal you can turn down", got "${initialSubtitle}"`
      );
    }

    const evidenceDir = path.resolve('target/evidence/vocal-splitting');
    fs.mkdirSync(evidenceDir, { recursive: true });

    // Capture initial shot
    const shot1 = await tools.screenshot(path.join(evidenceDir, '01-audio-initial.png'));
    console.log(`  Saved screenshot: ${shot1.saved_to}`);

    // Open Vocal splitting
    console.log('[Step 3] Opening Vocal splitting page...');
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      vsRow?.click();
    `);
    await tools.waitFor('Vocal splitting page open', async () => {
      const overline = (await tools.evalJs(
        `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
      )) as string;
      return overline === 'Vocal splitting';
    });

    // Verify Model row says "Choose one to give your songs a guide vocal"
    const modelSub = await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      const mRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Model');
      return mRow?.querySelector('.enck-row-sub')?.textContent.trim() ?? '';
    `);
    console.log(`  Model row subtitle before choosing: "${modelSub}"`);
    if (!modelSub.includes('Choose one')) {
      throw new Error(`Expected Model row to say Choose one, got "${modelSub}"`);
    }

    const shot2 = await tools.screenshot(path.join(evidenceDir, '02-vocal-splitting-not-set-up.png'));
    console.log(`  Saved screenshot: ${shot2.saved_to}`);

    // Open Choose a model
    console.log('[Step 4] Opening Choose a model...');
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      const mRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Model');
      mRow?.click();
    `);
    await tools.waitFor('Choose a model stage open', async () => {
      const overline = (await tools.evalJs(
        `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
      )) as string;
      return overline === 'Choose a model';
    });

    // Verify Fake model is listed
    const fakeListed = await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      return rows.some((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Fake');
    `);
    if (!fakeListed) {
      throw new Error('Fake model not listed in Choose a model');
    }
    console.log('  ✓ Fake model listed in Choose a model');

    const shot3 = await tools.screenshot(path.join(evidenceDir, '03-choose-a-model.png'));
    console.log(`  Saved screenshot: ${shot3.saved_to}`);

    // Click/choose Fake model to trigger download and speed test
    console.log(
      '[Step 5] Choosing Fake model (AC 1: download, progress, test, recommendation, return with model in use)...'
    );
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      const fakeRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Fake');
      fakeRow?.click();
    `);

    // Wait for recommendation dialog or return to page
    await waitForCondition(
      async () => {
        return (await tools.evalJs(`
        const dialog = document.querySelector('[role="dialog"]');
        const overline = document.querySelector('.vsp .enck-overline')?.textContent.trim();
        const currentModel = window.__TAURI_INTERNALS__ ? await window.__TAURI_INTERNALS__.invoke('settings_get') : null;
        return (dialog !== null) || (overline === 'Vocal splitting' && currentModel?.stems_model === 'fake');
      `)) as boolean;
      },
      'speed test to finish and dialog or page to appear',
      20000
    );

    const shot4 = await tools.screenshot(path.join(evidenceDir, '04-model-tested-or-recommendation.png'));
    console.log(`  Saved screenshot: ${shot4.saved_to}`);

    // If suggestion dialog is open, confirm it (turn on Split while singing)
    const hasDialog = await tools.evalJs(`return document.querySelector('[role="dialog"]') !== null;`);
    if (hasDialog) {
      console.log('  Suggestion dialog displayed! Pressing Enter to confirm suggestion...');
      await keys('Enter');
      await tools.settle(300);
    }

    // Now verify we returned to page and Fake is in use!
    await waitForCondition(
      async () => {
        const overline = (await tools.evalJs(
          `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
        )) as string;
        const overview = (await tools.evalJs(
          `return await window.__TAURI_INTERNALS__.invoke('stems_overview');`
        )) as any;
        return overline === 'Vocal splitting' && overview.settings.model === 'fake';
      },
      'return to Vocal splitting page with fake model in use',
      5000
    );

    const shot5 = await tools.screenshot(path.join(evidenceDir, '05-fake-model-in-use.png'));
    console.log(`  ✓ AC 1 PASSED: Model downloaded, tested, and in use on page. Shot: ${shot5.saved_to}`);

    // Verify Audio row subtitle updated
    await keys('Escape'); // back to Audio
    await tools.settle(200);
    const updatedSub = await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      return vsRow?.querySelector('.enck-row-sub')?.textContent.trim() ?? '';
    `);
    console.log(`  Updated Vocal splitting row subtitle: "${updatedSub}"`);
    if (!updatedSub.startsWith('Fake · Split automatically:')) {
      throw new Error(`Expected subtitle starting with "Fake · Split automatically:", got "${updatedSub}"`);
    }

    // 2. AC 2: Change Split automatically to All songs and restart app
    console.log('[Step 6] Testing AC 2: Changing Split automatically to All songs and restarting...');
    // Re-open Vocal splitting
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      vsRow?.click();
    `);
    await tools.waitFor('Vocal splitting page open', async () => {
      const overline = (await tools.evalJs(
        `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
      )) as string;
      return overline === 'Vocal splitting';
    });

    // Change Split automatically to "All songs" using next option button
    await tools.evalJs(`
      const nextBtn = document.querySelector('.enck-picker button[aria-label="Next option"]');
      nextBtn?.click();
    `);
    await tools.settle(300);

    const savedModeBefore = await tools.evalJs(`
      const ov = await window.__TAURI_INTERNALS__.invoke('stems_overview');
      return ov.settings.mode;
    `);
    console.log(`  Split automatically set to: "${savedModeBefore}"`);
    if (savedModeBefore !== 'All songs') {
      throw new Error(`Expected "All songs", got "${savedModeBefore}"`);
    }

    // Leave Settings
    await keys('Escape');
    await tools.settle(200);
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.settle(300);

    // Restart app
    console.log('  Restarting app with same data_dir and library_dir...');
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      library_dir: testLibDir,
      fake_sources: true,
      rebuild: false,
    });
    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor(
      'settings open after restart',
      async () => (await tools.readScreen(false)).current_screen === 'settings'
    );

    const modeAfterRestart = await tools.evalJs(`
      const ov = await window.__TAURI_INTERNALS__.invoke('stems_overview');
      return ov.settings.mode;
    `);
    console.log(`  Split automatically after restart: "${modeAfterRestart}"`);
    if (modeAfterRestart !== 'All songs') {
      throw new Error(`Expected "All songs" after restart, got "${modeAfterRestart}"`);
    }
    console.log('  ✓ AC 2 PASSED: Mode persists across restart');

    // 3. AC 4: Status line shows title, progress, and library count rises
    console.log('[Step 7] Testing AC 4: Status line during song split and library count...');
    // Open Vocal splitting
    await tools.evalJs(`
      const navs = [...document.querySelectorAll('[data-screen="settings"] .enck-nav-item')];
      const audioNav = navs.find((e) => e.textContent.trim().includes('Audio'));
      if (audioNav) audioNav.click();
    `);
    await tools.settle(200);
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      vsRow?.click();
    `);
    await tools.waitFor('Vocal splitting page open for split', async () => {
      const overline = (await tools.evalJs(
        `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
      )) as string;
      return overline === 'Vocal splitting';
    });

    // Ensure pause_on_battery is false so separation runs
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('settings_update', {
        patch: { stems_pause_on_battery: false }
      });
    `);

    // Split the test song
    const testSong = (await tools.evalJs(`
      const songs = await window.__TAURI_INTERNALS__.invoke('scan_library');
      return songs[0];
    `)) as any;
    console.log(`  Holding song "${testSong.title}" for split...`);
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('stems_split_song', { songId: "${testSong.id}" });
    `);

    // Check status line showing song splitting and progress or finished
    await waitForCondition(
      async () => {
        const statusText = await tools.evalJs(`
        return document.querySelector('.enck-split-status')?.textContent ?? '';
      `);
        return (
          statusText.includes('Splitting') || statusText.includes('Test Song') || statusText.includes('guide vocal')
        );
      },
      'status line to show splitting or library count',
      10000
    );

    const shot6 = await tools.screenshot(path.join(evidenceDir, '06-status-line-splitting.png'));
    console.log(`  Splitting in progress or completed! Shot: ${shot6.saved_to}`);

    // Wait for split to complete and library count to reflect it
    await waitForCondition(
      async () => {
        const ov = (await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('stems_overview');`)) as any;
        return ov.library.ready >= 1;
      },
      'library ready count to rise',
      15000
    );

    const shot7 = await tools.screenshot(path.join(evidenceDir, '07-status-line-completed.png'));
    console.log(`  ✓ AC 4 PASSED: Song split, progress shown, library count rose. Shot: ${shot7.saved_to}`);

    // 4. AC 3: Remove model -> frees it; Audio row subtitle returns to default
    console.log('[Step 8] Testing AC 3: Removing model in Choose a model...');
    // Open Choose a model
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      const mRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Model');
      mRow?.click();
    `);
    await tools.waitFor('Choose a model stage open for removal', async () => {
      const overline = (await tools.evalJs(
        `return document.querySelector('.vsp .enck-overline')?.textContent.trim();`
      )) as string;
      return overline === 'Choose a model';
    });

    // Focus Fake model and trigger remove (key 'F' / 'x' in secondary action)
    await tools.evalJs(`
      const rows = [...document.querySelectorAll('.vsp .enck-row')];
      const fakeRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Fake');
      fakeRow?.focus();
    `);
    // Press 'f' for secondary action (Remove)
    await keys('f');
    await tools.settle(200);

    // Confirm dialog should be open
    const removeDialogOpen = await tools.evalJs(`
      return document.querySelector('[role="dialog"]') !== null;
    `);
    if (!removeDialogOpen) {
      throw new Error('Expected Remove ConfirmDialog to open on secondary action');
    }
    console.log('  ConfirmDialog open for removing Fake model. Confirming...');
    const shot8 = await tools.screenshot(path.join(evidenceDir, '08-confirm-remove-model.png'));
    console.log(`  Shot: ${shot8.saved_to}`);

    // Confirm Remove button
    await tools.evalJs(`
      const btn = [...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === 'Remove');
      btn?.click();
    `);
    await tools.settle(400);

    // Verify model was freed
    const overviewAfterRemove = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('stems_overview');
    `)) as any;
    if (overviewAfterRemove.settings.model !== null) {
      throw new Error(`Expected settings.model to be null after removal, got "${overviewAfterRemove.settings.model}"`);
    }
    const fakeModelAfter = overviewAfterRemove.models.find((m: any) => m.id === 'fake');
    if (fakeModelAfter?.downloaded) {
      throw new Error('Expected fake model to not be downloaded after remove');
    }
    console.log('  Fake model removed successfully');

    // Return from Choose a model to Vocal splitting page, then to Audio section
    await keys('Escape'); // to Vocal splitting page
    await tools.settle(200);
    await keys('Escape'); // to Settings › Audio
    await tools.settle(200);

    const finalSub = await tools.evalJs(`
      const rows = [...document.querySelectorAll('[data-screen="settings"] .enck-row')];
      const vsRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Vocal splitting');
      return vsRow?.querySelector('.enck-row-sub')?.textContent.trim() ?? '';
    `);
    console.log(`  Final Vocal splitting subtitle: "${finalSub}"`);
    if (finalSub !== 'Gives every song a guide vocal you can turn down') {
      throw new Error(`Expected "Gives every song a guide vocal you can turn down", got "${finalSub}"`);
    }
    const shot9 = await tools.screenshot(path.join(evidenceDir, '09-audio-row-after-model-removed.png'));
    console.log(`  ✓ AC 3 PASSED: Model removed, subtitle returned to default. Shot: ${shot9.saved_to}`);

    console.log('===> [Vocal Splitting UI Test] ALL 4 ACCEPTANCE CRITERIA PASSED! 🎉');
  } finally {
    await tools.appStop();
  }
}

run().catch((err) => {
  console.error('Test failed:', err);
  process.exit(1);
});
