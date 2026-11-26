#!/usr/bin/env node

/**
 * Encore Native Desktop E2E Test Runner
 * Cross-platform runner (macOS, Windows, Linux) driving the compiled native desktop binary
 * via Tauri's embedded WebDriver.
 */

import { execSync } from 'node:child_process';
import * as net from 'node:net';

function hasBinary(cmd: string): boolean {
  try {
    const checkCmd = process.platform === 'win32' ? `where ${cmd}` : `command -v ${cmd}`;
    execSync(checkCmd, { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

async function getFreePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const s = net.createServer();
    s.listen(0, '127.0.0.1', () => {
      const addr = s.address();
      if (addr && typeof addr === 'object') {
        const port = addr.port;
        s.close(() => resolve(port));
      } else {
        s.close(() => reject(new Error('Failed to obtain port')));
      }
    });
    s.on('error', reject);
  });
}

async function main() {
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

  const port = env.TAURI_WEBDRIVER_PORT || String(await getFreePort());
  env.TAURI_WEBDRIVER_PORT = port;
  env.ENCORE_LIBRARY_DIR = env.ENCORE_LIBRARY_DIR || './target/test-songs';
  env.ENCORE_MUTE = env.ENCORE_MUTE || '1';
  env.ENCORE_HEADLESS = env.ENCORE_HEADLESS || '1';

  // pnpm verify sets ENCORE_SKIP_BUILD for its parallel stage, having already built the binary.
  if (!env.ENCORE_SKIP_BUILD) {
    console.log('===> [Native Desktop Test] Ensuring native desktop binary is compiled...');
    execSync('cargo build --bin encore', { stdio: 'inherit', env });
  }

  console.log('===> [Native Desktop Test] Ensuring test song library fixtures are generated...');
  execSync('node tools/dev-harness/test-library.ts', { stdio: 'inherit', env });

  console.log(`===> [Native Desktop Test] Running official Tauri WebDriver test suite on port ${port}...`);
  execSync('pnpm exec wdio run wdio.conf.ts', { stdio: 'inherit', env });

  console.log('===> Native Tauri Desktop Application Test PASSED!');
}

main().catch((err: unknown) => {
  console.error('ERROR in Native Desktop Test:', err instanceof Error ? err.message : err);
  process.exit(1);
});
