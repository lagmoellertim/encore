/*
 * Makes the workbench's song-video stills: one frame of each local reference video in
 * docs/screens/references/sing/local (git-excluded, so only on a machine that has them), saved into
 * apps/desktop/.workbench/videos (git-ignored) as a one-second video of that single frame. The dev server serves
 * the folder at /__workbench/videos (vite.config.ts).
 *
 *   node scripts/still-workbench-videos.ts
 *
 * Why a one-frame video and not a JPEG: the Sing frames then go through the real VideoBackdrop exactly as a song
 * video does (fitted frame, 28 px edge fade, soft blur from the small canvas), with no workbench-only path in it.
 * The frame doesn't change, so the backdrop is still. Needs ffmpeg on the PATH. A missing source is skipped;
 * the Sing frames then fall back to the blurred cover. Each still keeps the source's shape and any black bars,
 * since the backdrop measures and crops those itself.
 */

import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const SOURCE_DIR = path.join(here, '..', 'docs', 'screens', 'references', 'sing', 'local');
const OUT_DIR = path.join(here, '..', 'apps', 'desktop', '.workbench', 'videos');

/** Still name → source file and the moment taken, chosen for a busy, colorful frame. */
const STILLS: { name: string; source: string; atS: number }[] = [
  { name: 'wide', source: 'wide.mp4', atS: 75 },
  { name: '4x3', source: '4x3.mp4', atS: 40 },
  { name: '1x1', source: '1x1.mp4', atS: 40 },
];

function ffmpeg(args: string[]): boolean {
  return spawnSync('ffmpeg', ['-v', 'error', '-y', ...args], { stdio: 'inherit' }).status === 0;
}

fs.mkdirSync(OUT_DIR, { recursive: true });
let failed = 0;
for (const still of STILLS) {
  const input = path.join(SOURCE_DIR, still.source);
  if (!fs.existsSync(input)) {
    console.warn(`skip ${still.name}: ${still.source} is not in ${SOURCE_DIR}`);
    continue;
  }
  const frame = path.join(OUT_DIR, `${still.name}.jpg`);
  const output = path.join(OUT_DIR, `${still.name}.mp4`);
  const ok =
    // The frame at full size, so the fitted picture is as sharp as the source.
    ffmpeg(['-ss', String(still.atS), '-i', input, '-frames:v', '1', '-q:v', '2', frame]) &&
    // One second of that frame, even sizes for H.264, and the moov atom first so it shows at once.
    ffmpeg([
      '-loop', '1', '-i', frame, '-t', '1', '-r', '1', '-an',
      '-vf', 'scale=trunc(iw/2)*2:trunc(ih/2)*2',
      '-c:v', 'libx264', '-tune', 'stillimage', '-crf', '18', '-pix_fmt', 'yuv420p', '-movflags', '+faststart',
      output,
    ]);
  if (!ok) {
    failed++;
    console.error(`failed ${still.name}`);
  } else {
    console.log(`wrote ${path.relative(process.cwd(), output)}`);
  }
}
process.exit(failed > 0 ? 1 : 0);
