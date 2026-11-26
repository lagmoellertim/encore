import { spawn, execSync, type ChildProcess } from 'node:child_process';
import * as net from 'node:net';
import * as path from 'node:path';
import * as fs from 'node:fs';
import { remote } from 'webdriverio';
import { ensureTestLibrary, isGeneratedLibraryDir } from './test-library.ts';
import type { AppStartOptions, AppStartResult, AppStatusResult, LogEntry, LogsOptions, LogsResult } from './types.ts';

export function getAppBinaryPath(): string {
  const isWindows = process.platform === 'win32';
  return path.resolve('target/debug', isWindows ? 'encore.exe' : 'encore');
}

export function isPidAlive(pid: number): boolean {
  if (pid <= 0) return false;
  try {
    if (process.platform === 'win32') {
      const out = execSync(`tasklist /fi "PID eq ${pid}" /fo csv /nh`, {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'ignore'],
      });
      return out.includes(String(pid));
    } else {
      process.kill(pid, 0);
      return true;
    }
  } catch {
    return false;
  }
}

export function killProcessTree(pid: number, force = true): void {
  if (pid <= 0) return;
  try {
    if (process.platform === 'win32') {
      execSync(`taskkill /pid ${pid} /T /F`, { stdio: 'ignore' });
    } else {
      try {
        process.kill(pid, force ? 'SIGKILL' : 'SIGTERM');
      } catch {
        // ignore
      }
    }
  } catch {
    // ignore
  }
}

export class AppController {
  private child: ChildProcess | null = null;
  private browser: WebdriverIO.Browser | null = null;
  private port: number = 0;
  private pid: number = 0;
  private startTime: number = 0;
  private lastOptions: AppStartOptions = {
    headless: true,
    muted: true,
    library_dir: path.resolve('target/test-songs'),
    rebuild: true,
  };
  private lastExitCode: number | null = null;

  // Ring buffer for logs (up to 10,000 entries)
  private logsBuffer: LogEntry[] = [];
  private logCursorCounter: number = 0;
  private readonly maxLogs: number = 10000;

  // Lifecycle lock
  private lockPromise: Promise<void> = Promise.resolve();

  private harnessDir: string;
  private pidFilePath: string;

  constructor() {
    this.harnessDir = path.resolve('target/dev-harness');
    fs.mkdirSync(this.harnessDir, { recursive: true });
    // Startup kills whatever this file names, so harness processes running side by side each need
    // their own: pnpm verify sets ENCORE_HARNESS_INSTANCE per suite in its parallel stage.
    const instance = process.env.ENCORE_HARNESS_INSTANCE;
    this.pidFilePath = path.join(this.harnessDir, instance ? `app-${instance}.pid` : 'app.pid');

    this.cleanupLeftoverPid();

    // Ensure process is killed on harness exit
    const cleanup = () => {
      this.stopSync();
    };
    process.on('exit', cleanup);
    process.on('SIGINT', () => {
      cleanup();
      process.exit(130);
    });
    process.on('SIGTERM', () => {
      cleanup();
      process.exit(143);
    });
  }

  private cleanupLeftoverPid() {
    if (fs.existsSync(this.pidFilePath)) {
      try {
        const rawPid = fs.readFileSync(this.pidFilePath, 'utf8').trim();
        const oldPid = parseInt(rawPid, 10);
        if (!isNaN(oldPid) && oldPid > 0) {
          if (isPidAlive(oldPid)) {
            killProcessTree(oldPid, true);
            this.addLog('warn', 'harness', `Killed leftover process with PID ${oldPid} from previous harness run`);
          }
        }
      } catch {
        // ignore read error
      }
      try {
        fs.unlinkSync(this.pidFilePath);
      } catch {
        // ignore
      }
    }
  }

  public addLog(level: LogEntry['level'], source: LogEntry['source'], message: string) {
    this.logCursorCounter += 1;
    const entry: LogEntry = {
      id: this.logCursorCounter,
      timestamp: new Date().toISOString(),
      level,
      source,
      message,
    };
    this.logsBuffer.push(entry);
    if (this.logsBuffer.length > this.maxLogs) {
      this.logsBuffer.shift();
    }
  }

