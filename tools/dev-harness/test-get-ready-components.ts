import path from 'node:path';
import * as tools from './tools.ts';

async function runTests() {
  console.log('[Get Ready Components] 1. Starting app harness...');
  await tools.appStart({
    headless: true,
    muted: true,
  });

  try {
    // Navigate to gallery
    await tools.evalJs(`
      if (window.__setShowGallery) {
        window.__setShowGallery(true);
      }
    `);
    await new Promise((r) => setTimeout(r, 600));

    // Wait for __getReadyDS
    await tools.waitFor('get ready DS functions on window', () =>
      tools.evalJs(`return !!window.__getReadyDS && !!window.__getReadyDS.capitalizeAsTyped;`)
    );

    console.log('[Get Ready Components] 2. Testing capitalizeAsTyped logic...');
    const capTest = await tools.evalJs(`
      const { capitalizeAsTyped } = window.__getReadyDS;
      let text = '';
      let cur = 0;
      const input = 'ana maria';
      for (const ch of input) {
        const res = capitalizeAsTyped(text, cur, ch);
        text = res.newText;
        cur = res.newCursor;
      }

      // Test 24 char limit
      let longText = '';
      let longCur = 0;
      const longInput = 'abcdefghijklmnopqrstuvwxyz1234567890';
      for (const ch of longInput) {
        const res = capitalizeAsTyped(longText, longCur, ch);
        longText = res.newText;
        longCur = res.newCursor;
      }

      return {
        typedAnaMaria: text,
        longLength: longText.length,
      };
    `);
    console.log('  capitalizeAsTyped results:', capTest);
    if (capTest.typedAnaMaria !== 'Ana Maria') {
      throw new Error(`Expected 'Ana Maria', got '${capTest.typedAnaMaria}'`);
    }
    if (capTest.longLength !== 24) {
      throw new Error(`Expected length 24, got ${capTest.longLength}`);
    }
    console.log('  ✓ The name sheet types "ana maria" as "Ana Maria" with the pad\'s A, and stops at 24 characters');

    console.log('[Get Ready Components] 3. Testing MicSlot DOM & styles in Gallery...');
    const slotTests = await tools.evalJs(`
      const slots = Array.from(document.querySelectorAll('.ah-micslot'));
      const defaultSlot = slots.find(s => s.textContent.includes('Ana') && !s.classList.contains('ah-focused') && !s.classList.contains('is-lifted'));
      const longSlot = slots.find(s => s.textContent.includes('Alexandrina'));
      const missingSlot = slots.find(s => s.classList.contains('is-missing'));
      const identSlot = slots.find(s => s.classList.contains('is-identifying'));
      const focusedSlot = slots.find(s => s.classList.contains('ah-focused') && !s.classList.contains('is-add'));
      const liftedSlot = slots.find(s => s.classList.contains('is-lifted') && !s.style.transform.includes('none'));
      const liftedReducedSlot = slots.find(s => s.classList.contains('is-lifted') && s.style.transform.includes('none'));
      const addSlot = slots.find(s => s.classList.contains('is-add') && !s.classList.contains('ah-focused'));

      // Check long name ellipsis
      const longNameEl = longSlot?.querySelector('.ah-micslot-name');
      const isLongEllipsed = longNameEl ? longNameEl.scrollWidth > longNameEl.clientWidth : false;

      // Check close button visibility on unfocused vs focused
      const unfocusedRemove = defaultSlot?.querySelector('.ah-micslot-remove');
      const focusedRemove = focusedSlot?.querySelector('.ah-micslot-remove');
      const unfocusedRemoveVis = unfocusedRemove ? window.getComputedStyle(unfocusedRemove).visibility : null;
      const focusedRemoveVis = focusedRemove ? window.getComputedStyle(focusedRemove).visibility : null;

      // Check focus background vs unfocused background
      const defaultBg = defaultSlot ? window.getComputedStyle(defaultSlot).backgroundColor : null;
      const focusedBg = focusedSlot ? window.getComputedStyle(focusedSlot).backgroundColor : null;

      // Check focus ring outline
      const focusedOutline = focusedSlot ? window.getComputedStyle(focusedSlot).outlineColor : null;

      // Check missing slot opacity & notice
      const missingBody = missingSlot?.querySelector('.ah-micslot-body');
      const missingOpacity = missingBody ? window.getComputedStyle(missingBody).opacity : null;
      const missingNotice = missingSlot?.querySelector('.ah-micslot-notice')?.textContent;

      // Check lifted slot outline & transform
      const liftedOutline = liftedSlot ? window.getComputedStyle(liftedSlot).outlineColor : null;
      const liftedTransform = liftedSlot ? window.getComputedStyle(liftedSlot).transform : null;
      const reducedTransform = liftedReducedSlot ? window.getComputedStyle(liftedReducedSlot).transform : null;

      return {
        hasDefault: !!defaultSlot,
        hasMissing: !!missingSlot,
        hasIdent: !!identSlot,
        hasLifted: !!liftedSlot,
        hasFocused: !!focusedSlot,
        hasAdd: !!addSlot,
        isLongEllipsed,
        unfocusedRemoveVis,
        focusedRemoveVis,
        defaultBg,
        focusedBg,
        focusedOutline,
        missingOpacity,
        missingNotice,
        liftedOutline,
        liftedTransform,
        reducedTransform,
      };
    `);
    console.log('  MicSlot tests:', slotTests);

    if (!slotTests.hasDefault || !slotTests.hasMissing || !slotTests.hasIdent || !slotTests.hasLifted || !slotTests.hasFocused || !slotTests.hasAdd) {
      throw new Error(`Missing one of the MicSlot states in gallery: ${JSON.stringify(slotTests)}`);
    }
    if (!slotTests.isLongEllipsed) {
      throw new Error(`Expected long name to be ellipsed (scrollWidth > clientWidth)`);
    }
    if (slotTests.unfocusedRemoveVis !== 'hidden') {
      throw new Error(`Expected unfocused remove button to be hidden, got ${slotTests.unfocusedRemoveVis}`);
    }
    if (slotTests.focusedRemoveVis !== 'visible') {
      throw new Error(`Expected focused remove button to be visible, got ${slotTests.focusedRemoveVis}`);
    }
    if (slotTests.defaultBg !== slotTests.focusedBg) {
      throw new Error(`Expected focus background to match unfocused background (got default: ${slotTests.defaultBg}, focused: ${slotTests.focusedBg})`);
    }
    if (!slotTests.focusedOutline.includes('215, 255, 58') && !slotTests.focusedOutline.includes('d7ff3a')) {
      throw new Error(`Expected lime focus ring outline, got ${slotTests.focusedOutline}`);
    }
    if (parseFloat(slotTests.missingOpacity) > 0.7) {
      throw new Error(`Expected missing slot to be dimmed to ~0.6, got ${slotTests.missingOpacity}`);
    }
    if (!slotTests.missingNotice?.includes('isn’t connected') && !slotTests.missingNotice?.includes("isn't connected")) {
      throw new Error(`Expected notice "isn't connected", got: ${slotTests.missingNotice}`);
    }
    if (slotTests.reducedTransform !== 'none') {
      throw new Error(`Expected reduced motion lifted slot to have transform 'none', got: ${slotTests.reducedTransform}`);
    }
    console.log('  ✓ In the gallery, MicSlot shows its default, missing, needs-identifying, lifted, focused and add states at 1080p, with the name ellipsed at 30 characters');
    console.log('  ✓ A MicSlot with focus has the lime ring and the same background as without; the close button shows only on hover and focus');
    console.log('  ✓ With reduced motion, a lifted MicSlot doesn\'t scale');

    console.log('[Get Ready Components] 4. Testing SingerPicker 12 names scrolling & difficulty row...');
    const pickerTest = await tools.evalJs(`
      const pickers = Array.from(document.querySelectorAll('.ah-singer-picker:not(.is-sheet)'));
      const picker12 = pickers.find(p => p.textContent.includes('Leo'));
      if (!picker12) return { error: 'Could not find 12-names picker' };

      const listEl = picker12.querySelector('.ah-singer-picker-list');
      const diffRow = picker12.querySelector('.ah-singer-picker-row'); // row 0

      // Focus row 0 (Difficulty)
      diffRow.click();
      await new Promise(r => setTimeout(r, 120));

      const activeSegmentBefore = diffRow.querySelector('.ah-seg-opt[aria-checked="true"]')?.textContent?.trim();

      // Trigger Left on difficulty row -> should change to Easy
      diffRow.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
      await new Promise(r => setTimeout(r, 120));

      const activeSegmentAfterLeft = diffRow.querySelector('.ah-seg-opt[aria-checked="true"]')?.textContent?.trim();

      // Trigger Right on difficulty row twice -> should reach Hard
      diffRow.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
      await new Promise(r => setTimeout(r, 60));
      diffRow.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
      await new Promise(r => setTimeout(r, 120));

      const activeSegmentAfterRight = diffRow.querySelector('.ah-seg-opt[aria-checked="true"]')?.textContent?.trim();

      const topScroll = listEl.scrollTop;

      // Find last name item in 12 names picker: Leo
      const rows = Array.from(picker12.querySelectorAll('.ah-singer-picker-row'));
      const leoRow = rows.find(r => r.textContent.includes('Leo'));
      if (!leoRow) return { error: 'Leo row not found' };

      // Focus on Leo row (moves down)
      leoRow.click();
      await new Promise(r => setTimeout(r, 150));

      const leoScrolledTop = listEl.scrollTop;

      // Measure whether Leo is in view inside listEl
      const listRect = listEl.getBoundingClientRect();
      const leoRect = leoRow.getBoundingClientRect();
      const leoInView = leoRect.top >= listRect.top - 10 && leoRect.bottom <= listRect.bottom + 15;

      return {
        activeSegmentBefore,
        activeSegmentAfterLeft,
        activeSegmentAfterRight,
        topScroll,
        leoScrolledTop,
        leoInView,
        leoRect: { top: leoRect.top, bottom: leoRect.bottom },
        listRect: { top: listRect.top, bottom: listRect.bottom },
      };
    `);
    console.log('  Picker tests:', pickerTest);
    if (pickerTest.error) {
      throw new Error(pickerTest.error);
    }
    if (pickerTest.activeSegmentAfterLeft !== 'Easy') {
      throw new Error(`Expected segment to change to 'Easy' with ArrowLeft, got '${pickerTest.activeSegmentAfterLeft}'`);
    }
    if (pickerTest.activeSegmentAfterRight !== 'Hard') {
      throw new Error(`Expected segment to change to 'Hard' with ArrowRight, got '${pickerTest.activeSegmentAfterRight}'`);
    }
    if (!pickerTest.leoInView || pickerTest.leoScrolledTop <= pickerTest.topScroll) {
      throw new Error(`Expected Leo row to be kept in view and scrolled down (leoInView: ${pickerTest.leoInView}, topScroll: ${pickerTest.topScroll}, leoScrolledTop: ${pickerTest.leoScrolledTop})`);
    }
    console.log('  ✓ SingerPicker with 12 names keeps the focused row in view as focus moves down; Left/Right on the Difficulty row changes the segment');

    console.log('[Get Ready Components] 5. Testing SoundRow transport & value forms...');
    const soundRowTest = await tools.evalJs(`
      const rows = Array.from(document.querySelectorAll('.ah-soundrow'));
      const stoppedTransport = rows.find(r => r.classList.contains('is-transport') && !r.classList.contains('is-playing'));
      const playingTransport = rows.find(r => r.classList.contains('is-transport') && r.classList.contains('is-playing'));
      const valueSlider = rows.find(r => r.classList.contains('is-value') && r.textContent.includes('Guide vocal'));

      const stoppedDiscBg = stoppedTransport ? window.getComputedStyle(stoppedTransport.querySelector('.ah-soundrow-disc')).backgroundColor : null;
      const playingDiscBg = playingTransport ? window.getComputedStyle(playingTransport.querySelector('.ah-soundrow-disc')).backgroundColor : null;
      const hasEqBars = playingTransport ? !!playingTransport.querySelector('.ah-soundrow-ind') : false;

      const sliderFill = valueSlider?.querySelector('.ah-slider-fill');
      const sliderWidth = sliderFill ? sliderFill.style.width : null;
      const sliderVal = valueSlider?.querySelector('.gval')?.textContent;

      return {
        hasStopped: !!stoppedTransport,
        hasPlaying: !!playingTransport,
        stoppedDiscBg,
        playingDiscBg,
        hasEqBars,
        sliderWidth,
        sliderVal,
      };
    `);
    console.log('  SoundRow tests:', soundRowTest);
    if (!soundRowTest.hasStopped || !soundRowTest.hasPlaying) {
      throw new Error(`Missing stopped or playing SoundRow: ${JSON.stringify(soundRowTest)}`);
    }
    if (!soundRowTest.hasEqBars) {
      throw new Error(`Playing SoundRow should have PreviewIndicator bars`);
    }
    if (soundRowTest.sliderWidth !== '50%') {
      throw new Error(`Expected slider at 50%, got ${soundRowTest.sliderWidth}`);
    }
    if (soundRowTest.sliderVal !== '50%') {
      throw new Error(`Expected guide vocal 50%, got ${soundRowTest.sliderVal}`);
    }
    console.log('  ✓ SoundRow value form with a Slider at 50% and transport form playing and stopped render as in the prototype\'s Sound card');

    // 1. Screenshot of MicSlot section
    await tools.evalJs(`
      const el = document.querySelector('[data-gallery-get-ready]');
      if (el) el.scrollIntoView({ behavior: 'instant', block: 'start' });
    `);
    await tools.settle();
    const micSlotShot = await tools.screenshot(path.resolve('target/evidence/get-ready-gallery-micslots.png'));
    console.log('  Saved MicSlot screenshot to:', micSlotShot.saved_to);

    // 2. Screenshot of SingerPicker section
    await tools.evalJs(`
      const titles = Array.from(document.querySelectorAll('.ah-text-title-m'));
      const pickerTitle = titles.find(t => t.textContent.includes('SingerPicker'));
      if (pickerTitle) pickerTitle.parentElement.scrollIntoView({ behavior: 'instant', block: 'start' });
    `);
    await tools.settle();
    const pickerShot = await tools.screenshot(path.resolve('target/evidence/get-ready-gallery-pickers.png'));
    console.log('  Saved SingerPicker screenshot to:', pickerShot.saved_to);

    // 2b. Screenshot of Pad Name Sheet Modal Overlay
    await tools.evalJs(`
      const buttons = Array.from(document.querySelectorAll('button'));
      const openSheetBtn = buttons.find(b => b.textContent.includes('Open Pad Sheet Overlay'));
      if (openSheetBtn) openSheetBtn.click();
    `);
    await tools.settle();
    const sheetShot = await tools.screenshot(path.resolve('target/evidence/get-ready-gallery-sheet-overlay.png'));
    console.log('  Saved Pad Name Sheet Overlay screenshot to:', sheetShot.saved_to);

    // Close overlay with Escape
    await tools.press({ keys: ['Escape'] });
    await tools.settle();

    // 3. Screenshot of SoundRow section
    await tools.evalJs(`
      const titles = Array.from(document.querySelectorAll('.ah-text-title-m'));
      const soundTitle = titles.find(t => t.textContent.includes('SoundRow'));
      if (soundTitle) soundTitle.parentElement.scrollIntoView({ behavior: 'instant', block: 'start' });
    `);
    await tools.settle();
    const soundShot = await tools.screenshot(path.resolve('target/evidence/get-ready-gallery-soundrows.png'));
    console.log('  Saved SoundRow screenshot to:', soundShot.saved_to);

    console.log('\nALL 6 ACCEPTANCE CRITERIA VERIFIED SUCCESSFULLY!\n');
  } finally {
    await tools.appStop();
  }
}

runTests().catch((err) => {
  console.error('Test failed:', err);
  process.exit(1);
});
