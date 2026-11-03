#!/usr/bin/env node

/**
 * AuraKaraoke Full Verification Script
 * Cross-platform verification (macOS, Windows, Linux) validating:
 * 1. Rust workspace tests (including pitch golden test)
 * 2. Frontend desktop app build & production bundle leak check
 * 3. Dev harness self-test and suites (input router, focus, shell, mic registry, smoke walk)
 * 4. Full native desktop UI test via WebDriver
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

function hasBinary(cmd: string): boolean {
  try {
    const checkCmd = process.platform === 'win32' ? `where ${cmd}` : `command -v ${cmd}`;
    execSync(checkCmd, { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

function checkFrontendBundleLeak(): void {
  const assetsDir = path.resolve('apps/desktop/dist/assets');
  if (!fs.existsSync(assetsDir)) {
    throw new Error(`Frontend dist assets directory not found at ${assetsDir}`);
  }

  const forbiddenRegex = /debug_inject_pitch|debug_state|Live Pitch Telemetry|Captured Twitches|Live Oscilloscope/;
  const files = fs.readdirSync(assetsDir).filter((f) => f.endsWith('.js'));

  for (const file of files) {
    const content = fs.readFileSync(path.join(assetsDir, file), 'utf8');
    if (forbiddenRegex.test(content)) {
      throw new Error(`ERROR: Debug tools leaked into production frontend bundle in ${file}!`);
    }
  }
}

function checkReleaseBinaryLeak(): void {
  const isWindows = process.platform === 'win32';
  const binName = isWindows ? 'aura-karaoke.exe' : 'aura-karaoke';
  const releaseBin = path.resolve('target/release', binName);

  if (fs.existsSync(releaseBin)) {
    const buffer = fs.readFileSync(releaseBin);
    const content = buffer.toString('latin1');
    if (content.includes('debug_inject_pitch') || content.includes('debug_state')) {
      throw new Error('ERROR: Debug commands found in release binary!');
    }
  }
}

function checkAudioEngineGuard(): void {
  const srcDir = path.resolve('apps/desktop/src');
  const files: string[] = [];

  function scanDir(dir: string) {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const fullPath = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        scanDir(fullPath);
      } else if (/\.(tsx?|jsx?|html)$/.test(entry.name)) {
        files.push(fullPath);
      }
    }
  }
  scanDir(srcDir);

  const forbiddenPatterns = [
    { regex: /new\s+Audio\s*\(/, name: 'new Audio()' },
    { regex: /\bAudioContext\b/, name: 'AudioContext' },
    { regex: /<audio\b/, name: '<audio> element' },
    { regex: /<video\b(?![^>]*\bmuted\b)/, name: 'unmuted <video> element' },
  ];

  for (const file of files) {
    const content = fs.readFileSync(file, 'utf8');
    for (const { regex, name } of forbiddenPatterns) {
      if (regex.test(content)) {
        throw new Error(
          `Audio engine guard violation in ${path.relative(process.cwd(), file)}: forbidden ${name} found. Every sound must go through the Rust audio engine!`
        );
      }
    }
  }
}

function main() {
  const env: NodeJS.ProcessEnv = { ...process.env };

  if (process.env.RUSTC_WRAPPER !== undefined) {
    env.RUSTC_WRAPPER = process.env.RUSTC_WRAPPER;
  } else if (hasBinary('sccache')) {
    try {
      execSync('sccache --show-stats', { stdio: 'ignore' });
      env.RUSTC_WRAPPER = 'sccache';
      env.SCCACHE_CACHE_SIZE = env.SCCACHE_CACHE_SIZE || '30G';
    } catch {
      env.RUSTC_WRAPPER = '';
    }
  }

  console.log('===> [1/4] Running Rust Workspace Tests...');
  execSync('cargo test --workspace', { stdio: 'inherit', env });

  console.log('===> [1.5/4] Checking IPC bindings freshness...');
  execSync('cargo run --bin export_bindings', { stdio: 'inherit', env });
  execSync('git diff --exit-code apps/desktop/src/ipc/bindings.ts apps/desktop/src/ipc/debug_bindings.ts', { stdio: 'inherit', env });

  console.log('===> [2/4] Building Desktop App (TypeScript + Vite) & Checking Leaks...');
  execSync('pnpm --filter aura-desktop build', { stdio: 'inherit', env });
  checkAudioEngineGuard();
  checkFrontendBundleLeak();
  checkReleaseBinaryLeak();

  console.log('===> [3/4] Running Dev Harness Self-Test...');
  execSync('node tools/dev-harness/selftest.ts', { stdio: 'inherit', env });

  for (const suite of ['test-input-router', 'test-focus-manager', 'test-shell', 'test-mic-registry', 'smokewalk']) {
    console.log(`===> [3/4] Running Dev Harness suite ${suite}...`);
    execSync(`node tools/dev-harness/${suite}.ts`, { stdio: 'inherit', env });
  }

  console.log('===> [4/4] Testing Full Application UI via WebDriver...');
  execSync('node scripts/test-tauri-ui.ts', { stdio: 'inherit', env });

  console.log('===> All verification checks PASSED!');
}

try {
  main();
} catch (err: any) {
  console.error('\nVerification failed:', err.message || err);
  process.exit(1);
}