  private async withLock<T>(fn: () => Promise<T>): Promise<T> {
    const prev = this.lockPromise;
    let resolveNext!: () => void;
    this.lockPromise = new Promise((resolve) => {
      resolveNext = resolve;
    });
    try {
      await prev;
      return await fn();
    } finally {
      resolveNext();
    }
  }

  private isFrontendStale(): boolean {
    const distHtml = path.resolve('apps/desktop/dist/index.html');
    if (!fs.existsSync(distHtml)) return true;
    const distMtime = fs.statSync(distHtml).mtimeMs;

    const checkPaths = [
      path.resolve('apps/desktop/src'),
      path.resolve('apps/desktop/index.html'),
      path.resolve('apps/desktop/vite.config.ts'),
      path.resolve('apps/desktop/tailwind.config.js'),
    ];

    for (const p of checkPaths) {
      if (!fs.existsSync(p)) continue;
      const stat = fs.statSync(p);
      if (stat.isDirectory()) {
        if (this.isDirNewerThan(p, distMtime)) return true;
      } else if (stat.mtimeMs > distMtime) {
        return true;
      }
    }
    return false;
  }

  private isDirNewerThan(dir: string, mtime: number): boolean {
    const entries = fs.readdirSync(dir, { withFileTypes: true });
    for (const entry of entries) {
      const fullPath = path.join(dir, entry.name);
      if (entry.isDirectory()) {
        if (this.isDirNewerThan(fullPath, mtime)) return true;
      } else {
        const stat = fs.statSync(fullPath);
        if (stat.mtimeMs > mtime) return true;
      }
    }
    return false;
  }

  private async getFreePort(): Promise<number> {
    return new Promise((resolve, reject) => {
      const srv = net.createServer();
      srv.listen(0, '127.0.0.1', () => {
        const port = (srv.address() as net.AddressInfo).port;
        srv.close(() => resolve(port));
      });
      srv.on('error', reject);
    });
  }

