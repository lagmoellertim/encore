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

  fs.copyFileSync(fixtureSrc, fake1Path);
  fs.copyFileSync(fixtureSrc, fake2Path);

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
