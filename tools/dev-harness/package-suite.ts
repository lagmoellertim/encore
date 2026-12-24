#!/usr/bin/env node
/**
 * Plays an evening on a finished Encore, as people get it: installed, unpacked, in an AppImage or a Flatpak. Works on
 * every release build, with nothing but Node.
 *
 * Usage: node tools/dev-harness/package-suite.ts [options] -- <program> [argument]...
 *   --version <v>    the version it has to be
 *   --out <folder>   where the pictures and the log go (default target/package-suite)
 *   --work <folder>  where its songs and data go; a sandbox has to see it (default a new folder for temporary files)
 *   --slow           wait longer, for a computer that translates the program or draws without a graphics card
 *
 * Not covered: real microphones and gamepads, how it sounds, splitting vocals with a real model.
 */
import assert from 'node:assert/strict';
import { execFileSync, spawn, type ChildProcess } from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { parseArgs } from 'node:util';
import { decodePng } from './png.ts';
import * as tools from './tools.ts';
import type { AppStartOptions } from './types.ts';

const { values: options, positionals: program } = parseArgs({
  allowPositionals: true,
  options: {
    version: { type: 'string' },
    out: { type: 'string', default: 'target/package-suite' },
    work: { type: 'string' },
    slow: { type: 'boolean', default: false },
  },
});
if (program.length === 0) {
  console.error('Which Encore? package-suite.ts [options] -- <program> [argument]...');
  process.exit(2);
}
const windows = process.platform === 'win32';
const PIPES = '\\\\.\\pipe\\';
const patience = options.slow ? 4 : 1;
const out = path.resolve(options.out);
fs.mkdirSync(out, { recursive: true });
const work = fs.mkdtempSync(path.join(options.work ? path.resolve(options.work) : os.tmpdir(), 'encore-suite-'));

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));
const until = <T>(what: string, check: () => Promise<T>, seconds = 15) =>
  tools.waitFor(what, check, seconds * 1000 * patience);
const command = (cmd: string, args?: Record<string, unknown>) =>
  tools.appController.command(cmd, args, 30_000 * patience);
const on = (name: string, seconds?: number) =>
  until(`the screen ${name}`, async () => (await tools.readScreen(false)).current_screen === name, seconds);
const text = async () => (await tools.readScreen()).visible_text ?? '';
const says = (what: string) => until(`"${what}"`, async () => (await text()).includes(what));

/** Clicks what has this key, or says this. */
async function click(target: { selector: string } | { text: string }) {
  await until(`${JSON.stringify(target)} to click`, async () => (await tools.click(target)).ok);
  await tools.settle();
}

let step = '';
function now(what: string) {
  step = what;
  console.log(`- ${what}`);
}

async function picture(name: string) {
  const file = path.join(out, `${name}.png`);
  // In the work folder first: a sandbox can't write anywhere else
  const inside = path.join(work, `${name}.png`);
  await command('picture', { file: inside });
  fs.copyFileSync(inside, file);
  fs.rmSync(inside);
  const { width, height, rgb } = decodePng(fs.readFileSync(file));
  const at = (x: number, y: number) => {
    const i = (Math.floor(y * height) * width + Math.floor(x * width)) * 3;
    return [rgb[i], rgb[i + 1], rgb[i + 2]] as const;
  };
  const colours = new Set<string>();
  for (let y = 0.05; y < 1; y += 0.05) for (let x = 0.05; x < 1; x += 0.05) colours.add(at(x, y).join());
  assert.ok(colours.size > 5, `the picture ${name}.png is empty`);
  return at;
}

/** The app's own pictures don't tell whether its window is on the screen. On GitHub also saves what the screen shows. */
function theWindowIsThere() {
  const file = path.join(out, 'screen.png');
  if (windows) {
    const script = `
      $titles = (Get-Process encore).MainWindowTitle
      Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
      $picture = New-Object System.Drawing.Bitmap $b.Width, $b.Height
      if ($env:CI) {
        [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
        $picture.Save($env:SCREEN_PICTURE)
      }
      $titles`;
    const env = { ...process.env, SCREEN_PICTURE: file };
    const titles = execFileSync('powershell', ['-NoProfile', '-Command', script], { encoding: 'utf8', env });
    assert.match(titles, /^Encore\s*$/m, 'Encore has no window');
  } else if (process.platform === 'darwin' && process.env.CI) {
    execFileSync('screencapture', ['-x', file]);
  }
}

