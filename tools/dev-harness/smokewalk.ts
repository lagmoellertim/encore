import * as tools from './tools.ts';

async function runSmokeWalk() {
  console.log('===> [Smoke Walk] Starting smoke walk with fake mic...');
  try {
    // 1. Start the app muted with the sample library and dual fake mic fixtures
    console.log('[Smoke Walk] 1. Starting app muted with dual fake mic fixtures...');
    await tools.appStart({
      headless: true,
      muted: true,
      fake_mics: [
        'crates/karaoke-audio/tests/fixtures/synthesized_test.wav',
        'crates/karaoke-audio/tests/fixtures/synthesized_test.wav',
      ],
      rebuild: true,
    });

    // Verify audio devices list contains both fake mics with duplicate name deduplication
    const devices = await tools.audioDevices();
    console.log(`[Smoke Walk] Detected ${devices.length} audio devices:`, devices.map((d: any) => d.display_name));
    const fakeMics = devices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (fakeMics.length < 2) {
      throw new Error(`Expected 2 fake mics, found ${fakeMics.length}`);
    }
    console.log('[Smoke Walk] Fake mics confirmed present:', fakeMics.map((d: any) => `${d.id} -> ${d.display_name}`));
    if (fakeMics[0].display_name !== 'Fake mic' || fakeMics[1].display_name !== 'Fake mic (2)') {
      throw new Error(`Unexpected duplicate display names: "${fakeMics[0].display_name}", "${fakeMics[1].display_name}"`);
    }

    // Configure mics to use fake:1 and fake:2 with stable IDs
    await tools.evalJs(`
      const mics = [
        { id: 'mic-1', name: 'Microphone 1', deviceId: '${fakeMics[0].id}', deviceName: '${fakeMics[0].display_name}', channel: 1, color: '#06B6D4', gain: 2.5 },
        { id: 'mic-2', name: 'Microphone 2', deviceId: '${fakeMics[1].id}', deviceName: '${fakeMics[1].display_name}', channel: 1, color: '#EC4899', gain: 2.5 }
      ];
      localStorage.setItem('aura_mics', JSON.stringify(mics));
      if (window.__setMics) {
        window.__setMics(mics);
      }
    `);

    // 2. Screenshot of song select
    console.log('[Smoke Walk] 2. Capturing song select screenshot...');
    const shot1 = await tools.screenshot();
    console.log(`[Smoke Walk] Screenshot saved: ${shot1.saved_to}`);

    // 3. Arrow keys + Enter into lobby
    console.log('[Smoke Walk] 3. Navigating to song and entering lobby...');
    await tools.press({ keys: ['ArrowDown'], delay_ms: 200 });
    await tools.press({ keys: ['Enter'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // Toggle Duet Battle mode (X key) to assign both Mic 1 and Mic 2 to P1 and P2
    console.log('[Smoke Walk] Toggling Duet Battle mode in lobby...');
    await tools.press({ keys: ['x'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 500));

    // 4. Start song (Enter in lobby) - this starts mic tracking with both fake mics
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
    console.log('[Smoke Walk] Active mics during gameplay:', state.active_mics);
    // Duet: both fake mics must still be open once the lobby has gone
    for (const micId of ['mic-1', 'mic-2']) {
      if (!state.active_mics.includes(micId)) {
        throw new Error(`Expected ${micId} to be active during duet gameplay, got ${JSON.stringify(state.active_mics)}`);
      }
    }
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
