import * as fs from 'node:fs';
import * as path from 'node:path';
import { browser, expect, $ } from '@wdio/globals';

describe('AuraKaraoke Native Desktop Application', () => {
  it('should launch the native Tauri binary and load the full music library', async () => {
    // 1. Verify Title & Set Living-Room TV 1080p Viewport (1920x1080)
    await expect(browser).toHaveTitle('AuraKaraoke');
    await browser.setWindowSize(1920, 1080);
    const winSize = await browser.getWindowSize();
    console.log('[DEBUG] Living Room TV Viewport:', winSize);

    // 2. Allow real library scan to populate
    await browser.pause(2000);

    // 3. Verify that the sample library is loaded via native Tauri IPC
    const body = await $('body');
    const bodyText = await body.getText();
    expect(bodyText).toContain('AuraKaraoke');
    expect(bodyText).toContain('4 TRACKS');
    expect(bodyText).toContain('Bohemian Rhapsody');

    // 4. Test clicking sort tabs via WebDriver
    const titleSortBtn = await $('button*=TITLE');
    await titleSortBtn.click();
    await browser.pause(500);

    const artistSortBtn = await $('button*=ARTIST');
    await artistSortBtn.click();
    await browser.pause(500);

    const recSortBtn = await $('button*=RECOMMENDED');
    await recSortBtn.click();
    await browser.pause(500);

    // 5. Capture screenshot directly from the native webview via WebDriver
    const screenshotDir = path.resolve('target/e2e');
    fs.mkdirSync(screenshotDir, { recursive: true });
    await browser.saveScreenshot(path.join(screenshotDir, 'aurakaraoke_native_wdio.png'));
  });
});
