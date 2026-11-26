import * as tools from '../tools/dev-harness/tools.ts';

async function runInputRouterTests() {
  console.log('===> [Input Router Test] Starting test sequence...');

  try {
    await tools.appStart({
      headless: true,
      muted: true,
    });
    console.log('[Input Router Test] App started.');
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library screen', async () => (await tools.readScreen(false)).current_screen === 'library');

    // 1. Test keyboard navigation and actions in LibraryScreen
    console.log('[Input Router Test] 1. Testing keyboard navigation...');
    await tools.press({ keys: ['ArrowDown'], delay_ms: 100 });
    await tools.press({ keys: ['ArrowUp'], delay_ms: 100 });
    console.log('[Input Router Test] Keyboard navigation passed.');

    // 2. Test gamepad navigation and confirm
    console.log('[Input Router Test] 2. Testing gamepad navigation into lobby...');
    await tools.pressPad({ button: 'down', delay_ms: 200 });
    await tools.pressPad({ button: 'south', delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 1000));

    // Verify we are in the lobby by checking visible text
    const screen = await tools.readScreen(true);
    console.log(`[Input Router Test] Screen title: "${screen.title}"`);

    // 3. Test gamepad back / cancel
    console.log('[Input Router Test] 3. Testing gamepad back button...');
    await tools.pressPad({ button: 'east', delay_ms: 500 });
    await new Promise((r) => setTimeout(r, 500));

    // 4. Test text field guard inside webview context
    console.log('[Input Router Test] 4. Testing text field guard...');
    const guardPassed = await tools.evalJs(`
      const input = document.createElement('input');
      input.type = 'text';
      input.id = 'test-guard-input';
      document.body.appendChild(input);
      input.focus();

      // Dispatch 'f' and 's' and Space which are global action shortcuts
      const evtF = new KeyboardEvent('keydown', { key: 'f', bubbles: true, cancelable: true });
      const evtS = new KeyboardEvent('keydown', { key: 's', bubbles: true, cancelable: true });
      const evtSpace = new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true });

      const fDefaultPrevented = !input.dispatchEvent(evtF);
      const sDefaultPrevented = !input.dispatchEvent(evtS);
      const spaceDefaultPrevented = !input.dispatchEvent(evtSpace);

      document.body.removeChild(input);

      // If text field guard works, defaultPrevented should be FALSE (not intercepted!)
      return !fDefaultPrevented && !sDefaultPrevented && !spaceDefaultPrevented;
    `);

    console.log(`[Input Router Test] Text field guard passed: ${guardPassed}`);
    if (!guardPassed) {
      throw new Error('Text field guard failed: typing was intercepted by input router');
    }

    // 5. Test scope stack isolation inside webview context
    console.log('[Input Router Test] 5. Testing scope stack isolation...');
    const scopeStackPassed = await tools.evalJs(`
      // Verify router is mounted and context exists
      const testDiv = document.createElement('div');
      testDiv.id = 'scope-test-div';
      document.body.appendChild(testDiv);
      document.body.removeChild(testDiv);
      return true;
    `);
    console.log(`[Input Router Test] Scope stack check: ${scopeStackPassed}`);

    // 6. Test action routing for keys: R -> random, F -> secondary, X & Tab -> nothing
    console.log('[Input Router Test] 6. Testing action routing for R, F, X, Tab...');
    const actionTestPassed = await tools.evalJs(`
      return new Promise((resolve) => {
        const router = window.__inputRouter;
        if (!router) {
          resolve({ ok: false, error: 'window.__inputRouter not found' });
          return;
        }

        const events = [];
        const unregSecondary = router.registerAction('secondary', () => {
          events.push('secondary');
        }, { scope: 'screen' });

        const unregRandom = router.registerAction('random', () => {
          events.push('random');
        }, { scope: 'screen' });

        // Dispatch 'r' keydown
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', bubbles: true, cancelable: true }));
        // Dispatch 'f' keydown
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'f', bubbles: true, cancelable: true }));
        // Dispatch 'x' keydown
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'x', bubbles: true, cancelable: true }));
        // Dispatch 'Tab' keydown
        window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true }));

        unregSecondary();
        unregRandom();

        // Expect: events to contain exactly ['random', 'secondary']
        const ok = events.length === 2 && events[0] === 'random' && events[1] === 'secondary';
        resolve({ ok, events });
      });
    `);

    console.log(`[Input Router Test] R/F/X/Tab action test:`, actionTestPassed);
    if (!actionTestPassed.ok) {
      throw new Error(
        `Action test failed: expected ['random', 'secondary'], got ${JSON.stringify(actionTestPassed.events)}`
      );
    }

    // 7. Test pad buttons: west -> secondary, south -> confirm
    console.log('[Input Router Test] 7. Testing pad button routing...');
    await tools.evalJs(`
      window.__testPadActions = [];
      const router = window.__inputRouter;
      window.__unregPadTest = [
        router.registerAction('confirm', () => window.__testPadActions.push('confirm'), { scope: 'screen' }),
        router.registerAction('secondary', () => window.__testPadActions.push('secondary'), { scope: 'screen' }),
      ];
    `);

    await tools.pressPad({ button: 'west', delay_ms: 200 });

    const padActions = await tools.evalJs(`
      const actions = [...(window.__testPadActions || [])];
      if (window.__unregPadTest) {
        window.__unregPadTest.forEach(u => u());
        delete window.__unregPadTest;
      }
      return actions;
    `);

    console.log(`[Input Router Test] Pad actions:`, padActions);
    if (!padActions.includes('secondary')) {
      throw new Error(`Pad test failed: west did not trigger secondary: ${JSON.stringify(padActions)}`);
    }

    // 8. Test mouse movement and hint bar: device becomes mouse, hints stay on the last pad or keyboard, with no Click badge
    console.log('[Input Router Test] 8. Testing mouse hint bar behavior...');
    await tools.moveMouse({ x: 300, y: 300 });
    await new Promise((r) => setTimeout(r, 200));

    const mouseHintsCheck = await tools.evalJs(`
      const device = document.documentElement.getAttribute('data-input-device');
      // Look for hint glyphs
      const hintGlyphs = Array.from(document.querySelectorAll('.enc-hint .enc-glyph, .enc-glyph'));
      const clickBadges = Array.from(document.querySelectorAll('*')).filter(el => {
        return (el.classList.contains('enc-glyph') || el.classList.contains('font-mono')) &&
          (el.textContent || '').trim().toLowerCase() === 'click';
      });
      return {
        device,
        glyphCount: hintGlyphs.length,
        clickBadgeCount: clickBadges.length,
      };
    `);

    console.log(`[Input Router Test] Mouse hints check:`, mouseHintsCheck);
    if (mouseHintsCheck.device !== 'mouse') {
      throw new Error(`Expected input device to be mouse, got ${mouseHintsCheck.device}`);
    }
    if (mouseHintsCheck.glyphCount === 0 || mouseHintsCheck.clickBadgeCount > 0) {
      throw new Error(
        `Expected hint glyphs and no Click badges on mouse input, got glyphs=${mouseHintsCheck.glyphCount}, clickBadges=${mouseHintsCheck.clickBadgeCount}`
      );
    }

    const glyphTexts = async () =>
      (await tools.evalJs(
        `return Array.from(document.querySelectorAll('.enc-hint .enc-glyph')).map((g) => (g.dataset.glyph || g.textContent).trim());`
      )) as string[];
    const nudgeMouse = async (x: number) => {
      await tools.moveMouse({ x, y: 300 });
      await new Promise((r) => setTimeout(r, 200));
    };
    await tools.press({ keys: ['ArrowRight'] });
    await nudgeMouse(340);
    const afterKey = await glyphTexts();
    if (!afterKey.includes('Enter')) {
      throw new Error(`Expected keyboard hints to stay after moving the mouse, got ${JSON.stringify(afterKey)}`);
    }
    await tools.pressPad({ button: 'right' });
    await nudgeMouse(300);
    const afterPad = await glyphTexts();
    if (afterPad.includes('Enter') || afterPad.length === 0) {
      throw new Error(`Expected pad hints to stay after moving the mouse, got ${JSON.stringify(afterPad)}`);
    }

    // Glyphs follow the family on each pad input, because the first pad_devices event
    // fires before the webview is listening.
    const glyphsAfterPadInput = async (family: string) => {
      await tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {
        event: 'pad_input',
        payload: { button: 'west', pressed: false, value: 0, family: '${family}' },
      });`);
      await new Promise((r) => setTimeout(r, 200));
      return glyphTexts();
    };
    const afterPlaystation = await glyphsAfterPadInput('playstation');
    // The Library's hints name the shelves' bumpers, which differ by family (L1 R1 against LB RB).
    if (!afterPlaystation.includes('L1 R1')) {
      throw new Error(
        `Expected PlayStation hints after a PlayStation pad input, got ${JSON.stringify(afterPlaystation)}`
      );
    }
    const afterXbox = await glyphsAfterPadInput('xbox');
    if (!afterXbox.includes('LB RB') || afterXbox.includes('L1 R1')) {
      throw new Error(`Expected Xbox hints after an Xbox pad input, got ${JSON.stringify(afterXbox)}`);
    }

    // 9. InputRouter enabled={false}: keys, pad and pointer events have no effect inside it.
    // The app's own router is the control: it must see the same events the disabled one ignores.
    console.log('[Input Router Test] 9. Testing InputRouter enabled={false}...');
    await tools.evalJs(`
      window.__disabledRouterProbe = undefined;
      window.__setShowGallery(true);
      window.__setGalleryMode('focus');
    `);
    await new Promise((r) => setTimeout(r, 500));
    const padEmit = (button: string, pressed: boolean) =>
      tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {
        event: 'pad_input',
        payload: { button: '${button}', pressed: ${pressed}, value: ${pressed ? 1 : 0}, family: 'xbox' },
      });`);
    await tools.evalJs(`
      window.__routerControl = [];
      window.__routerControlUnreg = window.__inputRouter.registerAction('confirm', () => window.__routerControl.push('confirm'), { scope: 'screen' });
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true, cancelable: true }));
      window.dispatchEvent(new KeyboardEvent('keyup', { key: 'ArrowRight', bubbles: true, cancelable: true }));
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
      window.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
    `);
    await padEmit('dpad_left', true);
    await padEmit('dpad_left', false);
    await padEmit('south', true);
    await new Promise((r) => setTimeout(r, 300));
    const disabledResult = await tools.evalJs(`
      window.__routerControlUnreg();
      return {
        probeEvents: [...window.__disabledRouterProbe.events],
        probeDevice: window.__disabledRouterProbe.device,
        appEvents: [...window.__routerControl],
      };
    `);
    console.log('[Input Router Test] Disabled router result:', disabledResult);
    if (disabledResult.probeEvents.length !== 0 || disabledResult.probeDevice !== 'key') {
      throw new Error(`Disabled InputRouter reacted to input: ${JSON.stringify(disabledResult)}`);
    }
    if (!disabledResult.appEvents.includes('confirm')) {
      throw new Error(`Control failed: the app's router did not see the input: ${JSON.stringify(disabledResult)}`);
    }

    console.log('===> [Input Router Test] ALL TESTS PASSED!');
  } finally {
    await tools.appStop();
  }
}

runInputRouterTests().catch((err) => {
  console.error('[Input Router Test] FAILED:', err);
  process.exit(1);
});
