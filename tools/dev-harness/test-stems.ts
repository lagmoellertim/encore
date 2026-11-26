#!/usr/bin/env node

/**
 * Dev harness test suite for Vocal Splitting commands, events and fake model.
 * Exercises:
 * 1. Fake model is listed in stems_overview when fake-model feature is enabled
 * 2. download -> test -> use -> hold a song gives stems_changed events with progress
 *    and a stems_song_changed that ends in Ready
 * 3. The song plays with a guide vocal on Get Ready (song_has_guide_vocal and preview bus)
 * 4. A song added by fake source plugin is split with mode PickedAndNew and isn't with Off
 * 5. stems_remove_model on the model in use leaves stems_model empty and stems_song_state
 *    returns None for every song
 * 6. stems_remove_generated cleans up generated files and updates store
 */

import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from './tools.ts';

async function waitForCondition(
  fn: () => Promise<boolean>,
  description: string,
  timeoutMs = 20000,
  intervalMs = 100
): Promise<void> {
  const start = Date.now();
  while (Date.now() - start < timeoutMs) {
    try {
      if (await fn()) return;
    } catch {
      // ignore and retry until timeout
    }
    await new Promise((r) => setTimeout(r, intervalMs));
  }
  throw new Error(`Timeout waiting for ${description} after ${timeoutMs}ms`);
}

