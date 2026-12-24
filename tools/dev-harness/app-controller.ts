import { spawn, execFileSync, type ChildProcess } from 'node:child_process';
import * as fs from 'node:fs';
import * as net from 'node:net';
import * as os from 'node:os';
import * as path from 'node:path';
import { ensureTestLibrary, isGeneratedLibraryDir } from './song-library.ts';
import type { AppStartOptions, AppStartResult, AppStatusResult, LogEntry, LogsOptions, LogsResult } from './types.ts';

const LEVELS: LogEntry['level'][] = ['trace', 'debug', 'info', 'warn', 'error'];
const MAX_LOGS = 10000;
const windows = process.platform === 'win32';

export function getAppBinaryPath(): string {
  return path.resolve('target/debug', windows ? 'encore.exe' : 'encore');
}

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

/**
 * Starts one Encore and talks to it in two ways: Rune's inspect socket (the screen, keys, mouse, pictures), and
 * lines on its stdin (`apps/desktop-rune/src/debug.rs`: pads, pitches, the state of the backend). The app quits when
 * its stdin closes, so it never outlives this process.
 */
export class AppController {
  private child: ChildProcess | null = null;
  private socket = '';
  private startTime = 0;
  private lastExitCode: number | null = null;
  private lastOptions: AppStartOptions = {};
  private logs: LogEntry[] = [];
  private cursor = 0;
  private nextId = 1;
  private waiting = new Map<number, { resolve: (v: any) => void; reject: (e: Error) => void }>();
  private lock: Promise<unknown> = Promise.resolve();

  constructor() {
    process.on('exit', () => this.child?.kill('SIGKILL'));
    for (const [signal, code] of [
      ['SIGINT', 130],
      ['SIGTERM', 143],
    ] as const) {
      process.on(signal, () => process.exit(code));
    }
  }

  addLog(level: LogEntry['level'], source: LogEntry['source'], message: string) {
    this.cursor += 1;
    this.logs.push({ id: this.cursor, timestamp: new Date().toISOString(), level, source, message });
    if (this.logs.length > MAX_LOGS) this.logs.shift();
  }

  private onLine(raw: string) {
    const line = raw.trim();
    if (!line) return;
    if (line.startsWith('@encore ')) {
      const answer = JSON.parse(line.slice('@encore '.length));
      const w = this.waiting.get(answer.id);
      this.waiting.delete(answer.id);
      if ('error' in answer) w?.reject(new Error(answer.error));
      else w?.resolve(answer.ok);
      return;
    }
    const level = LEVELS.find((l) => new RegExp(`(^|\\s)${l.toUpperCase()}\\s`).test(line)) ?? 'info';
    this.addLog(level, 'rust', line);
  }

  private read(stream: NodeJS.ReadableStream) {
    let rest = '';
    stream.setEncoding('utf8');
    stream.on('data', (chunk: string) => {
      const lines = (rest + chunk).split('\n');
      rest = lines.pop() ?? '';
      for (const line of lines) this.onLine(line);
    });
  }

  private serialized<T>(fn: () => Promise<T>): Promise<T> {
    const run = this.lock.then(fn, fn);
    this.lock = run.catch(() => {});
    return run;
  }