function writeSongs(songs: string) {
  const fixtures = path.resolve(import.meta.dirname, 'fixtures');
  const wav = path.resolve(import.meta.dirname, '../../crates/encore-audio/tests/fixtures/synthesized_test.wav');
  const dir = path.join(songs, 'Encore Stars - Two Notes');
  fs.mkdirSync(dir, { recursive: true });
  fs.copyFileSync(wav, path.join(dir, 'audio.wav'));
  fs.copyFileSync(path.join(fixtures, 'red-blue.mp4'), path.join(dir, 'video.mp4'));
  // The two notes of the recording: A4 from 0.5 s, C4 from 1.5 s
  const chart = [
    '#TITLE:Two Notes',
    '#ARTIST:Encore Stars',
    '#MP3:audio.wav',
    '#VIDEO:video.mp4',
    '#BPM:120',
    '#GAP:500',
    ': 0 8 21 NoteA',
    '- 8',
    '* 8 8 12 NoteC',
    'E',
    '',
  ];
  fs.writeFileSync(path.join(dir, 'song.txt'), chart.join('\n'));
  // The same recording is the singer
  fs.copyFileSync(wav, path.join(work, 'singer.wav'));
}

/** macOS doesn't draw a window that others cover. A screen without a window manager has nothing to put it before. */
const toFront = () => command('front').catch((e: Error) => console.log(`  not put to the front: ${e.message}`));

const neverSung = async () => (await command('library', { shelf: 'never_sung' })).length;

/** A whole evening: set up a mic, sing, see the score, come back the next day. */
async function anEvening(): Promise<number> {
  const songs = path.join(work, 'songs');
  writeSongs(songs);
  const start: AppStartOptions = {
    program,
    headless: false,
    muted: true,
    library_dir: songs,
    data_dir: path.join(work, 'data'),
    fake_mics: [path.join(work, 'singer.wav')],
    start_ms: 60_000 * patience,
  };

  now('It starts');
  const { startup_time_ms } = await tools.appStart(start);
  await toFront();
  console.log(`  in ${startup_time_ms} ms`);
  await on('main-menu');
  await picture('menu');
  theWindowIsThere();

  now('It has its version and its programs');
  const has = await command('tools');
  if (options.version) assert.equal(has.version, options.version);
  assert.ok(has.ffmpeg?.own && /^ffmpeg version/.test(has.ffmpeg.says), JSON.stringify(has.ffmpeg));
  assert.ok(has.uv?.own && /^uv /.test(has.uv.says), JSON.stringify(has.uv));

  now('It finds the songs');
  await until('the song', async () => (await tools.library()).length === 1);
  assert.equal(await neverSung(), 1);

  now('A mic and a setting are changed');
  await click({ text: 'Settings' });
  await on('settings');
  await click({ text: 'Mics' });
  await click({ selector: 'set_row_0' });
  await says('Fake mic');
  await click({ selector: 'input_1' });
  await click({ text: 'Add mic' });
  await says('Mic 1');
  await click({ text: 'Gameplay' });
  await says('Line rating messages\nOn');
  await click({ selector: 'set_row_1' });
  await says('Line rating messages\nOff');
  await picture('settings');

  now('A song is sung');
  await until('the main menu', async () => {
    if ((await tools.readScreen(false)).current_screen === 'main-menu') return true;
    await tools.press({ keys: ['Escape'] });
    await tools.settle();
    return false;
  });
  await click({ text: 'Sing' });
  await on('library');
  await says('Two Notes');
  await tools.settle();
  await picture('library');
  await tools.press({ keys: ['Enter'] });
  await on('get-ready');
  await tools.settle();
  await tools.press({ keys: ['m'] });
  await on('sing', 30);
  await until(
    'the video',
    async () => {
      const at = await picture('sing');
      const [left, right] = [at(0.1, 0.5), at(0.9, 0.5)];
      return left[0] > left[2] + 20 && right[2] > right[0] + 20;
    },
    8
  );

  now('The score is right');
  await on('results', 40);
  await tools.settle(3000);
  await picture('results');
  const numbers = (await text()).match(/\d[\d.,\s]*\d/g) ?? [];
  const score = Math.max(0, ...numbers.map((n) => Number(n.replace(/\D/g, ''))).filter((n) => n <= 10_000));
  assert.ok(score >= 7000, `a perfect singer gets ${score}`);

  now('It quits and knows everything the next day');
  assert.equal((await tools.appStop()).exit_code, 0);
  await tools.appStart(start);
  await toFront();
  await on('main-menu');
  assert.equal(await neverSung(), 0);
  await click({ text: 'Settings' });
  await click({ text: 'Mics' });
  await says('Mic 1');
  await click({ text: 'Gameplay' });
  await says('Line rating messages\nOff');

  now('Nobody can record through it');
  for (const cmd of ['record_voice', 'record_output'])
    await assert.rejects(command(cmd, { seconds: 1 }), /unknown variant/);

  assert.equal((await tools.appStop()).exit_code, 0);
  assert.deepEqual(tools.getLogs({ level: 'error' }).lines, []);
  return startup_time_ms;
}

