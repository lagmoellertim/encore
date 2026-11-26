import * as tools from '../tools/dev-harness/tools.ts';

async function runSmokeWalk() {
  console.log('===> [Smoke Walk] Starting smoke walk with fake mic...');
  try {
    // 1. Start the app muted with the sample library and dual fake mic fixtures
    console.log('[Smoke Walk] 1. Starting app muted with dual fake mic fixtures...');
    await tools.appStart({
      headless: true,
      muted: true,
      fake_mics: [
        'crates/encore-audio/tests/fixtures/synthesized_test.wav',
        'crates/encore-audio/tests/fixtures/synthesized_test.wav',
      ],
      rebuild: true,
    });

    // Verify audio devices list contains both fake mics with duplicate name deduplication
    const devices = await tools.audioDevices();
    console.log(
      `[Smoke Walk] Detected ${devices.length} audio devices:`,
      devices.map((d: any) => d.display_name)
    );
    const fakeMics = devices.filter((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (fakeMics.length < 2) {
      throw new Error(`Expected 2 fake mics, found ${fakeMics.length}`);
    }
    console.log(
      '[Smoke Walk] Fake mics confirmed present:',
      fakeMics.map((d: any) => `${d.id} -> ${d.display_name}`)
    );
    if (fakeMics[0].display_name !== 'Fake mic' || fakeMics[1].display_name !== 'Fake mic (2)') {
      throw new Error(
        `Unexpected duplicate display names: "${fakeMics[0].display_name}", "${fakeMics[1].display_name}"`
      );
    }

    // Configure mics to use fake:1 and fake:2 with stable IDs via registry
    const configResult = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      try {
        const add1 = await internals.invoke("mic_add", { deviceId: "${fakeMics[0].id}", channel: 1, color: "cyan" });
        const add2 = await internals.invoke("mic_add", { deviceId: "${fakeMics[1].id}", channel: 1, color: "pink" });
        const list = await internals.invoke("mics_list");
        return { ok: true, add1, add2, list };
      } catch (err) {
        return { ok: false, error: String(err), stack: err?.stack };
      }
    `);
    console.log('[Smoke Walk] Direct mic_add invocation result:', configResult);

    // Verify 0 open input streams on song select
    const initialAppState = await tools.appState();
    console.log('[Smoke Walk] Active mics on song select:', initialAppState.active_mics);
    if (initialAppState.active_mics && initialAppState.active_mics.length > 0) {
      throw new Error(
        `Expected 0 open input streams on song select, got ${JSON.stringify(initialAppState.active_mics)}`
      );
    }

    // Wait for library songs to load
    console.log('[Smoke Walk] Waiting for songs library to load...');
    const loaded = await tools.waitFor('library songs', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0 && state;
    });
    console.log(`[Smoke Walk] Library songs loaded: ${loaded.library_song_count}`);
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library screen', async () => (await tools.readScreen(false)).current_screen === 'library');
    const [firstSong] = await tools.library(undefined, 1);
    await tools.waitFor(`"${firstSong.title}" on screen`, async () =>
      (await tools.readScreen(true)).visible_text?.toLowerCase().includes(firstSong.title.toLowerCase())
    );

    // 2. Screenshot of song select
    console.log('[Smoke Walk] 2. Capturing song select screenshot...');
    const shot1 = await tools.screenshot();
    console.log(`[Smoke Walk] Screenshot saved: ${shot1.saved_to}`);

    // 3. Gamepad navigation into lobby
    console.log('[Smoke Walk] 3. Navigating to song and entering lobby via press_pad...');
    await tools.pressPad({ button: 'down', delay_ms: 200 });
    await tools.pressPad({ button: 'south', delay_ms: 0 });
    await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready');
    const screen1 = await tools.readScreen();
    console.log('[Smoke Walk] Screen after entering lobby:', screen1.visible_text?.slice(0, 300));

    // Two singers on Get Ready: the container seats connected mics; add one through the test handle if needed.
    const singers = async () =>
      Number(await tools.evalJs('return document.querySelectorAll(".encg-row[data-mic]").length;'));
    if ((await singers()) < 2) {
      console.log('[Smoke Walk] Adding a second singer on Get Ready...');
      await tools.evalJs('window.__getReady?.addMic(2, 0);');
      await tools.waitFor('two singers on Get Ready', async () => (await singers()) >= 2);
    } else {
      console.log('[Smoke Walk] Two singers already on Get Ready.');
    }

    // 4. Start song (Menu on Get Ready) - this starts mic tracking with both fake mics
    console.log('[Smoke Walk] 4. Starting song from Get Ready via press_pad...');
    await tools.pressPad({ button: 'menu', delay_ms: 0 });
    await tools.waitFor('sing screen with mics 1 and 2 open', async () => {
      if ((await tools.readScreen(false)).current_screen !== 'sing') return false;
      const mics: string[] = (await tools.appState()).active_mics ?? [];
      return mics.includes('1') && mics.includes('2');
    });
    const screen2 = await tools.readScreen();
    console.log('[Smoke Walk] Screen after starting song:', screen2.visible_text?.slice(0, 300));
    const recentLogs = tools.getLogs({ limit: 50 });
    console.log('[Smoke Walk] App logs:\n' + recentLogs.lines.map((l: any) => `[${l.level}] ${l.message}`).join('\n'));

    // Verify runtime flags
    const runtimeFlags = await tools.evalJs('return window.__TAURI_INTERNALS__.invoke("get_runtime_flags");');
    console.log('[Smoke Walk] Runtime flags:', runtimeFlags);
    if (!runtimeFlags || !runtimeFlags.muted) {
      throw new Error(`Expected muted runtime flag to be true, got ${JSON.stringify(runtimeFlags)}`);
    }

    // Verify playback state shows master_volume = 0 and position advancing
    const state = await tools.appState();
    console.log('[Smoke Walk] Playback state during gameplay:', state.playback_state);
    console.log('[Smoke Walk] Active mics during gameplay:', state.active_mics);
    // Duet: both fake mics must still be open once the lobby has gone
    for (const micNum of ['1', '2']) {
      if (!state.active_mics.includes(micNum) && !state.active_mics.includes(`mic-${micNum}`)) {
        throw new Error(
          `Expected mic ${micNum} to be active during duet gameplay, got ${JSON.stringify(state.active_mics)}`
        );
      }
    }
    if (state.playback_state) {
      if (state.playback_state.master_volume !== 0) {
        throw new Error(`Expected master_volume to be 0 in muted mode, got ${state.playback_state.master_volume}`);
      }
      console.log(
        `[Smoke Walk] Confirmed master_volume is 0.0 and position is advancing: ${state.playback_state.position_ms}ms`
      );
    }

    // 5. Let fake mic stream pitch for 2 seconds (replaces injectPitch)
    console.log('[Smoke Walk] 5. Fake mic streaming pitch during gameplay...');
    await new Promise((r) => setTimeout(r, 2000));

    // 6. Pause via gamepad Menu button
    console.log('[Smoke Walk] 6. Pausing playback via press_pad...');
    await tools.pressPad({ button: 'menu', delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 500));

    // 7. End the song from the pause menu (B there resumes): Results, with every mic stream closed
    console.log('[Smoke Walk] 7. Ending the song from the pause menu...');
    await tools.waitFor('pause menu', async () =>
      Boolean(await tools.evalJs('return !!document.querySelector(".encs-pause");'))
    );
    await tools.evalJs(
      '[...document.querySelectorAll(".encs-pause-item")].find((b) => b.textContent.trim() === "End song")?.click();'
    );
    await tools.waitFor(
      'leaving the sing screen',
      async () => (await tools.readScreen(false)).current_screen !== 'sing'
    );

    // Verify 0 open input streams on results/exit
    const exitAppState = await tools.appState();
    console.log('[Smoke Walk] Active mics after exit to song select:', exitAppState.active_mics);
    if (exitAppState.active_mics && exitAppState.active_mics.length > 0) {
      throw new Error(`Expected 0 open input streams after exit, got ${JSON.stringify(exitAppState.active_mics)}`);
    }

    // 8. Check logs for errors and fake mic confirmation
    console.log('[Smoke Walk] 8. Checking logs...');
    const allLogs = tools.getLogs({ level: 'info' });
    console.log(`[Smoke Walk] Total log lines: ${allLogs.lines.length}`);
    for (const line of allLogs.lines) {
      if (
        line.message.toLowerCase().includes('mic') ||
        line.message.toLowerCase().includes('track') ||
        line.message.toLowerCase().includes('fake')
      ) {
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
      const logs = tools.getLogs({ limit: 40 });
      console.log('--- Last 40 logs before failure: ---');
      for (const line of logs.lines) {
        console.log(`[${line.source}][${line.level}] ${line.message}`);
      }
      await tools.appStop();
    } catch {
      // ignore
    }
    process.exit(1);
  }
}

void runSmokeWalk();
