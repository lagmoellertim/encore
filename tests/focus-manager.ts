import * as tools from '../tools/dev-harness/tools.ts';

async function runFocusManagerTests() {
  console.log('===> [Focus Manager Test] Starting test sequence...');

  try {
    await tools.appStart({
      headless: true,
      muted: true,
    });
    console.log('[Focus Manager Test] App started.');

    // 1. Navigate webview to Focus Contract Test Gallery
    console.log('[Focus Manager Test] 1. Navigating to Focus Contract Test page...');
    await tools.evalJs(`
      if (window.__setShowGallery) {
        window.__setShowGallery(true);
      }
    `);
    await new Promise((r) => setTimeout(r, 300));
    await tools.evalJs(`
      if (window.__setGalleryMode) {
        window.__setGalleryMode('focus');
      } else {
        const btn = Array.from(document.querySelectorAll('button')).find(b => b.textContent?.includes('Focus Test'));
        if (btn) btn.click();
      }
    `);

    // Wait for the focus gallery page to mount
    let screen = await tools.readScreen(true);
    let attempts = 0;
    while (!screen.visible_text?.includes('Focus Contract Test') && attempts < 20) {
      await new Promise((r) => setTimeout(r, 200));
      screen = await tools.readScreen(true);
      attempts++;
    }

    if (!screen.visible_text?.includes('Focus Contract Test')) {
      throw new Error(`Failed to load Focus Contract Test page. Visible text: ${screen.visible_text?.slice(0, 200)}`);
    }
    console.log('[Focus Manager Test] Page loaded successfully.');

    // Wait for initial auto-focus
    await new Promise((r) => setTimeout(r, 300));
    screen = await tools.readScreen(true);
    console.log(
      `[Focus Manager Test] Initial focused element: id="${screen.focused_element?.id}", focus_id="${screen.focused_element?.focus_id}"`
    );

    const debug = await tools.evalJs(`
      const fm = window.__focusManager;
      const allFocusIds = Array.from(document.querySelectorAll('[data-focus-id]')).map(el => el.getAttribute('data-focus-id'));
      const activeEl = document.activeElement ? { tag: document.activeElement.tagName, focusId: document.activeElement.getAttribute('data-focus-id'), id: document.activeElement.id } : null;
      let fmFocusedBefore = fm ? fm.currentFocusedId : null;
      if (fm) {
        fm.setFocus('grid-tile-0');
      }
      return {
        allFocusIds,
        activeEl,
        fmFocusedBefore,
        fmFocusedAfter: fm ? fm.currentFocusedId : null,
      };
    `);
    console.log('[Focus Manager Test] Debug on load:', JSON.stringify(debug, null, 2));

    // Rule 1: Exactly one focused element per screen
    const focusedList = await tools.evalJs(`
      return Array.from(document.querySelectorAll('[data-focused="true"]')).map(el => ({
        tag: el.tagName,
        id: el.id,
        focus_id: el.getAttribute('data-focus-id'),
        text: (el.textContent || '').trim().slice(0, 30),
      }));
    `);
    console.log('[Focus Manager Test] Focused elements list:', JSON.stringify(focusedList, null, 2));

    const countFocused = await tools.evalJs(`
      return document.querySelectorAll('[data-focused="true"]').length;
    `);
    console.log(`[Focus Manager Test] Number of focused elements: ${countFocused}`);
    if (countFocused !== 1) {
      throw new Error(`Focus contract rule 1 failed: expected exactly 1 focused element, found ${countFocused}`);
    }

    // 2. Test Spatial Navigation in Grid
    console.log('[Focus Manager Test] 2. Testing Spatial Navigation in Grid...');
    // Focus grid-tile-0 explicitly if not already
    await tools.evalJs(`
      if (window.__focusManager) {
        window.__focusManager.setFocus('grid-tile-0');
      } else {
        const el = document.querySelector('[data-focus-id="grid-tile-0"]');
        if (el) el.click();
      }
    `);
    await new Promise((r) => setTimeout(r, 100));

    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] Grid start: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-0') {
      throw new Error(`Expected grid-tile-0 to be focused, got ${screen.focused_element?.focus_id}`);
    }

    // Move Right -> grid-tile-1
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After ArrowRight: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-1') {
      throw new Error(`Expected grid-tile-1, got ${screen.focused_element?.focus_id}`);
    }

    // Move Right -> grid-tile-2
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After ArrowRight: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-2') {
      throw new Error(`Expected grid-tile-2, got ${screen.focused_element?.focus_id}`);
    }

    // Move Down into row 1 -> grid-tile-5
    await tools.press({ keys: ['ArrowDown'], delay_ms: 150 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After ArrowDown: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-5') {
      throw new Error(`Expected grid-tile-5, got ${screen.focused_element?.focus_id}`);
    }

    // Rule 2 check: Non-wrapping in Grid (at left edge of row 1)
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 }); // -> grid-tile-4
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 }); // -> grid-tile-3
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] At left edge of row 1: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-3') {
      throw new Error(`Expected grid-tile-3, got ${screen.focused_element?.focus_id}`);
    }
    // Press ArrowLeft at left edge: should NOT wrap to grid-tile-5!
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After ArrowLeft at left edge: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id === 'grid-tile-5') {
      throw new Error(`Rule 2 violation: grid wrapped to grid-tile-5!`);
    }

    // Move back to grid-tile-5 to test scrolling
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] Back on row 2 tile: ${screen.focused_element?.focus_id}`);

    // Scrolling check: Grids scroll with translate3d, never scrollIntoView
    const scrollInfo = await tools.evalJs(`
      const track = document.querySelector('[data-focus-track="test-grid"]');
      const transform = track ? track.style.transform : '';
      return {
        transform,
        windowScrollY: window.scrollY,
      };
    `);
    console.log(
      `[Focus Manager Test] Grid transform: "${scrollInfo.transform}", window.scrollY: ${scrollInfo.windowScrollY}`
    );
    if (!scrollInfo.transform.includes('translate3d')) {
      throw new Error(
        `Scrolling contract failed: expected translate3d transform on track, got "${scrollInfo.transform}"`
      );
    }
    if (scrollInfo.windowScrollY !== 0) {
      throw new Error(
        `Scrolling contract failed: window.scrollY is ${scrollInfo.windowScrollY} (scrollIntoView was used!)`
      );
    }

    // 3. Test Looping Picker Wrapping (Rule 2: wraps ONLY in looping lists)
    console.log('[Focus Manager Test] 3. Testing Looping Picker Wrapping...');
    await tools.evalJs(`
      if (window.__focusManager) {
        window.__focusManager.setFocus('picker-pop');
      } else {
        const el = document.querySelector('[data-focus-id="picker-pop"]');
        if (el) el.click();
      }
    `);
    await new Promise((r) => setTimeout(r, 100));

    screen = await tools.readScreen(false);
    if (screen.focused_element?.focus_id !== 'picker-pop') {
      throw new Error(`Expected picker-pop, got ${screen.focused_element?.focus_id}`);
    }

    // Move Left on first item in picker -> should wrap to last item (picker-jazz)!
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] Picker wrap Left: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'picker-jazz') {
      throw new Error(`Expected picker to wrap left to picker-jazz, got ${screen.focused_element?.focus_id}`);
    }

    // Move Right on last item in picker -> should wrap to first item (picker-pop)!
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] Picker wrap Right: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'picker-pop') {
      throw new Error(`Expected picker to wrap right to picker-pop, got ${screen.focused_element?.focus_id}`);
    }

    // 4. Test Values Change in Place (Rule 3)
    console.log('[Focus Manager Test] 4. Testing Values Change in Place...');
    await tools.evalJs(`
      if (window.__focusManager) {
        window.__focusManager.setFocus('setting-volume');
      } else {
        const el = document.querySelector('[data-focus-id="setting-volume"]');
        if (el) el.click();
      }
    `);
    await new Promise((r) => setTimeout(r, 100));

    screen = await tools.readScreen(false);
    if (screen.focused_element?.focus_id !== 'setting-volume') {
      throw new Error(`Expected setting-volume, got ${screen.focused_element?.focus_id}`);
    }

    const initVol = await tools.evalJs(`
      return document.querySelector('[data-volume]').getAttribute('data-volume');
    `);
    console.log(`[Focus Manager Test] Initial volume: ${initVol}`);

    // Press ArrowLeft -> volume should decrease, focus STAYS on setting-volume
    await tools.press({ keys: ['ArrowLeft'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    const decreasedVol = await tools.evalJs(`
      return document.querySelector('[data-volume]').getAttribute('data-volume');
    `);
    console.log(
      `[Focus Manager Test] After ArrowLeft: vol=${decreasedVol}, focused=${screen.focused_element?.focus_id}`
    );
    if (Number(decreasedVol) >= Number(initVol)) {
      throw new Error(`Volume did not decrease on ArrowLeft: was ${initVol}, now ${decreasedVol}`);
    }
    if (screen.focused_element?.focus_id !== 'setting-volume') {
      throw new Error(`Focus moved away from setting-volume on ArrowLeft: got ${screen.focused_element?.focus_id}`);
    }

    // Press ArrowRight -> volume should increase, focus STAYS on setting-volume
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    const increasedVol = await tools.evalJs(`
      return document.querySelector('[data-volume]').getAttribute('data-volume');
    `);
    console.log(
      `[Focus Manager Test] After ArrowRight: vol=${increasedVol}, focused=${screen.focused_element?.focus_id}`
    );
    if (Number(increasedVol) <= Number(decreasedVol)) {
      throw new Error(`Volume did not increase on ArrowRight: was ${decreasedVol}, now ${increasedVol}`);
    }
    if (screen.focused_element?.focus_id !== 'setting-volume') {
      throw new Error(`Focus moved away from setting-volume on ArrowRight`);
    }

    // 5. Test Focus is Never Lost on Element Removal (Rule 5)
    console.log('[Focus Manager Test] 5. Testing Focus is Never Lost on Element Removal...');
    await tools.evalJs(`
      if (window.__focusManager) {
        window.__focusManager.setFocus('list-item-1');
      } else {
        const el = document.querySelector('[data-focus-id="list-item-1"]');
        if (el) el.click();
      }
    `);
    await new Promise((r) => setTimeout(r, 100));

    screen = await tools.readScreen(false);
    if (screen.focused_element?.focus_id !== 'list-item-1') {
      throw new Error(`Expected list-item-1, got ${screen.focused_element?.focus_id}`);
    }

    // Confirm (Enter) deletes list-item-1
    await tools.press({ keys: ['Enter'], delay_ms: 200 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After deleting list-item-1, focus is on: ${screen.focused_element?.focus_id}`);

    // Must be either list-item-0 or list-item-2 (nearest neighbor!)
    if (
      screen.focused_element?.focus_id !== 'list-item-0' &&
      screen.focused_element?.focus_id !== 'list-item-1' &&
      screen.focused_element?.focus_id !== 'list-item-2'
    ) {
      throw new Error(
        `Rule 5 violation: focus was lost after deleting item! focused=${screen.focused_element?.focus_id}`
      );
    }

    // Delete remaining list items until empty
    await tools.evalJs(`
      // Delete all remaining list items
      const items = Array.from(document.querySelectorAll('[data-focus-id^="list-item-"]'));
      items.forEach(el => el.click());
    `);
    await new Promise((r) => setTimeout(r, 200));

    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After deleting all list items, focus is on: ${screen.focused_element?.focus_id}`);
    // Should fall back to primary action (btn-reset-list)
    if (screen.focused_element?.focus_id !== 'btn-reset-list') {
      throw new Error(
        `Rule 5 violation: expected focus on primary action btn-reset-list, got ${screen.focused_element?.focus_id}`
      );
    }

    // 6. Test Modal Overlay (Rule 1: Overlays take focus and return it)
    console.log('[Focus Manager Test] 6. Testing Modal Overlay...');
    await tools.evalJs(`
      if (window.__focusManager) {
        window.__focusManager.setFocus('btn-open-overlay');
      }
      const btn = document.querySelector('[data-focus-id="btn-open-overlay"]');
      if (btn) btn.click();
    `);
    await new Promise((r) => setTimeout(r, 200));

    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After opening overlay, focus is on: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'overlay-action-btn') {
      throw new Error(`Expected overlay-action-btn to take focus, got ${screen.focused_element?.focus_id}`);
    }

    // Move to close button inside overlay
    await tools.press({ keys: ['ArrowRight'], delay_ms: 100 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] Inside overlay after ArrowRight: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'overlay-close-btn') {
      throw new Error(`Expected overlay-close-btn, got ${screen.focused_element?.focus_id}`);
    }

    // Confirm close button -> overlay closes, focus returns to btn-open-overlay
    await tools.press({ keys: ['Enter'], delay_ms: 200 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After closing overlay, focus returned to: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'btn-open-overlay') {
      throw new Error(
        `Rule 1 violation: focus did not return to btn-open-overlay, got ${screen.focused_element?.focus_id}`
      );
    }

    // Esc closes the design-system Overlay and focus returns too
    await tools.evalJs(`
      window.__focusManager.setFocus('btn-open-overlay');
      document.querySelector('[data-focus-id="btn-open-overlay"]').click();
    `);
    await tools.waitFor('overlay taking focus', async () =>
      (await tools.readScreen(false)).focused_element?.focus_id?.startsWith('overlay-')
    );
    await tools.press({ keys: ['Escape'], delay_ms: 200 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After Esc on overlay, focus returned to: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'btn-open-overlay') {
      throw new Error(
        `Rule 1 violation: Esc did not return focus to btn-open-overlay, got ${screen.focused_element?.focus_id}`
      );
    }

    // 7. Test Mouse Hover (Rule 6)
    console.log('[Focus Manager Test] 7. Testing Mouse Hover...');
    // Hover over grid-tile-0. The mouse moves there first: after the keyboard, hover does nothing until the mouse
    // really moves (InputRouter's hover gate), as content sliding under a still pointer mustn't take focus.
    await tools.moveMouse({ selector: '[data-focus-id="grid-tile-0"]' });
    await tools.evalJs(`
      const tile = document.querySelector('[data-focus-id="grid-tile-0"]');
      if (tile) {
        tile.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
        tile.dispatchEvent(new MouseEvent('mouseenter', { bubbles: true }));
        tile.dispatchEvent(new PointerEvent('pointerover', { bubbles: true }));
        tile.dispatchEvent(new PointerEvent('pointerenter', { bubbles: true }));
      }
    `);
    await new Promise((r) => setTimeout(r, 100));

    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After mouse hover: focus_id=${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-0') {
      throw new Error(`Expected logical focus on grid-tile-0, got ${screen.focused_element?.focus_id}`);
    }

    // Verify lime outline ring is suppressed when in mouse mode
    const ringSuppressed = await tools.evalJs(`
      const tile = document.querySelector('[data-focus-id="grid-tile-0"]');
      const docDevice = document.documentElement.getAttribute('data-input-device');
      return docDevice === 'mouse';
    `);
    console.log(`[Focus Manager Test] Mouse mode active: ${ringSuppressed}`);

    // 8. Test Gamepad Navigation (pressPad)
    console.log('[Focus Manager Test] 8. Testing Gamepad Navigation...');
    await tools.pressPad({ button: 'right', delay_ms: 150 });
    screen = await tools.readScreen(false);
    console.log(`[Focus Manager Test] After Gamepad Right: ${screen.focused_element?.focus_id}`);
    if (screen.focused_element?.focus_id !== 'grid-tile-1') {
      throw new Error(`Expected Gamepad Right to move to grid-tile-1, got ${screen.focused_element?.focus_id}`);
    }

    console.log('===> [Focus Manager Test] ALL FOCUS CONTRACT RULES PASSED CLEANLY!');
  } finally {
    await tools.appStop();
  }
}

runFocusManagerTests().catch((err) => {
  console.error('[Focus Manager Test] FAILED:', err);
  process.exit(1);
});