  private async waitForWebDriverStatus(port: number, timeoutMs = 20000): Promise<boolean> {
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      try {
        const res = await fetch(`http://127.0.0.1:${port}/status`);
        if (res.ok) return true;
      } catch {
        // wait
      }
      await new Promise((r) => setTimeout(r, 100));
    }
    return false;
  }

  private parseLogLine(raw: string) {
    const line = raw.trim();
    if (!line) return;

    let level: LogEntry['level'] = 'info';
    let source: LogEntry['source'] = 'rust';

    if (line.includes('ERROR webview:') || line.includes('[webview] [error]')) {
      source = 'webview';
      level = 'error';
    } else if (line.includes('WARN webview:') || line.includes('[webview] [warn]')) {
      source = 'webview';
      level = 'warn';
    } else if (line.includes('INFO webview:') || line.includes('[webview] [info]')) {
      source = 'webview';
      level = 'info';
    } else if (line.includes('DEBUG webview:')) {
      source = 'webview';
      level = 'debug';
    } else if (line.includes(' ERROR ') || line.startsWith('ERROR')) {
      level = 'error';
    } else if (line.includes(' WARN ') || line.startsWith('WARN')) {
      level = 'warn';
    } else if (line.includes(' DEBUG ') || line.startsWith('DEBUG')) {
      level = 'debug';
    } else if (line.includes(' TRACE ') || line.startsWith('TRACE')) {
      level = 'trace';
    }

    this.addLog(level, source, line);
  }

  public async start(options: AppStartOptions = {}): Promise<AppStartResult> {
    return this.withLock(async () => {
      const mergedOptions: AppStartOptions = {
        headless: options.headless ?? this.lastOptions.headless ?? true,
        muted: options.muted ?? this.lastOptions.muted ?? true,
        library_dir: options.library_dir ?? this.lastOptions.library_dir ?? path.resolve('target/test-songs'),
        library_size: options.library_size ?? this.lastOptions.library_size,
        data_dir: options.data_dir ?? this.lastOptions.data_dir,
        fake_mics: options.fake_mics ?? this.lastOptions.fake_mics,
        room: options.room ?? this.lastOptions.room,
        fake_plugins: options.fake_plugins ?? this.lastOptions.fake_plugins,
        fake_sources: options.fake_sources ?? this.lastOptions.fake_sources,
        // pnpm verify sets ENCORE_SKIP_BUILD for its parallel stage, having already built the binary.
        rebuild: process.env.ENCORE_SKIP_BUILD ? false : (options.rebuild ?? this.lastOptions.rebuild ?? true),
      };
      this.lastOptions = mergedOptions;

      if (this.child && !this.child.killed) {
        await this.stopInternal();
      }

      const buildStart = Date.now();
      let buildSummary = 'No rebuild requested';

      if (mergedOptions.rebuild) {
        if (!fs.existsSync(path.resolve('node_modules')) || !fs.existsSync(path.resolve('apps/desktop/node_modules'))) {
          this.addLog('info', 'build', 'node_modules missing; installing dependencies...');
          try {
            execSync('pnpm install --frozen-lockfile --prefer-offline', {
              encoding: 'utf8',
              stdio: ['ignore', 'pipe', 'pipe'],
            });
            this.addLog('info', 'build', 'Dependencies installed successfully');
          } catch (e: any) {
            const errStr = e.stderr || e.stdout || e.message;
            this.addLog('error', 'build', `Dependency install failed: ${errStr}`);
            throw new Error(`Dependency install failed: ${errStr}`, { cause: e });
          }
        }

        const buildLogs: string[] = [];
        if (this.isFrontendStale()) {
          this.addLog('info', 'build', 'Frontend changes detected; building apps/desktop...');
          try {
            const out = execSync('pnpm --filter encore-desktop build', {
              encoding: 'utf8',
              stdio: ['ignore', 'pipe', 'pipe'],
            });
            buildLogs.push('Frontend built successfully');
            this.addLog('info', 'build', out);
          } catch (e: any) {
            const errStr = e.stderr || e.stdout || e.message;
            this.addLog('error', 'build', `Frontend build failed: ${errStr}`);
            throw new Error(`Frontend build failed: ${errStr}`, { cause: e });
          }
        } else {
          buildLogs.push('Frontend up-to-date');
        }

        this.addLog(
          'info',
          'build',
          'Running incremental cargo build --bin encore --bin encore-fake-source-plugin --features fake-model...'
        );
        try {
          const cargoEnv = { ...process.env };
          if (cargoEnv.RUSTC_WRAPPER === undefined) {
            try {
              execSync('which sccache', { stdio: 'ignore' });
              execSync('sccache --show-stats', { stdio: 'ignore' });
              cargoEnv.RUSTC_WRAPPER = 'sccache';
              cargoEnv.SCCACHE_CACHE_SIZE = cargoEnv.SCCACHE_CACHE_SIZE || '30G';
            } catch {
              cargoEnv.RUSTC_WRAPPER = '';
            }
          }
          const out = execSync('cargo build --bin encore --bin encore-fake-source-plugin --features fake-model', {
            encoding: 'utf8',
            env: cargoEnv,
            stdio: ['ignore', 'pipe', 'pipe'],
          });
          buildLogs.push('Rust binary compiled successfully');
          this.addLog('info', 'build', out);

          // Ensure any shared dylibs (e.g. Dawn for WebGPU) from cargo build-dir are present in target/debug
          try {
            const homeDir = process.env.HOME || process.env.USERPROFILE || '';
            const sharedBuildDir = path.join(homeDir, '.cargo/encore-build/debug');
            const targetDebugDir = path.resolve('target/debug');
            if (fs.existsSync(sharedBuildDir)) {
              for (const file of fs.readdirSync(sharedBuildDir)) {
                if (file.endsWith('.dylib') || file.endsWith('.so') || file.endsWith('.dll')) {
                  const src = path.join(sharedBuildDir, file);
                  const dest = path.join(targetDebugDir, file);
                  if (!fs.existsSync(dest)) {
                    fs.copyFileSync(src, dest);
                  }
                }
              }
            }
          } catch {
            // ignore dylib copy failure
          }
        } catch (e: any) {
          const errStr = e.stderr || e.stdout || e.message;
          this.addLog('error', 'build', `Cargo build failed: ${errStr}`);
          throw new Error(`Cargo build failed: ${errStr}`, { cause: e });
        }

        buildSummary = buildLogs.join('; ');
      }

      const binaryPath = getAppBinaryPath();
      if (!fs.existsSync(binaryPath)) {
        throw new Error(`Binary not found at ${binaryPath}`);
      }

      const port = await this.getFreePort();
      this.port = port;

      const targetLib = mergedOptions.library_dir || path.resolve('target/test-songs');
      if (isGeneratedLibraryDir(targetLib)) {
        ensureTestLibrary(targetLib, mergedOptions.library_size);
      } else {
        this.addLog(
          'info',
          'harness',
          `Scanning ${targetLib} as it is: it is outside target/, so no test songs are written to it.`
        );
      }

      let targetDataDir = mergedOptions.data_dir;
      if (!targetDataDir) {
        const tempRoot = path.resolve('target/dev-harness/data-dirs');
        fs.mkdirSync(tempRoot, { recursive: true });
        targetDataDir = fs.mkdtempSync(path.join(tempRoot, 'run-'));
      } else {
        fs.mkdirSync(targetDataDir, { recursive: true });
      }

      const env: Record<string, string> = {
        ...(process.env as Record<string, string>),
        TAURI_WEBDRIVER_PORT: String(port),
        WDIO_EMBEDDED_SERVER: 'true',
        ENCORE_HEADLESS: mergedOptions.headless ? '1' : '0',
        ENCORE_MUTE: mergedOptions.muted ? '1' : '0',
        ENCORE_LIBRARY_DIR: targetLib,
        ENCORE_DATA_DIR: targetDataDir,
      };

      if (mergedOptions.fake_mics && mergedOptions.fake_mics.length > 0) {
        env.ENCORE_FAKE_MICS = mergedOptions.fake_mics.join(',');
      }

      if (mergedOptions.room) {
        const room = mergedOptions.room;
        if (room.coupling_db !== undefined) env.ENCORE_SIM_ROOM_COUPLING_DB = String(room.coupling_db);
        if (room.delay_ms !== undefined) env.ENCORE_SIM_ROOM_DELAY_MS = String(room.delay_ms);
        if (room.tail_ms !== undefined) env.ENCORE_SIM_ROOM_TAIL_MS = String(room.tail_ms);
        if (room.drift_ppm !== undefined) env.ENCORE_SIM_ROOM_DRIFT_PPM = String(room.drift_ppm);
        if (room.ir) env.ENCORE_SIM_ROOM_IR = path.resolve(room.ir);
      }

      if (mergedOptions.fake_plugins) {
        env.ENCORE_FAKE_PLUGINS = '1';
      }

      if (mergedOptions.fake_sources) {
        env.ENCORE_FAKE_SOURCES = '1';
      }

      this.addLog(
        'info',
        'harness',
        `Launching app binary on WebDriver port ${port} (headless=${mergedOptions.headless}, muted=${mergedOptions.muted})...`
      );

      this.child = spawn(binaryPath, [], {
        env,
        stdio: ['ignore', 'pipe', 'pipe'],
      });

      this.pid = this.child.pid || 0;
      fs.writeFileSync(this.pidFilePath, String(this.pid));

      this.child.stdout?.on('data', (chunk) => {
        const text = chunk.toString();
        for (const line of text.split('\n')) {
          this.parseLogLine(line);
        }
      });

      this.child.stderr?.on('data', (chunk) => {
        const text = chunk.toString();
        for (const line of text.split('\n')) {
          this.parseLogLine(line);
        }
      });

      this.child.on('exit', (code) => {
        this.lastExitCode = code;
        this.addLog('info', 'harness', `App exited with code ${code}`);
        try {
          if (fs.existsSync(this.pidFilePath)) {
            fs.unlinkSync(this.pidFilePath);
          }
        } catch {
          // ignore
        }
      });

      const ready = await this.waitForWebDriverStatus(port, 20000);
      if (!ready) {
        this.stopSync();
        throw new Error(`Embedded WebDriver did not become ready on port ${port} within 20s`);
      }

      this.addLog('info', 'harness', `Embedded WebDriver ready at port ${port}. Connecting WebdriverIO...`);

      this.browser = await remote({
        hostname: '127.0.0.1',
        port,
        path: '/',
        capabilities: {
          browserName: 'wry',
          'tauri:options': {
            application: binaryPath,
          },
        } as Record<string, unknown>,
        logLevel: 'warn',
      });

      // Wait for webview to load document
      try {
        await this.browser.waitUntil(
          async () => {
            try {
              const ready = await this.browser!.execute(
                () => document.readyState === 'complete' && Boolean(document.title)
              );
              return Boolean(ready);
            } catch {
              return false;
            }
          },
          { timeout: 10000, interval: 100 }
        );
      } catch {
        // Continue even if title wait timed out
      }

      this.startTime = Date.now();
      const startupTime = this.startTime - buildStart;

      this.addLog('info', 'harness', `App started and session established in ${startupTime}ms (PID: ${this.pid})`);

      return {
        pid: this.pid,
        port: this.port,
        build_summary: buildSummary,
        startup_time_ms: startupTime,
      };
    });
  }

  public async restart(options: AppStartOptions = {}): Promise<AppStartResult> {
    return this.start(options);
  }

  private async stopInternal(): Promise<number | null> {
    if (this.browser) {
      try {
        await (this.browser as any).deleteSession();
      } catch {
        // ignore
      }
      this.browser = null;
    }

    if (this.child && !this.child.killed) {
      const pid = this.pid;
      if (process.platform === 'win32') {
        killProcessTree(pid, true);
        this.child = null;
      } else {
        const p = this.child;
        p.kill('SIGTERM');
        await new Promise<void>((resolve) => {
          const t = setTimeout(() => {
            try {
              p.kill('SIGKILL');
            } catch {
              // ignore
            }
            resolve();
          }, 3000);
          p.once('exit', () => {
            clearTimeout(t);
            resolve();
          });
        });
        this.child = null;
      }
    }

    try {
      if (fs.existsSync(this.pidFilePath)) {
        fs.unlinkSync(this.pidFilePath);
      }
    } catch {
      // ignore
    }

    return this.lastExitCode;
  }

  public async stop(): Promise<number | null> {
    return this.withLock(async () => {
      return this.stopInternal();
    });
  }

  public stopSync() {
    if (this.child && !this.child.killed) {
      if (process.platform === 'win32') {
        killProcessTree(this.pid, true);
      } else {
        try {
          this.child.kill('SIGKILL');
        } catch {
          // ignore
        }
      }
      this.child = null;
    }
    try {
      if (fs.existsSync(this.pidFilePath)) {
        fs.unlinkSync(this.pidFilePath);
      }
    } catch {
      // ignore
    }
  }

  public status(): AppStatusResult {
    const isRunning = Boolean(this.child && !this.child.killed);
    const uptime = isRunning && this.startTime > 0 ? (Date.now() - this.startTime) / 1000 : 0;

    let lastLogs: string[] | undefined;
    if (!isRunning && this.lastExitCode !== null && this.lastExitCode !== 0) {
      lastLogs = this.logsBuffer
        .slice(-20)
        .map((l) => `[${l.timestamp}] [${l.level.toUpperCase()}] [${l.source}] ${l.message}`);
    }

    return {
      running: isRunning,
      pid: isRunning ? this.pid : undefined,
      uptime_seconds: isRunning ? uptime : undefined,
      options: this.lastOptions,
      last_exit_code: this.lastExitCode,
      last_logs: lastLogs,
    };
  }

  public getLogs(options: LogsOptions = {}): LogsResult {
    const { since, level, source, grep, limit = 200 } = options;

    const levelWeights: Record<LogEntry['level'], number> = {
      trace: 0,
      debug: 1,
      info: 2,
      warn: 3,
      error: 4,
    };

    let filtered = this.logsBuffer;

    if (since !== undefined) {
      filtered = filtered.filter((l) => l.id > since);
    }

    if (level) {
      const minWeight = levelWeights[level] ?? 0;
      filtered = filtered.filter((l) => (levelWeights[l.level] ?? 0) >= minWeight);
    }

    if (source) {
      filtered = filtered.filter((l) => l.source === source);
    }

    if (grep) {
      const re = new RegExp(grep, 'i');
      filtered = filtered.filter((l) => re.test(l.message));
    }

    const sliced = filtered.slice(-limit);
    const nextCursor = this.logCursorCounter;

    return {
      lines: sliced,
      next_cursor: nextCursor,
    };
  }

  public async getBrowser(): Promise<WebdriverIO.Browser> {
    if (!this.browser || !this.child || this.child.killed) {
      await this.start();
    }
    return this.browser!;
  }
}

export const appController = new AppController();
