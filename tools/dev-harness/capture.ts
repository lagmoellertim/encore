#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { getAppBinaryPath } from './app-controller.ts';
import { repoRoot } from './commands.ts';

/**
 * Pictures of the app's scenes (`scenes()` in the app: every screen in its states, with made-up songs), without
 * opening a window:
 *
 *   just capture [scene…]            e.g. `just capture sing settings-mics`, or `just capture settings` for all of
 *                                    Settings; without a name, every scene
 *   just capture --size 1920x1080 …  another window size (default 1280x720, drawn at 2x)
 *
 * Saves to target/evidence/<checkout>/scenes/.
 */
process.chdir(repoRoot);
const args = process.argv.slice(2);
const at = args.indexOf('--size');
const size = at < 0 ? '1280x720' : args.splice(at, 2)[1];
if (!/^\d+x\d+$/.test(size ?? '')) {
  console.error('--size needs a width and a height, like 1920x1080');
  process.exit(1);
}

execFileSync('node', ['scripts/onnxruntime.ts'], { stdio: 'inherit' });
execFileSync('cargo', ['build', '-p', 'encore-rune', '--bin', 'encore'], { stdio: 'inherit' });

const app = getAppBinaryPath();
const all = execFileSync(app, ['--list-scenes'], { encoding: 'utf8' }).split('\n').filter(Boolean);
const wanted = all.filter((s) => args.length === 0 || args.some((a) => s === a || s.startsWith(`${a}-`)));
const unknown = args.filter((a) => !all.some((s) => s === a || s.startsWith(`${a}-`)));
if (unknown.length > 0) {
  console.error(`No scene ${unknown.join(', ')}. There are: ${all.join(', ')}`);
  process.exit(1);
}

const dir = path.join(repoRoot, 'target/evidence', path.basename(repoRoot), 'scenes');
fs.mkdirSync(dir, { recursive: true });
for (const scene of wanted) {
  const file = path.join(dir, `${scene}-${size}.png`);
  execFileSync(app, ['--scene', scene, '--size', size, '--scale', '2', '--snap', file], { stdio: 'pipe' });
  console.log(path.relative(repoRoot, file));
}
