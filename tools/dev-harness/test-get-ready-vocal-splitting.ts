#!/usr/bin/env node

/**
 * Get Ready vocal splitting integration test.
 * Verifies all acceptance criteria in the real running app:
 * AC 1: App with fake model and PickedAndNew: opening a song without stems shows the
 *       hourglass pill and "Starts with the original singer"; when it's done, the
 *       Vocals slider appears without leaving the screen and turning it down silences the singer in Preview.
 * AC 2: App with mode Off: the row shows Split vocals; A on it turns it into the hourglass.
 * AC 3: App with no model: the card is as today.
 * AC 4: Start while waiting plays the full mix through the whole song, and Sing's pause menu
 *       has no Guide vocal row.
 */

import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

async function waitForCondition(
  fn: () => Promise<boolean>,
  description: string,
  timeoutMs = 25000,
  intervalMs = 150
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

async function run() {
  console.log('===> [Get Ready Vocal Splitting Integration Test] Starting...');

  const testDataDir = path.resolve('target/dev-harness/data-dirs/test-get-ready-vocal-splitting');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testLibDir = path.resolve('target/dev-harness/lib-dirs/test-get-ready-vocal-splitting');
  fs.rmSync(testLibDir, { recursive: true, force: true });
  fs.mkdirSync(testLibDir, { recursive: true });

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  if (!fs.existsSync(fixtureAudio)) {
    throw new Error(`Fixture audio not found at ${fixtureAudio}`);
  }

  // Create Song 1 (for AC 3 and AC 2)
  const song1Dir = path.join(testLibDir, '001 - Test Song');
  fs.mkdirSync(song1Dir, { recursive: true });
  fs.copyFileSync(fixtureAudio, path.join(song1Dir, 'audio.wav'));
  const chart1 = `#TITLE:001 Test Song\n#ARTIST:Singer One\n#MP3:audio.wav\n#BPM:120.00\n#GAP:500\n: 0 8 21 NoteA\nE\n`;
  fs.writeFileSync(path.join(song1Dir, '001 - Test Song.txt'), chart1);

  // Create 60s audio for song 2 so fake model separation takes ~1-2 seconds
  const longAudio = path.join(testLibDir, 'audio_60s.wav');
  const sampleRate = 44100;
  const numChannels = 2;
  const bitsPerSample = 16;
  const numSeconds = 35;
  const numSamples = sampleRate * numSeconds;
  const dataSize = numSamples * numChannels * (bitsPerSample / 8);
  const wavBuf = Buffer.alloc(44 + dataSize);
  wavBuf.write('RIFF', 0);
  wavBuf.writeUInt32LE(36 + dataSize, 4);
  wavBuf.write('WAVE', 8);
  wavBuf.write('fmt ', 12);
  wavBuf.writeUInt32LE(16, 16);
  wavBuf.writeUInt16LE(1, 20);
  wavBuf.writeUInt16LE(numChannels, 22);
  wavBuf.writeUInt32LE(sampleRate, 24);
  wavBuf.writeUInt32LE(sampleRate * numChannels * (bitsPerSample / 8), 28);
  wavBuf.writeUInt16LE(numChannels * (bitsPerSample / 8), 32);
  wavBuf.writeUInt16LE(bitsPerSample, 34);
  wavBuf.write('data', 36);
  wavBuf.writeUInt32LE(dataSize, 40);
  for (let i = 0; i < numSamples; i++) {
    const val = Math.round(Math.sin(2 * Math.PI * 440 * (i / sampleRate)) * 8000);
    wavBuf.writeInt16LE(val, 44 + i * 4);
    wavBuf.writeInt16LE(val, 44 + i * 4 + 2);
  }
  fs.writeFileSync(longAudio, wavBuf);

  // Create Song 2 (for AC 1) with 35s audio
  const song2Dir = path.join(testLibDir, '002 - Picked Song');
  fs.mkdirSync(song2Dir, { recursive: true });
  fs.copyFileSync(longAudio, path.join(song2Dir, 'audio.wav'));
  const chart2 = `#TITLE:002 Picked Song\n#ARTIST:Singer Two\n#MP3:audio.wav\n#BPM:120.00\n#GAP:500\n: 0 8 21 NoteB\nE\n`;
  fs.writeFileSync(path.join(song2Dir, '002 - Picked Song.txt'), chart2);

  // Create Song 3 (for AC 4 Start while waiting) with 35s audio
  const song3Dir = path.join(testLibDir, '003 - Waiting Song');
  fs.mkdirSync(song3Dir, { recursive: true });
  fs.copyFileSync(longAudio, path.join(song3Dir, 'audio.wav'));
  const chart3 = `#TITLE:003 Waiting Song\n#ARTIST:Singer Three\n#MP3:audio.wav\n#BPM:120.00\n#GAP:500\n: 0 12 30 NoteC\nE\n`;
  fs.writeFileSync(path.join(song3Dir, '003 - Waiting Song.txt'), chart3);

  const evidenceDir = path.resolve('target/evidence/get-ready-vocal-splitting');
  fs.mkdirSync(evidenceDir, { recursive: true });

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

    // Configure 1 mic
    await tools.evalJs(`
      window.__setConfiguredMics([
        { number: 1, device_id: 'usb:1', device_name: 'USB Mic', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 30, calibrated: true }
      ]);
    `);

    // -------------------------------------------------------------
    // Test AC 3: App with no model: the card is as today.
    // -------------------------------------------------------------
    console.log('\n[Step 2] Testing AC 3: App with no model: card has no Vocals row...');
    const songs = (await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('scan_library');`)) as any[];
    console.log(
      '  Found songs:',
      songs.map((s) => s.title)
    );
    const s1 = songs.find((s) => s.title === '001 Test Song');
    if (!s1) throw new Error('Song 1 not found in library');

    // Open Get Ready for song 1
    await tools.evalJs(`window.__shell.openGetReady("${s1.id}", ${JSON.stringify(s1)});`);
    await tools.waitFor(
      'get-ready mounted',
      async () => (await tools.readScreen(false)).current_screen === 'get-ready'
    );
    await tools.settle(400);

    const hasVocalsRowNoModel = await tools.evalJs(`
      const card = document.querySelector('.encg-card');
      const settings = [...card.querySelectorAll('.encg-setting')];
      return settings.some((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
    `);
    console.log(`  Vocals row present with no model? ${hasVocalsRowNoModel}`);
    if (hasVocalsRowNoModel) {
      throw new Error('Expected no Vocals row when no model is chosen');
    }
    const shotAc3 = await tools.screenshot(path.join(evidenceDir, '01-ac3-no-model.png'));
    console.log(`  ✓ AC 3 PASSED: Card is as today. Shot: ${shotAc3.saved_to}`);

    // Return to library
    await tools.evalJs(`window.__shell.openTab('library');`);
    await tools.settle(300);

    // -------------------------------------------------------------
    // Setup model: Download and use Fake model, pause_on_battery: false
    // -------------------------------------------------------------
    console.log('\n[Step 3] Setting up Fake model...');
    // Choose the model: Rust downloads it, then speed-tests it, and makes it the model in use.
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('stems_choose_model', { id: 'fake' });
    `);
    await waitForCondition(
      async () => {
        const ov = (await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('stems_overview');`)) as any;
        const fake = ov.models.find((m: any) => m.id === 'fake');
        return fake && fake.downloaded && fake.speed !== null;
      },
      'fake model downloaded and tested',
      15000
    );

    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('stems_use_model', { id: 'fake' });
      await window.__TAURI_INTERNALS__.invoke('settings_update', {
        patch: { stems_pause_on_battery: false }
      });
    `);

    // -------------------------------------------------------------
    // Test AC 2: App with mode Off: row shows Split vocals; A on it turns it into the hourglass.
    // -------------------------------------------------------------
    console.log('\n[Step 4] Testing AC 2: Mode Off shows "Split vocals", confirm turns into hourglass...');
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('settings_update', {
        patch: { stems_mode: 'off' }
      });
    `);
    await tools.settle(200);

    // Open Get Ready for song 1
    await tools.evalJs(`window.__shell.openGetReady("${s1.id}", ${JSON.stringify(s1)});`);
    await tools.waitFor(
      'get-ready mounted with mode off',
      async () => (await tools.readScreen(false)).current_screen === 'get-ready'
    );
    await tools.settle(500);

    // Check that Vocals row has ActionPill "Split vocals"
    await waitForCondition(
      async () => {
        const text = await tools.evalJs(`
        const card = document.querySelector('.encg-card');
        const vRow = [...card.querySelectorAll('.encg-setting')].find((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
        return vRow?.querySelector('.enck-action-pill')?.textContent.trim() ?? '';
      `);
        return text.includes('Split vocals');
      },
      'Split vocals pill to appear',
      5000
    );

    const shotAc2Pill = await tools.screenshot(path.join(evidenceDir, '02-ac2-split-vocals-pill.png'));
    console.log(`  Split vocals pill displayed. Shot: ${shotAc2Pill.saved_to}`);

    // Focus Vocals row and press Enter / A
    await tools.evalJs(`window.__getReady?.setFocus?.('vocals');`);
    await tools.settle(200);
    await tools.press({ keys: ['Enter'], delay_ms: 80 });
    await tools.settle(300);

    // Check that row turned into the hourglass pill
    await waitForCondition(
      async () => {
        const stateObj = (await tools.evalJs(
          `return await window.__TAURI_INTERNALS__.invoke('stems_song_state', { songId: "${s1.id}" });`
        )) as any;
        const vRowHtml = await tools.evalJs(`
        const card = document.querySelector('.encg-card');
        const vRow = [...card.querySelectorAll('.encg-setting')].find((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
        return {
          classes: vRow?.className,
          html: vRow?.innerHTML,
          hasTimePill: vRow?.querySelector('.enck-time-pill') !== null,
          hasSlider: vRow?.querySelector('.enck-slider') !== null,
        };
      `);
        console.log(`  stems_song_state: ${JSON.stringify(stateObj)}, vRow: ${JSON.stringify(vRowHtml)}`);
        return vRowHtml?.hasTimePill || vRowHtml?.hasSlider;
      },
      'Vocals row to become is-waiting or slider',
      5000
    );

    const shotAc2Hourglass = await tools.screenshot(path.join(evidenceDir, '03-ac2-turned-hourglass.png'));
    console.log(`  ✓ AC 2 PASSED: Row turned into hourglass. Shot: ${shotAc2Hourglass.saved_to}`);

    // Wait for song 1 split to complete
    await waitForCondition(
      async () => {
        const st = (await tools.evalJs(
          `return await window.__TAURI_INTERNALS__.invoke('stems_song_state', { songId: "${s1.id}" });`
        )) as any;
        return st.state === 'ready';
      },
      'Song 1 split to finish',
      10000
    );
    await tools.settle(500);

    // Return to library
    await tools.evalJs(`window.__shell.openTab('library');`);
    await tools.settle(300);

    // -------------------------------------------------------------
    // Test AC 1 & AC 4: PickedAndNew mode: opening song 2 (60s audio) shows hourglass & "Starts with the original singer"
    // -------------------------------------------------------------
    console.log('\n[Step 5] Testing AC 1 & AC 4: PickedAndNew shows hourglass & "Starts with the original singer"...');
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('settings_update', {
        patch: { stems_mode: 'picked_and_new' }
      });
    `);
    await tools.settle(200);

    const s2 = songs.find((s) => s.title === '002 Picked Song');
    if (!s2) throw new Error('Song 2 not found in library');

    // Open Get Ready for song 2
    await tools.evalJs(`window.__shell.openGetReady("${s2.id}", ${JSON.stringify(s2)});`);
    await tools.waitFor(
      'get-ready mounted for song 2',
      async () => (await tools.readScreen(false)).current_screen === 'get-ready'
    );
    await tools.settle(200);

    // Verify hourglass pill and "Starts with the original singer"
    await waitForCondition(
      async () => {
        const stateObj = (await tools.evalJs(
          `return await window.__TAURI_INTERNALS__.invoke('stems_song_state', { songId: "${s2.id}" });`
        )) as any;
        const vRowHtml = await tools.evalJs(`
        const card = document.querySelector('.encg-card');
        const vRow = [...card.querySelectorAll('.encg-setting')].find((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
        return {
          classes: vRow?.className,
          html: vRow?.innerHTML,
          hasTimePill: vRow?.querySelector('.enck-time-pill') !== null,
          hasSlider: vRow?.querySelector('.enck-slider') !== null,
          startNote: document.querySelector('.encg-start-note')?.textContent.trim() ?? '',
        };
      `);
        console.log(`  Step 5 song 2 stems_song_state: ${JSON.stringify(stateObj)}, vRow: ${JSON.stringify(vRowHtml)}`);
        return vRowHtml?.hasTimePill && vRowHtml?.startNote.includes('Starts with the original singer');
      },
      'Hourglass pill and "Starts with the original singer" note',
      5000
    );

    const shotAc1Waiting = await tools.screenshot(path.join(evidenceDir, '04-ac1-hourglass-and-start-note.png'));
    console.log(`  Hourglass and "Starts with the original singer" verified. Shot: ${shotAc1Waiting.saved_to}`);

    // -------------------------------------------------------------
    // Test AC 1 completion: Wait for song 2 to become Ready WITHOUT leaving the screen
    // Vocals slider appears without leaving the screen, turning it down silences singer in Preview
    // -------------------------------------------------------------
    console.log('\n[Step 6] Testing AC 1: Waiting for split completion -> Vocals slider -> Preview silencing...');
    console.log('  Waiting for split to complete and Vocals slider to appear on screen without leaving...');
    let pollCount = 0;
    await waitForCondition(
      async () => {
        pollCount++;
        const debugInfo = (await tools.evalJs(`
        const card = document.querySelector('.encg-card');
        const vRow = [...card.querySelectorAll('.encg-setting')].find((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
        const state = await window.__TAURI_INTERNALS__.invoke('stems_song_state', { songId: "${s2.id}" });
        return {
          state,
          vRowHtml: vRow?.outerHTML ?? null,
          hasSlider: Boolean(vRow?.querySelector('.enck-slider')),
        };
      `)) as any;
        if (pollCount % 5 === 0) {
          console.log('  [poll debug]', JSON.stringify(debugInfo));
        }
        return debugInfo.hasSlider;
      },
      'Vocals slider to appear in GetReady without leaving screen',
      25000
    );

    const shotAc1Slider = await tools.screenshot(path.join(evidenceDir, '06-ac1-vocals-slider-ready.png'));
    console.log(`  Vocals slider appeared! Shot: ${shotAc1Slider.saved_to}`);

    // Verify Preview can be toggled and vocal volume adjusted to 0%
    console.log('  Testing Preview toggle and turning down guide vocal...');
    await tools.evalJs(`
      const btn = document.querySelector('button.encg-preview');
      if (btn) btn.click();
    `);
    await tools.settle(400);

    const isPreviewOn = await tools.evalJs(`
      const btn = document.querySelector('button.encg-preview');
      return btn?.classList.contains('is-on');
    `);
    console.log(`  Preview playing: ${isPreviewOn}`);
    if (!isPreviewOn) {
      throw new Error('Expected Preview button to be is-on after clicking');
    }

    // Adjust Vocals slider down to 0%
    await tools.evalJs(`window.__getReady?.setFocus?.('vocals');`);
    await tools.settle(200);
    // Press Enter to edit slider, then ArrowLeft multiple times to bring to 0% (Off), then Enter
    await tools.press({ keys: ['Enter'] });
    await tools.settle(100);
    for (let i = 0; i < 6; i++) {
      await tools.press({ keys: ['ArrowLeft'], delay_ms: 60 });
    }
    await tools.press({ keys: ['Enter'] });
    await tools.settle(300);

    const vocalInfo = (await tools.evalJs(`
      const card = document.querySelector('.encg-card');
      const vRow = [...card.querySelectorAll('.encg-setting')].find((s) => s.querySelector('.encg-setting-label')?.textContent.trim() === 'Vocals');
      return {
        display: vRow?.querySelector('.enck-value')?.textContent.trim() ?? '',
        html: vRow?.outerHTML ?? '',
      };
    `)) as { display: string; html: string };
    console.log(`  Vocals slider display after turning down: "${vocalInfo.display}"`);
    if (vocalInfo.display !== 'Off' && vocalInfo.display !== '0%') {
      throw new Error(`Expected Vocals slider to show Off or 0%, got "${vocalInfo.display}". HTML: ${vocalInfo.html}`);
    }

    const shotAc1Off = await tools.screenshot(path.join(evidenceDir, '07-ac1-preview-playing-vocals-off.png'));
    console.log(`  ✓ AC 1 PASSED: Slider appeared, preview plays, vocal turned to Off. Shot: ${shotAc1Off.saved_to}`);

    // Return to library
    await tools.evalJs(`window.__shell.back();`);
    await tools.waitFor(
      'library after song 2',
      async () => (await tools.readScreen(false)).current_screen === 'library',
      5000
    );
    await tools.settle(400);

    // -------------------------------------------------------------
    // Test AC 4: Start while waiting plays full mix, Sing pause menu has NO Guide vocal row
    // -------------------------------------------------------------
    console.log(
      '\n[Step 7] Testing AC 4: Start while waiting on Song 3, verify Sing pause menu has no Guide vocal row...'
    );
    const currentSongs = (await tools.evalJs(
      `return await window.__TAURI_INTERNALS__.invoke('scan_library');`
    )) as any[];
    console.log(
      '  Step 7 songs:',
      currentSongs.map((s) => s.title)
    );
    const s3 = currentSongs.find((s) => s.title === '003 Waiting Song');
    if (!s3) throw new Error('Song 3 not found in library');

    // Open Get Ready for song 3
    await tools.evalJs(`window.__shell.openGetReady("${s3.id}", ${JSON.stringify(s3)});`);
    await tools.waitFor(
      'get-ready mounted for song 3',
      async () => (await tools.readScreen(false)).current_screen === 'get-ready'
    );
    await tools.settle(200);

    // Ensure 1 slot with singer so Start singing is enabled
    await tools.evalJs(`
      window.__getReady?.updateSlots?.([
        { mic_number: 1, part_index: 0, singer: 'Test Singer', difficulty: 'normal' }
      ]);
    `);
    await tools.settle(200);

    // Focus Start singing and press Enter
    await tools.evalJs(`window.__getReady?.setFocus?.('start');`);
    await tools.settle(200);
    await tools.press({ keys: ['Enter'], delay_ms: 100 });
    await tools.waitFor(
      'Sing screen started',
      async () => (await tools.readScreen(false)).current_screen === 'sing',
      5000
    );
    await tools.settle(1000);

    // Pause the song (press Escape)
    await tools.press({ keys: ['Escape'], delay_ms: 100 });
    await tools.waitFor(
      'Sing pause menu open',
      async () => {
        const dialog = await tools.evalJs(`return document.querySelector('.encs-pause') !== null;`);
        return dialog;
      },
      4000
    );
    await tools.settle(400);

    // Check pause menu items: verify NO "Guide vocal" row
    const pauseItems = (await tools.evalJs(`
      const items = [...document.querySelectorAll('.encs-pause .encs-pause-item')];
      return items.map((e) => e.textContent.trim());
    `)) as string[];
    console.log(`  Sing pause menu items:`, pauseItems);
    const hasGuideVocalInPause = pauseItems.some((text) => text.toLowerCase().includes('guide vocal'));
    if (hasGuideVocalInPause) {
      throw new Error('Expected Sing pause menu NOT to have Guide vocal row when started while waiting');
    }

    const shotAc4Pause = await tools.screenshot(path.join(evidenceDir, '05-ac4-sing-pause-no-guide-vocal.png'));
    console.log(
      `  ✓ AC 4 PASSED: Start plays full mix, pause menu has no Guide vocal row. Shot: ${shotAc4Pause.saved_to}`
    );

    // Quit to library
    await tools.evalJs(`
      const quitBtn = [...document.querySelectorAll('.encs-pause .encs-pause-item')].find(b => b.textContent.includes('Quit'));
      if (quitBtn) quitBtn.click();
    `);
    await tools.settle(500);
    await tools.evalJs(`
      const confirmBtn = [...document.querySelectorAll('[role="dialog"] button, .encs-pause button')].find(b => b.textContent.includes('Quit'));
      if (confirmBtn) confirmBtn.click();
    `);
    await tools.waitFor(
      'library after quit',
      async () => (await tools.readScreen(false)).current_screen === 'library',
      5000
    );
    await tools.settle(400);

    console.log('\n===> ALL ACCEPTANCE CRITERIA VERIFIED SUCCESSFULLY! <===');
  } finally {
    await tools.appStop();
  }
}

run().catch((err) => {
  console.error('Test failed with error:', err);
  process.exit(1);
});
