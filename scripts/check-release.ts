#!/usr/bin/env node

/**
 * Encore Release Build Check
 * Verifies that release builds contain no debug tooling (HUD, debug commands)
 * and that debug builds retain them. Completely cross-platform (macOS, Windows, Linux).
 */

import { execFileSync, execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

function releaseTargetDir(): string {
  return path.resolve('target');
}

function releaseBinaryPath(): string {
  const binName = process.platform === 'win32' ? 'encore.exe' : 'encore';
  return path.join(releaseTargetDir(), 'release', binName);
}

function hasBinary(cmd: string): boolean {
  try {
    const checkCmd = process.platform === 'win32' ? `where ${cmd}` : `command -v ${cmd}`;
    execSync(checkCmd, { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

function checkFrontendBundle(): void {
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

  const isWindows = process.platform === 'win32';
  const binName = isWindows ? 'encore.exe' : 'encore';

  console.log('===> [1/4] Building Frontend for Production...');
  execSync('pnpm --filter encore-desktop build', { stdio: 'inherit', env });

  console.log('===> [2/4] Verifying Frontend Production Bundle has No Debug Tools...');
  checkFrontendBundle();

  console.log('===> [3/4] Verifying Release Binary has No Debug Commands...');
  execSync('cargo build --release --bin encore', {
    stdio: 'inherit',
    env: { ...env, CARGO_TARGET_DIR: releaseTargetDir() },
  });
  const releaseBin = releaseBinaryPath();
  if (!fs.existsSync(releaseBin)) {
    throw new Error(`Release binary not found at ${releaseBin}`);
  }
  const releaseContent = fs.readFileSync(releaseBin).toString('latin1');
  if (releaseContent.includes('debug_inject_pitch') || releaseContent.includes('debug_state')) {
    throw new Error('ERROR: Debug commands found in release binary!');
  }
  if (releaseContent.includes('encore-echo-plugin')) {
    throw new Error('ERROR: encore-echo-plugin found in release binary!');
  }
  if (releaseContent.includes('encore-fake-source-plugin')) {
    throw new Error('ERROR: encore-fake-source-plugin found in release binary!');
  }
  if (releaseContent.includes('encore-stems-fake-model')) {
    throw new Error('ERROR: encore-stems fake-model family found in release binary!');
  }

  console.log('===> [3b/4] Verifying encore-stems Release Build has No fake-model Family...');
  const stemsExtraArgs = process.argv
    .slice(2)
    .filter((arg) => arg !== '--')
    .map((arg) => arg.replace(/^encore-stems\//, ''));
  execFileSync('cargo', ['build', '--release', '-p', 'encore-stems', ...stemsExtraArgs], {
    stdio: 'inherit',
    env: { ...env, CARGO_TARGET_DIR: releaseTargetDir() },
  });
  const stemsRlib = path.join(releaseTargetDir(), 'release', 'libencore_stems.rlib');
  if (!fs.existsSync(stemsRlib)) {
    throw new Error(`encore-stems release library not found at ${stemsRlib}`);
  }
  const stemsContent = fs.readFileSync(stemsRlib).toString('latin1');
  if (stemsContent.includes('encore-stems-fake-model')) {
    throw new Error('ERROR: encore-stems fake-model family found in release build!');
  }

  console.log('===> [4/4] Verifying Debug Binary has Debug Commands...');
  execSync('cargo build --bin encore', { stdio: 'inherit', env });
  const debugBin = path.resolve('target/debug', binName);
  if (!fs.existsSync(debugBin)) {
    throw new Error(`Debug binary not found at ${debugBin}`);
  }
  const debugContent = fs.readFileSync(debugBin).toString('latin1');
  if (!debugContent.includes('debug_inject_pitch') || !debugContent.includes('debug_state')) {
    throw new Error('ERROR: Debug commands missing from debug binary!');
  }

  console.log('===> All release checks PASSED!');
}

try {
  main();
} catch (err: unknown) {
  console.error('\nRelease check failed:', err instanceof Error ? err.message : err);
  process.exit(1);
}
