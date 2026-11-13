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

    console.log('[Shell Test] Testing Back from settings -> library (rows -> sections -> library per doc-27)...');
    await tools.press({ keys: ['Escape'] }); // rows -> sections
    await new Promise((r) => setTimeout(r, 200));
    await tools.press({ keys: ['Escape'] }); // sections -> library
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

    console.log('[Shell Test] Pushing secondary overlay (players)...');
    await tools.evalJs('window.__shell.pushOverlay("players");');
    await new Promise((r) => setTimeout(r, 300));
    const micCheckOverlayScreen = await tools.readScreen();
    console.log(`  Top overlay after pushing players: ${micCheckOverlayScreen.current_overlay}`);
    if (micCheckOverlayScreen.current_overlay !== 'players') {
      throw new Error(`Expected top overlay 'players', got '${micCheckOverlayScreen.current_overlay}'`);
    }

    console.log('[Shell Test] Popping players via Back action...');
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

    // 7. Settings renders inside Stage with a Back + title header and no tabs
    console.log('[Shell Test] Testing Settings header frame...');
    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings open', async () => (await tools.readScreen(false)).current_screen === 'settings');
    const hasStage = await tools.evalJs('return !!document.querySelector("[data-screen-type=\\"new-stage\\"]");');
    if (!hasStage) {
      throw new Error('Expected Settings to render inside Stage with data-screen-type="new-stage"');
    }
    const headerInfo = await tools.evalJs(`
      return {
        hasHeader: !!document.querySelector('.ah-screen-header'),
        hasTabs: !!document.querySelector('.ah-screen-tabs'),
        title: document.querySelector('.ah-screen-title')?.textContent ?? '',
        hasBack: !!document.querySelector('.ah-screen-header [aria-label="Back"]'),
        hasMicStrip: !!document.querySelector('.ah-micstrip'),
        hasHintBar: !!document.querySelector('.ah-hintbar'),
      };
    `);
    console.log(`  Header frame components:`, headerInfo);
    if (!headerInfo.hasHeader || headerInfo.hasTabs || !headerInfo.hasBack || !headerInfo.title.includes('Settings') || headerInfo.hasMicStrip || !headerInfo.hasHintBar) {
      throw new Error(`Settings header is not Back + title without tabs or mic strip: ${JSON.stringify(headerInfo)}`);
    }
    for (const key of ['q', 'e']) {
      await tools.press({ keys: [key] });
      await new Promise((r) => setTimeout(r, 200));
      if ((await tools.readScreen(false)).current_screen !== 'settings') {
        throw new Error(`${key.toUpperCase()} on Settings should not switch screens`);
      }
    }
    console.log('  ✓ Settings has Back + title, no tabs or mic strip, and Q/E do not switch screens');

    console.log('[Shell Test] Returning to library from settings...');
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library after settings', async () => (await tools.readScreen(false)).current_screen === 'library');

    // 8. Shelf switching via Q/E keys without wrap on library
    console.log('[Shell Test] Testing shelf switching with Q/E keys without wrap on library...');
    // Currently on 'library' at shelf 0 ('All songs'). Press 'q' (prev shelf) -> should NOT wrap, stay on shelf 0
    await tools.press({ keys: ['q'] });
    await new Promise((r) => setTimeout(r, 300));
    let activeShelfIdx = await tools.evalJs('return window.__libraryState ? window.__libraryState.shelfIndex : null;');
    console.log('  Active shelf index after pressing q on first shelf:', activeShelfIdx);
    if (activeShelfIdx !== 0) {
      throw new Error(`Expected shelf index 0 after pressing 'q' on first shelf, got '${activeShelfIdx}'`);
    }
    console.log('  ✓ LB / Q on first shelf does not wrap');

    // Press 'e' (next shelf) -> should navigate to shelf 1 ('Favorites')
    await tools.press({ keys: ['e'] });
    await new Promise((r) => setTimeout(r, 400));
    activeShelfIdx = await tools.evalJs('return window.__libraryState ? window.__libraryState.shelfIndex : null;');
    console.log('  Active shelf index after pressing e:', activeShelfIdx);
    if (activeShelfIdx !== 1) {
      throw new Error(`Expected shelf index 1 after pressing 'e', got '${activeShelfIdx}'`);
    }
    console.log('  ✓ RB / E switches shelf to Favorites');

    // Press 'q' (prev shelf) -> should navigate back to shelf 0 ('All songs')
    await tools.press({ keys: ['q'] });
    await new Promise((r) => setTimeout(r, 400));
    activeShelfIdx = await tools.evalJs('return window.__libraryState ? window.__libraryState.shelfIndex : null;');
    console.log('  Active shelf index after pressing q:', activeShelfIdx);
    if (activeShelfIdx !== 0) {
      throw new Error(`Expected shelf index 0 after pressing 'q', got '${activeShelfIdx}'`);
    }
    console.log('  ✓ LB / Q switches shelf back to All songs');

    // 9. Menu key: Random on Library, nothing on Settings (no Mic check for now)
    console.log('[Shell Test] Testing Menu key: Random on Library, no overlay on Settings...');
    await tools.press({ keys: ['m'] });
    await new Promise((r) => setTimeout(r, 300));
    const libOverlay = await tools.readScreen();
    if (libOverlay.current_overlay !== null && libOverlay.current_overlay !== undefined) {
      throw new Error(`Expected no overlay after pressing 'm' on library, got '${libOverlay.current_overlay}'`);
    }
    console.log('  ✓ Menu on Library opens no overlay');

    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings open for Menu test', async () => (await tools.readScreen(false)).current_screen === 'settings');
    await tools.press({ keys: ['m'] });
    await new Promise((r) => setTimeout(r, 400));
    const settingsOverlay = await tools.readScreen();
    if (settingsOverlay.current_overlay !== null && settingsOverlay.current_overlay !== undefined) {
      throw new Error(`Expected no overlay after pressing 'm' on settings, got '${settingsOverlay.current_overlay}'`);
    }
    const settingsHints = await tools.evalJs(`return document.querySelector('.ah-hintbar')?.textContent ?? '';`);
    if (settingsHints.includes('Mic check')) {
      throw new Error(`Settings hint bar still offers Mic check: ${settingsHints}`);
    }
    console.log('  ✓ Menu on Settings opens nothing, and its hint bar has no Mic check');

    // Return to library
    await tools.press({ keys: ['Escape'] });
    await new Promise((r) => setTimeout(r, 400));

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
    // Pad LB/RB on library switches shelves
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library before pad test', async () => (await tools.readScreen(false)).current_screen === 'library');
    await tools.pressPad({ button: 'rb' });
    await tools.waitFor('pad RB switching shelf to next shelf', async () => {
      const activeText = await tools.evalJs(`
        const el = document.querySelector('.ah-shelf.is-selected');
        return el ? el.textContent : '';
      `);
      return activeText && !activeText.includes('All songs');
    });
    await tools.pressPad({ button: 'lb' });
    await tools.waitFor('pad LB switching shelf back to all songs', async () => {
      const activeText = await tools.evalJs(`
        const el = document.querySelector('.ah-shelf.is-selected');
        return el ? el.textContent : '';
      `);
      return activeText?.includes('All songs');
    });

    // Pad LB/RB on Settings don't switch screens: Settings has no tabs
    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings before pad test', async () => (await tools.readScreen(false)).current_screen === 'settings');
    for (const button of ['rb', 'lb'] as const) {
      await tools.pressPad({ button });
      await new Promise((r) => setTimeout(r, 200));
      if ((await tools.readScreen(false)).current_screen !== 'settings') {
        throw new Error(`${button.toUpperCase()} on Settings should not switch screens`);
      }
    }
    await tools.pressPad({ button: 'menu' });
    await new Promise((r) => setTimeout(r, 200));
    if ((await tools.readScreen(false)).current_overlay) {
      throw new Error('Pad Menu on Settings should open nothing');
    }
    console.log('  ✓ Pad LB/RB switch shelves on library; LB/RB and Menu do nothing on Settings');

    // Mic toasts against the real registry: fake mics going missing and coming back
    console.log('[Shell Test] Testing mic toasts with fake mics...');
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
    await tools.evalJs('window.__shell.openTab("settings");');

    const hasToast = (text: string) =>
      tools.evalJs(`return document.body.textContent.includes(${JSON.stringify(text)});`);

    const fakeDevs = (await tools.audioDevices()).filter((d: any) => d.id.startsWith('fake:'));
    if (fakeDevs.length < 2) {
      throw new Error(`Expected 2 fake devices, got ${fakeDevs.length}`);
    }
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[0].id}', channel: 1, color: 'cyan' });
      await internals.invoke('mic_add', { deviceId: '${fakeDevs[1].id}', channel: 1, color: 'pink' });
    `);
    await tools.waitFor('both mics added', () => tools.evalJs(`
      return document.querySelectorAll('[data-screen="settings"] .ah-setting').length > 0
        && [...document.querySelectorAll('[data-screen="settings"] .ah-setting')].some((r) => r.textContent.includes('Mic 2'));
    `));
    console.log('  ✓ Configured mics show in Settings');

    fs.unlinkSync(fake2);
    await tools.waitFor('disconnect toast', () => hasToast('Mic 2 disconnected'));
    console.log('  ✓ A fake mic going missing shows a toast');

    fs.copyFileSync(fixtureSrc, fake2);
    await tools.waitFor('reconnect toast', () => hasToast('Mic 2 is back'));
    console.log('  ✓ A fake mic coming back shows a toast');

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
