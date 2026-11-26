import * as fs from 'node:fs';
import * as path from 'node:path';
import { execSync } from 'node:child_process';
import * as tools from '../tools/dev-harness/tools.ts';

function querySqlite(dbPath: string, sql: string): string {
  try {
    return execSync(`sqlite3 "${dbPath}" "${sql}"`, { encoding: 'utf8' }).trim();
  } catch {
    return execSync(
      `python3 -c "import sqlite3; con=sqlite3.connect('${dbPath}'); cur=con.cursor(); cur.execute('''${sql}'''); print('\\n'.join(str(r) for r in cur.fetchall()))"`,
      { encoding: 'utf8' }
    ).trim();
  }
}

function createSilentWav(filePath: string, durationSec: number = 10) {
  const sampleRate = 48000;
  const numChannels = 1;
  const bitsPerSample = 16;
  const byteRate = sampleRate * numChannels * (bitsPerSample / 8);
  const blockAlign = numChannels * (bitsPerSample / 8);
  const dataSize = sampleRate * durationSec * blockAlign;
  const buffer = Buffer.alloc(44 + dataSize);

  buffer.write('RIFF', 0);
  buffer.writeUInt32LE(36 + dataSize, 4);
  buffer.write('WAVE', 8);
  buffer.write('fmt ', 12);
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20); // PCM
  buffer.writeUInt16LE(numChannels, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(byteRate, 28);
  buffer.writeUInt16LE(blockAlign, 32);
  buffer.writeUInt16LE(bitsPerSample, 34);
  buffer.write('data', 36);
  buffer.writeUInt32LE(dataSize, 40);

  fs.writeFileSync(filePath, buffer);
}

