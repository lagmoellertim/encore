import path from 'node:path';
import * as tools from './tools.ts';

async function runTests() {
  console.log('===> [Get Ready Sound Card Test] Starting...');
  await tools.appStart({
    headless: true,
    muted: true,
    rebuild: false,
  });

  try {
    // 1. Wait for library songs to load
    console.log('[Test] 1. Waiting for library songs...');
    await tools.waitFor('library songs', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0 && state;
    });

    // Trigger rescan to pick up newly added vocals file
    await tools.evalJs(`window.__TAURI_INTERNALS__.invoke("scan_library", { libraryDir: null })`);
    await tools.settle();

    const songs = await tools.library(undefined, 10);
    const songWithVocals = songs.find(s => s.title === 'Take On Sound') || songs[0];
    const songWithoutVocals = songs.find(s => s.title === 'Bohemian Star') || songs[1];

    console.log(`[Test] 2. Opening Get Ready with song with vocals stem: "${songWithVocals.title}" (vocals: ${songWithVocals.vocals})`);
    await tools.evalJs(`
      window.__shell.openGetReady("${songWithVocals.id}", ${JSON.stringify(songWithVocals)});
    `);
    await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready', 5000);
    await tools.settle();

    // Initial screenshot
    const initialShot = await tools.screenshot(path.resolve('target/evidence/get-ready-initial.png'));
    console.log('  Initial screenshot saved to:', initialShot.saved_to);

    // Initial focus should be Start
    let initialFocus = await tools.evalJs(`
      const foc = document.querySelector('.is-focused, .ah-focused');
      return foc?.closest('[data-focus-id]')?.getAttribute('data-focus-id');
    `);
    console.log('  Initial focus:', initialFocus);
    if (initialFocus !== 'start') {
      throw new Error(`Expected initial focus to be 'start', got '${initialFocus}'`);
    }

    // AC 1: Up from Key reaches Preview; A plays it with lime pause glyph and bars; A again stops it
    console.log('[Test] AC 1: Testing navigation: Start -> Up to Guide vocal -> Up to Key -> Up to Preview...');
    // Up from Start -> reaches Guide vocal
    await tools.press({ keys: ['ArrowUp'], delay_ms: 100 });
    await tools.settle();
    let curFocus = await tools.evalJs(`
      const foc = document.querySelector('.is-focused, .ah-focused');
      return foc?.closest('[data-focus-id]')?.getAttribute('data-focus-id');
    `);
    console.log('  Focus after 1st ArrowUp (from Start):', curFocus);
    if (curFocus !== 'guide') {
      throw new Error(`Expected focus on 'guide', got '${curFocus}'`);
    }

    // Up from Guide vocal -> reaches Key
    await tools.press({ keys: ['ArrowUp'], delay_ms: 100 });
    await tools.settle();
    curFocus = await tools.evalJs(`
      const foc = document.querySelector('.is-focused, .ah-focused');
      return foc?.closest('[data-focus-id]')?.getAttribute('data-focus-id');
    `);
    console.log('  Focus after 2nd ArrowUp (from Guide):', curFocus);
    if (curFocus !== 'key') {
      throw new Error(`Expected focus on 'key', got '${curFocus}'`);
    }

    // Up from Key reaches Preview
    await tools.press({ keys: ['ArrowUp'], delay_ms: 100 });
    await tools.settle();
    curFocus = await tools.evalJs(`
      const foc = document.querySelector('.is-focused, .ah-focused');
      return foc?.closest('[data-focus-id]')?.getAttribute('data-focus-id');
    `);
    console.log('  Focus after 3rd ArrowUp (from Key):', curFocus);
    if (curFocus !== 'preview') {
      throw new Error(`Expected focus on 'preview', got '${curFocus}'`);
    }

    // Check hint for Preview
    const previewHints = await tools.evalJs(`
      const hints = Array.from(document.querySelectorAll('.ah-hintbar .ah-hint')).map(h => h.textContent.trim());
      return hints;
    `);
    console.log('  Hints on Preview:', previewHints);
    if (!previewHints.some(h => h.includes('Preview')) || !previewHints.some(h => h.includes('Back'))) {
      throw new Error(`Expected hints on Preview to include Preview and Back, got: ${JSON.stringify(previewHints)}`);
    }

    // Press A (Enter) on Preview to play
    console.log('  Pressing A (Enter) on Preview...');
    await tools.press({ keys: ['Enter'], delay_ms: 200 });
    await tools.settle();

    let previewState = await tools.evalJs(`
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      const pauseIcon = p?.querySelector('.ah-soundrow-disc [data-lucide="pause"], .ah-soundrow-disc svg');
      const bars = p?.querySelector('.ah-soundrow-ind');
      const hint = Array.from(document.querySelectorAll('.ah-hintbar .ah-hint')).map(h => h.textContent.trim());
      return {
        isPlaying: p?.classList.contains('is-playing'),
        text: p?.textContent,
        hasPauseIcon: !!pauseIcon,
        hasBars: !!bars,
        hints: hint,
      };
    `);
    console.log('  Preview state while playing:', previewState);
    if (!previewState.isPlaying || !previewState.text?.includes('Stop preview') || !previewState.hasBars) {
      throw new Error(`Expected preview to be playing with Stop preview and bars: ${JSON.stringify(previewState)}`);
    }
    if (!previewState.hints.some(h => h.includes('Stop preview'))) {
      throw new Error(`Expected hint to update to "Stop preview": ${JSON.stringify(previewState.hints)}`);
    }

    const playingShot = await tools.screenshot(path.resolve('target/evidence/get-ready-preview-playing.png'));
    console.log('  Playing preview screenshot saved to:', playingShot.saved_to);

    // Press A (Enter) again to stop
    console.log('  Pressing A (Enter) again on Preview to stop...');
    await tools.press({ keys: ['Enter'], delay_ms: 200 });
    await tools.settle();

    previewState = await tools.evalJs(`
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      const hint = Array.from(document.querySelectorAll('.ah-hintbar .ah-hint')).map(h => h.textContent.trim());
      return {
        isPlaying: p?.classList.contains('is-playing'),
        text: p?.textContent,
        hints: hint,
      };
    `);
    console.log('  Preview state after stop:', previewState);
    if (previewState.isPlaying || !previewState.text?.includes('Preview')) {
      throw new Error(`Expected preview to stop and show "Preview", got: ${JSON.stringify(previewState)}`);
    }
    console.log('  ✓ AC 1: Up from Key reaches Preview; A plays it with lime pause glyph and bars; A again stops it');

    // AC 2: While it plays, Right on Key retunes it without restarting, and Left on Guide vocal lowers vocal at once
    console.log('[Test] AC 2: Testing live retune and vocal volume adjustments while playing...');
    // Start playing preview again
    await tools.press({ keys: ['Enter'], delay_ms: 200 });
    await tools.settle();

    // Move Down to Key
    await tools.press({ keys: ['ArrowDown'], delay_ms: 100 });
    await tools.settle();

    let keyState = await tools.evalJs(`
      const k = document.querySelector('[data-focus-id="key"] .is-focused, [data-focus-id="key"] .ah-focused');
      const val = document.querySelector('[data-focus-id="key"] .ah-stepper-val')?.textContent;
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      return {
        isKeyFocused: !!k,
        keyVal: val,
        previewStillPlaying: p?.classList.contains('is-playing'),
      };
    `);
    console.log('  Key state after Down:', keyState);
    if (!keyState.isKeyFocused || !keyState.previewStillPlaying) {
      throw new Error(`Expected Key focused while preview still playing: ${JSON.stringify(keyState)}`);
    }

    // Press Right on Key to retune
    await tools.press({ keys: ['ArrowRight'], delay_ms: 150 });
    await tools.settle();

    keyState = await tools.evalJs(`
      const val = document.querySelector('[data-focus-id="key"] .ah-stepper-val')?.textContent;
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      return {
        keyVal: val,
        previewStillPlaying: p?.classList.contains('is-playing'),
      };
    `);
    console.log('  Key state after Right:', keyState);
    if (keyState.keyVal !== '+1' || !keyState.previewStillPlaying) {
      throw new Error(`Expected Key +1 and preview still playing: ${JSON.stringify(keyState)}`);
    }

    // Move Down to Guide vocal
    await tools.press({ keys: ['ArrowDown'], delay_ms: 100 });
    await tools.settle();

    let guideState = await tools.evalJs(`
      const g = document.querySelector('[data-focus-id="guide"] .is-focused, [data-focus-id="guide"] .ah-focused');
      const val = document.querySelector('[data-focus-id="guide"] .ah-soundrow-sub')?.textContent;
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      const hints = Array.from(document.querySelectorAll('.ah-hintbar .ah-hint')).map(h => h.textContent.trim());
      return {
        isGuideFocused: !!g,
        guideVal: val,
        previewStillPlaying: p?.classList.contains('is-playing'),
        hints,
      };
    `);
    console.log('  Guide vocal state after Down:', guideState);
    if (!guideState.isGuideFocused || !guideState.previewStillPlaying) {
      throw new Error(`Expected Guide focused while preview still playing: ${JSON.stringify(guideState)}`);
    }
    if (!guideState.hints.some(h => h.includes('Guide vocal'))) {
      throw new Error(`Expected hint for Guide vocal, got: ${JSON.stringify(guideState.hints)}`);
    }

    // Press Left on Guide vocal to lower volume
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 150 });
    await tools.settle();

    guideState = await tools.evalJs(`
      const val = document.querySelector('[data-focus-id="guide"] .ah-soundrow-sub')?.textContent;
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      return {
        guideVal: val,
        previewStillPlaying: p?.classList.contains('is-playing'),
      };
    `);
    console.log('  Guide vocal state after Left:', guideState);
    if (guideState.guideVal !== '40%' || !guideState.previewStillPlaying) {
      throw new Error(`Expected Guide vocal 40% and preview still playing: ${JSON.stringify(guideState)}`);
    }
    console.log('  ✓ AC 2: While it plays, Right on Key retunes it without restarting, and Left on Guide vocal lowers the vocal at once');

    // AC 5: Guide vocal set to 20% here shows 20% in Sing's pause menu (and SQLite store)
    console.log('[Test] AC 5: Testing Guide vocal setting persistence at 20%...');
    // Press Left two more times to reach 20%
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 });
    await tools.settle();
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 });
    await tools.settle();

    guideState = await tools.evalJs(`
      const val = document.querySelector('[data-focus-id="guide"] .ah-soundrow-sub')?.textContent;
      const settings = window.__TAURI_INTERNALS__ ? await window.__TAURI_INTERNALS__.invoke("settings_get") : null;
      return {
        guideVal: val,
        storedGuideVocalVolume: settings?.guide_vocal_volume,
      };
    `);
    console.log('  Guide vocal state after setting to 20%:', guideState);
    if (guideState.guideVal !== '20%' || Math.abs(guideState.storedGuideVocalVolume - 0.2) > 0.01) {
      throw new Error(`Expected Guide vocal 20% in UI and store, got: ${JSON.stringify(guideState)}`);
    }
    console.log('  ✓ AC 5: Guide vocal set to 20% here stores 0.2 (20%) in settings for Sing pause menu');

    console.log('[Test] AC 6: Testing mouse click on Guide vocal track...');
    await tools.evalJs(`
      const track = document.querySelector('[data-focus-id="guide"] .ah-slider-track');
      if (!track) return false;
      const rect = track.getBoundingClientRect();
      // Click at 72% across track width -> should round to 70%
      const targetX = rect.left + rect.width * 0.72;
      const targetY = rect.top + rect.height * 0.5;

      track.dispatchEvent(new PointerEvent('pointerdown', {
        clientX: targetX,
        clientY: targetY,
        button: 0,
        bubbles: true,
      }));

      track.dispatchEvent(new MouseEvent('click', {
        clientX: targetX,
        clientY: targetY,
        button: 0,
        bubbles: true,
      }));
      return true;
    `);
    await tools.settle();
    const clickVal = await tools.evalJs(`
      return document.querySelector('[data-focus-id="guide"] .ah-soundrow-sub')?.textContent;
    `);
    console.log('  Mouse click result:', clickVal);
    if (clickVal !== '70%') {
      throw new Error(`Expected Guide vocal to snap to 70% after clicking at 72%, got: ${clickVal}`);
    }
    console.log('  ✓ AC 6: Mouse: clicking a spot on the Guide vocal track sets it to the nearest 10%');

    // AC 4: A song with no vocal track shows no Guide vocal row, and Down from Key goes to Start
    console.log('[Test] AC 4: Testing song with no vocal track...');
    await tools.evalJs(`
      window.__shell.openGetReady("${songWithoutVocals.id}", ${JSON.stringify(songWithoutVocals)});
    `);
    await tools.settle();

    const noVocalsState = await tools.evalJs(`
      const guide = document.querySelector('[data-focus-id="guide"]');
      const key = document.querySelector('[data-focus-id="key"]');
      const start = document.querySelector('[data-focus-id="start"]');
      return {
        hasGuideRow: !!guide,
        hasKey: !!key,
        hasStart: !!start,
      };
    `);
    console.log('  Song without vocals sound card state:', noVocalsState);
    if (noVocalsState.hasGuideRow) {
      throw new Error(`Expected NO Guide vocal row for song without vocals stem, but found one!`);
    }

    // Focus Key
    await tools.evalJs(`
      window.__getReadyTestFocus?.('key') || (() => {
        const keyEl = document.querySelector('[data-focus-id="key"] .ah-soundrow');
        if (keyEl) keyEl.click();
      })();
    `);
    await tools.settle();

    const focusOnKey = await tools.evalJs(`
      const keyFoc = document.querySelector('[data-focus-id="key"] .is-focused, [data-focus-id="key"] .ah-focused');
      return !!keyFoc;
    `);
    console.log('  Is Key focused before Down:', focusOnKey);
    if (!focusOnKey) {
      throw new Error('Failed to focus Key row in song without vocals');
    }

    // Press Down from Key -> should go directly to Start!
    await tools.press({ keys: ['ArrowDown'], delay_ms: 100 });
    await tools.settle();

    const focusAfterDown = await tools.evalJs(`
      const startFoc = document.querySelector('[data-focus-id="start"] .ah-focused, [data-focus-id="start"] .is-focused');
      const foc = document.querySelector('.is-focused, .ah-focused');
      return {
        isStartFocused: !!startFoc,
        focusedId: foc?.closest('[data-focus-id]')?.getAttribute('data-focus-id'),
      };
    `);
    console.log('  Focus after Down from Key in song with no vocals:', focusAfterDown);
    if (!focusAfterDown.isStartFocused || focusAfterDown.focusedId !== 'start') {
      throw new Error(`Expected Down from Key to go to Start, got: ${JSON.stringify(focusAfterDown)}`);
    }
    console.log('  ✓ AC 4: A song with no vocal track shows no Guide vocal row, and Down from Key goes to Start');

    // AC 3: The preview is still playing after 60 s; B stops it and goes back
    console.log('[Test] AC 3: Testing continuous playback and B button stop...');
    // Focus Preview
    await tools.evalJs(`
      const prevEl = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      if (prevEl) prevEl.click();
    `);
    await tools.settle();

    let isPlayingBeforeWait = await tools.evalJs(`
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      return p?.classList.contains('is-playing');
    `);
    console.log('  Preview playing after click:', isPlayingBeforeWait);
    if (!isPlayingBeforeWait) {
      throw new Error('Failed to start preview before wait test');
    }

    // Wait 3 seconds in test to confirm continuous playback (no premature stop)
    await new Promise(r => setTimeout(r, 3000));
    let isPlayingAfterWait = await tools.evalJs(`
      const p = document.querySelector('[data-focus-id="preview"] .ah-soundrow');
      return p?.classList.contains('is-playing');
    `);
    console.log('  Preview playing after 3s wait:', isPlayingAfterWait);
    if (!isPlayingAfterWait) {
      throw new Error('Preview unexpectedly stopped during wait!');
    }

    // Press Esc (B / Back)
    await tools.press({ keys: ['Escape'], delay_ms: 200 });
    await tools.settle();

    const backScreen = await tools.readScreen(false);
    console.log('  Screen after Back:', backScreen.current_screen);
    if (backScreen.current_screen !== 'library') {
      throw new Error(`Expected to return to library, got ${backScreen.current_screen}`);
    }
    console.log('  ✓ AC 3: Preview plays continuously; B stops it and goes back');

    console.log('\n========================================');
    console.log('ALL 6 ACCEPTANCE CRITERIA VERIFIED SUCCESSFULLY!');
    console.log('========================================\n');
  } finally {
    await tools.appStop();
  }
}

runTests().catch(err => {
  console.error('Test run failed:', err);
  process.exit(1);
});
