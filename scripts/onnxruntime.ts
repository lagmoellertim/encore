#!/usr/bin/env node

/**
 * ONNX Runtime for vocal splitting
 * Encore links its own build of ONNX Runtime (https://github.com/lagmoellertim/encore-onnxruntime),
 * pinned with its checksums in packaging/onnxruntime.json. This downloads that release's archive
 * for a Rust target, checks it and unpacks it: the host's to target/onnxruntime/host/, where
 * .cargo/config.toml points ORT_LIB_PATH, any other target's to target/onnxruntime/<target>/.
 *
 * An archive holds the static ONNX Runtime library and the shared libraries the app ships next
 * to it: Dawn (WebGPU) on every platform, and DXC's dxcompiler.dll on Windows.
 *
 * Usage: node scripts/onnxruntime.ts [--target <triple>] [--github-env]
 *   --target       Rust target triple (default: the host's)
 *   --github-env   also write ORT_LIB_PATH for this target to $GITHUB_ENV (CI)
 * Downloads are kept in the user cache folder, so new worktrees and `cargo clean` cost nothing.
 * `just` recipes, `just verify` and the dev harness run it before they build.
 */

import { execFileSync } from 'node:child_process';
import * as crypto from 'node:crypto';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const rootDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

interface Pin {
  repository: string;
  release: string;
  sha256: Record<string, string>;
}

function readPin(): Pin {
  return JSON.parse(fs.readFileSync(path.join(rootDir, 'packaging', 'onnxruntime.json'), 'utf8')) as Pin;
}

export function hostTarget(): string {
  const out = execFileSync('rustc', ['-vV'], { encoding: 'utf8' });
  const host = /^host: (.+)$/m.exec(out)?.[1]?.trim();
  if (!host) throw new Error('rustc -vV printed no host target');
  return host;
}

function cacheDir(): string {
  if (process.env.XDG_CACHE_HOME) return process.env.XDG_CACHE_HOME;
  if (process.platform === 'darwin') return path.join(os.homedir(), 'Library', 'Caches');
  if (process.platform === 'win32' && process.env.LOCALAPPDATA) return process.env.LOCALAPPDATA;
  return path.join(os.homedir(), '.cache');
}

function sha256(file: string): string {
  return crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');
}

async function download(url: string, dest: string): Promise<void> {
  const res = await fetch(url);
  if (!res.ok || !res.body) throw new Error(`downloading ${url} failed: HTTP ${res.status}`);
  const tmp = `${dest}.part`;
  fs.writeFileSync(tmp, Buffer.from(await res.arrayBuffer()));
  fs.renameSync(tmp, dest);
}

function unpack(archive: string, dir: string, stamp: string): void {
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  // tar is there on macOS, Linux and Windows 10+. On Windows the system's own (bsdtar): Git Bash's GNU
  // tar, first on PATH there, reads `C:\...` as a remote host.
  const tar =
    process.platform === 'win32' ? path.join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar';
  execFileSync(tar, ['-xzf', archive, '-C', dir], { stdio: 'inherit' });
  fs.writeFileSync(path.join(dir, '.release'), stamp);
}

/** Makes sure the target's folder holds the pinned release, and returns it. Quick when it is
 *  already there. */
export async function ensureOnnxRuntime(target: string = hostTarget()): Promise<string> {
  const pin = readPin();
  const expected = pin.sha256[target];
  if (!expected) {
    throw new Error(`${pin.release} has no ONNX Runtime for ${target} (packaging/onnxruntime.json)`);
  }
  const stamp = `${pin.release} ${expected}\n`;
  const dir = path.join(rootDir, 'target', 'onnxruntime', target === hostTarget() ? 'host' : target);
  const current = () => {
    try {
      return fs.readFileSync(path.join(dir, '.release'), 'utf8') === stamp;
    } catch {
      return false;
    }
  };
  if (current()) return dir;

  const name = `onnxruntime-${target}.tgz`;
  const cache = path.join(cacheDir(), 'encore', 'onnxruntime', pin.release);
  const archive = path.join(cache, name);
  fs.mkdirSync(cache, { recursive: true });
  if (!fs.existsSync(archive) || sha256(archive) !== expected) {
    const url = `https://github.com/${pin.repository}/releases/download/${pin.release}/${name}`;
    console.log(`Downloading ONNX Runtime ${pin.release} for ${target}...`);
    await download(url, archive);
    const got = sha256(archive);
    if (got !== expected) {
      fs.rmSync(archive, { force: true });
      throw new Error(`${name}: SHA-256 is ${got}, packaging/onnxruntime.json expects ${expected}`);
    }
  }
  unpack(archive, dir, stamp);
  console.log(`ONNX Runtime ${pin.release} for ${target} in ${path.relative(rootDir, dir)}`);
  return dir;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const args = process.argv.slice(2);
  const i = args.indexOf('--target');
  const target = i >= 0 ? args[i + 1] : undefined;
  const dir = await ensureOnnxRuntime(target);
  if (args.includes('--github-env')) {
    const env = process.env.GITHUB_ENV;
    if (!env) throw new Error('--github-env: GITHUB_ENV is not set');
    fs.appendFileSync(env, `ORT_LIB_PATH=${dir}\n`);
  }
}
