import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

async function runCalibrationTest() {
  console.log('===> [Latency Calibration E2E Test] Starting...');

  const testDataDir = path.resolve('target/dev-harness/data-dirs/calibration-test');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  try {
    // -------------------------------------------------------------
    // Test 1: Fake mics with 40ms and 80ms delay -> results within 5ms of 40 and 80, both good
    // -------------------------------------------------------------
    console.log('[Calibration Test] 1. Launching app with dual fake replay mics (40ms and 80ms)...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: ['fake1=replay:40', 'fake2=replay:80'],
    });

    const devices = await tools.audioDevices();
    const fakeDevs = devices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    console.log(
      '[Calibration Test] Detected devices:',
      fakeDevs.map((d: any) => `${d.id} (${d.name})`)
    );
    if (fakeDevs.length < 2) {
      throw new Error(`Expected at least 2 fake devices, got ${fakeDevs.length}`);
    }

    // Add mic 1 and mic 2
    console.log('[Calibration Test] Registering mic 1 on fake:1 and mic 2 on fake:2...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[0].id}', channel: 1, color: 'cyan' });
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[1].id}', channel: 1, color: 'pink' });
    `);

    // Attach listeners for calibration events
    await tools.evalJs(`
      window.__calibClicks = [];
      window.__calibOrder = [];
      window.__calibResult = null;
      if (window.__calibPlayedUnlisten) window.__calibPlayedUnlisten();
      window.__calibPlayedUnlisten = await window.__events.latencyCalibrationClickPlayed.listen((e) => {
        window.__calibOrder.push('played:' + e.payload.click_index);
      });
      if (window.__calibClickUnlisten) window.__calibClickUnlisten();
      if (window.__calibResultUnlisten) window.__calibResultUnlisten();

      window.__calibClickUnlisten = await window.__events.latencyCalibrationClick.listen((e) => {
        window.__calibClicks.push(e.payload);
        window.__calibOrder.push('heard:' + e.payload.click_index);
      });
      window.__calibResultUnlisten = await window.__events.latencyCalibrationResult.listen((e) => {
        window.__calibResult = e.payload;
      });
    `);

    // Start calibration
    console.log('[Calibration Test] Starting latency calibration for devices:', [fakeDevs[0].id, fakeDevs[1].id]);
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('latency_calibrate_start', {
        deviceIds: ['${fakeDevs[0].id}', '${fakeDevs[1].id}']
      });
    `);

    // Wait for result event (8 clicks * 600ms = 4.8s + overhead, wait up to 12s)
    console.log('[Calibration Test] Waiting for calibration result event...');
    const resultPayload = await tools.waitFor(
      'calibration result event',
      async () => {
        return await tools.evalJs(`return window.__calibResult;`);
      },
      15000,
      300
    );

    console.log('[Calibration Test] Received result:', JSON.stringify(resultPayload));

    // Check clicks heard
    const clicks = await tools.evalJs(`return window.__calibClicks;`);
    console.log(`[Calibration Test] Total click events received: ${clicks.length}`);
    if (clicks.length !== 8) {
      throw new Error(`Expected 8 click events, got ${clicks.length}`);
    }

    // The beat indicator follows the played event: each click is announced when it goes out,
    // before its listening window reports what heard it.
    const order: string[] = await tools.evalJs(`return window.__calibOrder;`);
    for (let i = 0; i < 8; i++) {
      const played = order.indexOf(`played:${i}`);
      const heard = order.indexOf(`heard:${i}`);
      if (played < 0) throw new Error(`No played event for click ${i}: ${order.join(', ')}`);
      if (heard >= 0 && played > heard)
        throw new Error(`Click ${i} was announced after it was heard: ${order.join(', ')}`);
    }
    console.log('[Calibration Test] Played events come first for all 8 clicks');

    // Verify results for fake:1 (40ms) and fake:2 (80ms)
    const res1 = resultPayload.results.find((r: any) => r.device_id === fakeDevs[0].id);
    const res2 = resultPayload.results.find((r: any) => r.device_id === fakeDevs[1].id);

    if (!res1 || !res2) {
      throw new Error(
        `Missing result for one of the devices: res1=${JSON.stringify(res1)}, res2=${JSON.stringify(res2)}`
      );
    }

    console.log(
      `[Calibration Test] Device 1 (${fakeDevs[0].id}): median=${res1.median_ms}ms, clicks=${res1.clicks_heard}, spread=${res1.spread_ms}ms, good=${res1.good}`
    );
    console.log(
      `[Calibration Test] Device 2 (${fakeDevs[1].id}): median=${res2.median_ms}ms, clicks=${res2.clicks_heard}, spread=${res2.spread_ms}ms, good=${res2.good}`
    );

    if (!res1.good || !res2.good) {
      throw new Error(`Expected both devices to be good, got res1.good=${res1.good}, res2.good=${res2.good}`);
    }

    if (res1.clicks_heard < 6 || res2.clicks_heard < 6) {
      throw new Error(`Expected at least 6 clicks heard per device, got ${res1.clicks_heard} and ${res2.clicks_heard}`);
    }

    // Within 5 ms of 40 and 80
    if (Math.abs(res1.median_ms - 40) > 5) {
      throw new Error(`Expected device 1 median within 5ms of 40ms, got ${res1.median_ms}`);
    }
    if (Math.abs(res2.median_ms - 80) > 5) {
      throw new Error(`Expected device 2 median within 5ms of 80ms, got ${res2.median_ms}`);
    }

    // Verify nothing saved to SQLite yet (UI saves later)
    const micsList = await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('mics_list');`);
    console.log('[Calibration Test] Mics list after calibration (checking nothing saved to SQLite):', micsList);
    for (const m of micsList) {
      if (m.calibrated) {
        throw new Error(`Expected calibrated flag to still be false/unset in SQLite, got true for mic ${m.number}`);
      }
    }

    // -------------------------------------------------------------
    // Test 2: Fake mic that hears only 4 clicks gets not good result and reason
    // -------------------------------------------------------------
    console.log('[Calibration Test] 2. Testing 4-clicks failure with fake mic (replay:50:4)...');
    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_mics: ['fake1=replay:50:4'],
    });

    const devices4 = await tools.audioDevices();
    const fakeDev4 = devices4.find((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (!fakeDev4) throw new Error('Missing fake device on restart');

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      const list = await internals.invoke('mics_list');
      if (!list.some((m) => m.device_id === '${fakeDev4.id}')) {
        await internals.invoke('mic_add', { deviceId: '${fakeDev4.id}', channel: 1, color: 'cyan' });
      }

      window.__calibClicks = [];
      window.__calibResult = null;
      if (window.__calibClickUnlisten) window.__calibClickUnlisten();
      if (window.__calibResultUnlisten) window.__calibResultUnlisten();

      window.__calibClickUnlisten = await window.__events.latencyCalibrationClick.listen((e) => {
        window.__calibClicks.push(e.payload);
      });
      window.__calibResultUnlisten = await window.__events.latencyCalibrationResult.listen((e) => {
        window.__calibResult = e.payload;
      });

      await internals.invoke('latency_calibrate_start', {
        deviceIds: ['${fakeDev4.id}']
      });
    `);

    const result4Payload = await tools.waitFor(
      '4-clicks calibration result',
      async () => {
        return await tools.evalJs(`return window.__calibResult;`);
      },
      15000,
      300
    );

    console.log('[Calibration Test] 4-clicks result:', JSON.stringify(result4Payload));
    const res4 = result4Payload.results.find((r: any) => r.device_id === fakeDev4.id);
    if (!res4) throw new Error('Missing result for 4-clicks device');

    if (res4.good) {
      throw new Error(`Expected 4-clicks device to NOT be good, but got good=true`);
    }
    if (res4.clicks_heard !== 4) {
      throw new Error(`Expected 4 clicks heard, got ${res4.clicks_heard}`);
    }
    if (!res4.reason || (!res4.reason.includes('closer') && !res4.reason.includes('clearly'))) {
      throw new Error(`Expected descriptive failure reason, got: ${res4.reason}`);
    }
    console.log(`[Calibration Test] 4-clicks failure reported reason successfully: "${res4.reason}"`);

    // -------------------------------------------------------------
    // Test 3: Cancel during clicks stops at once and sends no result
    // -------------------------------------------------------------
    console.log('[Calibration Test] 3. Testing cancellation during clicks...');
    await tools.evalJs(`
      window.__calibClicks = [];
      window.__calibResult = null;

      await window.__TAURI_INTERNALS__.invoke('latency_calibrate_start', {
        deviceIds: ['${fakeDev4.id}']
      });
    `);

    // Wait 1.0s (after ~1-2 clicks have played) and then cancel
    await new Promise((resolve) => setTimeout(resolve, 1000));
    console.log('[Calibration Test] Calling latency_calibrate_cancel...');
    await tools.evalJs(`
      await window.__TAURI_INTERNALS__.invoke('latency_calibrate_cancel');
    `);

    // Wait 3 more seconds to ensure clicks have stopped and no result event was sent
    await new Promise((resolve) => setTimeout(resolve, 3000));
    const cancelClicks = await tools.evalJs(`return window.__calibClicks;`);
    const cancelResult = await tools.evalJs(`return window.__calibResult;`);

    console.log(
      `[Calibration Test] Clicks received after cancel: ${cancelClicks.length}, result: ${JSON.stringify(cancelResult)}`
    );
    if (cancelResult !== null) {
      throw new Error(`Expected no result event after cancellation, got: ${JSON.stringify(cancelResult)}`);
    }
    if (cancelClicks.length >= 8) {
      throw new Error(`Expected clicks to stop early after cancellation, got ${cancelClicks.length} clicks`);
    }
    console.log('[Calibration Test] Cancel correctly stopped clicks and suppressed result event!');

    console.log('===> [Latency Calibration E2E Test] PASSED ALL CHECKS! <===');
  } finally {
    await tools.appStop();
  }
}

runCalibrationTest().catch((err) => {
  console.error('[Calibration Test] FAILED:', err);
  process.exit(1);
});
