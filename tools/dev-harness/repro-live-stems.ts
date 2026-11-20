// Reproduces: live split on, song being split, playback started -> are split vocals used?
// Run from the run/bd-p3.15 worktree root.
import * as fs from "node:fs";
import * as path from "node:path";
import * as tools from "./tools.ts";

const inv = (cmd: string, args: any = {}) =>
  tools.evalJs(`return await window.__TAURI_INTERNALS__.invoke(${JSON.stringify(cmd)}, ${JSON.stringify(args)});`) as Promise<any>;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Start of the first sung line minus 3 s, in ms, or null when the song has no intro over 10 s. */
function landingMs(txt: string): number | null {
  let bpm = 0;
  let gap = 0;
  const beats: number[] = [];
  for (const raw of txt.split(/\r?\n/)) {
    const line = raw.trim();
    if (line.startsWith("#BPM:")) bpm = parseFloat(line.slice(5).replace(",", "."));
    else if (line.startsWith("#GAP:")) gap = parseFloat(line.slice(5).replace(",", "."));
    else if (/^[:*FRG] /.test(line)) beats.push(parseInt(line.split(/\s+/)[1], 10));
    else if (line === "E") break;
  }
  if (!bpm || beats.length === 0) return null;
  const first = gap + Math.min(...beats) * (15000 / bpm);
  return first > 10000 ? Math.max(first - 3000, 0) : null;
}
const log = (...a: any[]) => console.log(`[${new Date().toISOString().slice(11, 19)}]`, ...a);

const dataDir = path.resolve("target/dev-harness/data-dirs/repro-live");
const libDir = path.resolve("target/dev-harness/lib-dirs/repro-live");
fs.rmSync(dataDir, { recursive: true, force: true });
fs.rmSync(libDir, { recursive: true, force: true });
fs.mkdirSync(path.join(dataDir, "models"), { recursive: true });
fs.symlinkSync(
  path.join(process.env.HOME!, "Library/Application Support/de.lagmoellertim.encore/models/duality-kara2-student"),
  path.join(dataDir, "models/duality-kara2-student"),
);
const src = "/Volumes/SSD/Musik/UltraStarPlay/Michael Jackson - Billie Jean";
const dst = path.join(libDir, "Michael Jackson - Billie Jean");
fs.mkdirSync(dst, { recursive: true });
for (const f of ["Michael Jackson - Billie Jean.txt", "audio.mp3"]) fs.copyFileSync(path.join(src, f), path.join(dst, f));

const MODEL = "duality-kara2-student";
try {
  await tools.appStart({ headless: true, muted: true, data_dir: dataDir, library_dir: libDir, rebuild: !process.env.ENCORE_SKIP_BUILD } as any);
  for (let i = 0; i < 100; i++) {
    if (await tools.evalJs(`return !!window.__TAURI_INTERNALS__`).catch(() => false)) break;
    await sleep(200);
  }
  await inv("settings_update", { patch: { stems_live: true, stems_pause_on_battery: false, stems_mode: "picked_and_new" } });
  log("testing speed");
  await inv("stems_test_speed", { id: MODEL });
  for (;;) {
    const ov = await inv("stems_overview");
    if (!ov.busy) { log("speed", ov.models.find((m: any) => m.id === MODEL)?.speed); break; }
    await sleep(500);
  }
  await inv("stems_use_model", { id: MODEL });
  const songs = await inv("scan_library");
  const song = songs[0];
  log("song", song.id, "mp3=", song.mp3);
  log("hold ->", JSON.stringify(await inv("stems_split_song", { songId: song.id })));
  for (let i = 0; i < 120; i++) {
    const st = await inv("stems_song_state", { songId: song.id });
    const ov = await inv("stems_overview");
    log("state", JSON.stringify(st), "now", JSON.stringify(ov.now));
    if (st.state === "ready") break;
    await sleep(1000);
  }
  log("has guide vocal (Get Ready check):", await inv("song_has_guide_vocal", { audioPath: song.mp3, vocalsPath: null, instrumentalPath: null }));
  // The song's intro landing point (doc-37, revised): playback starts there, where the live split
  // starts too. Same rule as the Rust timeline: first note minus 3 s, when the first note is past 10 s.
  const txtPath = path.join(dst, "Michael Jackson - Billie Jean.txt");
  const landing = landingMs(fs.readFileSync(txtPath, "utf8"));
  if (landing === null) throw new Error("the song has no intro over 10 s; the repro needs one");
  log(`intro landing point ${(landing / 1000).toFixed(3)} s`);
  const sess = await inv("start_media_playback", {
    backingPath: song.mp3, vocalsPath: null, instrumentalPath: null, videoPathOrUrl: null,
    videogapMs: 0, initialVocalVolume: 0.5, startMs: landing, pitchShiftSemitones: 0,
  });
  log("playback session:", JSON.stringify(sess));
  const levels = async () => inv("debug_live_stems_levels", { audioPath: song.mp3 });
  const line = (lv: any) => {
    const pos = lv.playheadFrame == null ? NaN : lv.playheadFrame / lv.sampleRate;
    return `playhead=${pos.toFixed(2)} s playing=${lv.playingMix ? "MIX" : "STEMS"} covered_ahead=${lv.coveredAheadS.toFixed(2)} s split=${(lv.splitFrames / lv.sampleRate).toFixed(2)} of ${(lv.totalFrames / lv.sampleRate).toFixed(2)} s`;
  };
  const start = await levels();
  if (start) log("at playback start:", line(start));
  else log("no live stems registered at playback start (split already finished?)");

  // Log every 5 s for 60 s. A seek to 150 s happens at 20 s; then report when the stems come back.
  let seekAtMs: number | null = null;
  let stemsBackMs: number | null = null;
  const t0 = Date.now();
  for (let t = 5; t <= 60; t += 5) {
    await sleep(5000);
    if (t === 20) {
      await inv("seek_media_playback", { positionMs: 150000 });
      seekAtMs = Date.now();
      log("seek to 150.00 s");
    }
    const lv = await levels();
    if (!lv) { log(`t=${t}s split registry released (split finished or cancelled)`); break; }
    log(`t=${t}s ${line(lv)} finished=${lv.finished}`);
    if (seekAtMs !== null && stemsBackMs === null && !lv.playingMix) {
      stemsBackMs = Date.now();
      log(`stems back ${((stemsBackMs - seekAtMs) / 1000).toFixed(2)} s after the seek`);
    }
  }
  log(`elapsed ${((Date.now() - t0) / 1000).toFixed(1)} s`);
  if (seekAtMs !== null && stemsBackMs === null) log("stems did not come back within the 60 s");
  const logs = tools.getLogs({ limit: 2000 } as any) as any;
  const lines: string[] = (logs.lines ?? []).map((l: any) => String(l.message ?? l));
  for (const line of lines) {
    if (/live stems|live split|stems written|stem separation|playback starts from live/i.test(line)) console.log("  LOG", line.slice(0, 300));
  }
} finally {
  await tools.appStop().catch(() => {});
}
