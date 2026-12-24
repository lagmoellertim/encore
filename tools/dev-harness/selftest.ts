#!/usr/bin/env node
/** Tries every tool of the dev harness on a running Encore without a window: `just test-harness`. */
import assert from 'node:assert/strict';
import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

process.chdir(path.resolve(import.meta.dirname, '../..'));
const wav = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
const on = (name: string) => tools.waitFor(name, async () => (await tools.readScreen(false)).current_screen === name);

try {
  const started = await tools.appStart({ fake_mics: [wav], fake_sources: true });
  console.log(`Started in ${started.startup_time_ms} ms`);
  await on('main-menu');
  await tools.waitFor('songs', async () => (await tools.library()).length === 7);
  assert.equal((await tools.library(undefined, 1)).length, 1);
  assert.equal((await tools.appState()).library_song_count, 7);
  assert.ok((await tools.audioDevices()).some((d) => d.id === 'fake:1'));

  await tools.press({ keys: ['Enter'] });
  await on('library');
  await tools.settle();
  const first = (await tools.readScreen()).focused_element;
  assert.ok(first?.text, 'the first song has the focus');
  await tools.press({ keys: ['ArrowRight'] });
  await tools.settle();
  assert.notEqual((await tools.readScreen()).focused_element?.key, first.key);
  await tools.press({ keys: ['/', 'take on'] });
  await tools.waitFor('the typed text', async () => (await tools.readScreen()).visible_text?.includes('take on'));
  await tools.press({ keys: ['Escape'] });
  await tools.settle();
  await tools.pressPad({ button: 'east' });
  await on('main-menu');

  assert.ok((await tools.parts()).some((p) => p.key && p.visible[2] > 0));

  const clicked = await tools.click({ text: 'Settings' });
  assert.ok(clicked.ok, clicked.message);
  await on('settings');
  assert.ok(!(await tools.click({ text: 'Not on this screen' })).ok);
  await tools.moveMouse({ x: 400, y: 300 });
  await tools.wheel({ x: 400, y: 300, delta_y: 100 });
  assert.deepEqual((await tools.resizeWindow(1600, 900)).viewport, { width: 1600, height: 900 });
  assert.equal((await tools.readScreen(false)).viewport.width, 1600);

  const shot = await tools.screenshot(path.resolve('target/dev-harness/selftest.png'));
  assert.ok(shot.size_bytes > 10_000);
  assert.equal((await tools.injectPitch({ midi: 69, duration_ms: 50 })).packets_sent, 5);
  await tools.simulateOutputLoss(true);
  await tools.simulateOutputLoss(false);
  const heard = await tools.recordOutputSample(1);
  assert.ok(fs.existsSync(heard.wav_path));
  await tools.waitFor('the made-up source', async () =>
    (await tools.appState()).plugins.some((p: any) => p.id === 'fake-source' && p.readiness?.ready)
  );

  assert.deepEqual(tools.getLogs({ level: 'error' }).lines, []);
  const restarted = await tools.appRestart({ rebuild: false });
  assert.notEqual(restarted.pid, started.pid);
  assert.equal((await tools.appStop()).exit_code, 0);
  assert.equal(tools.appStatus().running, false);
  console.log('Every tool works.');
} catch (e) {
  console.error(e);
  console.error(
    tools
      .getLogs({ limit: 30 })
      .lines.map((l) => `[${l.source}] ${l.message}`)
      .join('\n')
  );
  process.exitCode = 1;
} finally {
  await tools.appStop();
}
