import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

interface WorktreeInfo {
  path: string;
  head: string;
  branch?: string;
  exists: boolean;
  targetExists: boolean;
  targetSizeBytes: number;
  latestMtimeMs: number;
  isStale: boolean;
  isCurrent: boolean;
}

function getDirStats(dir: string): { totalBytes: number; latestMtimeMs: number } {
  let totalBytes = 0;
  let latestMtimeMs = 0;

  function walk(current: string) {
    let entries: fs.Dirent[] = [];
    try {
      entries = fs.readdirSync(current, { withFileTypes: true });
    } catch {
      return;
    }

    for (const entry of entries) {
      const fullPath = path.join(current, entry.name);
      try {
        const stat = fs.statSync(fullPath);
        if (stat.mtimeMs > latestMtimeMs) {
          latestMtimeMs = stat.mtimeMs;
        }
        if (entry.isDirectory()) {
          walk(fullPath);
        } else {
          totalBytes += stat.size;
        }
      } catch {
        // ignore unreadable entries
      }
    }
  }

  walk(dir);
  return { totalBytes, latestMtimeMs };
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return '0 B';
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return `${(bytes / Math.pow(1024, i)).toFixed(2)} ${units[i]}`;
}

function parseWorktrees(): WorktreeInfo[] {
  let raw = '';
  try {
    raw = execSync('git worktree list --porcelain', { encoding: 'utf8' });
  } catch (err: any) {
    console.error(`Failed to list worktrees: ${err.message}`);
    process.exit(1);
  }

  const lines = raw.split('\n');
  const worktrees: WorktreeInfo[] = [];
  let currentWt: Partial<WorktreeInfo> = {};

  const cwd = path.resolve(process.cwd());
  const fourteenDaysMs = 14 * 24 * 60 * 60 * 1000;
  const now = Date.now();

  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) {
      if (currentWt.path) {
        const wtPath = path.resolve(currentWt.path);
        const exists = fs.existsSync(wtPath);
        const targetPath = path.join(wtPath, 'target');
        const targetExists = exists && fs.existsSync(targetPath);

        let targetSizeBytes = 0;
        let latestMtimeMs = 0;
        if (targetExists) {
          const stats = getDirStats(targetPath);
          targetSizeBytes = stats.totalBytes;
          latestMtimeMs = stats.latestMtimeMs;
        }

        const isCurrent = wtPath === cwd;
        const isStale = !exists || (latestMtimeMs > 0 && now - latestMtimeMs > fourteenDaysMs);

        worktrees.push({
          path: wtPath,
          head: currentWt.head || '',
          branch: currentWt.branch,
          exists,
          targetExists,
          targetSizeBytes,
          latestMtimeMs,
          isStale,
          isCurrent,
        });
      }
      currentWt = {};
      continue;
    }

    if (trimmed.startsWith('worktree ')) {
      currentWt.path = trimmed.slice('worktree '.length).trim();
    } else if (trimmed.startsWith('HEAD ')) {
      currentWt.head = trimmed.slice('HEAD '.length).trim();
    } else if (trimmed.startsWith('branch ')) {
      currentWt.branch = trimmed.slice('branch '.length).trim();
    }
  }

  return worktrees;
}

function main() {
  const args = process.argv.slice(2);
  const apply = args.includes('--apply');

  console.log('===> [Clean Targets] Scanning Git worktrees and build targets...');
  const worktrees = parseWorktrees();

  if (worktrees.length === 0) {
    console.log('No worktrees detected.');
    return;
  }

  console.log('\nWorktree Targets:');
  console.log('----------------------------------------------------------------------------------------------------');
  console.log(
    `${'Worktree Path'.padEnd(50)} | ${'Target Size'.padEnd(12)} | ${'Last Touched'.padEnd(15)} | Status`
  );
  console.log('----------------------------------------------------------------------------------------------------');

  let reclaimableBytes = 0;
  const candidatesToDelete: { path: string; targetPath: string; bytes: number; reason: string }[] = [];

  for (const wt of worktrees) {
    const shortPath = wt.path.length > 48 ? '...' + wt.path.slice(-45) : wt.path;
    const sizeStr = wt.targetExists ? formatBytes(wt.targetSizeBytes) : 'none';
    const lastTouchedStr = wt.latestMtimeMs > 0
      ? new Date(wt.latestMtimeMs).toISOString().split('T')[0]
      : 'n/a';

    let status = 'ACTIVE';
    if (wt.isCurrent) {
      status = 'CURRENT (kept)';
    } else if (!wt.exists) {
      status = 'ORPHANED (worktree deleted)';
      if (wt.targetExists) {
        candidatesToDelete.push({
          path: wt.path,
          targetPath: path.join(wt.path, 'target'),
          bytes: wt.targetSizeBytes,
          reason: 'worktree deleted',
        });
        reclaimableBytes += wt.targetSizeBytes;
      }
    } else if (wt.isStale) {
      status = 'STALE (> 14 days)';
      if (wt.targetExists) {
        candidatesToDelete.push({
          path: wt.path,
          targetPath: path.join(wt.path, 'target'),
          bytes: wt.targetSizeBytes,
          reason: 'untouched > 14 days',
        });
        reclaimableBytes += wt.targetSizeBytes;
      }
    }

    console.log(
      `${shortPath.padEnd(50)} | ${sizeStr.padEnd(12)} | ${lastTouchedStr.padEnd(15)} | ${status}`
    );
  }
  console.log('----------------------------------------------------------------------------------------------------\n');

  console.log(`Potential space to reclaim: ${formatBytes(reclaimableBytes)}`);

  if (!apply) {
    if (candidatesToDelete.length > 0) {
      console.log('ℹ Dry run only. Pass --apply to delete stale/orphaned target directories.');
    } else {
      console.log('✓ No stale or orphaned targets found.');
    }
    return;
  }

  if (candidatesToDelete.length === 0) {
    console.log('✓ Nothing to delete.');
    return;
  }

  console.log(`===> [Clean Targets] Deleting ${candidatesToDelete.length} stale target directories (--apply)...`);
  for (const c of candidatesToDelete) {
    console.log(`Deleting ${c.targetPath} (${formatBytes(c.bytes)} - ${c.reason})...`);
    try {
      fs.rmSync(c.targetPath, { recursive: true, force: true });
      console.log(`  ✓ Deleted ${c.targetPath}`);
    } catch (e: any) {
      console.error(`  ✗ Failed to delete ${c.targetPath}: ${e.message}`);
    }
  }

  try {
    execSync('git worktree prune', { stdio: 'inherit' });
  } catch {}

  console.log(`\n✓ Cleanup finished. Reclaimed up to ${formatBytes(reclaimableBytes)}.`);
}

main();
