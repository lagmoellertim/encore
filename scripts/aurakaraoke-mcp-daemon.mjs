#!/usr/bin/env node

/**
 * AuraKaraoke Resilient MCP Daemon
 * 
 * - Stays connected to OpenCode 100% of the time over stdio.
 * - Worktree-isolated: resolves binary from process.cwd() and derives deterministic ports.
 * - Auto-launches the desktop binary on demand in silent & headless mode (zero focus stealing).
 * - Routes JSON-RPC MCP requests directly into the running application.
 */

import { spawn } from 'child_process';
import path from 'path';
import fs from 'fs';
import crypto from 'crypto';
import http from 'http';
import readline from 'readline';

const CWD = process.cwd();

// Deterministic port isolation per worktree directory
const cwdHash = crypto.createHash('md5').update(CWD).digest().readUInt16LE(0);
const MCP_PORT = 4000 + (cwdHash % 100);
const WEBDRIVER_PORT = 4445 + (cwdHash % 100);

let appProcess = null;

function logErr(...args) {
  process.stderr.write(`[AuraKaraoke MCP Proxy] ${args.join(' ')}\n`);
}

function getBinaryPath() {
  return path.resolve(CWD, 'target/debug/aura-karaoke');
}

async function isPortOpen(port) {
  return new Promise((resolve) => {
    const req = http.request(
      {
        host: '127.0.0.1',
        port,
        path: '/status',
        method: 'GET',
        timeout: 500,
      },
      (res) => resolve(true)
    );
    req.on('error', () => resolve(false));
    req.on('timeout', () => {
      req.destroy();
      resolve(false);
    });
    req.end();
  });
}

async function isMcpHttpOpen() {
  return new Promise((resolve) => {
    const req = http.request(
      {
        host: '127.0.0.1',
        port: MCP_PORT,
        path: '/mcp',
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        timeout: 500,
      },
      (res) => resolve(true)
    );
    req.on('error', () => resolve(false));
    req.on('timeout', () => {
      req.destroy();
      resolve(false);
    });
    req.write(JSON.stringify({ jsonrpc: '2.0', id: 0, method: 'ping' }));
    req.end();
  });
}

async function ensureAppRunning() {
  if (await isMcpHttpOpen()) {
    return;
  }

  const bin = getBinaryPath();
  if (!fs.existsSync(bin)) {
    logErr(`Binary not found at ${bin}. Building aura-karaoke...`);
    await new Promise((resolve, reject) => {
      const build = spawn('cargo', ['build', '--bin', 'aura-karaoke'], {
        cwd: CWD,
        stdio: 'inherit',
      });
      build.on('close', (code) => {
        if (code === 0) resolve();
        else reject(new Error(`Cargo build failed with code ${code}`));
      });
    });
  }

  logErr(`Auto-launching AuraKaraoke (headless & silent) on ports MCP:${MCP_PORT}, WD:${WEBDRIVER_PORT}...`);
  appProcess = spawn(bin, [], {
    cwd: CWD,
    env: {
      ...process.env,
      AURA_HEADLESS: '1',
      AURA_MUTE: '1',
      AURA_MCP_PORT: String(MCP_PORT),
      TAURI_WEBDRIVER_PORT: String(WEBDRIVER_PORT),
    },
    stdio: 'ignore',
  });

  appProcess.unref();

  // Wait for HTTP MCP port to open (up to 10s)
  for (let i = 0; i < 30; i++) {
    await new Promise((r) => setTimeout(r, 350));
    if (await isMcpHttpOpen()) {
      logErr('AuraKaraoke native instance is ready.');
      return;
    }
  }

  throw new Error(`Timeout waiting for AuraKaraoke to listen on port ${MCP_PORT}`);
}

async function forwardRpc(rpcMessage) {
  await ensureAppRunning();

  return new Promise((resolve, reject) => {
    const data = JSON.stringify(rpcMessage);
    const req = http.request(
      {
        host: '127.0.0.1',
        port: MCP_PORT,
        path: '/mcp',
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          'Content-Length': Buffer.byteLength(data),
        },
        timeout: 15000,
      },
      (res) => {
        let body = '';
        res.on('data', (chunk) => (body += chunk));
        res.on('end', () => {
          try {
            resolve(JSON.parse(body));
          } catch (e) {
            reject(new Error(`Failed to parse backend response: ${body}`));
          }
        });
      }
    );

    req.on('error', (err) => reject(err));
    req.on('timeout', () => {
      req.destroy();
      reject(new Error('Request to AuraKaraoke timed out'));
    });

    req.write(data);
    req.end();
  });
}

// Clean up child process on exit if we spawned it
process.on('exit', () => {
  if (appProcess && !appProcess.killed) {
    try {
      appProcess.kill();
    } catch (_) {}
  }
});

// Stdio JSON-RPC interface for OpenCode
const rl = readline.createInterface({
  input: process.stdin,
  output: process.stdout,
  terminal: false,
});

rl.on('line', async (line) => {
  const trimmed = line.trim();
  if (!trimmed) return;

  let parsed;
  try {
    parsed = JSON.parse(trimmed);
  } catch (e) {
    logErr('Failed to parse stdin JSON:', e.message);
    return;
  }

  // Handle initialize handshake locally so connection is instant & never drops
  if (parsed.method === 'initialize') {
    const initResponse = {
      jsonrpc: '2.0',
      id: parsed.id,
      result: {
        protocolVersion: '2024-11-05',
        capabilities: {
          tools: {},
        },
        serverInfo: {
          name: 'aurakaraoke-proxy',
          version: '0.1.0',
        },
      },
    };
    process.stdout.write(JSON.stringify(initResponse) + '\n');
    return;
  }

  if (parsed.method === 'notifications/initialized') {
    return;
  }

  if (parsed.method === 'ping') {
    process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: parsed.id, result: {} }) + '\n');
    return;
  }

  // Forward all tools/list and tools/call requests into the native instance
  try {
    const response = await forwardRpc(parsed);
    process.stdout.write(JSON.stringify(response) + '\n');
  } catch (err) {
    logErr('RPC forwarding error:', err.message);
    const errResponse = {
      jsonrpc: '2.0',
      id: parsed.id,
      error: {
        code: -32000,
        message: err.message,
      },
    };
    process.stdout.write(JSON.stringify(errResponse) + '\n');
  }
});