function end(child: ChildProcess) {
  if (child.exitCode !== null) return;
  if (windows) child.kill();
  // With everything it started: an AppImage and a Flatpak are more than one process
  else process.kill(-child.pid!, 'SIGTERM');
}

/** Started as people start it, there is no way to drive it. */
async function noWayIn(startup: number) {
  now('Without --test-driver nobody can drive it');
  const pipe = (name: string) => (windows ? `${PIPES}encore-suite-${process.pid}-${name}` : path.join(work, name));
  const [byOption, byVariable, data] = [pipe('option'), pipe('variable'), path.join(work, 'never')];
  // On somebody's own computer it must not touch their songs
  const home = path.join(work, 'home');
  fs.mkdirSync(home);
  const own = process.env.CI ? {} : { HOME: home };
  const env = { ...process.env, ...own, ENCORE_MUTE: '1', RUNE_INSPECT_SOCKET: byVariable, ENCORE_DATA_DIR: data };
  const child = spawn(program[0], [...program.slice(1), '--inspect-socket', byOption], {
    env,
    detached: !windows,
    stdio: ['pipe', 'pipe', 'inherit'],
  });
  const ended = new Promise<void>((r) => child.once('exit', () => r()));
  let said = '';
  child.stdout.on('data', (chunk) => (said += chunk));
  child.stdin.on('error', () => {});
  try {
    for (const wait of [startup, startup + 5000 * patience]) {
      await sleep(wait);
      child.stdin.write('{"id": 1, "cmd": "screen"}\n');
    }
    assert.equal(child.exitCode ?? child.signalCode, null, 'it ended by itself');
    assert.ok(!said.includes('@encore'), `it answered: ${said}`);
    // Looking a pipe up by its name would open it
    const there = windows ? fs.readdirSync(PIPES).map((n) => PIPES + n) : [byOption, byVariable].filter(fs.existsSync);
    for (const socket of [byOption, byVariable]) assert.ok(!there.includes(socket), `it listens at ${socket}`);
    assert.ok(!fs.existsSync(data), 'it took its data folder from a variable');
  } finally {
    end(child);
    await ended;
  }
}

try {
  await noWayIn(await anEvening());
  console.log('Everything works.');
} catch (e) {
  console.error(
    process.env.GITHUB_ACTIONS ? `::error::${step}: ${(e as Error).message.split('\n')[0]}` : `Failed at: ${step}`
  );
  console.error(e);
  await command('picture', { file: path.join(work, 'failed.png') })
    .then(() => fs.copyFileSync(path.join(work, 'failed.png'), path.join(out, 'failed.png')))
    .catch(() => {});
  await tools.appController.command('screen').then(console.error, () => {});
  process.exitCode = 1;
} finally {
  await tools.appStop();
  const lines = tools.getLogs({ limit: 10_000 }).lines.map((l) => `${l.timestamp} [${l.source}] ${l.message}`);
  fs.writeFileSync(path.join(out, 'encore.log'), lines.join('\n') + '\n');
  if (process.exitCode) console.error(lines.slice(-30).join('\n'));
  fs.rmSync(work, { recursive: true, force: true, maxRetries: 5 });
}