  private build(options: AppStartOptions): string {
    const args = ['build', '-p', 'encore-rune', '--bin', 'encore', '--features', 'fake-model'];
    if (options.fake_plugins) args.push('-p', 'encore-echo-plugin', '--bin', 'encore-echo-plugin');
    if (options.fake_plugins || options.fake_sources)
      args.push('-p', 'encore-fake-source-plugin', '--bin', 'encore-fake-source-plugin');
    const run = (cmd: string, cmdArgs: string[]) => {
      try {
        const out = execFileSync(cmd, cmdArgs, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
        if (out) this.addLog('info', 'build', out);
      } catch (e: any) {
        const why = e.stderr || e.stdout || e.message;
        this.addLog('error', 'build', why);
        throw new Error(`Build failed: ${why}`, { cause: e });
      }
    };
    // Encore's ONNX Runtime (and Dawn) for this computer, which the build links; quick when unpacked.
    run('node', ['scripts/onnxruntime.ts']);
    run('cargo', args);
    return `cargo ${args.join(' ')}`;
  }

  start(options: AppStartOptions = {}): Promise<AppStartResult> {
    return this.serialized(async () => {
      const given = Object.fromEntries(Object.entries(options).filter(([, v]) => v !== undefined));
      const o: AppStartOptions = { headless: true, muted: true, rebuild: true, ...this.lastOptions, ...given };
      this.lastOptions = o;
      await this.stopNow();

      const began = Date.now();
      const built = o.rebuild && !process.env.ENCORE_SKIP_BUILD ? this.build(o) : 'No rebuild requested';
      const binary = getAppBinaryPath();
      if (!fs.existsSync(binary)) throw new Error(`Binary not found at ${binary}`);

      const library = path.resolve(o.library_dir ?? 'target/test-songs');
      if (isGeneratedLibraryDir(library)) ensureTestLibrary(library, o.library_size);
      else this.addLog('info', 'harness', `Scanning ${library} as it is: no test songs are written outside target/.`);

      let data = o.data_dir;
      if (data) fs.mkdirSync(data, { recursive: true });
      else {
        const root = path.resolve('target/dev-harness/data-dirs');
        fs.mkdirSync(root, { recursive: true });
        data = fs.mkdtempSync(path.join(root, 'run-'));
      }

      const env: NodeJS.ProcessEnv = {
        ...process.env,
        ENCORE_DEBUG_STDIN: '1',
        ENCORE_HEADLESS: o.headless ? '1' : '0',
        ENCORE_MUTE: o.muted ? '1' : '0',
        ENCORE_LIBRARY_DIR: library,
        ENCORE_DATA_DIR: path.resolve(data),
      };
      if (o.fake_mics?.length) env.ENCORE_FAKE_MICS = o.fake_mics.join(',');
      const { coupling_db, delay_ms, tail_ms, drift_ppm, ir } = o.room ?? {};
      if (coupling_db !== undefined) env.ENCORE_SIM_ROOM_COUPLING_DB = String(coupling_db);
      if (delay_ms !== undefined) env.ENCORE_SIM_ROOM_DELAY_MS = String(delay_ms);
      if (tail_ms !== undefined) env.ENCORE_SIM_ROOM_TAIL_MS = String(tail_ms);
      if (drift_ppm !== undefined) env.ENCORE_SIM_ROOM_DRIFT_PPM = String(drift_ppm);
      if (ir) env.ENCORE_SIM_ROOM_IR = path.resolve(ir);
      if (o.fake_plugins) env.ENCORE_FAKE_PLUGINS = '1';
      if (o.fake_sources) env.ENCORE_FAKE_SOURCES = '1';

      // Short and in the temp folder: a socket's path has about 100 characters
      const name = `encore-${process.pid}-${this.nextId++}`;
      this.socket = windows ? `\\\\.\\pipe\\${name}` : path.join(os.tmpdir(), `${name}.sock`);
      const args = ['--inspect-socket', this.socket, '--size', '1280x720', '--scale', '2'];
      // Without a window it draws in real time; with one it may stay behind the others
      args.push(o.headless ? '--realtime' : '--inspect-background');

      const child = spawn(binary, args, { env, stdio: ['pipe', 'pipe', 'pipe'] });
      this.child = child;
      this.lastExitCode = null;
      this.read(child.stdout);
      this.read(child.stderr);
      child.stdin.on('error', () => {});
      child.on('error', (e) => this.addLog('error', 'harness', `Encore did not start: ${e.message}`));
      child.on('exit', (code) => {
        this.addLog('info', 'harness', `Encore quit with code ${code}`);
        if (this.child !== child) return;
        this.child = null;
        this.lastExitCode = code;
        for (const w of this.waiting.values()) w.reject(new Error(`Encore quit with code ${code}`));
        this.waiting.clear();
      });

      for (;;) {
        if (!this.child) throw new Error(`Encore quit while starting:\n${this.lastLines()}`);
        if (Date.now() - began > 60_000 && !(await this.alive())) {
          await this.stopNow();
          throw new Error(`Encore did not answer:\n${this.lastLines()}`);
        }
        if (await this.alive()) break;
        await sleep(100);
      }
      await this.command('screen');
      this.startTime = Date.now();
      return { pid: child.pid ?? 0, build_summary: built, startup_time_ms: this.startTime - began };
    });
  }

  restart(options: AppStartOptions = {}): Promise<AppStartResult> {
    return this.start(options);
  }

  private async alive(): Promise<boolean> {
    try {
      await this.inspect('hello', {}, 2000);
      return true;
    } catch {
      return false;
    }
  }

  private async stopNow(): Promise<number | null> {
    const child = this.child;
    if (child) {
      const gone = new Promise<void>((r) => child.once('exit', () => r()));
      child.stdin?.end();
      const timer = setTimeout(() => child.kill('SIGKILL'), 3000);
      await gone;
      clearTimeout(timer);
    }
    if (!windows && this.socket) fs.rmSync(this.socket, { force: true });
    return this.lastExitCode;
  }

  stop(): Promise<number | null> {
    return this.serialized(() => this.stopNow());
  }

  /** Starts Encore when it isn't running, as it was started last. */
  async running(): Promise<void> {
    if (!this.child) await this.start();
  }

  /** A command of `apps/desktop-rune/src/debug.rs`. */
  command<T = any>(cmd: string, args?: Record<string, unknown>, timeoutMs = 30_000): Promise<T> {
    const id = this.nextId++;
    return new Promise<T>((resolve, reject) => {
      if (!this.child?.stdin) return reject(new Error('Encore is not running'));
      const timer = setTimeout(() => {
        this.waiting.delete(id);
        reject(new Error(`Encore did not answer ${cmd}`));
      }, timeoutMs);
      this.waiting.set(id, {
        resolve: (v) => (clearTimeout(timer), resolve(v)),
        reject: (e) => (clearTimeout(timer), reject(e)),
      });
      this.child.stdin.write(JSON.stringify(args ? { id, cmd, args } : { id, cmd }) + '\n');
    });
  }

  /** A method of Rune's inspect socket (JSON-RPC, one line each way). */
  inspect<T = any>(method: string, params: Record<string, unknown> = {}, timeoutMs = 30_000): Promise<T> {
    return new Promise<T>((resolve, reject) => {
      const socket = net.connect(this.socket);
      const parts: Buffer[] = [];
      const end = (fn: () => void) => {
        socket.destroy();
        fn();
      };
      socket.setTimeout(timeoutMs, () => end(() => reject(new Error(`Encore did not answer ${method}`))));
      socket.on('error', (e) => end(() => reject(e)));
      socket.on('close', () => reject(new Error(`Encore closed the connection during ${method}`)));
      socket.on('connect', () => socket.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }) + '\n'));
      socket.on('data', (chunk: Buffer) => {
        parts.push(chunk);
        if (chunk[chunk.length - 1] !== 0x0a) return;
        const reply = JSON.parse(Buffer.concat(parts).toString('utf8'));
        end(() => (reply.error ? reject(new Error(`${method}: ${reply.error.message}`)) : resolve(reply.result)));
      });
    });
  }

  private lastLines(): string {
    return this.logs
      .slice(-20)
      .map((l) => `[${l.timestamp}] [${l.level.toUpperCase()}] [${l.source}] ${l.message}`)
      .join('\n');
  }

  status(): AppStatusResult {
    const running = this.child !== null;
    return {
      running,
      pid: this.child?.pid,
      uptime_seconds: running && this.startTime ? (Date.now() - this.startTime) / 1000 : undefined,
      options: this.lastOptions,
      last_exit_code: this.lastExitCode,
      last_logs: !running && this.lastExitCode ? this.lastLines().split('\n') : undefined,
    };
  }

  getLogs({ since = 0, level = 'trace', source, grep, limit = 200 }: LogsOptions = {}): LogsResult {
    const re = grep ? new RegExp(grep, 'i') : null;
    const lines = this.logs.filter(
      (l) =>
        l.id > since &&
        LEVELS.indexOf(l.level) >= LEVELS.indexOf(level) &&
        (!source || l.source === source) &&
        (!re || re.test(l.message))
    );
    return { lines: lines.slice(-limit), next_cursor: this.cursor };
  }
}

export const appController = new AppController();
