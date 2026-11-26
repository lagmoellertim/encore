import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

async function runSelfTest() {
  console.log('===> [Dev Harness Self-Test] Starting test sequence...');
  const startMs = Date.now();

  try {
    // 1. app_start
    console.log('[Dev Harness] 1. Testing app_start...');
    const startRes = await tools.appStart({
      headless: true,
      muted: true,
      rebuild: true,
    });
    console.log(
      `[Dev Harness] App started with PID ${startRes.pid} on port ${startRes.port} (${startRes.startup_time_ms}ms)`
    );
    if (!startRes.pid || !startRes.port) {
      throw new Error('app_start did not return valid pid or port');
    }

    // 2. read_screen
    console.log('[Dev Harness] 2. Testing read_screen...');
    const screen = await tools.readScreen(true);
    console.log(
      `[Dev Harness] Screen title: "${screen.title}", viewport: ${screen.viewport.width}x${screen.viewport.height}`
    );
    if (!screen.title || !screen.title.includes('Encore')) {
      throw new Error(`Unexpected screen title: "${screen.title}"`);
    }

    // 3. press
    console.log('[Dev Harness] 3. Testing press...');
    await tools.evalJs(`
      window.__keysSeen = [];
      window.addEventListener('keydown', (e) => window.__keysSeen.push((e.ctrlKey ? 'Control+' : '') + e.key), true);
    `);
    const pressRes = await tools.press({ keys: ['x', 'x', 'Control+k'] });
    if (!pressRes.ok) {
      throw new Error('press failed');
    }
    const keysSeen = (await tools.evalJs(
      'return window.__keysSeen.filter((k) => !k.endsWith("Control"));'
    )) as string[];
    if (JSON.stringify(keysSeen) !== JSON.stringify(['x', 'x', 'Control+k'])) {
      throw new Error(`press should send keys in order with chords held, the app saw ${JSON.stringify(keysSeen)}`);
    }
    console.log('[Dev Harness] Pressed keys successfully');

    // 3b. press_pad
    console.log('[Dev Harness] 3b. Testing press_pad...');
    const padRes = await tools.pressPad({ button: 'down' });
    if (!padRes.ok) {
      throw new Error('press_pad failed');
    }
    console.log('[Dev Harness] Pressed gamepad button successfully');

    // 4. screenshot
    console.log('[Dev Harness] 4. Testing screenshot...');
    const shot = await tools.screenshot();
    console.log(`[Dev Harness] Captured screenshot: ${shot.size_bytes} bytes at ${shot.saved_to}`);
    if (shot.size_bytes < 1000) {
      throw new Error(`Screenshot size suspiciously small: ${shot.size_bytes} bytes`);
    }

    // 5. eval_js
    console.log('[Dev Harness] 5. Testing eval_js...');
    const evalRes = await tools.evalJs('return 1 + 1;');
    console.log(`[Dev Harness] eval_js result: ${evalRes}`);
    if (evalRes !== 2) {
      throw new Error(`eval_js returned ${evalRes}, expected 2`);
    }

    // 5b. app_state & inject_pitch
    console.log('[Dev Harness] Testing app_state...');
    const stateRes = await tools.appState();
    console.log(`[Dev Harness] app_state result:`, JSON.stringify(stateRes));
    if (!stateRes || typeof stateRes.library_song_count !== 'number') {
      throw new Error(`app_state returned invalid data: ${JSON.stringify(stateRes)}`);
    }

    console.log('[Dev Harness] Testing inject_pitch...');
    const pitchRes = await tools.injectPitch({
      mic_id: 'mic-1',
      midi: 60.0,
      duration_ms: 50,
      interval_ms: 10,
    });
    console.log(`[Dev Harness] inject_pitch result:`, pitchRes);
    if (pitchRes.packets_sent < 1) {
      throw new Error('inject_pitch failed to send packets');
    }

    console.log('[Dev Harness] Testing record_voice_sample & save_pitch_debug_trace...');
    const voiceRes = await tools.recordVoiceSample(0.1);
    console.log(`[Dev Harness] record_voice_sample result:`, voiceRes);
    if (!voiceRes.wav_path || !voiceRes.wav_path.includes('/debug/debug_singing_')) {
      throw new Error(`Expected wav_path containing /debug/debug_singing_, got: ${voiceRes.wav_path}`);
    }

    const outputRes = await tools.recordOutputSample(0.1);
    console.log(`[Dev Harness] record_output_sample result:`, outputRes);
    if (!outputRes.wav_path || !outputRes.wav_path.includes('/debug/debug_output_')) {
      throw new Error(`Expected wav_path containing /debug/debug_output_, got: ${outputRes.wav_path}`);
    }

    const traceRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('save_pitch_debug_trace', { traceJson: '{"test": true}' });
    `)) as string;
    console.log(`[Dev Harness] save_pitch_debug_trace result:`, traceRes);
    if (!traceRes || !traceRes.includes('/debug/debug_pitch_trace_')) {
      throw new Error(`Expected traceRes containing /debug/debug_pitch_trace_, got: ${traceRes}`);
    }

    // 5c. preview_play with key shift & preview_set_key
    console.log('[Dev Harness] Testing preview_play with key_shift and preview_set_key...');
    const invalidPlayRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_play', {
        audioPath: 'nonexistent.wav',
        vocalsPath: null,
        startMs: 0,
        keyShift: 10
      }).then(() => 'unexpected_success').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    console.log('[Dev Harness] preview_play with out-of-range key_shift returned:', invalidPlayRes);
    if (!invalidPlayRes || !invalidPlayRes.includes('invalid_argument')) {
      throw new Error(`Expected invalid_argument for key_shift: 10, got: ${invalidPlayRes}`);
    }

    const invalidSetKeyRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_set_key', {
        keyShift: -7
      }).then(() => 'unexpected_success').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    console.log('[Dev Harness] preview_set_key with out-of-range key_shift returned:', invalidSetKeyRes);
    if (!invalidSetKeyRes || !invalidSetKeyRes.includes('invalid_argument')) {
      throw new Error(`Expected invalid_argument for key_shift: -7, got: ${invalidSetKeyRes}`);
    }

    // Test preview_set_key when idle (valid range -6..=6, returns Ok(()))
    const idleSetKeyRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_set_key', {
        keyShift: 2
      }).then(() => 'ok').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    if (idleSetKeyRes !== 'ok') {
      throw new Error(`Expected ok for preview_set_key when idle, got: ${idleSetKeyRes}`);
    }

    // Test real audio preview with key_shift and mid-stream retuning
    const fixtureAudioPath = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
    const playWithKeyRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_play', {
        audioPath: ${JSON.stringify(fixtureAudioPath)},
        vocalsPath: null,
        startMs: 0,
        keyShift: 3
      }).then(() => 'ok').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    console.log('[Dev Harness] preview_play with keyShift: 3 returned:', playWithKeyRes);
    if (playWithKeyRes !== 'ok') {
      throw new Error(`Expected ok for preview_play with keyShift: 3, got: ${playWithKeyRes}`);
    }

    // Retune mid-stream via preview_set_key
    await new Promise((r) => setTimeout(r, 100));
    const retuneRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_set_key', {
        keyShift: -2
      }).then(() => 'ok').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    console.log('[Dev Harness] preview_set_key to -2 mid-stream returned:', retuneRes);
    if (retuneRes !== 'ok') {
      throw new Error(`Expected ok for preview_set_key to -2, got: ${retuneRes}`);
    }

    // Change vocal volume mid-stream via preview_set_vocal_volume
    const volRes = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_set_vocal_volume', {
        volume: 0.5
      }).then(() => 'ok').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    console.log('[Dev Harness] preview_set_vocal_volume to 0.5 mid-stream returned:', volRes);
    if (volRes !== 'ok') {
      throw new Error(`Expected ok for preview_set_vocal_volume to 0.5, got: ${volRes}`);
    }

    await new Promise((r) => setTimeout(r, 100));
    const stopResPreview = (await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('preview_stop')
        .then(() => 'ok').catch(e => e.code || e.message || JSON.stringify(e));
    `)) as string;
    if (stopResPreview !== 'ok') {
      throw new Error(`Expected ok for preview_stop, got: ${stopResPreview}`);
    }

    // 6. logs
    console.log('[Dev Harness] 6. Testing logs...');
    const logsRes = tools.getLogs({ limit: 50 });
    console.log(`[Dev Harness] Retrieved ${logsRes.lines.length} log lines (next cursor: ${logsRes.next_cursor})`);
    if (logsRes.lines.length === 0) {
      throw new Error('Logs buffer is unexpectedly empty');
    }

    // 7. app_restart
    console.log('[Dev Harness] 7. Testing app_restart...');
    const restartRes = await tools.appRestart({
      headless: true,
      muted: true,
      rebuild: false,
    });
    console.log(`[Dev Harness] App restarted with PID ${restartRes.pid} on port ${restartRes.port}`);
    if (!restartRes.pid || !restartRes.port) {
      throw new Error('app_restart did not return valid pid or port');
    }

    // 8. app_stop
    console.log('[Dev Harness] 8. Testing app_stop...');
    const stopRes = await tools.appStop();
    console.log(`[Dev Harness] App stopped with exit code: ${stopRes.exit_code}`);

    const status = tools.appStatus();
    if (status.running) {
      throw new Error('App is still running after app_stop');
    }

    console.log(`===> [Dev Harness Self-Test] PASSED in ${Date.now() - startMs}ms!`);
  } catch (err: any) {
    console.error(`===> [Dev Harness Self-Test] FAILED:`, err);
    try {
      await tools.appStop();
    } catch {
      // ignore
    }
    process.exit(1);
  }
}

void runSelfTest();