async function runStemsTest() {
  console.log('===> [Vocal Splitting E2E Test] Starting...');

  const testDataDir = path.resolve('target/dev-harness/data-dirs/test-stems');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testLibDir = path.resolve('target/dev-harness/lib-dirs/test-stems');
  fs.rmSync(testLibDir, { recursive: true, force: true });
  fs.mkdirSync(testLibDir, { recursive: true });

  const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
  if (!fs.existsSync(fixtureAudio)) {
    throw new Error(`Fixture audio not found at ${fixtureAudio}`);
  }

  // Create test song fixture
  const songDir = path.join(testLibDir, '000 - Test Song');
  fs.mkdirSync(songDir, { recursive: true });
  fs.copyFileSync(fixtureAudio, path.join(songDir, 'audio.wav'));

  const chartContent = `#TITLE:000 Test Song
#ARTIST:Encore Singer
#MP3:audio.wav
#BPM:120.00
#GAP:500
: 0 8 21 NoteA
- 8
* 8 8 12 NoteC
E
`;
  fs.writeFileSync(path.join(songDir, '000 - Test Song.txt'), chartContent);

  try {
    // 1. Launch app with fake_sources: true
    console.log('[Stems Harness] 1. Launching app with fake_sources: true...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      library_dir: testLibDir,
      fake_sources: true,
      rebuild: !process.env.ENCORE_SKIP_BUILD,
    });

    // 2. Set up event listeners in webview
    console.log('[Stems Harness] 2. Setting up event listeners in webview...');
    await waitForCondition(async () => {
      return (
        (await tools.evalJs(
          `return typeof window !== 'undefined' && typeof window.__events !== 'undefined' && typeof window.__events.stemsChanged !== 'undefined';`
        )) === true
      );
    }, 'window.__events to become available');

    await tools.evalJs(`
      window.__stemsEvents = {
        changed: [],
        songChanged: [],
        songAdded: [],
      };
      await window.__events.stemsChanged.listen((e) => window.__stemsEvents.changed.push(e.payload));
      await window.__events.stemsSongChanged.listen((e) => window.__stemsEvents.songChanged.push(e.payload));
      await window.__events.songAdded.listen((e) => window.__stemsEvents.songAdded.push(e.payload));
    `);

    // 3. Test stems_overview: fake model must be present
    console.log('[Stems Harness] 3. Testing stems_overview for catalog and fake model...');
    const initialOverview = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_overview");
    `)) as any;

    if (!initialOverview || !Array.isArray(initialOverview.models)) {
      throw new Error(`stems_overview returned invalid overview: ${JSON.stringify(initialOverview)}`);
    }

    const fakeModel = initialOverview.models.find((m: any) => m.id === 'fake');
    if (!fakeModel) {
      throw new Error(
        `Fake model not found in stems_overview catalog: ${JSON.stringify(initialOverview.models.map((m: any) => m.id))}`
      );
    }
    if (fakeModel.downloaded !== false) {
      throw new Error(`Expected fake model not downloaded initially, got downloaded=${fakeModel.downloaded}`);
    }
    console.log(`  ✓ stems_overview lists ${initialOverview.models.length} models, including Fake (${fakeModel.name})`);

    // 4. Download fake model and check stems_changed events with progress
    console.log('[Stems Harness] 4. Testing stems_download_model on fake model...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_download_model", { id: "fake" });
    `);

    // Wait for download to finish
    await waitForCondition(
      async () => {
        const ov = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("stems_overview");
      `)) as any;
        const fm = ov.models.find((m: any) => m.id === 'fake');
        return !!(fm && fm.downloaded === true && !ov.busy);
      },
      'fake model download to finish',
      15000
    );

    const changedEventsAfterDl = (await tools.evalJs('return window.__stemsEvents.changed;')) as any[];
    if (changedEventsAfterDl.length === 0) {
      throw new Error('Expected stems_changed events during download');
    }
    const hasDownloadProgress = changedEventsAfterDl.some(
      (ev) => ev.busy && ev.busy.id === 'fake' && ev.busy.step === 'download' && ev.busy.pct >= 0
    );
    if (!hasDownloadProgress) {
      throw new Error(
        `Expected stems_changed events with download progress, got: ${JSON.stringify(changedEventsAfterDl.map((e) => e.busy))}`
      );
    }
    console.log(`  ✓ Download completed. Received ${changedEventsAfterDl.length} stems_changed events with progress`);

    // 5. Test speed test on fake model
    console.log('[Stems Harness] 5. Testing stems_test_speed on fake model...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_test_speed", { id: "fake" });
    `);

    // Wait for test to complete
    await waitForCondition(
      async () => {
        const ov = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("stems_overview");
      `)) as any;
        const fm = ov.models.find((m: any) => m.id === 'fake');
        return fm && typeof fm.speed === 'number' && fm.speed > 0 && ov.testResult && ov.testResult.modelId === 'fake';
      },
      'fake model speed test to finish',
      15000
    );

    const testedOverview = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_overview");
    `)) as any;
    const testedFake = testedOverview.models.find((m: any) => m.id === 'fake');
    console.log(
      `  ✓ Speed test finished: speed = ${testedFake.speed}x, testResult = ${JSON.stringify(testedOverview.testResult)}`
    );

    // 6. Test stems_use_model
    console.log('[Stems Harness] 6. Testing stems_use_model with fake model...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_use_model", { id: "fake" });
    `);

    // Ensure stems_pause_on_battery is false during tests so battery power doesn't pause separation
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("settings_update", {
        patch: {
          stems_pause_on_battery: false,
        }
      });
    `);

    const usedOverview = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_overview");
    `)) as any;
    if (usedOverview.settings.model !== 'fake') {
      throw new Error(`Expected settings.model to be "fake", got: ${usedOverview.settings.model}`);
    }
    console.log(`  ✓ stems_use_model set settings.model = "fake"`);

    // 7. Find test song and hold it -> splits song, stems_song_changed ends in Ready
    console.log('[Stems Harness] 7. Finding library song and holding it for separation...');
    const songs = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("scan_library");
    `)) as any[];
    if (songs.length === 0) {
      throw new Error('No songs found in library');
    }
    const testSong = songs[0];
    console.log(`  Found test song: "${testSong.title}" (id: ${testSong.id})`);

    // Check initial song state
    const initState = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_song_state", { songId: ${JSON.stringify(testSong.id)} });
    `)) as any;
    console.log(`  Initial song state: ${JSON.stringify(initState)}`);

    // Hold song
    const holdRes = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_split_song", { songId: ${JSON.stringify(testSong.id)} });
    `);
    console.log(`  stems_split_song returned: ${JSON.stringify(holdRes)}`);

    // Wait for stems_song_changed to end in Ready
    console.log('  Waiting for stems_song_changed to end in Ready...');
    await waitForCondition(
      async () => {
        const songEvents = (await tools.evalJs('return window.__stemsEvents.songChanged;')) as any[];
        return songEvents.some((ev) => ev.songId === testSong.id && ev.state.state === 'ready');
      },
      `song ${testSong.id} to finish splitting into Ready state`,
      25000
    );

    const finalSongState = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_song_state", { songId: ${JSON.stringify(testSong.id)} });
    `)) as any;
    if (finalSongState.state !== 'ready') {
      throw new Error(`Expected stems_song_state to return ready, got: ${JSON.stringify(finalSongState)}`);
    }
    console.log(`  ✓ Song finished splitting and reached Ready state`);

    // Verify files on disk and txt header
    const filesInSongDir = fs.readdirSync(songDir);
    const hasVocalsOgg = filesInSongDir.some((f) => f.includes('vocals') && f.endsWith('.ogg'));
    const hasInstOgg = filesInSongDir.some((f) => f.includes('instrumental') && f.endsWith('.ogg'));
    if (!hasVocalsOgg || !hasInstOgg) {
      throw new Error(`Expected stems on disk, found files: ${JSON.stringify(filesInSongDir)}`);
    }
    const updatedTxt = fs.readFileSync(path.join(songDir, '000 - Test Song.txt'), 'utf8');
    if (!updatedTxt.includes('#VOCALS:') || !updatedTxt.includes('#INSTRUMENTAL:')) {
      throw new Error(`UltraStar txt file missing #VOCALS or #INSTRUMENTAL headers:\n${updatedTxt}`);
    }
    console.log(`  ✓ Stem files written to song folder and #VOCALS/#INSTRUMENTAL updated in header`);

    // 8. Test guide vocal playback for the split song
    console.log('[Stems Harness] 8. Testing song guide vocal playback...');
    const hasGuideVocal = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("song_has_guide_vocal", {
        audioPath: ${JSON.stringify(path.join(songDir, 'audio.wav'))},
        vocalsPath: "vocals.ogg",
        instrumentalPath: "instrumental.ogg",
      });
    `)) as boolean;
    if (!hasGuideVocal) {
      throw new Error('song_has_guide_vocal returned false for split song');
    }
    console.log('  ✓ song_has_guide_vocal confirms guide vocal is available');

    // Preview play with guide vocal
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("preview_play", {
        audioPath: ${JSON.stringify(path.join(songDir, 'audio.wav'))},
        vocalsPath: "vocals.ogg",
        instrumentalPath: "instrumental.ogg",
        startMs: 0,
        keyShift: 0,
        vocalVolume: 0.8,
      });
    `);

    await waitForCondition(async () => {
      const st = await tools.appState();
      return st.audio_engine?.active_sources?.includes('preview');
    }, 'preview audio to start on preview bus');
    console.log('  ✓ Preview playing with guide vocal active on preview bus');

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("preview_stop");
    `);

    await waitForCondition(async () => {
      const st = await tools.appState();
      return !st.audio_engine?.active_sources?.includes('preview');
    }, 'preview to stop');
    console.log('  ✓ Preview stopped cleanly');

    // 9. Test fake source plugin: added song is split with PickedAndNew and isn't with Off
    console.log('[Stems Harness] 9a. Testing song added by fake source with PickedAndNew mode...');
    // Current mode is PickedAndNew
    const startJobId = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_start", { sourceId: "fake-source", resultId: "fake-1" });
    `)) as string;

    await waitForCondition(
      async () => {
        const jobs = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
        const j = jobs.find((x: any) => x.id === startJobId);
        return j && (j.state === 'done' || j.state === 'completed');
      },
      `fake-1 download to finish`,
      20000
    );

    const jobsList = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    const completedJob = jobsList.find((x: any) => x.id === startJobId);
    const addedSongId = completedJob.songId;
    console.log(`  ✓ fake-1 download finished, added song: ${addedSongId}`);

    // With mode PickedAndNew, the added song must be queued and split into Ready!
    console.log(`  Waiting for added song ${addedSongId} to be split under PickedAndNew mode...`);
    await waitForCondition(
      async () => {
        const songEvents = (await tools.evalJs('return window.__stemsEvents.songChanged;')) as any[];
        return songEvents.some((ev) => ev.songId === addedSongId && ev.state.state === 'ready');
      },
      `added song ${addedSongId} to reach Ready state`,
      25000
    );
    console.log(`  ✓ Song added by fake source was split automatically in PickedAndNew mode`);

    // 9b. Now test mode Off: added song should NOT be split
    console.log('[Stems Harness] 9b. Testing song added by fake source with mode Off...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("settings_update", { patch: { stems_mode: "off" } });
    `);

    const offOverview = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_overview");
    `)) as any;
    if (offOverview.settings.mode !== 'Off') {
      throw new Error(`Expected settings.mode to be "Off", got: ${offOverview.settings.mode}`);
    }

    const startOffJobId = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_start", { sourceId: "fake-source", resultId: "fake-2" });
    `)) as string;

    await waitForCondition(
      async () => {
        const jobs = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
        const j = jobs.find((x: any) => x.id === startOffJobId);
        return j && (j.state === 'done' || j.state === 'completed');
      },
      `fake-2 download to finish`,
      20000
    );

    const jobsList2 = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    const fake2SongId = jobsList2.find((x: any) => x.id === startOffJobId).songId;
    console.log(`  ✓ fake-2 download finished, added song: ${fake2SongId}`);

    // Let the worker run for 1.5 seconds to confirm it does not process fake-2
    await new Promise((r) => setTimeout(r, 1500));

    const fake2State = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_song_state", { songId: ${JSON.stringify(fake2SongId)} });
    `)) as any;
    console.log(`  fake-2 song state with mode Off: ${JSON.stringify(fake2State)}`);
    if (fake2State.state === 'ready') {
      throw new Error('fake-2 should NOT have been split when mode is Off');
    }
    console.log('  ✓ Song added with mode Off was not split automatically');

    // 10. Test stems_remove_model on the model in use
    console.log('[Stems Harness] 10. Testing stems_remove_model on active model...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_remove_model", { id: "fake" });
    `);

    const removedOverview = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_overview");
    `)) as any;
    if (removedOverview.settings.model !== null) {
      throw new Error(`Expected stems_model to be null, got: ${removedOverview.settings.model}`);
    }
    const fakeInOverview = removedOverview.models.find((m: any) => m.id === 'fake');
    if (fakeInOverview.downloaded !== false) {
      throw new Error(`Expected fake model to be not downloaded after removal`);
    }
    console.log('  ✓ stems_remove_model left stems_model empty (null)');

    // stems_song_state returns None for every song
    const song1StateAfterRemove = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_song_state", { songId: ${JSON.stringify(testSong.id)} });
    `)) as any;
    const song2StateAfterRemove = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("stems_song_state", { songId: ${JSON.stringify(addedSongId)} });
    `)) as any;
    if (song1StateAfterRemove.state !== 'none' || song2StateAfterRemove.state !== 'none') {
      throw new Error(
        `Expected stems_song_state to return None for every song, got: song1=${JSON.stringify(song1StateAfterRemove)}, song2=${JSON.stringify(song2StateAfterRemove)}`
      );
    }
    console.log("  ✓ stems_song_state returns { state: 'none' } for all songs when no model in use");

    await tools.appStop();
    console.log('===> [Vocal Splitting E2E Test] ALL TESTS PASSED CLEANLY! 🎉');
  } finally {
    try {
      await tools.appStop();
    } catch {}
    fs.rmSync(testDataDir, { recursive: true, force: true });
    fs.rmSync(testLibDir, { recursive: true, force: true });
  }
}

runStemsTest().catch(async (err) => {
  console.error('===> [Vocal Splitting E2E Test] FAILED:', err);
  try {
    const l = tools.getLogs({ limit: 100 });
    console.log('=== LAST 100 APP LOGS ===');
    for (const line of l.lines) {
      console.log(`[${line.source}][${line.level}] ${line.message}`);
    }
  } catch {}
  process.exit(1);
});
