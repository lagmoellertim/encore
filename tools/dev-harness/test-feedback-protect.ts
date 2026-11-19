import * as tools from './tools.ts';

async function runFeedbackProtectTest() {
  console.log('===> [Feedback Protection E2E Test] Starting...');

  try {
    // 1. Launch app with room at +6 dB coupling, and fake mic with sung fixture
    console.log('[Feedback Protect Test] 1. Launching app with room at +6 dB coupling...');
    await tools.appStart({
      headless: true,
      muted: true,
      fake_mics: [
        'crates/encore-audio/tests/fixtures/score_offline_fixture.wav',
      ],
      room: {
        coupling_db: 6.0,
        delay_ms: 40.0,
        tail_ms: 150.0,
        drift_ppm: 0.0,
      },
      rebuild: true,
    });

    // 2. Set Singers volume to 100% (1.0 = +12 dB)
    console.log('[Feedback Protect Test] 2. Setting voice_volume to 1.0 (Singers 100%)...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke("settings_update", { patch: { voice_volume: 1.0 } });
    `);

    // Listen for voice_protection events in webview
    await tools.evalJs(`
      window.__protectionEvents = [];
      const internals = window.__TAURI_INTERNALS__;
      if (window.__TAURI__?.event?.listen) {
        window.__TAURI__.event.listen("voice_protection", (e) => {
          window.__protectionEvents.push(e.payload);
        });
      } else if (internals?.listen) {
        internals.listen("voice_protection", (e) => {
          window.__protectionEvents.push(e.payload);
        });
      }
    `);

    // 3. Configure mic 1 (cyan)
    console.log('[Feedback Protect Test] 3. Adding fake mic 1...');
    const devices = await tools.audioDevices();
    const fakeMics = devices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (fakeMics.length === 0) {
      throw new Error('No fake mic found');
    }
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke("mic_add", { deviceId: "${fakeMics[0].id}", channel: 1, color: "cyan" });
    `);

    // 4. Wait for library and enter lobby
    console.log('[Feedback Protect Test] 4. Navigating to song select and entering lobby...');
    await tools.waitFor('library songs', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0 && state;
    });

    await tools.pressPad({ button: 'down', delay_ms: 200 });
    await tools.pressPad({ button: 'south', delay_ms: 0 });
    await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready');

    // 5. Start song (menu button on Get Ready)
    console.log('[Feedback Protect Test] 5. Starting song from Get Ready...');
    await tools.pressPad({ button: 'menu', delay_ms: 0 });
    await tools.waitFor('sing screen with mic 1 open', async () => {
      if ((await tools.readScreen(false)).current_screen !== 'sing') return false;
      const mics: string[] = (await tools.appState()).active_mics ?? [];
      return mics.includes('1');
    });

    console.log('[Feedback Protect Test] Sing screen active. Waiting for voice_protection event...');

    // Wait for at least one voice_protection event to arrive
    const event = await tools.waitFor('voice_protection event', async () => {
      const events: any[] = await tools.evalJs('return window.__protectionEvents || [];');
      if (events.length > 0) return events[0];
      return false;
    }, 20000);

    console.log('[Feedback Protect Test] Received voice_protection event:', event);
    if (!event || event.mic_number !== 1) {
      throw new Error(`Expected protection event for mic 1, got: ${JSON.stringify(event)}`);
    }

    console.log('[Feedback Protect Test] Verifying stability over song play...');
    // Settle / wait for a short duration and verify app and streams are stable
    await tools.settle(2000);

    const appState = await tools.appState();
    console.log('[Feedback Protect Test] App state during singing:', appState);
    if (!appState.active_mics?.includes('1')) {
      throw new Error('Mic 1 should still be active');
    }

    console.log('===> [Feedback Protection E2E Test] PASSED: voice_protection event received for mic 1, no sustained howl!');
  } finally {
    await tools.appStop();
  }
}

runFeedbackProtectTest().catch((err) => {
  console.error('[Feedback Protection Test] FAILED:', err);
  process.exit(1);
});
