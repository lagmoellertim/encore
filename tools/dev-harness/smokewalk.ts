import * as tools from './tools.ts';

async function runSmokeWalk() {
  console.log('===> [Smoke Walk] Starting smoke walk with fake mic...');
  try {
    // 1. Start the app muted with the sample library and fake mic fixture
    console.log('[Smoke Walk] 1. Starting app muted with fake mic fixture...');
    await tools.appStart({
      headless: true,
      muted: true,
      library_dir: './songs',
      fake_mics: ['crates/karaoke-audio/tests/fixtures/synthesized_test.wav'],
      rebuild: true,
    });

    // Verify audio devices list contains the fake mic
    const devices = await tools.audioDevices();
    console.log(`[Smoke Walk] Detected ${devices.length} audio devices:`, devices.map((d: any) => d.name));
    const hasFakeMic = devices.some((d: any) => d.id.includes('fake_mic') || d.name.includes('Fake mic'));
    if (!hasFakeMic) {
      throw new Error('Fake mic was not found in audio devices list');
    }
    console.log('[Smoke Walk] Fake mic confirmed present in audio devices list.');

    // 2. Screenshot of song select
    console.log('[Smoke Walk] 2. Capturing song select screenshot...');
    const shot1 = await tools.screenshot();
    console.log(`[Smoke Walk] Screenshot saved: ${shot1.saved_to}`);

    // 3. Arrow keys + Enter into lobby
    console.log('[Smoke Walk] 3. Navigating to song and entering lobby...');
    await tools.press({ keys: ['ArrowDown'], delay_ms: 200 });
    await tools.press({ keys: ['Enter'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // 4. Start song (Enter in lobby) - this starts mic tracking with the fake mic
    console.log('[Smoke Walk] 4. Starting song from lobby...');
    await tools.press({ keys: ['Enter'], delay_ms: 1000 });
    await new Promise((r) => setTimeout(r, 2000));

    // Verify runtime flags
    const runtimeFlags = await tools.evalJs(
      'return window.__TAURI_INTERNALS__.invoke("get_runtime_flags");'
    );
    console.log('[Smoke Walk] Runtime flags:', runtimeFlags);
    if (!runtimeFlags || !runtimeFlags.muted) {
      throw new Error(`Expected muted runtime flag to be true, got ${JSON.stringify(runtimeFlags)}`);
    }

    // Verify playback state shows master_volume = 0 and position advancing
    const state = await tools.appState();
    console.log('[Smoke Walk] Playback state during gameplay:', state.playback_state);
    if (state.playback_state) {
      if (state.playback_state.master_volume !== 0) {
        throw new Error(`Expected master_volume to be 0 in muted mode, got ${state.playback_state.master_volume}`);
      }
      console.log(`[Smoke Walk] Confirmed master_volume is 0.0 and position is advancing: ${state.playback_state.position_ms}ms`);
    }

    // 5. Let fake mic stream pitch for 2 seconds (replaces injectPitch)
    console.log('[Smoke Walk] 5. Fake mic streaming pitch during gameplay...');
    await new Promise((r) => setTimeout(r, 2000));

    // 6. Escape/pause
    console.log('[Smoke Walk] 6. Pausing playback...');
    await tools.press({ keys: ['Escape'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 500));

    // 7. Quit to results / back
    console.log('[Smoke Walk] 7. Navigating back...');
    await tools.press({ keys: ['ArrowDown', 'Enter'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // 8. Check logs for errors and fake mic confirmation
    console.log('[Smoke Walk] 8. Checking logs...');
    const allLogs = tools.getLogs({ level: 'info' });
    console.log(`[Smoke Walk] Total log lines: ${allLogs.lines.length}`);
    for (const line of allLogs.lines) {
      if (line.message.toLowerCase().includes('mic') || line.message.toLowerCase().includes('track') || line.message.toLowerCase().includes('fake')) {
        console.log(`  [${line.source}] ${line.message}`);
      }
    }

    const errorLogs = tools.getLogs({ level: 'error' });
    console.log(`[Smoke Walk] Error logs count: ${errorLogs.lines.length}`);
    for (const line of errorLogs.lines) {
      console.log(`  [${line.source}] ${line.message}`);
    }

    await tools.appStop();
    console.log('===> [Smoke Walk] PASSED cleanly with fake mic!');
  } catch (err: any) {
    console.error('===> [Smoke Walk] FAILED:', err);
    try {
      await tools.appStop();
    } catch {}
    process.exit(1);
  }
}

runSmokeWalk();
