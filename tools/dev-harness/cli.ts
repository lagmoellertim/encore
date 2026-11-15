#!/usr/bin/env node
import { spawn } from 'node:child_process';
import * as fs from 'node:fs';
import * as http from 'node:http';
import * as path from 'node:path';
import { captureEvidence, repoRoot, withLibrarySize } from './commands.ts';
import * as tools from './tools.ts';

/**
 * The dev harness for agents whose MCP servers can't start in their own worktree:
 *
 *   node tools/dev-harness/cli.ts <tool> ['<json args>']
 *
 * The app has to outlive each command, so the first command starts a small background process for
 * this checkout, which later commands talk to. It stops after app_stop, or after IDLE_MS without use.
 */

const IDLE_MS = 30 * 60 * 1000;
const stateDir = path.join(repoRoot, 'target/dev-harness');
const stateFile = path.join(stateDir, 'cli-daemon.json');

type Args = Record<string, any>;

const commands: Record<string, (args: Args) => unknown> = {
  app_start: (a) => tools.appStart(withLibrarySize(a)),
  app_restart: (a) => tools.appRestart(withLibrarySize(a)),
  app_stop: () => tools.appStop(),
  app_status: () => ({ ...tools.appStatus(), repo_root: repoRoot }),
  logs: (a) => tools.getLogs(a),
  screenshot: async (a) => {
    const { preview, ...saved } = await captureEvidence(a);
    const previewPath = path.join(path.dirname(saved.saved_to), 'previews', path.basename(saved.saved_to));
    fs.mkdirSync(path.dirname(previewPath), { recursive: true });
    fs.writeFileSync(previewPath, preview);
    return { ...saved, view_this_image: previewPath };
  },
  press: (a) => tools.press(a as any),
  press_pad: (a) => tools.pressPad(a as any),
  click: (a) => tools.click(a),
  move_mouse: (a) => tools.moveMouse(a),
  hover: (a) => tools.hover(a),
  settle: (a) => tools.settle(a.wait_ms),
  wheel: (a) => tools.wheel(a as any),
  resize_window: (a) => tools.resizeWindow(a.width, a.height),
  read_screen: (a) => tools.readScreen(a.include_text ?? true),
  eval_js: (a) => tools.evalJs(a.code),
  app_state: () => tools.appState(),
  library: (a) => tools.library(a.query, a.limit),
  audio_devices: () => tools.audioDevices(),
  inject_pitch: (a) => tools.injectPitch(a as any),
  record_voice_sample: (a) => tools.recordVoiceSample(a.seconds),
  record_output_sample: (a) => tools.recordOutputSample(a.seconds),
  simulate_output_loss: (a) => tools.simulateOutputLoss(a.lost),
};

async function runDaemon(): Promise<void> {
  process.chdir(repoRoot);
  let idleTimer: NodeJS.Timeout;
  const shutDown = async () => {
    await Promise.resolve(tools.appStop()).catch(() => {});
    fs.rmSync(stateFile, { force: true });
    process.exit(0);
  };
  const touch = () => {
    clearTimeout(idleTimer);
    idleTimer = setTimeout(shutDown, IDLE_MS);
  };
  process.on('SIGTERM', shutDown);
  process.on('SIGINT', shutDown);

  const server = http.createServer((req, res) => {
    let body = '';
    req.on('data', (chunk) => (body += chunk));
    req.on('end', async () => {
      touch();
      const { tool, args } = JSON.parse(body || '{}');
      let reply: { ok: boolean; result?: unknown; error?: string };
      try {
        reply = { ok: true, result: await commands[tool](args ?? {}) };
      } catch (err: any) {
        reply = { ok: false, error: err?.message ?? String(err) };
      }
      res.end(JSON.stringify(reply));
      if (tool === 'app_stop') setTimeout(shutDown, 100);
    });
  });
  server.requestTimeout = 0;
  server.listen(0, '127.0.0.1', () => {
    const { port } = server.address() as { port: number };
    fs.writeFileSync(stateFile, JSON.stringify({ port, pid: process.pid }));
    touch();
  });
}

function call(port: number, tool: string, args: Args): Promise<{ ok: boolean; result?: unknown; error?: string }> {
  return new Promise((resolve, reject) => {
    const req = http.request({ host: '127.0.0.1', port, method: 'POST', timeout: 0 }, (res) => {
      let body = '';
      res.on('data', (chunk) => (body += chunk));
      res.on('end', () => resolve(JSON.parse(body)));
    });
    req.on('error', reject);
    req.end(JSON.stringify({ tool, args }));
  });
}

/** Returns the port of this checkout's background process, starting one if none answers. */
async function daemonPort(): Promise<number> {
  try {
    const { port } = JSON.parse(fs.readFileSync(stateFile, 'utf8'));
    await call(port, 'app_status', {});
    return port;
  } catch {
    fs.rmSync(stateFile, { force: true });
  }
  fs.mkdirSync(stateDir, { recursive: true });
  const log = fs.openSync(path.join(stateDir, 'cli-daemon.log'), 'a');
  spawn(process.execPath, [import.meta.filename, '--daemon'], { detached: true, stdio: ['ignore', log, log], cwd: repoRoot }).unref();
  for (let i = 0; i < 100; i++) {
    await new Promise((r) => setTimeout(r, 100));
    if (fs.existsSync(stateFile)) return JSON.parse(fs.readFileSync(stateFile, 'utf8')).port;
  }
  throw new Error(`The harness didn't start. See ${path.join(stateDir, 'cli-daemon.log')}`);
}

const [tool, rawArgs] = process.argv.slice(2);
if (tool === '--daemon') {
  await runDaemon();
} else if (!tool || !commands[tool]) {
  console.error(`Usage: node tools/dev-harness/cli.ts <tool> ['<json args>']\nTools: ${Object.keys(commands).join(', ')}`);
  process.exit(2);
} else {
  const reply = await call(await daemonPort(), tool, rawArgs ? JSON.parse(rawArgs) : {});
  if (reply.ok) {
    console.log(JSON.stringify(reply.result ?? null, null, 2));
  } else {
    console.error(`${tool} failed: ${reply.error}`);
    process.exit(1);
  }
}
