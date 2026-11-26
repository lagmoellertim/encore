import assert from 'node:assert';
import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function runHighwayPerf() {
  console.log('===> [Highway Performance Benchmark] Measuring 8-mic frame draw time...');

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  if (!fs.existsSync(fixtureAudio)) {
    throw new Error(`Fixture audio not found at ${fixtureAudio}`);
  }

  const testDataDir = path.resolve('target/dev-harness/data-dirs/highway-perf');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testSongsDir = path.resolve('target/dev-harness/test-highway-songs');
  fs.rmSync(testSongsDir, { recursive: true, force: true });
  fs.mkdirSync(testSongsDir, { recursive: true });

  const songDir = path.join(testSongsDir, '000 - Highway Song');
  fs.mkdirSync(songDir, { recursive: true });

  const dummyCover = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
    'base64'
  );
  fs.writeFileSync(path.join(songDir, 'cover.png'), dummyCover);
  fs.copyFileSync(fixtureAudio, path.join(songDir, 'audio.wav'));

  const chartContent = `#TITLE:000 Highway Song
#ARTIST:Encore Stars
#MP3:audio.wav
#COVER:cover.png
#BPM:120.00
#GAP:500
#GENRE:Test
#YEAR:2026
#LANGUAGE:English
: 0 4 21 NoteA
: 4 4 23 NoteB
: 8 4 25 NoteC
* 12 4 28 GoldD
: 16 4 23 NoteE
- 20
E
`;
  fs.writeFileSync(path.join(songDir, '000 - Highway Song.txt'), chartContent);

  try {
    await tools.appStart({
      data_dir: testDataDir,
      library_dir: testSongsDir,
      fake_mics: [path.join(songDir, 'audio.wav')],
      rebuild: false,
      headless: true,
      muted: true,
    });

    await tools.waitFor('highway song in library', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0;
    });

    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready');

    await tools.evalJs(`
      const curRoute = window.__shell.route;
      if (curRoute.screen === 'get-ready' && curRoute.summary) {
        const res = await window.__TAURI_INTERNALS__.invoke('load_song_file', { filePath: curRoute.summary.path });
        const song = res?.data ?? res;
        const colors = ['cyan', 'pink', 'yellow', 'purple', 'orange', 'green', 'blue', 'red'];
        const names = ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus', 'Hana'];
        const eightSingers = names.map((name, i) => ({
          player: { id: 'p' + (i + 1), name, color: colors[i] },
          mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
          trackNumber: 1,
        }));
        window.__shell.startSinging({
          songId: curRoute.songId,
          song,
          summary: curRoute.summary,
          singers: eightSingers,
        });
      }
    `);

    await tools.waitFor('sing screen', async () => (await tools.readScreen(false)).current_screen === 'sing');
    await sleep(600);

    // Wait for at least 30 render samples to accumulate
    await tools.waitFor(
      'canvas draw samples',
      async () => {
        const count = await tools.evalJs('return (window.__highwaySamples || []).length');
        return count >= 30;
      },
      5000
    );

    const stats = await tools.evalJs(`
      const samples = [...(window.__highwaySamples || [])];
      samples.sort((a, b) => a - b);
      const avg = samples.reduce((a, b) => a + b, 0) / samples.length;
      const p95 = samples[Math.floor(samples.length * 0.95)];
      const min = samples[0];
      const max = samples[samples.length - 1];
      return { count: samples.length, avg, p95, min, max };
    `);

    console.log(`  Samples collected: ${stats.count}`);
    console.log(`  Frame Draw Time (min): ${stats.min.toFixed(2)} ms`);
    console.log(`  Frame Draw Time (avg): ${stats.avg.toFixed(2)} ms`);
    console.log(`  Frame Draw Time (p95): ${stats.p95.toFixed(2)} ms`);
    console.log(`  Frame Draw Time (max): ${stats.max.toFixed(2)} ms`);

    assert(stats.avg < 8.0, `Average frame draw time with 8 mics must be < 8.0 ms, got ${stats.avg.toFixed(2)} ms`);
    console.log('  ✓ Frame draw time with 8 mics is well under 8 ms in debug build!');
  } finally {
    await tools.appStop();
  }
}

runHighwayPerf().catch((err) => {
  console.error('Highway perf test failed:', err);
  process.exit(1);
});
