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

    // 3. Verify that the full real library is loaded via native Tauri IPC
    const body = await $('body');
    const bodyText = await body.getText();
    expect(bodyText).toContain('AuraKaraoke');
    expect(bodyText).toContain('73 TRACKS');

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
    await browser.saveScreenshot('/var/folders/xh/8mw04jcd0_g64xd_xd6dntdw0000gp/T/opencode/aurakaraoke_native_wdio.png');
  });
});
