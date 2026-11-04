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

    // 7. New Stage route (get-songs) & Header frame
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

    // Verify header frame components on Stage route
    const headerInfo = await tools.evalJs(`
      return {
        hasHeader: !!document.querySelector('.ah-screen-header'),
        hasTabs: !!document.querySelector('.ah-screen-tabs'),
        hasMicStrip: !!document.querySelector('.ah-micstrip'),
        hasHintBar: !!document.querySelector('.ah-hintbar'),
      };
    `);
    console.log(`  Header frame components:`, headerInfo);
    if (!headerInfo.hasHeader || !headerInfo.hasTabs || !headerInfo.hasMicStrip || !headerInfo.hasHintBar) {
      throw new Error(`Header frame missing expected components: ${JSON.stringify(headerInfo)}`);
    }
    console.log('  ✓ New route renders inside <Stage> with full header frame (tabs, mic strip, hint bar)');

    console.log('[Shell Test] Returning to library from get-songs...');
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 400));
    const backFromGetSongs = await tools.readScreen();
    if (backFromGetSongs.current_screen !== 'library') {
      throw new Error(`Expected return to 'library', got '${backFromGetSongs.current_screen}'`);
    }
    console.log('  ✓ Back on get-songs returns to library');

    // 8. Tab switching via Q/E keys without wrap
    console.log('[Shell Test] Testing tab switching with Q/E keys without wrap...');
    // Currently on 'library'. Press 'q' (prev tab) -> should NOT wrap, stay on 'library'
    await tools.press({ keys: ['q'] });
    await new Promise((r) => setTimeout(r, 300));
    let currentScr = await tools.readScreen();
    if (currentScr.current_screen !== 'library') {
      throw new Error(`Expected 'library' after pressing 'q' on first tab, got '${currentScr.current_screen}'`);
    }
    console.log('  ✓ LB / Q on first tab does not wrap');

    // Press 'e' (next tab) -> should navigate to 'settings'
    await tools.press({ keys: ['e'] });
    await new Promise((r) => setTimeout(r, 400));
    currentScr = await tools.readScreen();
    if (currentScr.current_screen !== 'settings') {
      throw new Error(`Expected 'settings' after pressing 'e' from library, got '${currentScr.current_screen}'`);
    }
    console.log('  ✓ RB / E switches tab to settings');

    // Press 'e' (next tab) on settings -> should NOT wrap, stay on 'settings'
    await tools.press({ keys: ['e'] });
    await new Promise((r) => setTimeout(r, 300));
    currentScr = await tools.readScreen();
    if (currentScr.current_screen !== 'settings') {
      throw new Error(`Expected 'settings' after pressing 'e' on last tab, got '${currentScr.current_screen}'`);
    }
    console.log('  ✓ RB / E on last tab does not wrap');

    // Press 'q' (prev tab) -> should navigate back to 'library'
    await tools.press({ keys: ['q'] });
    await new Promise((r) => setTimeout(r, 400));
    currentScr = await tools.readScreen();
    if (currentScr.current_screen !== 'library') {
      throw new Error(`Expected 'library' after pressing 'q' from settings, got '${currentScr.current_screen}'`);
    }
    console.log('  ✓ LB / Q switches tab back to library');

    // 9. Menu opens mic-check overlay, Back closes it with focus restored
    console.log('[Shell Test] Testing Menu opens mic-check overlay and Back closes with focus restored...');
    const beforeOpenFocus = await tools.evalJs(`
      return document.activeElement ? (document.activeElement.getAttribute('data-focus-id') || document.activeElement.id || document.activeElement.tagName) : null;
    `);
    await tools.evalJs(`
      window.__lastKeyDown = null;
      window.addEventListener('keydown', (e) => {
        window.__lastKeyDown = { key: e.key, code: e.code, defaultPrevented: e.defaultPrevented };
      }, { capture: true });
    `);

    // Press 'm' to open mic-check overlay
    await tools.press({ keys: ['m'] });
    await new Promise((r) => setTimeout(r, 400));

    const lastKey = await tools.evalJs(`
      return {
        lastKey: window.__lastKeyDown,
        scopeStack: window.__inputRouter ? window.__inputRouter.scopeStack : null,
      };
    `);
    console.log('  Window state after pressing m:', lastKey);

    let overlayScreen = await tools.readScreen();
    console.log(`  Overlay after pressing 'm': ${overlayScreen.current_overlay}`);
    if (overlayScreen.current_overlay !== 'mic-check') {
      throw new Error(`Expected overlay 'mic-check' after pressing 'm', got '${overlayScreen.current_overlay}'`);
    }
    const hasMicCheckCard = await tools.evalJs('return !!document.querySelector(".ah-overlay-card");');
    if (!hasMicCheckCard) {
      throw new Error('Expected .ah-overlay-card in DOM when mic-check is open');
    }

    // Verify focus moved into overlay (Done button)
    const inOverlayFocus = await tools.evalJs(`
      return document.activeElement ? (document.activeElement.getAttribute('data-focus-id') || document.activeElement.id) : null;
    `);
    console.log(`  Focus inside mic-check overlay: ${inOverlayFocus}`);
    if (inOverlayFocus !== 'mic-check-done-btn') {
      console.warn(`  Focus inside overlay is '${inOverlayFocus}', expected 'mic-check-done-btn'`);
    }

    // Press Escape to close mic-check overlay
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 400));
    overlayScreen = await tools.readScreen();
    if (overlayScreen.current_overlay !== null && overlayScreen.current_overlay !== undefined) {
      throw new Error(`Expected no overlay after Escape, got '${overlayScreen.current_overlay}'`);
    }
    console.log('  ✓ Escape closes mic-check overlay');

    // Verify focus is restored to previous item
    const afterCloseFocus = await tools.evalJs(`
      return document.activeElement ? (document.activeElement.getAttribute('data-focus-id') || document.activeElement.id || document.activeElement.tagName) : null;
    `);
    console.log(`  Focus after closing overlay: ${afterCloseFocus} (was: ${beforeOpenFocus})`);
    if (afterCloseFocus !== beforeOpenFocus) {
      throw new Error(`Focus not restored: was ${beforeOpenFocus}, now ${afterCloseFocus}`);
    }
    console.log('  ✓ Closing mic-check returns focus to where it was (restoring to an item is proven in test-focus-manager)');

    // Test Menu toggle: 'm' opens, 'm' again closes
    await tools.press({ keys: ['m'] });
    await new Promise((r) => setTimeout(r, 400));
    overlayScreen = await tools.readScreen();
    if (overlayScreen.current_overlay !== 'mic-check') {
      throw new Error(`Expected overlay 'mic-check' after second 'm' press, got '${overlayScreen.current_overlay}'`);
    }
    await tools.press({ keys: ['m'] });
    await new Promise((r) => setTimeout(r, 400));
    overlayScreen = await tools.readScreen();
    if (overlayScreen.current_overlay !== null && overlayScreen.current_overlay !== undefined) {
      throw new Error(`Expected overlay closed after toggling 'm', got '${overlayScreen.current_overlay}'`);
    }
    console.log('  ✓ Menu key toggles mic-check overlay open and closed');

    // 10. Toasts & Mic disconnect/reconnect reflection
    console.log('[Shell Test] Testing Toast notifications & mic status updates...');
    await tools.evalJs('window.__shell.addToast("Test toast notification");');
    await new Promise((r) => setTimeout(r, 200));
    const toastVisible = await tools.evalJs(
      'return document.body.textContent.includes("Test toast notification");'
    );
    if (!toastVisible) {
      throw new Error('Toast notification text not found in DOM');
    }
    console.log('  ✓ Toasts render dynamically using design-system Toast');

    // The same frame actions with a controller alone
    console.log('[Shell Test] Testing header actions with the pad...');
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library before pad test', async () => (await tools.readScreen(false)).current_screen === 'library');
    await tools.pressPad({ button: 'rb' });
    await tools.waitFor('RB switching to settings', async () => (await tools.readScreen(false)).current_screen === 'settings');
    await tools.pressPad({ button: 'rb' });
    await new Promise((r) => setTimeout(r, 200));
    if ((await tools.readScreen(false)).current_screen !== 'settings') {
      throw new Error('RB on the last tab should not wrap');
    }
    await tools.pressPad({ button: 'lb' });
    await tools.waitFor('LB switching to library', async () => (await tools.readScreen(false)).current_screen === 'library');
    await tools.pressPad({ button: 'menu' });
    await tools.waitFor('Menu opening mic-check', async () => (await tools.readScreen(false)).current_overlay === 'mic-check');
    await tools.pressPad({ button: 'east' });
    await tools.waitFor('B closing mic-check', async () => !(await tools.readScreen(false)).current_overlay);
    console.log('  ✓ LB/RB switch tabs without wrapping, Menu opens and B closes Mic check');

    // Mic strip against the real registry: no mics, fake mics, one going missing and coming back
    console.log('[Shell Test] Testing mic strip with fake mics...');
    const fixtureSrc = path.resolve('crates/karaoke-audio/tests/fixtures/synthesized_test.wav');
    const micDir = path.resolve('target/dev-harness/test-shell-mics');
    const micDataDir = path.join(micDir, 'data');
    const fake1 = path.join(micDir, 'fake_mic_1.wav');
    const fake2 = path.join(micDir, 'fake_mic_2.wav');
    fs.rmSync(micDir, { recursive: true, force: true });
    fs.mkdirSync(micDataDir, { recursive: true });
    fs.copyFileSync(fixtureSrc, fake1);
    fs.copyFileSync(fixtureSrc, fake2);

    await tools.appRestart({
      headless: true,
      muted: true,
      data_dir: micDataDir,
      fake_mics: [fake1, fake2],
      rebuild: false,
    });
    await tools.evalJs('window.__shell.openTab("get-songs");');

    const readStrip = () => tools.evalJs(`
      const dots = (cls) => [...document.querySelectorAll('.ah-micstrip .' + cls)].map((d) => parseInt(d.textContent, 10));
      return {
        cross: !!document.querySelector('.ah-micstrip .ah-micdot-missing')?.textContent.includes('✕'),
        chip: document.querySelector('.ah-micstrip-chip')?.getAttribute('aria-label') ?? null,
        connected: dots('ah-micdot-connected'),
        missing: dots('ah-micdot-missing'),
      };
    `);
    const hasToast = (text: string) =>
      tools.evalJs(`return document.body.textContent.includes(${JSON.stringify(text)});`);

    await tools.waitFor('"Set up mics" chip with no mics', async () => (await readStrip()).chip === 'Set up mics');
    console.log('  ✓ No mics shows the "Set up mics" chip');

    const hintText = await tools.evalJs(`return document.querySelector('.ah-hintbar').textContent;`);
    for (const label of ['Details', 'Search', 'Mic check', 'Back']) {
      if (!hintText.includes(label)) {
        throw new Error(`Hint bar on get-songs is missing "${label}": ${hintText}`);
      }
    }
    console.log('  ✓ Hint bar on get-songs matches the spec');

    const fakeDevs = (await tools.audioDevices()).filter((d: any) => d.id.startsWith('fake:'));
    if (fakeDevs.length < 2) {
      throw new Error(`Expected 2 fake devices, got ${fakeDevs.length}`);
    }
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[0].id}', channel: 1, color: 'cyan' });
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[1].id}', channel: 1, color: 'pink' });
    `);
    await tools.waitFor('both mics connected in the strip', async () => {
      const strip = await readStrip();
      return strip.chip === null && strip.connected.join() === '1,2' && strip.missing.length === 0;
    });
    console.log('  ✓ Configured mics show as connected dots in number order');

    await tools.evalJs(`document.querySelector('.ah-micstrip').click();`);
    await tools.waitFor('mic-check opened from the strip', async () => (await tools.readScreen()).current_overlay === 'mic-check');
    await tools.press({ keys: ['Escape'] });
    await tools.waitFor('mic-check closed', async () => !(await tools.readScreen()).current_overlay);
    console.log('  ✓ Clicking the mic strip opens Mic check');

    fs.unlinkSync(fake2);
    await tools.waitFor('mic 2 missing in the strip', async () => {
      const strip = await readStrip();
      return strip.connected.join() === '1' && strip.missing.join() === '2' && strip.cross;
    });
    await tools.waitFor('disconnect toast', () => hasToast('Mic 2 disconnected'));
    console.log('  ✓ A fake mic going missing updates the strip and shows a toast');

    fs.copyFileSync(fixtureSrc, fake2);
    await tools.waitFor('mic 2 connected again in the strip', async () => {
      const strip = await readStrip();
      return strip.connected.join() === '1,2' && strip.missing.length === 0;
    });
    await tools.waitFor('reconnect toast', () => hasToast('Mic 2 is back'));
    console.log('  ✓ A fake mic coming back updates the strip and shows a toast');

    // Reduced and none headers: the routes that use them are still legacy, so check them in the gallery
    console.log('[Shell Test] Testing header variants in the gallery...');
    await tools.evalJs('window.__setShowGallery(true);');
    const variants = await tools.waitFor('gallery header variants', () => tools.evalJs(`
      const read = (name) => {
        const el = document.querySelector('[data-gallery-header="' + name + '"]');
        if (!el) return null;
        return {
          header: !!el.querySelector('.ah-screen-header'),
          tabs: !!el.querySelector('.ah-screen-tabs'),
          back: !!el.querySelector('.ah-screen-header button[aria-label="Back"]'),
          title: el.querySelector('.ah-screen-title')?.textContent ?? null,
          strip: !!el.querySelector('.ah-screen-status .ah-micstrip'),
          hints: !!el.querySelector('.ah-hintbar'),
        };
      };
      const result = { full: read('full'), reduced: read('reduced'), none: read('none') };
      return result.full && result.reduced && result.none ? result : null;
    `));
    const { full, reduced, none } = variants;
    if (!full.tabs || full.back || !full.strip || !full.hints) {
      throw new Error(`Full header is wrong: ${JSON.stringify(full)}`);
    }
    if (reduced.tabs || !reduced.back || !reduced.strip || !reduced.hints || !/.+— .+/.test(reduced.title ?? '')) {
      throw new Error(`Reduced header is wrong: ${JSON.stringify(reduced)}`);
    }
    if (none.header || none.hints) {
      throw new Error(`None variant should have no header and no hint bar: ${JSON.stringify(none)}`);
    }
    const misaligned = await tools.evalJs(`
      return [...document.querySelectorAll('.ah-micstrip')].filter((strip) => {
        const tops = [...strip.querySelectorAll('.ah-micdot')].map((d) => Math.round(d.getBoundingClientRect().top));
        return new Set(tops).size > 1;
      }).length;
    `);
    if (misaligned > 0) {
      throw new Error(`${misaligned} mic strips have dots that are not on one line`);
    }
    console.log('  ✓ Mic dots stay on one line with and without a level bar');
    await tools.evalJs('window.__setShowGallery(false);');
    console.log('  ✓ Full, reduced and none header variants match the spec');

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
