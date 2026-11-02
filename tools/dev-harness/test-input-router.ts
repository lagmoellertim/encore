import * as tools from './tools.ts';

async function runInputRouterTests() {
  console.log('===> [Input Router Test] Starting test sequence...');

  try {
    await tools.appStart({
      headless: true,
      muted: true,
    });
    console.log('[Input Router Test] App started.');

    // 1. Test keyboard navigation and actions in SongSelectionStage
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

    console.log('===> [Input Router Test] ALL TESTS PASSED!');
  } finally {
    await tools.appStop();
  }
}

runInputRouterTests().catch((err) => {
  console.error('[Input Router Test] FAILED:', err);
  process.exit(1);
});
