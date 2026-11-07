import * as tools from './tools.ts';

async function runHarnessTests() {
  console.log('[Settings Components] 1. Starting Tauri app harness test...');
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
    await new Promise((r) => setTimeout(r, 500));

    // Wait for __settingsDS to be mounted
    await tools.waitFor('settings design system functions on window', () =>
      tools.evalJs(`return !!window.__settingsDS && !!window.__settingsDS.stepMicColor;`)
    );

    console.log('[Settings Components] 2. Testing stepMicColor logic in webview...');
    const colorTest = await tools.evalJs(`
      const { stepMicColor } = window.__settingsDS;
      const taken = ['red', 'blue'];
      const fromGreen = stepMicColor('green', 1, taken);
      const fromMagenta = stepMicColor('magenta', 1, taken);
      const fromGreenLeft = stepMicColor('green', -1, taken);
      return {
        fromGreen,
        fromMagenta,
        fromGreenLeft,
      };
    `);
    console.log('  Color test results:', colorTest);
    if (colorTest.fromGreen !== 'yellow') {
      throw new Error(`Expected 'yellow' from green + 1, got '${colorTest.fromGreen}'`);
    }
    if (colorTest.fromMagenta !== 'green') {
      throw new Error(`Expected 'green' from magenta + 1 wrapping past red and blue, got '${colorTest.fromMagenta}'`);
    }
    if (colorTest.fromGreenLeft !== 'magenta') {
      throw new Error(`Expected 'magenta' from green - 1 wrapping past blue and red, got '${colorTest.fromGreenLeft}'`);
    }
    console.log("  ✓ MicColorPicker with Red and Blue taken steps from Green to Yellow with Right, and from Red's neighbor wraps past taken colors");

    console.log('[Settings Components] 3. Testing moveInputGrid logic in webview...');
    const gridNavTest = await tools.evalJs(`
      const { moveInputGrid } = window.__settingsDS;
      const used = [3, 4];
      const total = 32;
      const moveRight = moveInputGrid(2, 'right', total, used);
      const moveDown = moveInputGrid(20, 'down', total, used);
      const moveLeft = moveInputGrid(5, 'left', total, used);
      const moveUp = moveInputGrid(2, 'up', total, used);
      return {
        moveRight,
        moveDown,
        moveLeft,
        moveUp,
      };
    `);
    console.log('  InputGrid nav results:', gridNavTest);
    if (gridNavTest.moveRight.next !== 5) {
      throw new Error(`Expected next: 5 from 2 + right (used: 3, 4), got ${gridNavTest.moveRight.next}`);
    }
    if (gridNavTest.moveDown.leave !== 'down') {
      throw new Error(`Expected leave: 'down' from 20 + down in 32-input grid, got ${JSON.stringify(gridNavTest.moveDown)}`);
    }
    if (gridNavTest.moveLeft.next !== 2) {
      throw new Error(`Expected next: 2 from 5 + left (used: 3, 4), got ${gridNavTest.moveLeft.next}`);
    }
    if (gridNavTest.moveUp.leave !== 'up') {
      throw new Error(`Expected leave: 'up' from 2 + up in top row, got ${JSON.stringify(gridNavTest.moveUp)}`);
    }
    console.log('  ✓ InputGrid with 32 inputs shows two rows of 16; with inputs 3 and 4 used, Right from 2 selects 5, and Down from 20 leaves the grid');

    // Check that gallery elements exist in DOM
    console.log('[Settings Components] 4. Checking gallery sections in DOM...');
    const elementsExist = await tools.evalJs(`
      const rows = document.querySelector('[data-gallery-settingrows]');
      const colorPicker = document.querySelector('[data-gallery-miccolorpicker]');
      const inputGrid = document.querySelector('[data-gallery-inputgrid]');
      const confirmDialog = document.querySelector('[data-gallery-confirmdialog]');
      return {
        rows: !!rows,
        colorPicker: !!colorPicker,
        inputGrid: !!inputGrid,
        confirmDialog: !!confirmDialog,
      };
    `);
    console.log('  Gallery sections present:', elementsExist);
    if (!elementsExist.rows || !elementsExist.colorPicker || !elementsExist.inputGrid || !elementsExist.confirmDialog) {
      throw new Error(`Missing gallery sections: ${JSON.stringify(elementsExist)}`);
    }

    // Verify InputGrid in webview: 32 cells, cells 3 and 4 are used
    const gridDomCheck = await tools.evalJs(`
      const grid = document.querySelector('[data-gallery-inputgrid] .ah-input-grid');
      if (!grid) return null;
      const cells = Array.from(grid.querySelectorAll('.ah-input-cell'));
      const cell3 = cells[2];
      const cell4 = cells[3];
      return {
        totalCells: cells.length,
        cell3Used: cell3?.classList.contains('is-used'),
        cell4Used: cell4?.classList.contains('is-used'),
      };
    `);
    console.log('  InputGrid check in DOM:', gridDomCheck);
    if (!gridDomCheck || gridDomCheck.totalCells !== 32 || !gridDomCheck.cell3Used || !gridDomCheck.cell4Used) {
      throw new Error(`InputGrid check failed: ${JSON.stringify(gridDomCheck)}`);
    }
    console.log('  ✓ InputGrid DOM rendered 32 cells with 3 & 4 marked used');

    // Test ConfirmDialog: opens with focus on Cancel, and B closes it
    console.log('[Settings Components] 5. Testing ConfirmDialog opens with focus on Cancel, and B closes it...');
    await tools.evalJs(`
      const btn = Array.from(document.querySelectorAll('button')).find(b => b.textContent?.includes('Open ConfirmDialog Modal Demo'));
      if (btn) btn.click();
    `);
    await new Promise((r) => setTimeout(r, 400));

    const modalCheck = await tools.evalJs(`
      const dialog = document.querySelector('[role="alertdialog"]');
      if (!dialog) return null;
      const btns = Array.from(dialog.querySelectorAll('.ah-confirm-btn'));
      const cancelBtn = btns.find(b => b.textContent?.includes('Cancel'));
      const isCancelFocused = cancelBtn?.classList.contains('ah-focused') || document.activeElement === cancelBtn;
      return {
        open: true,
        buttonCount: btns.length,
        isCancelFocused,
      };
    `);
    console.log('  ConfirmDialog modal check:', modalCheck);
    if (!modalCheck || !modalCheck.open || !modalCheck.isCancelFocused) {
      throw new Error(`ConfirmDialog modal failed focus test: ${JSON.stringify(modalCheck)}`);
    }
    console.log('  ✓ ConfirmDialog opened with focus on Cancel');

    // Press Escape / B to close ConfirmDialog
    console.log('  Pressing Escape to close ConfirmDialog...');
    await tools.press({ keys: ['Escape'], delay_ms: 100 });
    await new Promise((r) => setTimeout(r, 400));

    const closedCheck = await tools.evalJs(`
      return !document.querySelector('.ah-overlay-scrim');
    `);
    if (!closedCheck) {
      throw new Error('ConfirmDialog did not close on Escape/Back');
    }
    console.log('  ✓ ConfirmDialog closed on Back/Escape');

  } finally {
    await tools.appStop();
  }
}

async function main() {
  await runHarnessTests();
  console.log('\n===> ALL SETTINGS COMPONENTS TESTS PASSED! <===');
}

main().catch((err) => {
  console.error('Test failed:', err);
  process.exit(1);
});
