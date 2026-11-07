import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

async function runMicRegistryTest() {
  console.log('===> [Mic Registry E2E Test] Starting...');

  const fixtureSrc = path.resolve('crates/karaoke-audio/tests/fixtures/synthesized_test.wav');
  const tempDir = path.resolve('target/dev-harness/test-mic-fixtures');
  fs.mkdirSync(tempDir, { recursive: true });

  const fake1Path = path.join(tempDir, 'fake_mic_1.wav');
  const fake2Path = path.join(tempDir, 'fake_mic_2.wav');
  const fake3Path = path.join(tempDir, 'fake_mic_3.wav');
  const fake4Path = path.join(tempDir, 'fake_mic_4.wav');
  const fake5Path = path.join(tempDir, 'fake_mic_5.wav');
  const fake6Path = path.join(tempDir, 'fake_mic_6.wav');

  fs.copyFileSync(fixtureSrc, fake1Path);
  fs.copyFileSync(fixtureSrc, fake2Path);
  fs.copyFileSync(fixtureSrc, fake4Path);
  fs.copyFileSync(fixtureSrc, fake5Path);
  fs.copyFileSync(fixtureSrc, fake6Path);

  const testDataDir = path.resolve('target/dev-harness/data-dirs/mic-reg-test');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  try {
    // 1. Start app with fake1 and fake2
    console.log('[Mic Registry Test] 1. Launching app with dual fake mics...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: [fake1Path, fake2Path],
      rebuild: false,
    });

    const devices = await tools.audioDevices();
    const fakeDevs = devices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    console.log('[Mic Registry Test] Detected fake devices:', fakeDevs.map((d: any) => `${d.id} (${d.display_name})`));
    if (fakeDevs.length < 2) {
      throw new Error(`Expected at least 2 fake devices, got ${fakeDevs.length}`);
    }

    // Check zero open streams on startup
    const initialAppState = await tools.appState();
    if (initialAppState.active_mics && initialAppState.active_mics.length > 0) {
      throw new Error(`Expected zero open streams on startup, got ${JSON.stringify(initialAppState.active_mics)}`);
    }

    // 2. Add mic 1 (cyan) and mic 2 (pink)
    console.log('[Mic Registry Test] 2. Adding mic 1 and mic 2 via Tauri IPC...');
    const addResult = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      const m1 = await internals.invoke('mic_add', { deviceId: '${fakeDevs[0].id}', channel: 1, color: 'cyan' });
      const m2 = await internals.invoke('mic_add', { deviceId: '${fakeDevs[1].id}', channel: 1, color: 'pink' });
      await internals.invoke('device_set_latency', { deviceId: '${fakeDevs[0].id}', ms: 45 });
      const list = await internals.invoke('mics_list');
      return { m1, m2, list };
    `);
    console.log('[Mic Registry Test] Add result:', addResult);

    if (addResult.m1 !== 1 || addResult.m2 !== 2) {
      throw new Error(`Expected mic numbers 1 and 2, got ${addResult.m1} and ${addResult.m2}`);
    }

    const mics1 = addResult.list;
    if (mics1.length !== 2) {
      throw new Error(`Expected 2 mics, found ${mics1.length}`);
    }
    const mic1 = mics1.find((m: any) => m.number === 1);
    const mic2 = mics1.find((m: any) => m.number === 2);
    if (!mic1 || !mic2) throw new Error('Missing mic 1 or mic 2 in list');
    if (mic1.color !== 'cyan' || mic2.color !== 'pink') {
      throw new Error(`Unexpected colors: mic1=${mic1.color}, mic2=${mic2.color}`);
    }
    if (mic1.latency_ms !== 45) {
      throw new Error(`Expected device latency 45ms for mic 1, got ${mic1.latency_ms}`);
    }

    // 3. Restart app and verify mic numbers, colors, and latency survive restart
    console.log('[Mic Registry Test] 3. Restarting app and checking persistence across restart...');
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: [fake1Path, fake2Path],
      rebuild: false,
    });

    const restartedMics = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mics_list');
    `);
    console.log('[Mic Registry Test] Mics after restart:', restartedMics);
    if (restartedMics.length !== 2) {
      throw new Error(`Expected 2 mics after restart, got ${restartedMics.length}`);
    }
    const rMic1 = restartedMics.find((m: any) => m.number === 1);
    const rMic2 = restartedMics.find((m: any) => m.number === 2);
    if (!rMic1 || !rMic2) throw new Error('Missing mic 1 or mic 2 after restart');
    if (rMic1.color !== 'cyan' || rMic2.color !== 'pink') {
      throw new Error(`Colors did not survive restart: rMic1=${rMic1.color}, rMic2=${rMic2.color}`);
    }
    if (rMic1.latency_ms !== 45) {
      throw new Error(`Latency did not survive restart: expected 45ms, got ${rMic1.latency_ms}`);
    }
    if (!rMic1.connected || !rMic2.connected) {
      throw new Error(`Expected both mics to be connected after restart`);
    }

    // 4. Test hot-unplug: remove fake_mic_2 file and wait for watcher
    console.log('[Mic Registry Test] 4. Testing hot-unplug (deleting fake mic 2 file)...');
    fs.unlinkSync(fake2Path);

    // The device watcher polls every 2 s
    const unpluggedMics = await tools.waitFor('mic 2 marked missing', async () => {
      const mics = await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('mics_list');`);
      return mics.find((m: any) => m.number === 2)?.status === 'missing' && mics;
    }, 6000, 200);
    console.log('[Mic Registry Test] Mics after unplug:', unpluggedMics);
    const uMic1 = unpluggedMics.find((m: any) => m.number === 1);
    const uMic2 = unpluggedMics.find((m: any) => m.number === 2);
    if (!uMic1 || !uMic2) throw new Error('Mics disappeared completely from list');
    if (!uMic1.connected || uMic1.status !== 'connected') {
      throw new Error(`Mic 1 should still be connected, got status=${uMic1.status}`);
    }
    if (uMic2.connected || uMic2.status !== 'missing') {
      throw new Error(`Mic 2 should be missing/disconnected after unplug, got status=${uMic2.status}, connected=${uMic2.connected}`);
    }
    console.log('[Mic Registry Test] Hot-unplug successfully marked mic 2 as missing!');

    // 5. Test re-plug under a new device ID and check rebinding (Rule 2)
    console.log('[Mic Registry Test] 5. Re-plugging under new device ID and verifying Rule 2 rebind...');
    fs.copyFileSync(fixtureSrc, fake3Path);

    // Restart app with fake1 and fake3
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: [fake1Path, fake3Path],
      rebuild: false,
    });

    const reboundMics = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mics_list');
    `);
    console.log('[Mic Registry Test] Mics after rebind:', reboundMics);
    const rebMic2 = reboundMics.find((m: any) => m.number === 2);
    if (!rebMic2) throw new Error('Mic 2 not found after rebind');
    if (rebMic2.status !== 'connected' || !rebMic2.connected) {
      throw new Error(`Mic 2 was not rebound: status=${rebMic2.status}`);
    }
    if (rebMic2.color !== 'pink') {
      throw new Error(`Mic 2 color lost on rebind: ${rebMic2.color}`);
    }
    console.log(`[Mic Registry Test] Mic 2 successfully rebound to device ${rebMic2.device_id}!`);

    // 6. Test lease lifecycle (zero open streams when no leases)
    console.log('[Mic Registry Test] 6. Testing listen lease acquisition and release...');
    const leaseId = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('mics_listen', {
        request: { mics: [1, 2], mode: 'pitch' }
      });
    `);
    console.log('[Mic Registry Test] Acquired lease:', leaseId);

    const activeWithLease = await tools.appState();
    console.log('[Mic Registry Test] Active mics with lease:', activeWithLease.active_mics);
    if (!activeWithLease.active_mics.includes('1') || !activeWithLease.active_mics.includes('2')) {
      throw new Error(`Expected mics 1 and 2 active with lease, got ${JSON.stringify(activeWithLease.active_mics)}`);
    }

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mics_release', { leaseId: '${leaseId}' });
    `);

    const activeAfterRelease = await tools.appState();
    console.log('[Mic Registry Test] Active mics after lease release:', activeAfterRelease.active_mics);
    if (activeAfterRelease.active_mics && activeAfterRelease.active_mics.length > 0) {
      throw new Error(`Expected zero active mics after release, got ${JSON.stringify(activeAfterRelease.active_mics)}`);
    }

    // 7. Test mic_set_color to purple and verify UI in MicStrip, MicTag, and MicLevel (AC 6)
    console.log('[Mic Registry Test] 7. Setting mic 1 to purple and verifying UI in MicStrip, MicTag, and MicLevel...');
    await tools.waitFor('shell is mounted', () => tools.evalJs('return !!(window.__shell && window.__shell.openTab);'));
    await tools.evalJs('window.__shell.openTab("get-songs");');
    await tools.waitFor('get-songs screen active', () => tools.evalJs('return !!document.querySelector(".ah-micstrip");'));

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_set_color', { number: 1, color: 'purple' });
    `);

    // Verify MicStrip dot for mic 1 is purple
    const micStripCheck = await tools.waitFor('mic 1 dot is purple in MicStrip', async () => {
      return await tools.evalJs(`
        const dots = Array.from(document.querySelectorAll('.ah-micstrip .ah-micdot'));
        const dot1 = dots.find(d => d.textContent.trim().startsWith('1'));
        if (!dot1) return null;
        const bg = window.getComputedStyle(dot1).backgroundColor;
        const inlineBg = dot1.style.background || dot1.style.backgroundColor;
        // #9B6BFF in RGB is rgb(155, 107, 255)
        const isPurple = bg === 'rgb(155, 107, 255)' || inlineBg.includes('purple');
        return isPurple ? { bg, inlineBg } : null;
      `);
    }, 4000, 200);
    console.log('[Mic Registry Test] MicStrip dot 1 color check:', micStripCheck);

    // Open mic-check overlay
    console.log('[Mic Registry Test] Opening mic-check overlay...');
    await tools.evalJs('window.__shell.pushOverlay("mic-check");');

    // Wait for overlay to open and verify MicTag & MicLevel for mic 1
    const overlayCheck = await tools.waitFor('mic-check overlay displays purple MicTag and MicLevel', async () => {
      return await tools.evalJs(`
        const overlay = document.querySelector('.ah-overlay-card');
        if (!overlay) return null;
        const micTags = Array.from(overlay.querySelectorAll('.ah-micnum'));
        const tag1 = micTags.find(t => t.textContent.trim() === '1');
        if (!tag1) return null;
        const tagBg = window.getComputedStyle(tag1).backgroundColor;
        const isTagPurple = tagBg === 'rgb(155, 107, 255)' || (tag1.style.background && tag1.style.background.includes('purple'));

        const levelFills = Array.from(overlay.querySelectorAll('.ah-level-fill'));
        const fill1 = levelFills[0];
        if (!fill1) return null;
        const fillBg = window.getComputedStyle(fill1).backgroundColor;
        const isFillPurple = fillBg === 'rgb(155, 107, 255)' || (fill1.style.background && fill1.style.background.includes('purple'));

        if (isTagPurple && isFillPurple) {
          return { tagBg, fillBg };
        }
        return null;
      `);
    }, 4000, 200);
    console.log('[Mic Registry Test] MicCheckOverlay MicTag and MicLevel color check:', overlayCheck);

    // Close mic-check overlay
    await tools.evalJs('window.__shell.back();');

    // 8. Test Settings screen MicColorPicker cycles colors and color persists across restart (AC 7)
    console.log('[Mic Registry Test] 8. Testing Settings deck 12 colors and persistence across restart...');
    await tools.evalJs('window.__shell.openTab("settings");');

    // Wait for Settings screen
    await tools.waitFor('settings screen renders', async () => {
      return await tools.evalJs('return !!document.querySelector("[data-screen=\\"settings\\"]");');
    }, 4000, 200);

    // Open Mic 1 page
    await tools.evalJs(`
      if (typeof window.__settingsOpenMicPage === 'function') {
        window.__settingsOpenMicPage(1);
      } else {
        const rows = Array.from(document.querySelectorAll('.ah-setting'));
        const mic1Row = rows.find(r => r.textContent?.includes('Mic 1'));
        if (mic1Row) {
          (mic1Row.querySelector('.ah-setting-label') || mic1Row).click();
        }
      }
    `);

    // Wait for Mic 1 MicColorPicker to render
    const pickerCheck = await tools.waitFor('mic 1 MicColorPicker renders', async () => {
      return await tools.evalJs(`
        const picker = document.querySelector('.ah-color-picker');
        if (!picker) return null;
        const val = picker.querySelector('.ah-color-picker-value');
        const swatch = picker.querySelector('.ah-color-swatch');
        const nextBtn = picker.querySelector('button[aria-label="Next color"]');
        const prevBtn = picker.querySelector('button[aria-label="Previous color"]');
        if (val && swatch && nextBtn && prevBtn) {
          return {
            text: val.textContent?.trim(),
            swatch: swatch.style.background,
          };
        }
        return null;
      `);
    }, 4000, 200);
    console.log('[Mic Registry Test] Mic 1 MicColorPicker found:', pickerCheck);

    // Cycle forward until mic 1 color reaches 'mint' (skipping taken color 'pink')
    const colorsSeen: string[] = [pickerCheck.text.toLowerCase()];
    while (!colorsSeen.includes('mint')) {
      const cur = colorsSeen[colorsSeen.length - 1];
      await tools.evalJs(`
        const nextBtn = document.querySelector('.ah-color-picker button[aria-label="Next color"]');
        if (nextBtn) nextBtn.click();
      `);
      const next = await tools.waitFor(`color stepped from ${cur}`, async () => {
        const val = await tools.evalJs(`
          const el = document.querySelector('.ah-color-picker .ah-color-picker-value');
          return el?.textContent?.trim().toLowerCase();
        `);
        return val && val !== cur ? val : null;
      }, 4000, 100);
      colorsSeen.push(next);
    }
    console.log('[Mic Registry Test] Colors seen while cycling forward to mint:', colorsSeen);

    // Verify 'pink' was skipped because it is taken by mic 2
    if (colorsSeen.includes('pink')) {
      throw new Error(`Expected taken color 'pink' to be skipped by MicColorPicker, but it was visited: ${colorsSeen}`);
    }

    // Test stepping backward with Previous color button
    await tools.evalJs(`
      const prevBtn = document.querySelector('.ah-color-picker button[aria-label="Previous color"]');
      if (prevBtn) prevBtn.click();
    `);
    const steppedBack = await tools.waitFor('color steps back to grey', async () => {
      const val = await tools.evalJs(`
        const el = document.querySelector('.ah-color-picker .ah-color-picker-value');
        return el?.textContent?.trim().toLowerCase();
      `);
      return val === 'grey' ? val : null;
    }, 4000, 100);
    console.log('[Mic Registry Test] Stepped back to:', steppedBack);

    // Step forward again to mint
    await tools.evalJs(`
      const nextBtn = document.querySelector('.ah-color-picker button[aria-label="Next color"]');
      if (nextBtn) nextBtn.click();
    `);
    await tools.waitFor('color returns to mint', async () => {
      const val = await tools.evalJs(`
        const el = document.querySelector('.ah-color-picker .ah-color-picker-value');
        return el?.textContent?.trim().toLowerCase();
      `);
      return val === 'mint' ? val : null;
    }, 4000, 100);

    // Verify mic 1 is now mint in store
    const mintCheck = await tools.waitFor('mic 1 changed to mint', async () => {
      const mics = await tools.evalJs('return await window.__TAURI_INTERNALS__.invoke("mics_list");');
      const m1 = mics.find((m: any) => m.number === 1);
      return m1?.color === 'mint' ? m1 : null;
    }, 4000, 200);
    console.log('[Mic Registry Test] Mic 1 updated to mint:', mintCheck.color);

    // Restart app and verify mint survived restart
    console.log('[Mic Registry Test] Restarting app to verify mint color persistence...');
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: [fake1Path, fake3Path],
      rebuild: false,
    });

    const restartedMicsAfterColor = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mics_list');
    `);
    const rMic1Color = restartedMicsAfterColor.find((m: any) => m.number === 1)?.color;
    console.log('[Mic Registry Test] Mic 1 color after restart:', rMic1Color);
    if (rMic1Color !== 'mint') {
      throw new Error(`Expected mic 1 to persist color 'mint' across restart, got '${rMic1Color}'`);
    }
    console.log('[Mic Registry Test] Color persistence across restart verified successfully!');

    // 9. Test free inputs: lease on three free inputs sends levels for exactly those three, and releasing closes them (AC 1)
    console.log('[Mic Registry Test] 9. Testing lease on three free inputs and verifying levels...');
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: [fake1Path, fake3Path, fake4Path, fake5Path, fake6Path],
      rebuild: false,
    });

    const allDevices = await tools.audioDevices();
    const currentMics = await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('mics_list');`);
    const usedKeys = new Set(currentMics.map((m: any) => `${m.device_id}:${m.channel}`));
    const fakeDevsList = allDevices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    const freeDevs = fakeDevsList.filter((d: any) => !usedKeys.has(`${d.id}:1`));
    console.log('[Mic Registry Test] Free fake devices found:', freeDevs.map((d: any) => d.id));
    if (freeDevs.length < 3) {
      throw new Error(`Expected at least 3 free fake devices, got ${freeDevs.length}`);
    }

    const freeInputs = [
      { device_id: freeDevs[0].id, channel: 1 },
      { device_id: freeDevs[1].id, channel: 1 },
      { device_id: freeDevs[2].id, channel: 1 },
    ];

    // Set up levels listener in JS
    await tools.evalJs(`
      window.__receivedLevels = [];
      const unlisten = await window.__events.micLevels.listen((e) => {
        window.__receivedLevels.push(e.payload);
      });
      window.__unlistenLevels = unlisten;
    `);

    const freeLeaseId = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mics_listen', {
        request: { mics: ${JSON.stringify(freeInputs)}, mode: 'level' }
      });
    `);
    console.log('[Mic Registry Test] Acquired lease on 3 free inputs:', freeLeaseId);

    // Verify exactly 3 streams open in app state
    const freeStateWithLease = await tools.appState();
    console.log('[Mic Registry Test] Active mics with free lease:', freeStateWithLease.active_mics);
    if (!freeStateWithLease.active_mics || freeStateWithLease.active_mics.length !== 3) {
      throw new Error(`Expected exactly 3 active streams with free lease, got ${JSON.stringify(freeStateWithLease.active_mics)}`);
    }

    // Wait for levels event to arrive
    const receivedLevelsPayload = await tools.waitFor('levels received for 3 free inputs', async () => {
      const payloads = await tools.evalJs('return window.__receivedLevels;');
      if (!payloads || payloads.length === 0) return null;
      const last = payloads[payloads.length - 1];
      if (last.length === 3) return last;
      return null;
    }, 4000, 100);
    console.log('[Mic Registry Test] Received levels payload:', receivedLevelsPayload);

    // Check payload items: all have number === null and match device_id/channel
    for (const inp of freeInputs) {
      const match = receivedLevelsPayload.find((item: any) => item.device_id === inp.device_id && item.channel === inp.channel);
      if (!match) throw new Error(`Missing level item for ${inp.device_id}:${inp.channel}`);
      if (match.number !== null) throw new Error(`Expected number null for free input, got ${match.number}`);
    }

    // Clean up levels listener
    await tools.evalJs('if (window.__unlistenLevels) { window.__unlistenLevels(); }');

    // Release free lease and verify all closed
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('mics_release', { leaseId: '${freeLeaseId}' });
    `);

    const freeStateAfterRelease = await tools.appState();
    console.log('[Mic Registry Test] Active mics after releasing free lease:', freeStateAfterRelease.active_mics);
    if (freeStateAfterRelease.active_mics && freeStateAfterRelease.active_mics.length > 0) {
      throw new Error(`Expected zero active mics after release, got ${JSON.stringify(freeStateAfterRelease.active_mics)}`);
    }
    console.log('[Mic Registry Test] Lease on 3 free inputs verified cleanly!');

    // 10. Test mic_first_voice on free input with fake mic (AC 2)
    console.log('[Mic Registry Test] 10. Testing mic_first_voice on free input...');
    const voiceLeaseId = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mics_listen', {
        request: { mics: [{ device_id: '${freeDevs[0].id}', channel: 1 }], mode: 'level' }
      });
    `);

    const firstVoiceResult = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('mic_first_voice', {
        leaseId: '${voiceLeaseId}',
        timeoutMs: 5000,
        exclude: []
      });
    `);
    console.log('[Mic Registry Test] First voice result on free input:', firstVoiceResult);
    if (!firstVoiceResult || firstVoiceResult.device_id !== freeDevs[0].id || firstVoiceResult.channel !== 1) {
      throw new Error(`Expected first voice to return freeDevs[0] (${freeDevs[0].id}) channel 1, got ${JSON.stringify(firstVoiceResult)}`);
    }
    if (firstVoiceResult.mic_number !== null) {
      throw new Error(`Expected mic_number null for free input, got ${firstVoiceResult.mic_number}`);
    }

    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('mics_release', { leaseId: '${voiceLeaseId}' });
    `);

    const stateAfterVoice = await tools.appState();
    if (stateAfterVoice.active_mics && stateAfterVoice.active_mics.length > 0) {
      throw new Error(`Expected zero active mics after voice lease release, got ${JSON.stringify(stateAfterVoice.active_mics)}`);
    }
    console.log('[Mic Registry Test] mic_first_voice on free input verified cleanly!');

    await tools.appStop();
    console.log('===> [Mic Registry E2E Test] ALL TESTS PASSED CLEANLY! 🎉');
  } finally {
    try {
      await tools.appStop();
    } catch {}
    fs.rmSync(tempDir, { recursive: true, force: true });
    fs.rmSync(testDataDir, { recursive: true, force: true });
  }
}

runMicRegistryTest().catch((err) => {
  console.error('===> [Mic Registry E2E Test] FAILED:', err);
  process.exit(1);
});
