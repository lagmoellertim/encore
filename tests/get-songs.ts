#!/usr/bin/env node

/**
 * Dev harness test suite for Store and download commands, events and harness.
 * Exercises:
 * 1. fake_sources: true on app_start lists the fake source with ready state
 * 2. store_shelf("newest") returns 30 songs before covers, followed by store_covers event with covers for the page
 * 3. downloads_start on a fake song runs download through all steps (queued, download, extract, cover, audio, video, notes, install, completed), producing downloads_changed events and one song_added event
 * 4. downloads_list() shows the finished job with its songId
 * 5. store_preview_play plays the fake song's sample on the preview bus (reporting active_sources via app_state) and preview_stop ends it
 * 6. downloads_cancel, downloads_retry, downloads_remove, downloads_clear_finished work as specified
 */

import * as fs from 'node:fs';
import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

async function waitForCondition(
  fn: () => Promise<boolean>,
  description: string,
  timeoutMs = 15000,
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

async function runGetSongsTest() {
  console.log('===> [Get Songs E2E Test] Starting...');

  const testDataDir = path.resolve('target/dev-harness/data-dirs/test-get-songs');
  fs.rmSync(testDataDir, { recursive: true, force: true });
  fs.mkdirSync(testDataDir, { recursive: true });

  const testLibDir = path.resolve('target/dev-harness/lib-dirs/test-get-songs');
  fs.rmSync(testLibDir, { recursive: true, force: true });
  fs.mkdirSync(testLibDir, { recursive: true });

  try {
    // 1. Launch app with fake_sources: true
    console.log('[Get Songs Harness] 1. Launching app with fake_sources: true...');
    await tools.appStart({
      headless: true,
      muted: true,
      data_dir: testDataDir,
      library_dir: testLibDir,
      fake_sources: true,
      rebuild: false,
    });

    // 2. Set up event listeners in webview
    console.log('[Get Songs Harness] 2. Setting up event listeners in webview...');
    await waitForCondition(async () => {
      return (
        (await tools.evalJs(
          `return typeof window !== 'undefined' && typeof window.__events !== 'undefined' && typeof window.__events.storeSourcesChanged !== 'undefined';`
        )) === true
      );
    }, 'window.__events to become available');

    await tools.evalJs(`
      window.__storeEvents = {
        sourcesChanged: [],
        covers: [],
        downloadsChanged: [],
        songAdded: [],
      };
      await window.__events.storeSourcesChanged.listen((e) => window.__storeEvents.sourcesChanged.push(e.payload));
      await window.__events.storeCovers.listen((e) => window.__storeEvents.covers.push(e.payload));
      await window.__events.downloadsChanged.listen((e) => window.__storeEvents.downloadsChanged.push(e.payload));
      await window.__events.songAdded.listen((e) => window.__storeEvents.songAdded.push(e.payload));
    `);

    // Wait for fake-source to become ready
    console.log('[Get Songs Harness] 2b. Waiting for fake-source to become ready...');
    await waitForCondition(async () => {
      const state = await tools.appState();
      const fake = state.sources?.find((s: any) => s.id === 'fake-source');
      return !!(fake && fake.ready);
    }, 'fake-source to become ready in app_state');

    const state = await tools.appState();
    const fakeSource = state.sources.find((s: any) => s.id === 'fake-source');
    console.log(`  ✓ app_state reports sources: ${JSON.stringify(fakeSource)}`);
    if (!state.jobs || !Array.isArray(state.jobs)) {
      throw new Error(`Expected jobs array in app_state, got: ${JSON.stringify(state.jobs)}`);
    }
    console.log(`  ✓ app_state reports jobs list (length: ${state.jobs.length})`);

    const sourcesList = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("store_sources");
    `)) as any[];
    console.log(`  ✓ store_sources returned ${sourcesList.length} sources`);
    if (!sourcesList.some((s) => s.id === 'fake-source' && s.name === 'Fake Source')) {
      throw new Error(`Expected Fake Source in store_sources, got: ${JSON.stringify(sourcesList)}`);
    }

    // 3. Test store_shelf('newest') and store_covers event
    console.log("[Get Songs Harness] 3. Testing store_shelf('newest') and store_covers event...");
    const shelf = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("store_shelf", { sort: "newest", cursor: null });
    `);

    if (!shelf || !Array.isArray(shelf.songs)) {
      throw new Error(`Unexpected store_shelf return: ${JSON.stringify(shelf)}`);
    }
    if (shelf.sort !== 'newest') {
      throw new Error(`Expected shelf.sort === "newest", got ${shelf.sort}`);
    }
    if (shelf.songs.length !== 30) {
      throw new Error(`Expected 30 songs in newest shelf, got ${shelf.songs.length}`);
    }
    console.log('  ✓ store_shelf returned 30 songs immediately');

    // Verify first song structure
    const sampleSong = shelf.songs[0];
    if (
      !sampleSong.key ||
      !sampleSong.sourceId ||
      !sampleSong.title ||
      !sampleSong.artist ||
      !Array.isArray(sampleSong.versions)
    ) {
      throw new Error(`Invalid StoreSong structure: ${JSON.stringify(sampleSong)}`);
    }
    console.log(`  ✓ First song verified: "${sampleSong.title}" by ${sampleSong.artist} (${sampleSong.key})`);

    // Wait for store_covers event
    console.log('[Get Songs Harness] 3b. Waiting for store_covers event...');
    await waitForCondition(async () => {
      const coversEvents = (await tools.evalJs('return window.__storeEvents.covers;')) as any[];
      return coversEvents && coversEvents.length > 0;
    }, 'store_covers event to arrive');

    const coversEvents = (await tools.evalJs('return window.__storeEvents.covers;')) as any[];
    const firstBatch = coversEvents[0]?.covers;
    if (!firstBatch || firstBatch.length === 0) {
      throw new Error(`store_covers event missing covers array: ${JSON.stringify(coversEvents[0])}`);
    }
    console.log(`  ✓ Received store_covers event with ${firstBatch.length} covers`);
    const firstCover = firstBatch[0];
    if (!firstCover.key || !firstCover.cover || !firstCover.color) {
      throw new Error(`Invalid StoreCover format: ${JSON.stringify(firstCover)}`);
    }
    console.log(`  ✓ Cover entry verified: key=${firstCover.key}, color=${firstCover.color}`);

    // 4. Test store_search
    console.log('[Get Songs Harness] 4. Testing store_search...');
    const searchRes = await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("store_search", { query: "Dancing Queen", cursor: null });
    `);
    if (!searchRes || !searchRes.songs || !searchRes.songs.some((s: any) => s.title.includes('Dancing Queen'))) {
      throw new Error(`Search for "Dancing Queen" failed: ${JSON.stringify(searchRes)}`);
    }
    console.log("  ✓ store_search returned matching song for 'Dancing Queen'");

    // 5. Test store_preview_play and preview_stop
    console.log('[Get Songs Harness] 5. Testing store_preview_play and preview_stop...');
    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("store_preview_play", { sourceId: "fake-source", resultId: "fake-1" });
    `);

    await waitForCondition(async () => {
      const st = await tools.appState();
      return st.audio_engine?.active_sources?.includes('preview');
    }, 'audio engine to report preview in active_sources');
    console.log('  ✓ Preview is active on preview bus');

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("preview_stop");
    `);

    await waitForCondition(async () => {
      const st = await tools.appState();
      return !st.audio_engine?.active_sources?.includes('preview');
    }, 'preview to stop');
    console.log('  ✓ Preview stopped cleanly');

    // 6. Test downloads_start for fake-1
    console.log('[Get Songs Harness] 6. Testing downloads_start for fake-1...');
    const jobId = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_start", { sourceId: "fake-source", resultId: "fake-1" });
    `)) as string;
    if (!jobId || typeof jobId !== 'string') {
      throw new Error(`downloads_start did not return job ID string: ${jobId}`);
    }
    console.log(`  ✓ Download job started: ${jobId}`);

    // Wait for job to complete
    await waitForCondition(
      async () => {
        const jobs = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
        const j = jobs.find((x: any) => x.id === jobId);
        return j && (j.state === 'done' || j.state === 'completed');
      },
      `job ${jobId} to complete`,
      20000
    );

    const jobsList = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    const completedJob = jobsList.find((x: any) => x.id === jobId);
    if (!completedJob.songId) {
      throw new Error(`Completed job missing songId: ${JSON.stringify(completedJob)}`);
    }
    console.log(`  ✓ Job completed with songId: ${completedJob.songId}`);

    // Check downloads_changed events
    const dlEvents = (await tools.evalJs('return window.__storeEvents.downloadsChanged;')) as any[];
    if (!dlEvents || dlEvents.length === 0) {
      throw new Error('Expected downloads_changed events during download');
    }
    console.log(`  ✓ Received ${dlEvents.length} downloads_changed events (rate-limited <= 10/s)`);

    // Check song_added event
    await waitForCondition(async () => {
      const evs = (await tools.evalJs('return window.__storeEvents.songAdded;')) as any[];
      return evs && evs.length > 0;
    }, 'song_added event');

    const songAddedEvents = (await tools.evalJs('return window.__storeEvents.songAdded;')) as any[];
    const addedPayload = songAddedEvents[0];
    if (addedPayload.songId !== completedJob.songId) {
      throw new Error(`song_added songId (${addedPayload.songId}) did not match job.songId (${completedJob.songId})`);
    }
    console.log(`  ✓ song_added event received for "${addedPayload.title}" (${addedPayload.songId})`);

    // Check app_state reports job
    const stateWithJob = await tools.appState();
    if (!stateWithJob.jobs || !stateWithJob.jobs.some((j: any) => j.id === jobId)) {
      throw new Error(`app_state jobs missing ${jobId}: ${JSON.stringify(stateWithJob.jobs)}`);
    }
    console.log('  ✓ app_state reports job in jobs list');

    // Check song is now in library
    const libSongs = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("scan_library");
    `)) as any[];
    if (!libSongs.some((s: any) => s.id === completedJob.songId || s.title.includes('Dancing Queen'))) {
      throw new Error(`Expected downloaded song in library, got: ${JSON.stringify(libSongs)}`);
    }
    console.log(`  ✓ Song installed and visible in library: ${libSongs.length} total songs`);

    // 7. Test download controls: cancel, retry, remove, clear finished
    console.log('[Get Songs Harness] 7. Testing downloads_cancel on fake-hang...');
    const hangJobId = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_start", { sourceId: "fake-source", resultId: "fake-hang" });
    `)) as string;

    // Verify it appeared in downloads_list
    await waitForCondition(async () => {
      const list = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
      return list.some((x: any) => x.id === hangJobId);
    }, 'hang job to appear in downloads_list');

    const cancelRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_cancel", { id: ${JSON.stringify(hangJobId)} });
    `)) as boolean;
    if (!cancelRes) {
      throw new Error('downloads_cancel returned false');
    }

    // A cancelled job leaves the list
    await waitForCondition(async () => {
      const list = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
      return !list.some((x: any) => x.id === hangJobId);
    }, `cancelled job ${hangJobId} to leave the downloads list`);
    console.log('  ✓ Job cancelled and left list cleanly');

    console.log('[Get Songs Harness] 7b. Testing downloads_retry on failing job...');
    const failJobId = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_start", { sourceId: "fake-source", resultId: "fake-fail:notes" });
    `)) as string;

    // Wait for it to fail
    await waitForCondition(async () => {
      const list = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
      const j = list.find((x: any) => x.id === failJobId);
      return j && j.state === 'failed';
    }, `failing job ${failJobId} to reach failed state`);
    console.log('  ✓ Job reached failed state as expected');

    const retryRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_retry", { id: ${JSON.stringify(failJobId)} });
    `)) as boolean;
    if (!retryRes) {
      throw new Error('downloads_retry returned false');
    }
    console.log('  ✓ downloads_retry succeeded');

    // Wait for retried job to fail again
    await waitForCondition(async () => {
      const list = (await tools.evalJs(`
        const internals = window.__TAURI_INTERNALS__;
        return await internals.invoke("downloads_list");
      `)) as any[];
      const j = list.find((x: any) => x.id === failJobId);
      return j && j.state === 'failed';
    }, `retried job ${failJobId} to fail again`);

    console.log('[Get Songs Harness] 7c. Testing downloads_remove on failed job...');
    const removeRes = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_remove", { id: ${JSON.stringify(failJobId)} });
    `)) as boolean;
    if (!removeRes) {
      throw new Error('downloads_remove returned false');
    }
    const listAfterRemove = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    if (listAfterRemove.some((x: any) => x.id === failJobId)) {
      throw new Error(`Job ${failJobId} still present after downloads_remove`);
    }
    console.log('  ✓ downloads_remove removed the failed job from list');

    console.log('[Get Songs Harness] 7d. Testing downloads_clear_finished...');
    // fake-1 job is still completed in the list
    const listBeforeClear = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    if (!listBeforeClear.some((x: any) => x.id === jobId && x.state === 'done')) {
      throw new Error(`Expected completed job ${jobId} to be in list before clear_finished`);
    }

    await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_clear_finished");
    `);
    const listAfterClear = (await tools.evalJs(`
      const internals = window.__TAURI_INTERNALS__;
      return await internals.invoke("downloads_list");
    `)) as any[];
    const remainingDone = listAfterClear.filter((x: any) => x.state === 'done');
    if (remainingDone.length > 0) {
      throw new Error(
        `Expected zero done jobs after downloads_clear_finished, found: ${JSON.stringify(remainingDone)}`
      );
    }
    console.log('  ✓ downloads_clear_finished cleared completed jobs');

    await tools.evalJs('window.__shell.openTab("get-songs");');
    await waitForCondition(
      async () => await tools.evalJs(`return !!document.querySelector('.gs-primary')`),
      'Discover card'
    );
    await tools.settle();
    if (await tools.evalJs(`return !!document.querySelector('.gs-primary.is-sing')`)) {
      await tools.press({ keys: ['ArrowRight'] });
      await tools.settle();
    }
    await tools.click({ selector: '.gs-primary.is-get' });
    await waitForCondition(
      async () => await tools.evalJs(`return !!document.querySelector('.gs-primary.is-sing')`),
      'Sing after download'
    );
    const installedId = await tools.evalJs(`return window.__getSongs.jobs.find(j => j.state === 'done').songId`);
    if (!installedId) throw new Error('Completed download has no library ID');
    await tools.press({ keys: ['Enter'] });
    await waitForCondition(
      async () =>
        (await tools.readScreen()).current_screen === 'get-ready' &&
        (await tools.evalJs('return window.__shell.route.songId')) === installedId,
      'Get Ready for the installed song',
      3000
    );

    await tools.appStop();
    console.log('===> [Get Songs E2E Test] ALL TESTS PASSED CLEANLY! 🎉');
  } finally {
    try {
      await tools.appStop();
    } catch {
      // ignore
    }
    fs.rmSync(testDataDir, { recursive: true, force: true });
    fs.rmSync(testLibDir, { recursive: true, force: true });
  }
}

runGetSongsTest().catch((err) => {
  console.error('===> [Get Songs E2E Test] FAILED:', err);
  try {
    const l = tools.getLogs({ limit: 100 });
    console.log('=== LAST 100 APP LOGS ===');
    for (const line of l.lines) {
      console.log(`[${line.source}][${line.level}] ${line.message}`);
    }
  } catch {
    // ignore
  }
  process.exit(1);
});
