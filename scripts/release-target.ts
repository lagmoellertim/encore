import { execSync } from 'node:child_process';
import * as path from 'node:path';

/**
 * All worktrees share one release build in the main checkout's `target/` (4.5 GB each otherwise).
 * Cargo locks each profile dir separately, so a release build here never blocks debug builds;
 * two worktrees running the release check at once take turns.
 */
export function releaseTargetDir(): string {
  try {
    const commonDir = execSync('git rev-parse --path-format=absolute --git-common-dir', {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
    return path.join(path.dirname(commonDir), 'target');
  } catch {
    return path.resolve('target');
  }
}

export function releaseBinaryPath(): string {
  const binName = process.platform === 'win32' ? 'aura-karaoke.exe' : 'aura-karaoke';
  return path.join(releaseTargetDir(), 'release', binName);
}
