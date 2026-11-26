import * as assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { browser, $ } from '@wdio/globals';

describe('Encore Native Desktop Application', () => {
  it('should launch the native Tauri binary and load the full music library', async () => {
    // 1. Verify Title & Set Living-Room TV 1080p Viewport (1920x1080)
    assert.strictEqual(await browser.getTitle(), 'Encore');
    await browser.setWindowSize(1920, 1080);
    const winSize = await browser.getWindowSize();
    console.log('[DEBUG] Living Room TV Viewport:', winSize);

    // 2. Allow real library scan to populate, then open Library from the Main Menu
    await browser.pause(2000);
    const singBtn = await $('button*=Sing');
    await singBtn.click();
    await browser.waitUntil(async () => (await $('body').getText()).includes('All songs'), {
      timeout: 5000,
      timeoutMsg: 'Expected Library ("All songs") after clicking Sing on Main Menu',
    });

    // 3. Verify that the sample library is loaded via native Tauri IPC
    const body = await $('body');
    const bodyText = await body.getText();
    assert.ok(bodyText.includes('All songs'), `Expected "All songs" in body text`);
    assert.ok(bodyText.includes('Bohemian Star'), `Expected "Bohemian Star" in body text`);

    // 4. Test clicking the Sort pill via WebDriver (Encore Library: it cycles the sort)
    const sortBtn = await $('button.encl-sort');
    await sortBtn.click();
    await browser.pause(500);

    // Test clicking a shelf button
    const favShelf = await $('button*=Favorites');
    if (await favShelf.isExisting()) {
      await favShelf.click();
      await browser.pause(500);
    }

    // 5. Capture screenshot directly from the native webview via WebDriver
    const screenshotDir = path.resolve('target/e2e');
    fs.mkdirSync(screenshotDir, { recursive: true });
    await browser.saveScreenshot(path.join(screenshotDir, 'encore_native_wdio.png'));
  });
});
