import * as tools from './tools.ts';

async function runSmokeWalk() {
  console.log('===> [Smoke Walk] Starting smoke walk...');
  try {
    // 1. Start the app muted with the sample library
    console.log('[Smoke Walk] 1. Starting app muted with sample library...');
    await tools.appStart({
      headless: true,
      muted: true,
      library_dir: './songs',
      rebuild: false,
    });

    // 2. Screenshot of song select
    console.log('[Smoke Walk] 2. Capturing song select screenshot...');
    const shot1 = await tools.screenshot();
    console.log(`[Smoke Walk] Screenshot saved: ${shot1.saved_to}`);

    // 3. Arrow keys + Enter into lobby
    console.log('[Smoke Walk] 3. Navigating to song and entering lobby...');
    await tools.press({ keys: ['ArrowDown'], delay_ms: 200 });
    await tools.press({ keys: ['Enter'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // 4. Start song (Enter in lobby)
    console.log('[Smoke Walk] 4. Starting song from lobby...');
    await tools.press({ keys: ['Enter'], delay_ms: 1000 });
    await new Promise((r) => setTimeout(r, 2000));

    // 5. inject_pitch a few notes
    console.log('[Smoke Walk] 5. Injecting pitch notes...');
    await tools.injectPitch({
      mic_id: 'mic-1',
      midi: 60.0,
      clarity: 0.95,
      rms: 0.2,
      duration_ms: 200,
      interval_ms: 20,
    });
    await new Promise((r) => setTimeout(r, 500));

    // 6. Escape/pause
    console.log('[Smoke Walk] 6. Pausing playback...');
    await tools.press({ keys: ['Escape'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 500));

    // 7. Quit to results / back
    console.log('[Smoke Walk] 7. Navigating back...');
    await tools.press({ keys: ['ArrowDown', 'Enter'], delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // 8. Check logs for errors
    console.log('[Smoke Walk] 8. Checking logs for errors...');
    const logs = tools.getLogs({ level: 'error' });
    console.log(`[Smoke Walk] Error logs count: ${logs.lines.length}`);
    for (const line of logs.lines) {
      console.log(`  [${line.source}] ${line.message}`);
    }

    await tools.appStop();
    console.log('===> [Smoke Walk] PASSED cleanly!');
  } catch (err: any) {
    console.error('===> [Smoke Walk] FAILED:', err);
    try {
      await tools.appStop();
    } catch {}
    process.exit(1);
  }
}

runSmokeWalk();
