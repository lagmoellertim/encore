#!/usr/bin/env node

/**
 * Dev harness test suite for Plugin Host facade & Tauri commands.
 * Exercises:
 * 1. fake_plugins: true lists the echo plugin with ready state
 * 2. installs a zip built from echo plugin into a temp data folder (starts off)
 * 3. turns it on
 * 4. saves options of every type; reads back password as { set: true }
 * 5. sees "Wrong password" error message from options/apply
 * 6. updates it from 1.0.0 to 1.1.0 (trust rule: off again)
 * 7. removes it cleanly
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

function crc32(buf: Buffer): number {
  let crc = ~0;
  for (let i = 0; i < buf.length; i++) {
    crc ^= buf[i];
    for (let j = 0; j < 8; j++) {
      crc = (crc >>> 1) ^ (-(crc & 1) & 0xedb88320);
    }
  }
  return ~crc >>> 0;
}

interface ZipEntry {
  name: string;
  data: Buffer | string;
}

function createZipBuffer(entries: ZipEntry[]): Buffer {
  const localChunks: Buffer[] = [];
  const cdChunks: Buffer[] = [];
  let offset = 0;

  for (const entry of entries) {
    const nameBuf = Buffer.from(entry.name);
    const dataBuf = Buffer.isBuffer(entry.data) ? entry.data : Buffer.from(entry.data);
    const crc = crc32(dataBuf);

    const localHdr = Buffer.alloc(30);
    localHdr.writeUInt32LE(0x04034b50, 0);
    localHdr.writeUInt16LE(20, 4);
    localHdr.writeUInt16LE(0, 6);
    localHdr.writeUInt16LE(0, 8); // Store (no compression)
    localHdr.writeUInt16LE(0, 10);
    localHdr.writeUInt16LE(0, 12);
    localHdr.writeUInt32LE(crc, 14);
    localHdr.writeUInt32LE(dataBuf.length, 18);
    localHdr.writeUInt32LE(dataBuf.length, 22);
    localHdr.writeUInt16LE(nameBuf.length, 26);
    localHdr.writeUInt16LE(0, 28);

    const cdHdr = Buffer.alloc(46);
    cdHdr.writeUInt32LE(0x02014b50, 0);
    cdHdr.writeUInt16LE(20, 4);
    cdHdr.writeUInt16LE(20, 6);
    cdHdr.writeUInt16LE(0, 8);
    cdHdr.writeUInt16LE(0, 10);
    cdHdr.writeUInt16LE(0, 12);
    cdHdr.writeUInt16LE(0, 14);
    cdHdr.writeUInt32LE(crc, 16);
    cdHdr.writeUInt32LE(dataBuf.length, 20);
    cdHdr.writeUInt32LE(dataBuf.length, 24);
    cdHdr.writeUInt16LE(nameBuf.length, 28);
    cdHdr.writeUInt16LE(0, 30);
    cdHdr.writeUInt16LE(0, 32);
    cdHdr.writeUInt16LE(0, 34);
    cdHdr.writeUInt16LE(0, 36);
    cdHdr.writeUInt32LE(0o755 << 16, 38);
    cdHdr.writeUInt32LE(offset, 42);

    localChunks.push(localHdr, nameBuf, dataBuf);
    cdChunks.push(cdHdr, nameBuf);
    offset += 30 + nameBuf.length + dataBuf.length;
  }

  const cdOffset = offset;
  const cdBuf = Buffer.concat(cdChunks);

  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(0, 4);
  eocd.writeUInt16LE(0, 6);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(cdBuf.length, 12);
  eocd.writeUInt32LE(cdOffset, 16);
  eocd.writeUInt16LE(0, 20);

  return Buffer.concat([...localChunks, cdBuf, eocd]);
}

function getEchoPluginBinary(): Buffer {
  const isWindows = process.platform === 'win32';
  const binName = isWindows ? 'encore-echo-plugin.exe' : 'encore-echo-plugin';
  const binPath = path.resolve('target/debug', binName);

  if (!fs.existsSync(binPath)) {
    console.log(`[Plugin Harness] Compiling ${binName}...`);
    execSync('cargo build --bin encore-echo-plugin', { stdio: 'inherit' });
  }

  if (!fs.existsSync(binPath)) {
    throw new Error(`Failed to find compiled echo plugin binary at ${binPath}`);
  }

  return fs.readFileSync(binPath);
}

async function runPluginsSuite() {
  console.log('===> [Plugin Host Harness Suite] Starting verification...');

  const tempRoot = path.resolve('target/dev-harness/data-dirs');
  fs.mkdirSync(tempRoot, { recursive: true });
  const testDataDir = fs.mkdtempSync(path.join(tempRoot, 'plugin-test-'));

  const echoBytes = getEchoPluginBinary();
  const isWindows = process.platform === 'win32';
  const relCmd = isWindows ? 'bin/encore-echo-plugin.exe' : 'bin/encore-echo-plugin';

  const manifestV1 = `api = 1

[plugin]
id = "installed-echo"
name = "Installed Echo"
version = "1.0.0"
description = "Echo plugin installed from zip"

[run.default]
command = "${relCmd}"

[[options]]
key = "greeting"
type = "text"
label = "Greeting"
default = "Hello"

[[options]]
key = "password"
type = "password"
label = "Password"
default = ""

[[options]]
key = "videoQuality"
type = "select"
label = "Video quality"
default = "1080"
choices = [
  { value = "1080", label = "1080p" },
  { value = "720", label = "720p" },
]

[[options]]
key = "languages"
type = "multiselect"
label = "Languages"
default = ["en"]
choices = [
  { value = "en", label = "English" },
  { value = "de", label = "German" },
]

[[options]]
key = "duetsOnly"
type = "checkbox"
label = "Duets only"
default = false
`;

  const manifestV2 = manifestV1.replace('version = "1.0.0"', 'version = "1.1.0"');

  const zipV1Path = path.join(testDataDir, 'installed-echo-1.0.0.zip');
  fs.writeFileSync(
    zipV1Path,
    createZipBuffer([
      { name: 'plugin.toml', data: manifestV1 },
      { name: relCmd, data: echoBytes },
    ])
  );

  const zipV2Path = path.join(testDataDir, 'installed-echo-1.1.0.zip');
  fs.writeFileSync(
    zipV2Path,
    createZipBuffer([
      { name: 'plugin.toml', data: manifestV2 },
      { name: relCmd, data: echoBytes },
    ])
  );

  try {
    // 1. Launch app with fake_plugins: true
    console.log('[Plugin Harness] 1. Launching app instance with fake_plugins: true...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      fake_plugins: true,
      rebuild: false,
    });

    // 2. Lists the echo plugin in app_state and plugins_list
    console.log('[Plugin Harness] 2. Checking plugin list contains fake echo plugin...');
    const state = await tools.appState();
    console.log(`  Debug state reported plugins count: ${state.plugins?.length || 0}`);
    const echoPlugin = state.plugins?.find((p: any) => p.id === 'echo');
    if (!echoPlugin) {
      throw new Error(`Expected echo plugin in app_state plugins, found: ${JSON.stringify(state.plugins)}`);
    }
    if (echoPlugin.state !== 'ready') {
      throw new Error(`Expected echo plugin state 'ready', got '${echoPlugin.state}'`);
    }
    console.log(`  ✓ Echo plugin listed with state '${echoPlugin.state}'`);

    const list1 = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_list');
    `)) as any[];
    if (!list1.some((p: any) => p.id === 'echo')) {
      throw new Error(`Expected echo plugin in plugins_list invoke, got: ${JSON.stringify(list1)}`);
    }
    console.log('  ✓ plugins_list command confirms echo plugin');

    // 3. Inspect zip
    console.log('[Plugin Harness] 3. Inspecting zip built from echo plugin...');
    const inspectRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_inspect_zip', { path: ${JSON.stringify(zipV1Path)} });
    `)) as any;
    if (inspectRes.id !== 'installed-echo' || inspectRes.version !== '1.0.0') {
      throw new Error(`Unexpected inspect_zip result: ${JSON.stringify(inspectRes)}`);
    }
    console.log('  ✓ plugins_inspect_zip validated id and version');

    // 4. Install zip
    console.log('[Plugin Harness] 4. Installing zip into temp data folder...');
    const installRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_install', { path: ${JSON.stringify(zipV1Path)} });
    `)) as any;
    if (installRes.id !== 'installed-echo' || installRes.state !== 'off') {
      throw new Error(`Expected newly installed plugin to be off, got: ${JSON.stringify(installRes)}`);
    }
    console.log(`  ✓ Installed plugin '${installRes.id}' initially in state '${installRes.state}'`);

    // 5. Turn it on
    console.log('[Plugin Harness] 5. Turning plugin on (plugins_set_enabled)...');
    const enabledRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_set_enabled', { id: 'installed-echo', on: true });
    `)) as any;
    if (enabledRes.state !== 'ready') {
      throw new Error(`Expected plugin state 'ready' after enabling, got: ${JSON.stringify(enabledRes)}`);
    }
    console.log(`  ✓ Plugin '${enabledRes.id}' turned on, state is '${enabledRes.state}'`);

    // 6. Save options of every type
    console.log('[Plugin Harness] 6. Saving options of every type (text, password, select, multiselect, checkbox)...');
    const setOptionsRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_options_set', {
        id: 'installed-echo',
        values: {
          greeting: 'Aura Cheers',
          password: 'my_super_secret_pw',
          videoQuality: '720',
          languages: ['en', 'de'],
          duetsOnly: true,
        }
      });
    `)) as any;
    if (setOptionsRes !== null) {
      throw new Error(`Expected options_set to succeed with null, got: ${JSON.stringify(setOptionsRes)}`);
    }
    console.log('  ✓ Options saved successfully');

    // Verify password reads back as { set: true }
    console.log('[Plugin Harness] 6b. Verifying password reads back as { set: true }...');
    const optionsReadBack = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_options_get', { id: 'installed-echo' });
    `)) as any;
    if (!optionsReadBack.password || optionsReadBack.password.set !== true) {
      throw new Error(`Expected password option to be { set: true }, got: ${JSON.stringify(optionsReadBack.password)}`);
    }
    if (
      optionsReadBack.greeting !== 'Aura Cheers' ||
      optionsReadBack.videoQuality !== '720' ||
      optionsReadBack.duetsOnly !== true
    ) {
      throw new Error(`Unexpected options values read back: ${JSON.stringify(optionsReadBack)}`);
    }
    console.log('  ✓ Options read back verified; password is { set: true }');

    // Start the plugin with a request so its process is running
    console.log('[Plugin Harness] Starting plugin process with a request...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('debug_plugin_request', {
        id: 'installed-echo',
        method: 'echo',
        params: { started: true }
      });
    `);

    const listRunning = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_list');
    `)) as any[];
    const echoProc = listRunning.find((p: any) => p.id === 'installed-echo');
    if (echoProc?.state !== 'running') {
      throw new Error(`Expected installed-echo to be in state 'running', got '${echoProc?.state}'`);
    }
    console.log(`  ✓ Plugin 'installed-echo' is running`);

    // 7. Test wrong password from options/apply (sent to running plugin)
    console.log('[Plugin Harness] 7. Testing wrong password refusal from options/apply...');
    const wrongPassRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_options_set', {
        id: 'installed-echo',
        values: {
          password: 'wrong',
        }
      });
    `)) as any;
    console.log(`  options_set with wrong password response: ${JSON.stringify(wrongPassRes)}`);
    if (!wrongPassRes || wrongPassRes.message !== 'Wrong password') {
      throw new Error(`Expected 'Wrong password' error message, got: ${JSON.stringify(wrongPassRes)}`);
    }
    console.log('  ✓ options/apply correctly returned "Wrong password"');

    // 8. Update plugin (off again)
    console.log('[Plugin Harness] 8. Updating plugin to 1.1.0 and checking trust rule (off again)...');
    const updateRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_install', { path: ${JSON.stringify(zipV2Path)} });
    `)) as any;
    if (updateRes.version !== '1.1.0' || updateRes.state !== 'off') {
      throw new Error(`Expected updated plugin to be version 1.1.0 and state 'off', got: ${JSON.stringify(updateRes)}`);
    }
    console.log(`  ✓ Updated plugin is 1.1.0 and state is '${updateRes.state}'`);

    // 9. Remove plugin
    console.log('[Plugin Harness] 9. Removing plugin (plugins_remove)...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('plugins_remove', { id: 'installed-echo' });
    `);
    const listAfterRemove = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke('plugins_list');
    `)) as any[];
    if (listAfterRemove.some((p: any) => p.id === 'installed-echo')) {
      throw new Error(`Plugin 'installed-echo' still present after remove`);
    }
    console.log('  ✓ Plugin removed successfully');

    console.log('===> [Plugin Host Harness Suite] ALL CHECKS PASSED!');
  } finally {
    try {
      await tools.appStop();
    } catch {}
    try {
      fs.rmSync(testDataDir, { recursive: true, force: true });
    } catch {}
  }
}

runPluginsSuite().catch((err) => {
  console.error('\nPlugin Harness Test FAILED:', err.message || err);
  process.exit(1);
});
