import { spawn, type ChildProcess } from 'node:child_process';
import * as net from 'node:net';
import * as path from 'node:path';
import * as fs from 'node:fs';
import { remote } from 'webdriverio';

interface SpikeResults {
  step1_spawn_free_port: boolean;
  step2_attach_remote: boolean;
  step3_execute_returns_value: boolean;
  step4_keys_reach_keydown: boolean;
  step5_screenshot_hidden_window: boolean;
  step6_tauri_internals_invoke: boolean;
  notes: string[];
}

async function getFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.listen(0, '127.0.0.1', () => {
      const port = (srv.address() as net.AddressInfo).port;
      srv.close(() => resolve(port));
    });
    srv.on('error', reject);
  });
}

async function waitForPort(port: number, timeoutMs = 15000): Promise<boolean> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/status`);
      if (res.ok) return true;
    } catch {
      // not ready yet
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  return false;
}

async function runSpike() {
  const results: SpikeResults = {
    step1_spawn_free_port: false,
    step2_attach_remote: false,
    step3_execute_returns_value: false,
    step4_keys_reach_keydown: false,
    step5_screenshot_hidden_window: false,
    step6_tauri_internals_invoke: false,
    notes: [],
  };

  let child: ChildProcess | null = null;
  let browser: WebdriverIO.Browser | null = null;

  try {
    // 1. Pick free port & spawn app
    const port = await getFreePort();
    console.log(`[SPIKE] 1. Free port chosen: ${port}`);

    const isWindows = process.platform === 'win32';
    const binaryPath = path.resolve('target/debug', isWindows ? 'aura-karaoke.exe' : 'aura-karaoke');
    if (!fs.existsSync(binaryPath)) {
      throw new Error(`Binary not found at ${binaryPath}. Run cargo build first.`);
    }

    child = spawn(binaryPath, [], {
      env: {
        ...process.env,
        TAURI_WEBDRIVER_PORT: String(port),
        WDIO_EMBEDDED_SERVER: 'true',
        AURA_HEADLESS: '1',
        AURA_MUTE: '1',
        AURA_LIBRARY_DIR: './songs',
      },
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    child.stderr?.on('data', (d) => {
      const line = d.toString();
      if (line.includes('ERROR') || line.includes('WARN')) {
        console.log(`[APP STDERR] ${line.trim()}`);
      }
    });

    const isReady = await waitForPort(port, 15000);
    if (!isReady) {
      throw new Error(`Embedded WebDriver did not become ready on port ${port} within 15s`);
    }
    results.step1_spawn_free_port = true;
    console.log(`[SPIKE] 1. App spawned & embedded WebDriver ready on port ${port} (PASS)`);

    // 2. Attach WebdriverIO remote() to the embedded driver and open a session
    console.log(`[SPIKE] 2. Attaching WebdriverIO remote()...`);
    browser = await remote({
      hostname: '127.0.0.1',
      port,
      path: '/',
      capabilities: {
        browserName: 'wry',
        'tauri:options': {
          application: binaryPath,
        },
      },
      logLevel: 'warn',
    });
    results.step2_attach_remote = true;
    console.log(`[SPIKE] 2. WebdriverIO session established (PASS)`);

    // Allow webview to load
    await new Promise((r) => setTimeout(r, 1500));

    // 3. executeScript returns values
    console.log(`[SPIKE] 3. Testing executeScript return values...`);
    const mathResult = await browser.executeScript('return 40 + 2;', []);
    const docTitle = await browser.execute(() => document.title);
    console.log(`[SPIKE] 3. Returned values: mathResult = ${mathResult}, docTitle = "${docTitle}"`);
    if (mathResult === 42 && typeof docTitle === 'string') {
      results.step3_execute_returns_value = true;
      console.log(`[SPIKE] 3. executeScript returns values (PASS)`);
    } else {
      results.notes.push(`Step 3 unexpected values: mathResult=${mathResult}, docTitle=${docTitle}`);
    }

    // 4. browser.keys(...) reaches app's keydown handlers (real key events)
    console.log(`[SPIKE] 4. Testing browser.keys(...) keydown events...`);
    await browser.execute(() => {
      (window as any).__received_keys = [];
      window.addEventListener('keydown', (ev) => {
        (window as any).__received_keys.push({
          key: ev.key,
          code: ev.code,
          isTrusted: ev.isTrusted,
        });
      });
    });

    await browser.keys(['ArrowDown']);
    await new Promise((r) => setTimeout(r, 300));
    await browser.keys(['Enter']);
    await new Promise((r) => setTimeout(r, 300));

    const receivedKeys = (await browser.execute(() => (window as any).__received_keys)) as Array<{
      key: string;
      code: string;
      isTrusted: boolean;
    }>;
    console.log(`[SPIKE] 4. Received key events:`, JSON.stringify(receivedKeys));
    const hasArrowDown = receivedKeys?.some((k) => k.key === 'ArrowDown');
    const hasEnter = receivedKeys?.some((k) => k.key === 'Enter');
    if (hasArrowDown && hasEnter) {
      results.step4_keys_reach_keydown = true;
      console.log(`[SPIKE] 4. Real key events reached keydown handlers (isTrusted: ${receivedKeys[0]?.isTrusted}) (PASS)`);
    } else {
      results.notes.push(`Step 4 keys missing: ${JSON.stringify(receivedKeys)}`);
    }

    // 5. A screenshot works while the window is hidden (AURA_HEADLESS=1)
    console.log(`[SPIKE] 5. Testing screenshot with hidden window (AURA_HEADLESS=1)...`);
    try {
      const screenshotBase64 = await browser.takeScreenshot();
      const targetDir = path.resolve('target/dev-harness');
      fs.mkdirSync(targetDir, { recursive: true });
      const screenshotPath = path.join(targetDir, 'spike_hidden_screenshot.png');
      fs.writeFileSync(screenshotPath, Buffer.from(screenshotBase64, 'base64'));
      const stat = fs.statSync(screenshotPath);
      console.log(`[SPIKE] 5. Screenshot captured: ${stat.size} bytes at ${screenshotPath}`);
      if (stat.size > 1000) {
        results.step5_screenshot_hidden_window = true;
        console.log(`[SPIKE] 5. Screenshot works while window is hidden (PASS)`);
      } else {
        results.notes.push(`Screenshot was suspiciously small: ${stat.size} bytes`);
      }
    } catch (e: any) {
      console.warn(`[SPIKE] 5. Screenshot failed:`, e.message);
      results.notes.push(`Step 5 failed: ${e.message}`);
    }

    // 6. window.__TAURI_INTERNALS__.invoke('get_audio_devices') via executeScript returns data
    console.log(`[SPIKE] 6. Testing window.__TAURI_INTERNALS__.invoke('get_audio_devices')...`);
    try {
      const devices = await browser.execute(async () => {
        return await (window as any).__TAURI_INTERNALS__.invoke('get_audio_devices');
      });

      console.log(`[SPIKE] 6. Audio devices response:`, JSON.stringify(devices));
      if (Array.isArray(devices)) {
        results.step6_tauri_internals_invoke = true;
        console.log(`[SPIKE] 6. __TAURI_INTERNALS__.invoke returned ${devices.length} audio devices (PASS)`);
      } else {
        results.notes.push(`Step 6 returned invalid data: ${JSON.stringify(devices)}`);
      }
    } catch (e: any) {
      console.warn(`[SPIKE] 6. Invoke failed:`, e.message);
      results.notes.push(`Step 6 failed: ${e.message}`);
    }
  } catch (err: any) {
    console.error(`[SPIKE ERROR]`, err);
    results.notes.push(`Fatal spike error: ${err.message}`);
  } finally {
    if (browser) {
      try {
        await (browser as any).deleteSession();
      } catch {}
    }
    if (child && !child.killed) {
      child.kill('SIGTERM');
    }
  }

  console.log('\n========================================');
  console.log('SPIKE SUMMARY:');
  console.log(`1. Spawn with free port: ${results.step1_spawn_free_port ? 'CONFIRMED' : 'FAILED'}`);
  console.log(`2. Attach WebdriverIO remote: ${results.step2_attach_remote ? 'CONFIRMED' : 'FAILED'}`);
  console.log(`3. executeScript returns values: ${results.step3_execute_returns_value ? 'CONFIRMED' : 'FAILED'}`);
  console.log(`4. browser.keys reaches handlers: ${results.step4_keys_reach_keydown ? 'CONFIRMED' : 'FAILED'}`);
  console.log(`5. Screenshot with hidden window: ${results.step5_screenshot_hidden_window ? 'CONFIRMED' : 'FAILED'}`);
  console.log(`6. __TAURI_INTERNALS__.invoke returns data: ${results.step6_tauri_internals_invoke ? 'CONFIRMED' : 'FAILED'}`);
  if (results.notes.length > 0) {
    console.log('Notes:', results.notes);
  }
  console.log('========================================\n');

  const allPassed =
    results.step1_spawn_free_port &&
    results.step2_attach_remote &&
    results.step3_execute_returns_value &&
    results.step4_keys_reach_keydown &&
    results.step5_screenshot_hidden_window &&
    results.step6_tauri_internals_invoke;

  if (!allPassed) {
    process.exit(1);
  }
}

runSpike();