async function runScoreTest() {
  console.log('===> [Score E2E Test] Starting fake-mic scoring e2e test...');

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  if (!fs.existsSync(fixtureAudio)) {
    throw new Error(`Fixture audio not found at ${fixtureAudio}`);
  }

  const testDataDir = path.resolve('target/dev-harness/data-dirs/score-test');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testSongsDir = path.resolve('target/dev-harness/test-score-songs');
  fs.rmSync(testSongsDir, { recursive: true, force: true });
  fs.mkdirSync(testSongsDir, { recursive: true });

  // Create a short test song matching synthesized_test.wav:
  // synthesized_test.wav:
  // 0.0 - 0.5s: Silence
  // 0.5 - 1.5s: A4 (MIDI 69.0)
  // 1.5 - 2.5s: C4 (MIDI 60.0)
  // 2.5 - 7.5s: Glide, Vibrato, outro silence
  const songDir = path.join(testSongsDir, '000 - Score Test Song');
  fs.mkdirSync(songDir, { recursive: true });

  const dummyCover = Buffer.from(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
    'base64'
  );
  fs.writeFileSync(path.join(songDir, 'cover.png'), dummyCover);
  fs.copyFileSync(fixtureAudio, path.join(songDir, 'audio.wav'));

  // UltraStar chart: BPM 120 (1 beat = 125ms), GAP 500ms
  // Note 1: beat 0 to 8 (500ms - 1500ms), pitch 21 (A4)
  // Note 2: beat 8 to 16 (1500ms - 2500ms), pitch 12 (C4)
  const chartContent = `#TITLE:000 Score Test Song
#ARTIST:Encore Stars
#MP3:audio.wav
#COVER:cover.png
#BPM:120.00
#GAP:500
#GENRE:Test
#YEAR:2026
#LANGUAGE:English
: 0 8 21 NoteA
- 8
* 8 8 12 NoteC
E
`;
  fs.writeFileSync(path.join(songDir, '000 - Score Test Song.txt'), chartContent);

  try {
    // 1. Launch app with the synthesized fake mic fixture and custom song library
    console.log('[Score Test] 1. Launching app with fake mic...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      library_dir: testSongsDir,
      fake_mics: [fixtureAudio],
      rebuild: false,
    });

    // 2. Verify fake mic presence and register mic 1
    const devices = await tools.audioDevices();
    const fakeDev = devices.find((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (!fakeDev) {
      throw new Error(`Expected fake mic device, got: ${JSON.stringify(devices)}`);
    }
    console.log(`[Score Test] 2. Registering mic 1 on device ${fakeDev.id}...`);

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_add', { deviceId: '${fakeDev.id}', channel: 1, color: 'cyan' });
    `);

    // 3. Wait for library to scan and display the song
    console.log('[Score Test] 3. Waiting for song library scan...');
    await tools.waitFor('library song loaded', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0;
    });

    // The app opens on the main menu: go to the Library first.
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library screen', async () => (await tools.readScreen(false)).current_screen === 'library');

    await tools.waitFor('Score Test Song on screen', async () => {
      const screen = await tools.readScreen(true);
      return screen.visible_text?.toLowerCase().includes('score test');
    });

    // 4. Navigate into lobby (get-ready screen)
    console.log('[Score Test] 4. Entering lobby...');
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.waitFor('get-ready screen', async () => (await tools.readScreen(false)).current_screen === 'get-ready');

    // 5. Start song (sing screen)
    console.log('[Score Test] 5. Starting song from lobby...');
    // Start is Menu on Encore's Get Ready (A on a singer opens the name picker).
    await tools.pressPad({ button: 'menu', delay_ms: 0 });
    await tools.waitFor('sing screen with mic 1 open', async () => {
      if ((await tools.readScreen(false)).current_screen !== 'sing') return false;
      const mics: string[] = (await tools.appState()).active_mics ?? [];
      return mics.includes('1') || mics.includes('mic-1');
    });

    // 6. Fake mic audio is automatically synchronized with song playback from 0ms
    console.log('[Score Test] 6. Fake mic locked to song clock, singing in progress...');

    // 7. Let the song sing to completion (~7.5s audio duration) and transition to results
    console.log('[Score Test] 7. Singing song to completion (waiting for results screen)...');
    await tools.waitFor(
      'results screen transition',
      async () => {
        const screen = await tools.readScreen(false);
        return screen.current_screen === 'results';
      },
      25000,
      250
    );
    console.log('[Score Test] Successfully arrived at results screen!');

    // 8. Assert result_get returns a valid session result with expected score
    console.log('[Score Test] 8. Asserting result_get and score details...');
    const resultId = await tools.waitFor('resultId attribute', async () => {
      const id = await tools.evalJs(
        "return document.querySelector('[data-result-id]')?.getAttribute('data-result-id');"
      );
      return id || false;
    });
    console.log(`[Score Test] Result ID: ${resultId}`);

    const result = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('result_get', { id: '${resultId}' });
    `);
    console.log('[Score Test] Result payload from Rust result_get:', JSON.stringify(result, null, 2));

    if (!result || !result.slots || result.slots.length === 0) {
      throw new Error(`Expected non-empty slots in result_get, got ${JSON.stringify(result)}`);
    }

    const slot0 = result.slots[0];
    const score = slot0.stats.score;
    console.log(
      `[Score Test] Slot 0 Score: ${score}, Accuracy: ${slot0.stats.accuracy}%, Combo: ${slot0.stats.max_combo}`
    );

    if (score < 7000) {
      throw new Error(`Expected score >= 7000 for synthesized_test.wav fixture, got ${score}`);
    }
    if (!slot0.received_frames) {
      throw new Error('Expected slot 0 received_frames to be true');
    }

    // 9. Assert SQLite database has recorded scores and song_prefs
    console.log('[Score Test] 9. Verifying SQLite persistence in encore.db...');
    const dbPath = path.join(testDataDir, 'encore.db');
    if (!fs.existsSync(dbPath)) {
      throw new Error(`Expected SQLite database at ${dbPath}`);
    }

    // Scores table: verify row matching session exists
    const scoresOutput = querySqlite(dbPath, 'SELECT score, notes_hit, notes_total, rating FROM scores;');
    console.log('[Score Test] SQLite scores table rows:\n' + scoresOutput);
    if (!scoresOutput || scoresOutput.trim().length === 0) {
      throw new Error('Expected at least one row in scores table, found 0');
    }

    // Song prefs table: verify last_played_at and play_count incremented
    const prefsOutput = querySqlite(dbPath, 'SELECT play_count, last_played_at FROM song_prefs;');
    console.log('[Score Test] SQLite song_prefs table rows:\n' + prefsOutput);
    if (!prefsOutput || prefsOutput.trim().length === 0) {
      throw new Error('Expected at least one row in song_prefs table');
    }

    const [playCountStr, lastPlayedAt] = prefsOutput.split('|');
    const playCount = parseInt(playCountStr, 10);
    if (playCount < 1) {
      throw new Error(`Expected play_count >= 1 in song_prefs, got ${playCount}`);
    }
    if (!lastPlayedAt || lastPlayedAt.trim().length === 0) {
      throw new Error('Expected last_played_at to be populated in song_prefs');
    }

    console.log(`[Score Test] Confirmed SQLite persistence: play_count=${playCount}, last_played_at=${lastPlayedAt}`);

    await tools.appStop();

    // =========================================================================
    // Phase 2: Simulated room and nobody singing a song with a guide vocal at 0.5
    // Acceptance criterion 3: no notes are hit (baseline with no cleanup was 2 notes hit, score 9640, Superstar).
    // =========================================================================
    console.log('\n[Score Test Phase 2] Testing simulated room with nobody singing (guide vocal at 0.5)...');
    const testDataDirRoom = path.resolve('target/dev-harness/data-dirs/score-test-room');
    fs.rmSync(testDataDirRoom, { recursive: true, force: true });
    fs.mkdirSync(testDataDirRoom, { recursive: true });

    const silentAudio = path.join(testSongsDir, 'silent_mic.wav');
    createSilentWav(silentAudio, 12);

    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDirRoom,
      library_dir: testSongsDir,
      fake_mics: [silentAudio],
      room: {},
      rebuild: false,
    });

    // Check Settings default on fresh data dir (AC 5: voice_volume is 0.5, and Settings › Audio shows Singers at 50%)
    const settings = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('settings_get');
    `);
    console.log(`[Score Test Phase 2] Fresh data dir settings.voice_volume: ${settings.voice_volume}`);
    if (Math.abs(settings.voice_volume - 0.5) > 1e-4) {
      throw new Error(`Expected fresh data dir voice_volume to be 0.5, got ${settings.voice_volume}`);
    }

    await tools.evalJs('window.__shell.openTab("settings");');
    await tools.waitFor('settings screen', async () => (await tools.readScreen(false)).current_screen === 'settings');

    // Switch to Audio section in Settings
    await tools.evalJs(`
      const btn = Array.from(document.querySelectorAll('button.enck-nav-item')).find(b => b.textContent?.includes('Audio'));
      btn?.click();
    `);
    await tools.settle();

    const settingsScreenText = (await tools.readScreen(true)).visible_text || '';
    console.log(
      `[Score Test Phase 2] Settings Audio screen contains Singers and 50%: ${settingsScreenText.includes('Singers') && settingsScreenText.includes('50%')}`
    );
    if (!settingsScreenText.includes('Singers') || !settingsScreenText.includes('50%')) {
      throw new Error(`Expected Settings › Audio to show Singers at 50%, got: ${settingsScreenText}`);
    }

    // Return to library
    await tools.evalJs('window.__shell.openTab("library");');
    await tools.waitFor('library screen', async () => (await tools.readScreen(false)).current_screen === 'library');

    const devices2 = await tools.audioDevices();
    const fakeDev2 = devices2.find((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
    if (!fakeDev2) {
      throw new Error(`Expected fake mic device in Phase 2, got: ${JSON.stringify(devices2)}`);
    }
    console.log(`[Score Test Phase 2] Registering mic 1 on device ${fakeDev2.id}...`);

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      await internals.invoke('mic_add', { deviceId: '${fakeDev2.id}', channel: 1, color: 'cyan' });
    `);

    console.log('[Score Test Phase 2] Waiting for song library scan...');
    await tools.waitFor('library song loaded (phase 2)', async () => {
      const state = await tools.appState();
      return state.library_song_count > 0;
    });

    await tools.waitFor('Score Test Song on screen (phase 2)', async () => {
      const screen = await tools.readScreen(true);
      return screen.visible_text?.toLowerCase().includes('score test');
    });

    console.log('[Score Test Phase 2] Entering lobby...');
    await tools.pressPad({ button: 'south', delay_ms: 100 });
    await tools.waitFor(
      'get-ready screen (phase 2)',
      async () => (await tools.readScreen(false)).current_screen === 'get-ready'
    );

    console.log('[Score Test Phase 2] Starting song from lobby...');
    await tools.pressPad({ button: 'menu', delay_ms: 0 });
    await tools.waitFor('sing screen with mic 1 open (phase 2)', async () => {
      if ((await tools.readScreen(false)).current_screen !== 'sing') return false;
      const mics: string[] = (await tools.appState()).active_mics ?? [];
      return mics.includes('1') || mics.includes('mic-1');
    });

    console.log('[Score Test Phase 2] Singing in progress with simulated room and nobody singing...');
    await tools.waitFor(
      'results screen transition (phase 2)',
      async () => {
        const screen = await tools.readScreen(false);
        return screen.current_screen === 'results';
      },
      25000,
      250
    );
    console.log('[Score Test Phase 2] Successfully arrived at results screen!');

    const resultId2 = await tools.waitFor('resultId attribute (phase 2)', async () => {
      const id = await tools.evalJs(
        "return document.querySelector('[data-result-id]')?.getAttribute('data-result-id');"
      );
      return id || false;
    });

    const result2 = await tools.evalJs(`
      return await window.__TAURI_INTERNALS__.invoke('result_get', { id: '${resultId2}' });
    `);
    console.log('[Score Test Phase 2] Result payload from Rust result_get:', JSON.stringify(result2, null, 2));

    if (!result2 || !result2.slots || result2.slots.length === 0) {
      throw new Error(`Expected non-empty slots in result_get for Phase 2, got ${JSON.stringify(result2)}`);
    }

    const slot0_phase2 = result2.slots[0];
    const notesHit = slot0_phase2.stats.notes_hit;
    const roomScore = slot0_phase2.stats.score;
    console.log(`[Score Test Phase 2] Simulated room nobody singing: notes_hit=${notesHit}, score=${roomScore}`);
    console.log(
      `[Score Test Phase 2] Measurement: baseline with no cleanup was 2 notes hit, score 9640 (Superstar); current is ${notesHit} notes hit, score ${roomScore}.`
    );

    if (notesHit > 0) {
      throw new Error(
        `Expected notes_hit === 0 when nobody singing in simulated room, got ${notesHit} (score ${roomScore})`
      );
    }

    await tools.appStop();
    console.log(
      '===> [Score E2E Test] Both Phase 1 (sung fixture) and Phase 2 (simulated room nobody singing) PASSED cleanly!'
    );
  } catch (err: any) {
    console.error('===> [Score E2E Test] FAILED:', err);
    try {
      const logs = tools.getLogs({ limit: 40 });
      console.log('--- Last 40 logs before failure: ---');
      for (const line of logs.lines) {
        console.log(`[${line.source}][${line.level}] ${line.message}`);
      }
      await tools.appStop();
    } catch {
      // ignore
    }
    process.exit(1);
  }
}

void runScoreTest();
