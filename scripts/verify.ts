#!/usr/bin/env node

/**
 * Encore Full Verification Script
 * Cross-platform verification (macOS, Windows, Linux), after pruning target/debug if it is over
 * its size limit (scripts/prune-target.ts), validating:
 * 1. Rust workspace tests (including the pitch golden test, and every scene of the app drawn once)
 * 2. The generated files are fresh: the licence list and the plugin protocol
 * 3. The TypeScript code: types, lint, formatting, unit tests
 * 4. The dev harness can start and drive the app
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { ensureOnnxRuntime } from './onnxruntime.ts';
import { pruneTarget } from './prune-target.ts';

function hasBinary(cmd: string): boolean {
  try {
    const checkCmd = process.platform === 'win32' ? `where ${cmd}` : `command -v ${cmd}`;
    execSync(checkCmd, { stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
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

  // Keeps the build folders from growing without bound across builds (see scripts/prune-target.ts).
  pruneTarget();
  // Encore's ONNX Runtime, which every Rust build links (scripts/onnxruntime.ts).
  await ensureOnnxRuntime();

  console.log('===> [1/4] Running Rust Workspace Tests...');
  execSync('cargo test --workspace', { stdio: 'inherit', env });

  console.log('===> [2/4] Checking that the licence list and the plugin protocol are fresh...');
  execSync('cargo fetch --locked', { stdio: 'inherit', env });
  execSync('node scripts/licences.ts --check', { stdio: 'inherit', env });
  const openrpcPath = path.resolve('protocol/plugin-protocol.openrpc.json');
  const beforeOpenrpc = fs.existsSync(openrpcPath) ? fs.readFileSync(openrpcPath, 'utf8') : '';
  execSync('cargo run --bin export_plugin_protocol', { stdio: 'inherit', env });
  const afterOpenrpc = fs.existsSync(openrpcPath) ? fs.readFileSync(openrpcPath, 'utf8') : '';
  if (beforeOpenrpc !== afterOpenrpc) {
    fs.writeFileSync(openrpcPath, beforeOpenrpc);
    throw new Error(
      'protocol/plugin-protocol.openrpc.json is stale. Run cargo run --bin export_plugin_protocol or just plugin-protocol.'
    );
  }

  console.log('===> [3/4] Typechecking, linting, formatting and unit tests of the TypeScript code...');
  execSync('just typecheck lint format-check-web check-view-purity test-frontend', { stdio: 'inherit', env });

  console.log('===> [4/4] Driving the app with the dev harness...');
  execSync('just test-harness', { stdio: 'inherit', env });

  console.log('===> All verification checks PASSED!');
}

main().catch((err: unknown) => {
  console.error('\nVerification failed:', err instanceof Error ? err.message : err);
  process.exit(1);
});
