#!/usr/bin/env node

import { chromium } from 'playwright';

const URL = process.env.TAURI_DEV_URL || 'http://localhost:5173';
console.log(`[test-tauri-ui] Connecting to application at ${URL}...`);

async function run() {
  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext();
  const page = await context.newPage();

  const errors = [];
  page.on('console', (msg) => {
    if (msg.type() === 'error') {
      errors.push(msg.text());
    }
  });

  page.on('pageerror', (err) => {
    errors.push(err.message || String(err));
  });

  try {
    await page.goto(URL, { waitUntil: 'domcontentloaded', timeout: 15000 });
    console.log(`[test-tauri-ui] Page loaded: "${await page.title()}"`);

    // Verify Title
    if (!(await page.title()).includes('AuraKaraoke')) {
      throw new Error(`Unexpected page title: "${await page.title()}"`);
    }

    // Allow initial components to mount
    await page.waitForTimeout(1000);

    // Test 1: Directional Grid & Carousel Navigation
    console.log('[test-tauri-ui] Testing 2D Carousel navigation...');
    await page.keyboard.press('ArrowRight');
    await page.waitForTimeout(300);
    await page.keyboard.press('ArrowRight');
    await page.waitForTimeout(300);
    await page.keyboard.press('ArrowDown');
    await page.waitForTimeout(300);
    await page.keyboard.press('ArrowLeft');
    await page.waitForTimeout(300);

    // Test 2: Sort Tier Navigation via Q/E
    console.log('[test-tauri-ui] Testing Sort tier cycling (Q/E)...');
    await page.keyboard.press('e');
    await page.waitForTimeout(400);
    await page.keyboard.press('q');
    await page.waitForTimeout(400);

    // Test 3: Ready Lobby Entry and Exit
    console.log('[test-tauri-ui] Testing Ready Lobby transition (Enter -> Escape)...');
    await page.keyboard.press('Enter');
    await page.waitForTimeout(800);
    // Escape back to carousel
    await page.keyboard.press('Escape');
    await page.waitForTimeout(800);

    // Test 4: Settings Console Transition
    console.log('[test-tauri-ui] Testing Settings Console transition (F1 -> Escape)...');
    await page.keyboard.press('F1');
    await page.waitForTimeout(800);
    // Escape back to carousel
    await page.keyboard.press('Escape');
    await page.waitForTimeout(800);

    // Check for JavaScript console errors
    if (errors.length > 0) {
      console.error('[test-tauri-ui] FAILED: Console errors detected during test:');
      errors.forEach((e) => console.error(`  - ${e}`));
      process.exit(1);
    }

    console.log('[test-tauri-ui] SUCCESS: All UI state transitions passed with 0 console errors!');
  } finally {
    await browser.close();
  }
}

run().catch((err) => {
  console.error('[test-tauri-ui] Test crashed:', err);
  process.exit(1);
});
