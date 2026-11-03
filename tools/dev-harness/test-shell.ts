import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

async function runShellTests() {
  console.log('===> [Shell & Navigation Test] Starting verification...');

  // 1. Verify App.tsx line count < 80 lines
  const appTsxPath = path.resolve('apps/desktop/src/App.tsx');
  const appTsxContent = fs.readFileSync(appTsxPath, 'utf8');
  const lineCount = appTsxContent.split('\n').length;
  console.log(`[Shell Test] App.tsx line count: ${lineCount}`);
  if (lineCount >= 80) {
    throw new Error(`App.tsx exceeds 80 lines (${lineCount} lines)`);
  }
  console.log('  ✓ App.tsx < 80 lines verified');

  try {
    // 2. Launch app
    console.log('[Shell Test] Launching app instance...');
    await tools.appStart({
      headless: true,
      muted: true,
      rebuild: true,
    });

    // 3. Initial state
    console.log('[Shell Test] Verifying initial screen state...');
    const initialScreen = await tools.readScreen();
    console.log(`  Initial screen: ${initialScreen.current_screen}, overlay: ${initialScreen.current_overlay}`);
    if (initialScreen.current_screen !== 'library') {
      throw new Error(`Expected initial screen 'library', got '${initialScreen.current_screen}'`);
    }
    if (initialScreen.current_overlay !== null && initialScreen.current_overlay !== undefined) {
      throw new Error(`Expected no overlay on startup, got '${initialScreen.current_overlay}'`);
    }
    console.log('  ✓ Initial screen is library without overlays');

    // 4. Tab navigation & Back
    console.log('[Shell Test] Testing tab navigation to settings...');
    await tools.evalJs('window.__shell.openTab("settings");');
    await new Promise((r) => setTimeout(r, 300));
    const settingsScreen = await tools.readScreen();
    console.log(`  Screen after openTab('settings'): ${settingsScreen.current_screen}`);
    if (settingsScreen.current_screen !== 'settings') {
      throw new Error(`Expected screen 'settings', got '${settingsScreen.current_screen}'`);
    }

    console.log('[Shell Test] Testing Back from settings -> library...');
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 300));
    const backScreen = await tools.readScreen();
    console.log(`  Screen after Back: ${backScreen.current_screen}`);
    if (backScreen.current_screen !== 'library') {
      throw new Error(`Expected screen 'library', got '${backScreen.current_screen}'`);
    }
    console.log('  ✓ Back on settings returns to library');

    console.log('[Shell Test] Testing Back on library does nothing...');
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 200));
    const libraryScreenAfterBack = await tools.readScreen();
    if (libraryScreenAfterBack.current_screen !== 'library') {
      throw new Error(`Back on library should stay on library, got '${libraryScreenAfterBack.current_screen}'`);
    }
    console.log('  ✓ Back on library does nothing (concept §9)');

    // 5. Overlay stack navigation
    console.log('[Shell Test] Testing overlay stack push and pop...');
    await tools.evalJs('window.__shell.pushOverlay("search");');
    await new Promise((r) => setTimeout(r, 300));
    const searchOverlayScreen = await tools.readScreen();
    console.log(`  Current overlay after pushing search: ${searchOverlayScreen.current_overlay}`);
    if (searchOverlayScreen.current_overlay !== 'search') {
      throw new Error(`Expected overlay 'search', got '${searchOverlayScreen.current_overlay}'`);
    }
    if (searchOverlayScreen.current_screen !== 'library') {
      throw new Error(`Current screen should remain 'library', got '${searchOverlayScreen.current_screen}'`);
    }

    console.log('[Shell Test] Pushing secondary overlay (mic-check)...');
    await tools.evalJs('window.__shell.pushOverlay("mic-check");');
    await new Promise((r) => setTimeout(r, 300));
    const micCheckOverlayScreen = await tools.readScreen();
    console.log(`  Top overlay after pushing mic-check: ${micCheckOverlayScreen.current_overlay}`);
    if (micCheckOverlayScreen.current_overlay !== 'mic-check') {
      throw new Error(`Expected top overlay 'mic-check', got '${micCheckOverlayScreen.current_overlay}'`);
    }

    console.log('[Shell Test] Popping mic-check via Back action...');
    await tools.evalJs('window.__shell.back();');
    await new Promise((r) => setTimeout(r, 300));
    const afterFirstPopScreen = await tools.readScreen();
    console.log(`  Overlay after first pop: ${afterFirstPopScreen.current_overlay}`);
    if (afterFirstPopScreen.current_overlay !== 'search') {
      throw new Error(`Expected overlay 'search', got '${afterFirstPopScreen.current_overlay}'`);
    }

    console.log('[Shell Test] Popping search via Back action...');
    await tools.evalJs('window.__shell.back();');
    await new Promise((r) => setTimeout(r, 300));
    const afterSecondPopScreen = await tools.readScreen();
    console.log(`  Overlay after second pop: ${afterSecondPopScreen.current_overlay}`);
    if (afterSecondPopScreen.current_overlay !== null && afterSecondPopScreen.current_overlay !== undefined) {
      throw new Error(`Expected null overlay, got '${afterSecondPopScreen.current_overlay}'`);
    }
    console.log('  ✓ Overlay stack operates LIFO; Back always pops top overlay first');

    // 6. Get-Ready route
    console.log('[Shell Test] Testing Get-Ready route transition...');
    await tools.evalJs(`
      const songs = window.__shell.songs;
      const testSong = songs && songs.length > 0 ? songs[0] : {
        id: "test-song",
        title: "Test Song",
        artist: "Test Artist",
        parts: 1,
        duration_ms: 120000,
        has_video: false,
        is_duet: false,
        path: ""
      };
      window.__shell.openGetReady(testSong.id, testSong);
    `);
    await new Promise((r) => setTimeout(r, 500));
    const getReadyScreen = await tools.readScreen();
    console.log(`  Current screen in get-ready: ${getReadyScreen.current_screen}`);
    if (getReadyScreen.current_screen !== 'get-ready') {
      throw new Error(`Expected screen 'get-ready', got '${getReadyScreen.current_screen}'`);
    }

    console.log('[Shell Test] Testing Back from get-ready -> library...');
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 500));
    const afterGetReadyBack = await tools.readScreen();
    if (afterGetReadyBack.current_screen !== 'library') {
      throw new Error(`Expected return to 'library', got '${afterGetReadyBack.current_screen}'`);
    }
    console.log('  ✓ Get-ready enters and exits cleanly back to library');

    // 7. New Stage route (get-songs)
    console.log('[Shell Test] Testing new Stage route rendering (get-songs)...');
    await tools.evalJs('window.__shell.openTab("get-songs");');
    await new Promise((r) => setTimeout(r, 400));
    const getSongsScreen = await tools.readScreen();
    console.log(`  Current screen in get-songs: ${getSongsScreen.current_screen}`);
    if (getSongsScreen.current_screen !== 'get-songs') {
      throw new Error(`Expected screen 'get-songs', got '${getSongsScreen.current_screen}'`);
    }
    const hasStage = await tools.evalJs('return !!document.querySelector("[data-screen-type=\\"new-stage\\"]");');
    if (!hasStage) {
      throw new Error('Expected new route to render inside Stage with data-screen-type="new-stage"');
    }
    console.log('  ✓ New route renders inside <Stage> with slots');

    console.log('[Shell Test] Returning to library from get-songs...');
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 400));
    const backFromGetSongs = await tools.readScreen();
    if (backFromGetSongs.current_screen !== 'library') {
      throw new Error(`Expected return to 'library', got '${backFromGetSongs.current_screen}'`);
    }
    console.log('  ✓ Back on get-songs returns to library');

    // 8. Toasts
    console.log('[Shell Test] Testing Toast notifications...');
    await tools.evalJs('window.__shell.addToast("Test toast notification");');
    await new Promise((r) => setTimeout(r, 200));
    const toastVisible = await tools.evalJs(
      'return document.body.textContent.includes("Test toast notification");'
    );
    if (!toastVisible) {
      throw new Error('Toast notification text not found in DOM');
    }
    console.log('  ✓ Toasts render dynamically');

    await tools.appStop();
    console.log('===> [Shell & Navigation Test] ALL CHECKS PASSED cleanly!');
  } catch (err: any) {
    console.error('===> [Shell & Navigation Test] FAILED:', err);
    try {
      await tools.appStop();
    } catch {}
    process.exit(1);
  }
}

runShellTests();
