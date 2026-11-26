#!/usr/bin/env node

/**
 * Encore Build Cache Pruning
 * Cargo never deletes old build variants: every dependency, feature or profile change leaves a full
 * copy of our crates behind, so `target/debug` grows by gigabytes a day.
 * When they are over the limit, this cleans our own workspace crates (where the growth is), and the
 * whole dev profile if that isn't enough. The next build redoes them (about a minute with sccache).
 * Harness data dirs and screenshots older than a day are always removed.
 *
 * Usage: node scripts/prune-target.ts [--force] [--limit-gb <n>]
 *   --force        prune regardless of size
 *   --limit-gb     size limit for the build folders (default: ENCORE_TARGET_LIMIT_GB or 8)
 * Runs automatically at the start of `pnpm verify`.
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

const GB = 1024 ** 3;
const ONE_DAY_MS = 24 * 60 * 60 * 1000;

/** Disk usage like `du`: allocated blocks where the OS reports them, and hard links counted once
 *  (Cargo hard-links binaries out of `deps/`). */
function dirSize(dir: string, seen = new Set<string>()): number {
  let total = 0;
  let entries: fs.Dirent[];
  try {
    entries = fs.readdirSync(dir, { withFileTypes: true });
  } catch {
    return 0;
  }
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      total += dirSize(full, seen);
    } else if (entry.isFile()) {
      try {
        const stat = fs.statSync(full);
        const key = `${stat.dev}:${stat.ino}`;
        if (stat.ino && seen.has(key)) continue;
        seen.add(key);
        total += stat.blocks !== undefined ? stat.blocks * 512 : stat.size;
      } catch {
        // removed while walking
      }
    }
  }
  return total;
}

function cargoMetadata(): { packages: { name: string }[]; build_directory?: string } {
  const raw = execSync('cargo metadata --no-deps --format-version 1', {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  return JSON.parse(raw) as { packages: { name: string }[]; build_directory?: string };
}

/** Removes entries of `dir` last modified more than a day ago; returns the bytes freed. */
function removeOlderThanADay(dir: string, filter: (name: string) => boolean): number {
  let freed = 0;
  let names: string[];
  try {
    names = fs.readdirSync(dir);
  } catch {
    return 0;
  }
  const now = Date.now();
  for (const name of names.filter(filter)) {
    const full = path.join(dir, name);
    try {
      const stat = fs.statSync(full);
      if (now - stat.mtimeMs < ONE_DAY_MS) continue;
      const size = stat.isDirectory() ? dirSize(full) : stat.size;
      fs.rmSync(full, { recursive: true, force: true });
      freed += size;
    } catch {
      // in use or already gone
    }
  }
  return freed;
}

export function pruneTarget(options: { limitGb?: number; force?: boolean } = {}): void {
  const limitGb = options.limitGb ?? (Number(process.env.ENCORE_TARGET_LIMIT_GB) || 8);

  const harnessDir = path.resolve('target/dev-harness');
  const harnessFreed =
    removeOlderThanADay(path.join(harnessDir, 'data-dirs'), (n) => n.startsWith('run-')) +
    removeOlderThanADay(harnessDir, (n) => n.startsWith('screenshot_') && n.endsWith('.png'));
  if (harnessFreed > 0) {
    console.log(
      `===> [Prune] Removed ${(harnessFreed / GB).toFixed(2)} GB of harness data dirs and screenshots older than a day`
    );
  }

  const metadata = cargoMetadata();
  const dirs = [path.resolve('target/debug'), metadata.build_directory].filter((d): d is string => Boolean(d));
  const totalSize = () => dirs.reduce((sum, dir) => sum + dirSize(dir), 0);

  const before = totalSize();
  if (!options.force && before <= limitGb * GB) {
    console.log(`===> [Prune] Build folders are ${(before / GB).toFixed(1)} GB (limit ${limitGb} GB), nothing to do`);
    return;
  }

  const packages = metadata.packages.map((p) => p.name);
  console.log(
    `===> [Prune] Build folders are ${(before / GB).toFixed(1)} GB; cleaning workspace crates (${packages.join(', ')})...`
  );
  execSync(`cargo clean --profile dev ${packages.map((p) => `-p ${p}`).join(' ')}`, { stdio: 'inherit' });

  let after = totalSize();
  if (after > limitGb * GB) {
    console.log(`===> [Prune] Still ${(after / GB).toFixed(1)} GB; cleaning the whole dev profile...`);
    execSync('cargo clean --profile dev', { stdio: 'inherit' });
    after = totalSize();
  }
  console.log(`===> [Prune] Build folders ${(before / GB).toFixed(1)} GB -> ${(after / GB).toFixed(1)} GB`);
}

if (process.argv[1] && process.argv[1].endsWith('prune-target.ts')) {
  const args = process.argv.slice(2);
  const limitIdx = args.indexOf('--limit-gb');
  try {
    pruneTarget({
      force: args.includes('--force'),
      limitGb: limitIdx >= 0 ? Number(args[limitIdx + 1]) : undefined,
    });
  } catch (err: unknown) {
    console.error('Prune failed:', err instanceof Error ? err.message : err);
    process.exit(1);
  }
}
