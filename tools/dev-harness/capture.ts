#!/usr/bin/env node
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { repoRoot, withLibrarySize } from './commands.ts';
import { measureProblems } from './measure.ts';
import { shrinkPng, stackPngs } from './png.ts';
import * as tools from './tools.ts';

/**
 * Walks a screen through its states with no model involved, so checking how it looks takes a few
 * images instead of many manual steps:
 *
 *   just capture <screen> [--visible]
 *
 * Saves to target/evidence/<checkout>/capture-<screen>/, with report.md listing what to look at.
 * A shot with a reference is stacked under it in one image. The window stays hidden, so it never
 * disturbs anyone. A hidden window doesn't run transitions, so motion is switched off and each shot
 * shows the final state. --visible is only for a person who wants to watch.
 * After each shot it also measures what a script can judge exactly, such as things past the window
 * edge or empty icons, and lists those first in the report.
 * Add a screen by adding its steps to `screens`.
 */

interface Step {
  name: string;
  /** Runs before the screenshot. */
  act?: () => Promise<unknown>;
  /** Image in the screen's reference folder, without .png. */
  reference?: string;
}

interface Screen {
  library_size?: number;
  /** Folder with reference images (in screens/) to stack over the shots. None is set since the After Hours prototypes were deleted. */
  references?: string;
  /** Elements that have to cover the whole window. */
  mustFillWindow?: string[];
  steps: Step[];
  customStart?: () => Promise<tools.AppStartOptions> | tools.AppStartOptions;
  onBeforeSteps?: () => Promise<void>;
}

/**
 * The file picker sheet (doc-39) over Settings: makes a Songs folder (with song folders in it) and a Downloads
 * folder (a .zip, a .txt) in the temp folder, points the callers' last pick at them through settings, opens the
 * Settings section and clicks the row that opens the sheet.
 */
async function openSettingsPicker(section: number, caller: 'library' | 'plugin', row: string): Promise<void> {
  const root = path.join(os.tmpdir(), 'encore-capture-picker');
  const songs = path.join(root, 'Songs');
  const downloads = path.join(root, 'Downloads');
  for (const name of ['Queen - Bohemian Rhapsody', 'ABBA - Dancing Queen', 'Adele - Hello']) {
    fs.mkdirSync(path.join(songs, name), { recursive: true });
    fs.writeFileSync(path.join(songs, name, 'song.txt'), '#TITLE:x\n');
  }
  fs.mkdirSync(path.join(songs, 'Duets'), { recursive: true });
  fs.mkdirSync(downloads, { recursive: true });
  fs.writeFileSync(path.join(downloads, 'party-lights.zip'), 'zip');
  fs.writeFileSync(path.join(downloads, 'notes.txt'), 'notes');
  fs.mkdirSync(path.join(downloads, 'Old installers'), { recursive: true });
  const last = caller === 'library' ? songs : downloads;
  await tools.evalJs(`
    const keys = ['video_default', 'reduce_motion', 'confirm_button', 'ui_sfx_volume', 'line_ratings', 'music_volume',
      'voice_volume', 'guide_vocal_volume', 'lane_mode', 'window_mode', 'stems_model', 'stems_mode',
      'stems_live', 'stems_pause_on_battery', 'stems_run_on', 'stems_speed'];
    const patch = Object.fromEntries(keys.map((k) => [k, null]));
    patch.picker_last = { ${caller}: ${JSON.stringify(last)} };
    await window.__TAURI_INTERNALS__.invoke('settings_update', { patch });
  `);
  // Leave Settings first: opening it while it is open keeps the page it was on.
  await tools.evalJs("window.__shell.openTab('main-menu')");
  await tools.settle(400);
  await tools.evalJs(`window.__shell.openTab('settings', { section: ${section} })`);
  await tools.settle(600);
  await tools.evalJs(`
    const label = ${JSON.stringify(row)};
    const hit = [...document.querySelectorAll('button, [role="button"], [role="menuitem"], li, div')]
      .filter((e) => e.textContent?.trim().startsWith(label))
      .sort((a, b) => a.textContent.length - b.textContent.length)[0];
    hit?.click();
  `);
  await tools.settle(800);
}

const SETTLE_MS = 1000;
const TITLE_BAR = 32;

const press =
  (...keys: string[]) =>
  async () => {
    for (const key of keys) await tools.press({ keys: [key], delay_ms: 80 });
  };
const size = (width: number, height: number) => () => tools.resizeWindow(width, height + TITLE_BAR);

/** Types a query into the Library search field (keyboard search), then waits for the sources' first page. */
async function typeSearch(text: string, waitMs = 1200): Promise<void> {
  await tools.evalJs(`
    const inp = document.querySelector('input.encl-query-input');
    if (inp) {
      inp.focus();
      const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
      setter.call(inp, ${JSON.stringify(text)});
      inp.dispatchEvent(new Event('input', { bubbles: true }));
    }
  `);
  await tools.settle(waitMs);
}

const screens: Record<string, Screen> = {
  library: {
    library_size: 200,
    mustFillWindow: ['.enc-stage-frame'],
    steps: [
      {
        name: 'relevance-focus-first',
        act: async () => {
          await size(1920, 1080)();
          // The app can start on the main menu: open the Library from wherever it is.
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(600);
        },
      },
      { name: 'focus-moved', act: press('ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowDown') },
      { name: 'title-sort', act: press('s') },
      { name: 'newest-first', act: press('s', 's') },
      {
        name: 'top-line-focus',
        act: async () => {
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await tools.press({ keys: ['s'], delay_ms: 120 });
          await new Promise((r) => setTimeout(r, 300));
          await tools.press({ keys: ['ArrowUp'], delay_ms: 80 });
        },
      },
      {
        name: 'size-1280x720',
        act: async () => {
          await press('ArrowDown')();
          await size(1280, 720)();
        },
      },
      { name: 'size-1728x1117', act: size(1728, 1117) },
      { name: 'size-2560x1080', act: size(2560, 1080) },
      {
        name: 'scrolled-down',
        act: async () => {
          await size(1920, 1080)();
          await press('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown')();
        },
      },
      { name: 'mouse-hover', act: () => tools.moveMouse({ x: 500, y: 400 }) },
      { name: 'pad-input', act: () => tools.pressPad({ button: 'right' }) },
      {
        name: 'random-song',
        act: async () => {
          await size(1920, 1080)();
          await tools.press({ keys: ['r'], delay_ms: 100 });
        },
      },
      {
        name: 'switch-shelf',
        act: async () => {
          await tools.press({ keys: ['e'], delay_ms: 100 });
        },
      },
      {
        name: 'favorite-toggle',
        act: async () => {
          await tools.press({ keys: ['f'], delay_ms: 100 });
        },
      },
      {
        name: 'get-ready-return',
        act: async () => {
          await tools.press({ keys: ['Enter'], delay_ms: 300 });
          await new Promise((r) => setTimeout(r, 500));
          await tools.press({ keys: ['Escape'], delay_ms: 300 });
        },
      },
      // Search is built in: the card shows only the focused result, and picking one opens Get Ready.
      {
        name: 'search-open-no-focus',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          // Back to All songs (the earlier steps left another shelf selected), so the grid's song is a real one
          for (let i = 0; i < 5; i++) await tools.press({ keys: ['q'], delay_ms: 80 });
          await tools.settle(300);
          await tools.press({ keys: ['/'], delay_ms: 120 });
          await tools.settle(400);
        },
      },
      {
        name: 'search-typed-results-no-focus',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('input.encl-query-input');
            if (inp) {
              const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              setter.call(inp, 'a');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await tools.settle(800);
        },
      },
      {
        name: 'search-result-focused',
        act: async () => {
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(800);
        },
      },
      {
        name: 'search-result-moved',
        act: async () => {
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(800);
        },
      },
      {
        name: 'search-back-to-field',
        act: async () => {
          await tools.press({ keys: ['ArrowUp', 'ArrowUp'], delay_ms: 80 });
          await tools.settle(600);
        },
      },
      {
        name: 'search-pick-opens-get-ready',
        act: async () => {
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(300);
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.waitFor(
            'get-ready after search pick',
            async () => (await tools.readScreen(false)).current_screen === 'get-ready',
            5000
          );
          await tools.settle(500);
        },
      },
      {
        name: 'search-back-from-get-ready',
        act: async () => {
          await tools.press({ keys: ['Escape'], delay_ms: 80 });
          await tools.waitFor(
            'library after get ready',
            async () => (await tools.readScreen(false)).current_screen === 'library',
            5000
          );
          await tools.settle(600);
        },
      },
      {
        name: 'search-closed-grid-song',
        act: async () => {
          await tools.press({ keys: ['Escape'], delay_ms: 80 });
          await tools.settle(800);
        },
      },
      // Search finds songs on your sources too (doc-33 part 9): two sections, paging, and the one-line states.
      {
        name: 'search-both-sections',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.press({ keys: ['/'], delay_ms: 120 });
          await tools.settle(300);
          // A query few of your songs match, so the sources section shows in frame too
          await typeSearch('queen');
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(600);
        },
      },
      {
        // While the first page of the sources is coming, only the two placeholder rows show ("slow" makes the fake
        // source take 2 s to answer).
        name: 'search-first-page-coming',
        act: () => typeSearch('slow', 500),
      },
      {
        // A title only the fake source has: "None of your … songs match" above one source row, its StoreCard.
        name: 'search-sources-only',
        act: async () => {
          await typeSearch('wonderwall');
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(600);
        },
      },
      {
        // Down through a long list: the next page loads by itself, two placeholder rows while it comes.
        name: 'search-long-paging',
        act: async () => {
          // "o" matches a few of your songs and more source songs than one page holds.
          await typeSearch('o');
          for (let i = 0; i < 40; i++) await tools.press({ keys: ['ArrowDown'], delay_ms: 40 });
          await tools.settle(150);
        },
      },
      {
        name: 'search-long-paged',
        act: async () => {
          await tools.settle(1500);
        },
      },
      {
        // The wheel scrolls to the end without moving focus (it stays in the field), and loads the next page.
        name: 'search-wheel-end',
        act: async () => {
          await typeSearch('', 300);
          await typeSearch('o');
          for (let i = 0; i < 12; i++) await tools.wheel({ selector: '.encl-results', delta_y: 600 });
          await tools.settle(1200);
        },
      },
      {
        name: 'search-nothing-found',
        act: async () => {
          await tools.press({ keys: ['ArrowUp'], delay_ms: 40 });
          await typeSearch('zqxjv');
          await tools.settle(300);
        },
      },
      {
        name: 'search-nothing-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle(300);
        },
      },
      {
        // Enter on a source row gets it and focus stays; the row shows the step and its percentage.
        name: 'search-source-getting',
        act: async () => {
          await size(1920, 1080)();
          await typeSearch('wonderwall');
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.settle(300);
          await tools.press({ keys: ['Enter'], delay_ms: 40 });
          await tools.settle(80);
        },
      },
      {
        // Esc: the song is in All songs, as a pending tile while it comes in (the fake source is quick).
        name: 'search-got-song-in-all-songs',
        act: async () => {
          await tools.press({ keys: ['Escape'], delay_ms: 40 });
          await tools.settle(300);
        },
      },
      // Songs on their way (doc-33 part 9): a pending tile first in New, the chip, and Downloads with a failed song.
      {
        name: 'pending-tile-in-new',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.evalJs(
            "[...document.querySelectorAll('.encl-top .enc-track button')].find((b) => b.textContent.trim() === 'New')?.click()"
          );
          await tools.settle(500);
          // fake-hang stays on its way (until the 60 s watchdog), so the pending tile holds still for the shot.
          await tools.evalJs(
            "window.__TAURI_INTERNALS__.invoke('downloads_start', { sourceId: 'fake-source', resultId: 'fake-hang' })"
          );
          await tools
            .waitFor(
              'pending tile',
              async () => (await tools.evalJs("return !!document.querySelector('[data-arriving]')")) === true,
              8000,
              200
            )
            .catch(() => {});
          await tools.settle(800);
        },
      },
      { name: 'pending-tile-1280x720', act: size(1280, 720) },
      {
        name: 'downloads-failed-and-chip',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(
            "window.__TAURI_INTERNALS__.invoke('downloads_start', { sourceId: 'fake-source', resultId: 'fake-fail:notes' })"
          );
          await tools
            .waitFor(
              'failed chip',
              async () => (await tools.evalJs("return !!document.querySelector('.enck-chip-failed')")) === true,
              8000,
              200
            )
            .catch(() => {});
          await tools.evalJs("document.querySelector('.enck-chip')?.click()");
          await tools.settle(800);
        },
      },
      { name: 'downloads-1280x720', act: size(1280, 720) },
      {
        // The failed tile has focus: one ivory ring, the card offers Retry and the hints show Retry and Remove.
        name: 'downloads-failed-focused',
        act: async () => {
          await size(1920, 1080)();
          await tools.press({ keys: ['ArrowRight'], delay_ms: 120 });
          await tools.settle(600);
        },
      },
      {
        // F on the failed song removes it; focus stays at its place.
        name: 'downloads-remove-failed',
        act: async () => {
          await tools.press({ keys: ['f'], delay_ms: 120 });
          await tools.settle(1200);
        },
      },
      {
        // Enter cancels the last song on its way: Downloads empties and the Library goes back to All songs.
        name: 'downloads-cancel-empties',
        act: async () => {
          await tools.press({ keys: ['Enter'], delay_ms: 120 });
          await tools.settle(1500);
        },
      },
      {
        // A song comes in (3 s) while its tile, first in New, has focus: the card offers Cancel.
        name: 'pending-focused-card',
        act: async () => {
          await tools.evalJs(
            "[...document.querySelectorAll('.encl-top .enc-track button')].find((b) => b.textContent.trim() === 'New')?.click()"
          );
          await tools.settle(500);
          await tools.evalJs(
            "window.__TAURI_INTERNALS__.invoke('downloads_start', { sourceId: 'fake-source', resultId: 'fake-long-download' })"
          );
          await tools
            .waitFor(
              'pending tile',
              async () => (await tools.evalJs("return !!document.querySelector('[data-arriving]')")) === true,
              5000,
              100
            )
            .catch(() => {});
          // Focus followed the song it was on to index 1; Left goes to the pending tile in front.
          await tools.press({ keys: ['ArrowLeft'], delay_ms: 80 });
          await tools.settle(300);
        },
      },
      {
        name: 'arrived-keeps-focus',
        act: async () => {
          await tools
            .waitFor(
              'song in',
              async () => (await tools.evalJs("return !document.querySelector('[data-arriving]')")) === true,
              10000,
              200
            )
            .catch(() => {});
          await tools.settle(1500);
        },
      },
      {
        // Q from All songs opens search (the bar's first stop).
        name: 'q-from-all-songs-opens-search',
        act: async () => {
          // New is third (All songs, Favorites, New): two presses reach All songs.
          for (let i = 0; i < 2; i++) await tools.press({ keys: ['q'], delay_ms: 120 });
          await tools.settle(300);
          await tools.press({ keys: ['q'], delay_ms: 120 });
          await tools.settle(600);
        },
      },
      {
        // Reduce motion: nothing turns; a waiting song (the fourth in the queue) shows a "Waiting" pill.
        name: 'reduce-motion-waiting-pill',
        act: async () => {
          await tools
            .evalJs(
              `
            const keys = ['video_default', 'confirm_button', 'ui_sfx_volume', 'line_ratings', 'music_volume',
              'voice_volume', 'guide_vocal_volume', 'lane_mode', 'window_mode', 'stems_model', 'stems_mode',
              'stems_live', 'stems_pause_on_battery', 'stems_run_on', 'stems_speed'];
            const patch = Object.fromEntries(keys.map((k) => [k, null]));
            patch.reduce_motion = true;
            await window.__TAURI_INTERNALS__.invoke('settings_update', { patch });
            location.reload();
          `
            )
            .catch(() => {});
          await sleep(3000);
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(500);
          await tools.evalJs(
            "[...document.querySelectorAll('.encl-top .enc-track button')].find((b) => b.textContent.trim() === 'New')?.click()"
          );
          await tools.settle(500);
          await tools.evalJs(`
            // Three run at once (downloads.rs), so the fourth waits.
            for (const id of ['fake-hang', 'fake-hang-2', 'fake-hang-3', 'fake-hang-4']) {
              await window.__TAURI_INTERNALS__.invoke('downloads_start', { sourceId: 'fake-source', resultId: id });
            }
          `);
          await tools.settle(1500);
        },
      },
    ],
    customStart: () => {
      // search-source-getting gets Wonderwall from the fake source; a song from an earlier capture would make it
      // one of your songs, so it starts gone.
      const dir = path.join(repoRoot, 'target/test-songs-200');
      if (fs.existsSync(dir)) {
        for (const name of fs.readdirSync(dir)) {
          if (name.startsWith('Oasis - Wonderwall')) fs.rmSync(path.join(dir, name), { recursive: true, force: true });
        }
      }
      return Promise.resolve({ fake_sources: true });
    },
  },
  search: {
    library_size: 200,
    mustFillWindow: ['.enc-stage-frame'],
    steps: [
      {
        name: 'pad-layout-empty',
        act: async () => {
          await size(1920, 1080)();
          await tools.pressPad({ button: 'y' });
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'pad-layout-results',
        act: async () => {
          await tools.pressPad({ button: 'south' }); // press 'A' on on-screen keyboard
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'digits-layer',
        act: async () => {
          await tools.pressPad({ button: 'lt' }); // switch to digits layer
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'kbm-layout-results',
        act: async () => {
          await tools.press({ keys: ['e'], delay_ms: 80 }); // real key switches to kbm layout
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'no-results',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'zzzz');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'typo-query',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'abbba');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'broken-row',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'broken');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
          // Move into results and select the broken song to trigger the toast
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 100));
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 400));
        },
      },
      {
        name: 'return-from-get-ready',
        act: async () => {
          await tools.evalJs(`
            const inp = document.querySelector('#search-input');
            if (inp) {
              inp.focus();
              const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              nativeInputValueSetter.call(inp, 'abbba');
              inp.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await new Promise((r) => setTimeout(r, 500));
          // Enter results and select the first song
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await new Promise((r) => setTimeout(r, 100));
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.waitFor(
            'get-ready screen',
            async () => (await tools.readScreen(false)).current_screen === 'get-ready',
            5000
          );
          await new Promise((r) => setTimeout(r, 400));
          // Press Back on Get Ready to return to search
          await tools.press({ keys: ['Escape'], delay_ms: 80 });
          await tools.waitFor(
            'search overlay returned',
            async () => (await tools.readScreen(false)).current_overlay === 'search',
            5000
          );
          await new Promise((r) => setTimeout(r, 500));
        },
      },
      {
        name: 'recently-played',
        act: async () => {
          await tools.evalJs(`
            return (async () => {
              if (window.__simulateSongPlayed && window.__shell?.songs?.[0]) {
                await window.__simulateSongPlayed(window.__shell.songs[0]);
                if (window.__shell.songs[1]) {
                  await window.__simulateSongPlayed(window.__shell.songs[1]);
                }
              }
              const inp = document.querySelector('#search-input');
              if (inp) {
                inp.focus();
                const nativeInputValueSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                nativeInputValueSetter.call(inp, '');
                inp.dispatchEvent(new Event('input', { bubbles: true }));
              }
            })();
          `);
          await new Promise((r) => setTimeout(r, 800));
        },
      },
    ],
  },
  'get-songs': {
    library_size: 40,
    mustFillWindow: ['.enc-stage-frame'],
    customStart: () =>
      Promise.resolve({
        fake_sources: true,
      }),
    onBeforeSteps: async () => {
      await tools.evalJs("window.__shell.openTab('get-songs')");
      await tools.settle(500);
      await tools.waitFor(
        'get-songs ready',
        async () => {
          const s = (await tools.readScreen(false)).current_screen;
          return s === 'get-songs';
        },
        15000,
        300
      );
    },
    steps: [
      {
        name: 'discover-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('get-songs')");
          await tools.settle();
          await tools.waitFor(
            'discover shelves',
            async () => {
              const text = (await tools.readScreen(true)).visible_text;
              return text?.includes('New songs');
            },
            15000,
            300
          );
          await tools.settle();
        },
      },
      {
        name: 'discover-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'see-all-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            const seeAll = document.querySelector('.gs-seeall');
            if (seeAll) seeAll.click();
          `);
          await tools.settle(500);
        },
      },
      {
        name: 'see-all-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'search-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            // Return to discover from see-all
            const discoverBtn = document.querySelector('.gs-category button');
            if (discoverBtn) discoverBtn.click();
            // Open search
            const searchBtn = document.querySelector('button[aria-label="Search online"]');
            if (searchBtn) searchBtn.click();
          `);
          await tools.settle(500);
          await tools.press({ keys: ['a'], delay_ms: 80 });
          await tools.settle(500);
        },
      },
      {
        name: 'search-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'versions-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            // In search, query for queen to get Bohemian Rhapsody (2 versions)
            const input = document.querySelector('.encl-query-input');
            if (input) {
              const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
              setter.call(input, 'queen');
              input.dispatchEvent(new Event('input', { bubbles: true }));
            }
          `);
          await tools.settle(600);
          await tools.evalJs(`
            const results = Array.from(document.querySelectorAll('.encl-result'));
            const boh = results.find(r => r.textContent?.includes('Bohemian'));
            if (boh) boh.click();
          `);
          await tools.settle(300);
          await tools.evalJs(`
            const vBtn = document.querySelector('button[aria-label*="versions"]') || Array.from(document.querySelectorAll('button')).find(b => b.textContent?.includes('versions'));
            if (vBtn) vBtn.click();
          `);
          await tools.settle(500);
        },
      },
      {
        name: 'versions-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'downloads-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          // Close versions overlay
          await tools.press({ keys: ['Escape'] });
          await tools.settle(300);
          await tools.evalJs(`
            // Close search if open
            const closeSearch = document.querySelector('.encl-close');
            if (closeSearch) closeSearch.click();
          `);
          await tools.settle(300);
          await tools.evalJs(`
            window.__getSongs?.setJobs([
              {
                id: 'job-1',
                resultId: 'fake-queen-1',
                song: {
                  key: 'fake:queen:1',
                  sourceId: 'fake',
                  resultId: 'fake-queen-1',
                  title: 'Bohemian Rhapsody',
                  artist: 'Queen',
                  year: 1975,
                  cover: '',
                  color: 'purple',
                  duet: false,
                  preview: '',
                },
                state: 'running',
                step: 'Downloading audio',
                fraction: 0.65,
                warnings: [],
              },
              {
                id: 'job-2',
                resultId: 'fake-sweet-1',
                song: {
                  key: 'fake:sweet:1',
                  sourceId: 'fake',
                  resultId: 'fake-sweet-1',
                  title: "Sweet Child O' Mine",
                  artist: "Guns N' Roses",
                  year: 1987,
                  cover: '',
                  color: 'orange',
                  duet: false,
                  preview: '',
                },
                state: 'waiting',
                step: 'Waiting in queue',
                fraction: 0,
                warnings: [],
              },
              {
                id: 'job-3',
                resultId: 'fake-waterloo-1',
                song: {
                  key: 'fake:waterloo:1',
                  sourceId: 'fake',
                  resultId: 'fake-waterloo-1',
                  title: 'Waterloo',
                  artist: 'ABBA',
                  year: 1974,
                  cover: '',
                  color: 'blue',
                  duet: false,
                  preview: '',
                },
                state: 'done',
                step: 'Complete',
                fraction: 1,
                warnings: [],
                songId: 'song-waterloo-1',
              },
            ]);
          `);
          await tools.settle(300);
          await tools.evalJs(`
            // Switch to downloads tab
            const dlTab = Array.from(document.querySelectorAll('.enc-tab')).find(t => t.textContent?.includes('Downloads'));
            if (dlTab) dlTab.click();
          `);
          await tools.settle(500);
        },
      },
      {
        name: 'downloads-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'discover-right-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.evalJs("window.__shell.openTab('get-songs')");
          await tools.settle();
          await tools.waitFor(
            'discover shelves',
            async () => {
              const text = (await tools.readScreen(true)).visible_text;
              return text?.includes('New songs');
            },
            15000,
            300
          );
          // Right along the first shelf: the focus must move and the row scroll with it
          await tools.press({
            keys: [
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
              'ArrowRight',
            ],
            delay_ms: 80,
          });
          await tools.settle(500);
        },
      },
      {
        name: 'discover-cancel-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.evalJs("window.__shell.openTab('get-songs')");
          await tools.settle();
          await tools.waitFor(
            'discover shelves',
            async () => {
              const text = (await tools.readScreen(true)).visible_text;
              return text?.includes('New songs');
            },
            15000,
            300
          );
          // The focused song (the first of the first shelf) is getting: its card's button reads Cancel
          await tools.evalJs(`
            const gs = window.__getSongs;
            const song = gs?.shelves?.[0]?.songs?.[0];
            if (song) gs.setJobs([{ id: 'job-cancel-1', resultId: song.versions?.[0]?.resultId ?? song.key, song, state: 'running', step: 'Audio', fraction: 0.4, warnings: [] }]);
          `);
          await tools.settle(500);
        },
      },
      {
        name: 'search-long-end-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.evalJs("window.__shell.openTab('get-songs')");
          await tools.settle();
          await tools.evalJs(`
            const searchBtn = document.querySelector('button[aria-label="Search online"]');
            if (searchBtn) searchBtn.click();
          `);
          await tools.settle(300);
          await tools.press({ keys: ['a'], delay_ms: 80 });
          await tools.settle(500);
          // Down past the visible rows, to the last result; the list scrolls and more results load near the end
          await tools.press({ keys: Array.from({ length: 25 }, () => 'ArrowDown'), delay_ms: 40 });
          await tools.settle(800);
        },
      },
      {
        name: 'downloads-long-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs("window.__shell.openTab('library')");
          await tools.settle(300);
          await tools.evalJs("window.__shell.openTab('get-songs')");
          await tools.settle();
          await tools.waitFor(
            'discover shelves',
            async () => {
              const text = (await tools.readScreen(true)).visible_text;
              return text?.includes('New songs');
            },
            15000,
            300
          );
          await tools.evalJs(`
            const gs = window.__getSongs;
            const songs = (gs?.shelves?.[0]?.songs ?? []).slice(0, 9);
            gs?.setJobs(songs.map((song, i) => ({
              id: 'job-long-' + i,
              resultId: song.versions?.[0]?.resultId ?? song.key,
              song,
              state: i === 0 ? 'running' : i === 1 ? 'failed' : i < 5 ? 'waiting' : 'done',
              step: i === 0 ? 'Audio' : i === 1 ? 'Audio' : 'Waiting',
              fraction: i === 0 ? 0.3 : undefined,
              message: i === 1 ? 'No audio found for this song' : undefined,
              warnings: [],
              songId: i > 4 ? song.key : undefined,
            })));
          `);
          await tools.settle(300);
          await tools.press({ keys: ['e'], delay_ms: 80 });
          await tools.settle(300);
          // Down to the last job; the list scrolls to keep it in view
          await tools.press({ keys: Array.from({ length: 8 }, () => 'ArrowDown'), delay_ms: 60 });
          await tools.settle(500);
        },
      },
      {
        name: 'empty-state-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            // Switch back to discover tab
            const discTab = Array.from(document.querySelectorAll('.enc-tab')).find(t => t.textContent?.includes('Discover'));
            if (discTab) discTab.click();
            // Clear sources to show empty state
            window.__getSongs?.setSources([]);
          `);
          await tools.settle(500);
        },
      },
      {
        name: 'empty-state-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
    ],
  },
  settings: {
    library_size: 1,
    mustFillWindow: ['.enc-stage-frame'],
    steps: [
      {
        name: 'mics-first-row-1920x1080',
        act: async () => {
          await tools.evalJs('window.__shell.openTab("settings")');
          await size(1920, 1080)();
          await tools.settle();
        },
      },
      {
        name: 'mics-0-mics',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([]);
            window.__setMicLevels({});
          `);
          await tools.settle();
        },
      },
      {
        name: 'mics-2-mics',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.35 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'mics-8-mics',
        act: async () => {
          await tools.evalJs(`
            const colors = ['cyan', 'pink', 'yellow', 'purple', 'orange', 'green', 'blue', 'red'];
            window.__setConfiguredMics(colors.map((c, i) => ({
              number: i + 1,
              device_id: 'scarlett:1',
              device_name: 'Scarlett 18i20',
              channel: i + 1,
              color: c,
              gain: 1,
              connected: true,
              status: 'connected',
              latency_ms: 20,
              calibrated: i % 2 === 0,
            })));
            window.__setMicLevels({ 1: 0.7, 2: 0.4, 3: 0.5, 4: 0.2 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'mics-missing-mic',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: false, status: 'missing', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.6 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'mic-page',
        act: async () => {
          await tools.evalJs(`
            window.__settingsOpenMicPage(2);
          `);
          await tools.settle();
        },
      },
      {
        // The color grid open on the mic page, the cursor moved up a row.
        name: 'mic-color-grid',
        act: async () => {
          await tools.press({ keys: ['ArrowDown', 'Enter', 'ArrowUp'], delay_ms: 100 });
          await tools.settle();
        },
      },
      {
        // B puts the mic's old color back and closes the grid.
        name: 'mic-color-after-b',
        act: async () => {
          await tools.press({ keys: ['Escape'] });
          await tools.settle();
        },
      },
      {
        name: 'chooser-32-inputs',
        act: async () => {
          await tools.evalJs(`
            window.__mockAudioDevices = [
              { id: 'xusb', name: 'X-USB Mixer', display_name: 'X-USB Mixer', default: true, max_channels: 32 },
              { id: 'scarlett', name: 'Scarlett 4i4', display_name: 'Scarlett 4i4', default: false, max_channels: 4 },
            ];
            window.__settingsOpenChooser(null);
          `);
          await tools.settle();
        },
      },
      {
        name: 'chooser-find-by-singing',
        act: async () => {
          await tools.evalJs(`
            const btn = document.querySelector('button.enck-button.is-secondary');
            if (btn) btn.click();
          `);
          await tools.settle();
        },
      },
      {
        name: 'calibrate-prepare',
        act: async () => {
          await tools.press({ keys: ['Escape'] });
          await tools.evalJs(`
            window.__mockAudioDevices = null;
            if (window.__settingsCloseChooser) window.__settingsCloseChooser();
            window.__settingsOpenMicPage(null);
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.4 });
            window.__settingsOpenCalibrate();
          `);
          await tools.settle();
        },
      },
      {
        name: 'calibrate-measuring',
        act: async () => {
          await tools.evalJs(`
            if (window.__setCalibrateState) {
              window.__setCalibrateState({
                step: 'measuring',
                clickCount: 4,
                isPulsing: true,
                heardClicks: {
                  'usb:1': [true, true, true, true],
                  'usb:2': [false, true, false, false],
                },
              });
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'calibrate-results',
        act: async () => {
          await tools.evalJs(`
            if (window.__setCalibrateState) {
              window.__setCalibrateState({
                step: 'results',
                clickCount: 8,
                isPulsing: false,
                heardClicks: {
                  'usb:1': [true, true, true, true, true, true, true, true],
                  'usb:2': [false, true, false, false, true, false, false, true],
                },
                results: {
                  'usb:1': {
                    device_id: 'usb:1',
                    median_ms: 42,
                    clicks_heard: 8,
                    spread_ms: 2.1,
                    good: true,
                    reason: null,
                  },
                  'usb:2': {
                    device_id: 'usb:2',
                    median_ms: null,
                    clicks_heard: 3,
                    spread_ms: null,
                    good: false,
                    reason: "Didn't hear the clicks clearly. Move the mic closer to the speaker.",
                  },
                },
                focusedButton: 'save',
              });
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'mics-cleanup-and-audio',
        act: async () => {
          await tools.press({ keys: ['Escape'] });
          await tools.evalJs(`
            window.__mockAudioDevices = null;
            if (window.__settingsCloseChooser) window.__settingsCloseChooser();
            if (window.__settingsCloseCalibrate) window.__settingsCloseCalibrate();
            window.__settingsOpenMicPage(null);
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
          `);
          await tools.press({ keys: ['Escape'] });
          await tools.press({ keys: ['PageDown'] });
          await tools.settle();
        },
      },
      {
        name: 'audio-section-rows',
        act: async () => {
          await tools.settle();
        },
      },
      {
        name: 'audio-adjusting',
        act: async () => {
          await tools.pressPad({ button: 'south' });
          await tools.settle();
        },
      },
      {
        name: 'audio-after-b',
        act: async () => {
          await tools.pressPad({ button: 'left' });
          await tools.settle();
          await tools.pressPad({ button: 'b' });
          await tools.settle();
        },
      },
      {
        name: 'audio-volume-changed',
        act: async () => {
          await tools.press({ keys: ['Enter'] });
          await tools.settle();
          await tools.press({ keys: ['ArrowLeft', 'ArrowLeft', 'Enter'] });
          await tools.settle();
        },
      },
      {
        name: 'audio-singers-adjusting',
        act: async () => {
          await tools.press({ keys: ['ArrowDown', 'Enter'] });
          await tools.settle();
        },
      },
      {
        name: 'audio-singers-after-b',
        act: async () => {
          await tools.pressPad({ button: 'b' });
          await tools.settle();
        },
      },
      {
        name: 'vocal-splitting-page',
        act: async () => {
          await tools.evalJs(`
            if (window.__settingsOpenVocalSplitting) {
              window.__settingsOpenVocalSplitting(true);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'vocal-splitting-choose-model',
        act: async () => {
          await tools.evalJs(`
            const rows = [...document.querySelectorAll('.vsp .enck-row')];
            const mRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Model');
            if (mRow) mRow.click();
          `);
          await tools.settle();
        },
      },
      {
        name: 'vocal-splitting-performance',
        act: async () => {
          await tools.press({ keys: ['Escape'] });
          await tools.settle();
          await tools.evalJs(`
            const rows = [...document.querySelectorAll('.vsp .enck-row')];
            const pRow = rows.find((r) => r.querySelector('.enck-row-title')?.textContent.trim() === 'Performance');
            if (pRow) pRow.click();
          `);
          await tools.settle();
        },
      },
      {
        name: 'vocal-splitting-return-to-audio',
        act: async () => {
          await tools.press({ keys: ['Escape'] });
          await tools.settle();
          await tools.press({ keys: ['Escape'] });
          await tools.settle();
        },
      },
      {
        name: 'gameplay-section',
        act: async () => {
          await tools.press({ keys: ['PageDown'] });
          await tools.settle();
        },
      },
      {
        name: 'display-section',
        act: async () => {
          await tools.press({ keys: ['PageDown'] });
          await tools.settle();
        },
      },
      {
        name: 'library-folders',
        act: async () => {
          await tools.press({ keys: ['PageDown'] });
          await tools.evalJs(`
            if (window.__setLibraryFolders) {
              window.__setLibraryFolders([
                { path: '~/Music/Encore', song_count: 86, is_default: true },
                { path: '~/Music/Karaoke', song_count: 312, is_default: false },
                { path: '/Volumes/Party Drive/Karaoke Backup/UltraStar Songs', song_count: 1840, is_default: false },
                { path: '~/Downloads/New songs', song_count: 14, is_default: false },
              ]);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'library-folder-focused-remove-button',
        act: async () => {
          await tools.press({ keys: ['ArrowDown'] });
          await tools.settle();
        },
      },
      {
        name: 'library-scanning',
        act: async () => {
          await tools.evalJs(`
            if (window.__setScanning) {
              window.__setScanning(true, 1240);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'library-no-folders',
        act: async () => {
          await tools.evalJs(`
            if (window.__setScanning) {
              window.__setScanning(false, 0);
            }
            if (window.__setLibraryFolders) {
              window.__setLibraryFolders([]);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'plugins-row-readiness',
        act: async () => {
          await tools.evalJs(`
            if (window.__setPlugins) {
              window.__setPlugins([
                {
                  id: 'usdb',
                  name: 'USDB',
                  version: '1.0.0',
                  description: 'The UltraStar community song database',
                  state: 'running',
                  readiness: { ready: false, message: 'Getting the song list', progress: 0.4 },
                  options: []
                },
                {
                  id: 'stems',
                  name: 'Stem Splitter',
                  version: '0.3.1',
                  description: 'Splits a song into voice and music',
                  state: 'running',
                  readiness: { ready: false, message: 'Wrong username or password', action: 'options' },
                  options: []
                },
                {
                  id: 'party-lights',
                  name: 'Party Lights',
                  version: '1.2.0',
                  description: 'Lights that follow the song',
                  state: 'running',
                  readiness: { ready: false, message: "The lights didn't answer", action: 'retry' },
                  options: []
                }
              ]);
            }
            if (window.__settingsOpenPlugin) {
              window.__settingsOpenPlugin(null);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'plugin-page-readiness-progress',
        act: async () => {
          await tools.evalJs(`
            if (window.__settingsOpenPlugin) {
              window.__settingsOpenPlugin('usdb');
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'plugin-page-readiness-options',
        act: async () => {
          await tools.evalJs(`
            if (window.__settingsOpenPlugin) {
              window.__settingsOpenPlugin('stems');
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'plugin-page-readiness-retry',
        act: async () => {
          await tools.evalJs(`
            if (window.__settingsOpenPlugin) {
              window.__settingsOpenPlugin('party-lights');
            }
          `);
          await tools.settle();
        },
      },
      {
        name: 'about-section',
        act: async () => {
          await tools.evalJs(`
            if (window.__settingsOpenPlugin) {
              window.__settingsOpenPlugin(null);
            }
            if (window.__setLibraryFolders) {
              window.__setLibraryFolders([
                { path: '~/Music/Encore', song_count: 86, is_default: true },
                { path: '~/Music/Karaoke', song_count: 312, is_default: false },
              ]);
            }
          `);
          await tools.press({ keys: ['PageDown'] });
          await tools.settle();
        },
      },
      {
        name: 'focus-in-sections',
        act: async () => {
          await tools.press({ keys: ['ArrowUp'] });
          await tools.settle();
        },
      },
      {
        name: 'help-panel-section-description',
        act: async () => {
          await tools.press({ keys: ['ArrowUp'] });
          await tools.settle();
        },
      },
      {
        name: 'size-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'size-1728x1117',
        act: async () => {
          await size(1728, 1117)();
          await tools.settle();
        },
      },
      {
        name: 'size-2560x1080',
        act: async () => {
          await size(2560, 1080)();
          await tools.settle();
        },
      },
      {
        name: 'pad-hints',
        act: async () => {
          await size(1920, 1080)();
          await tools.pressPad({ button: 'down' });
          await tools.settle();
        },
      },
      {
        name: 'mouse-hover-no-ring',
        act: async () => {
          await tools.moveMouse({ x: 600, y: 300 });
          await tools.settle();
        },
      },
      {
        name: 'picker-add-folder-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await openSettingsPicker(4, 'library', 'Add folder');
          // One key press: the focus ring shows only after the keyboard or pad was used.
          await tools.press({ keys: ['ArrowDown'] });
          await tools.settle(300);
        },
      },
      {
        name: 'picker-add-folder-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        // X (F on the keyboard) adds the open folder, the sheet closes and the folder is the last row.
        name: 'picker-added-folder',
        act: async () => {
          await size(1920, 1080)();
          await tools.press({ keys: ['f'] });
          await tools.settle(800);
        },
      },
      {
        // Add folder again starts in the folder the last pick was in (the one above Songs); opening Songs and
        // choosing it again is a folder already in the list: a toast, nothing added.
        name: 'picker-reopen-then-duplicate',
        act: async () => {
          await tools.press({ keys: ['Enter'] });
          await tools.settle(800);
          await tools.press({ keys: ['ArrowDown'] });
          await tools.press({ keys: ['Enter'] });
          await tools.settle(600);
          await tools.press({ keys: ['f'] });
          await tools.settle(600);
        },
      },
      {
        name: 'picker-install-plugin-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await openSettingsPicker(5, 'plugin', 'Install plugin');
          await tools.press({ keys: ['ArrowDown'] });
          await tools.settle(300);
        },
      },
      {
        name: 'picker-install-plugin-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        // Esc goes up a folder, and closes the sheet at the top (doc-39 decision 5), with nothing installed and
        // focus back on the row that opened it.
        name: 'picker-esc-closes',
        act: async () => {
          for (let i = 0; i < 20; i++) {
            if (!(await tools.evalJs("return !!document.querySelector('.fp-sheet')"))) break;
            await tools.press({ keys: ['Escape'] });
            await tools.settle(250);
          }
          await tools.settle(400);
        },
      },
    ],
  },
  gallery: {
    library_size: 10,
    steps: [
      {
        name: 'gallery-components',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`
            if (window.__setShowGallery) {
              window.__setShowGallery(true);
            }
          `);
        },
      },
      {
        name: 'gallery-mouse',
        act: async () => {
          await tools.moveMouse({ x: 400, y: 400 });
        },
      },
      {
        name: 'gallery-icons',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-icon="gear"]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-searchfield',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-searchfield]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-songrow',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-songrow]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-keyboard',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-keyboard]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-keyboard-nav',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('.enck-osk');
            if (el) el.focus();
          `);
          await tools.press({
            keys: ['ArrowRight', 'ArrowRight', 'ArrowDown', 'ArrowDown', 'ArrowDown'],
            delay_ms: 100,
          });
        },
      },
      {
        name: 'gallery-keyboard-layer-switch',
        act: async () => {
          await tools.press({ keys: ['['], delay_ms: 100 });
        },
      },
      {
        name: 'gallery-settings-rows',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-settingrows]');
            if (el) el.scrollIntoView({ block: 'start' });
          `);
        },
      },
      {
        name: 'gallery-settings-miccolorpicker',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-miccolorpicker]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-settings-inputgrid',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-inputgrid]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
      {
        name: 'gallery-settings-confirmdialog',
        act: async () => {
          await tools.evalJs(`
            const el = document.querySelector('[data-gallery-confirmdialog]');
            if (el) el.scrollIntoView({ block: 'center' });
          `);
        },
      },
    ],
  },
  sing: {
    customStart: () => {
      const fixtureAudio = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');
      if (!fs.existsSync(fixtureAudio)) {
        throw new Error(`Fixture audio not found at ${fixtureAudio}`);
      }

      const testDataDir = path.resolve('target/dev-harness/data-dirs/capture-sing');
      fs.rmSync(testDataDir, { recursive: true, force: true });
      fs.mkdirSync(testDataDir, { recursive: true });

      const testSongsDir = path.resolve('target/dev-harness/test-sing-songs');
      fs.rmSync(testSongsDir, { recursive: true, force: true });
      fs.mkdirSync(testSongsDir, { recursive: true });

      const songDir = path.join(testSongsDir, '000 - Sing Capture Song');
      fs.mkdirSync(songDir, { recursive: true });

      const dummyCover = Buffer.from(
        'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
        'base64'
      );
      fs.writeFileSync(path.join(songDir, 'cover.png'), dummyCover);

      const origWav = fs.readFileSync(fixtureAudio);
      const header = Buffer.from(origWav.subarray(0, 44));
      const pcm = origWav.subarray(44);
      const repeats = 8;
      const longPcm = Buffer.concat(Array(repeats).fill(pcm));
      header.writeUInt32LE(36 + longPcm.length, 4);
      header.writeUInt32LE(longPcm.length, 40);
      const longWav = Buffer.concat([header, longPcm]);
      const songAudioPath = path.join(songDir, 'audio.wav');
      fs.writeFileSync(songAudioPath, longWav);

      const chartContent = `#TITLE:000 Sing Capture Song
#ARTIST:Encore Stars
#MP3:audio.wav
#COVER:cover.png
#BPM:120.00
#GAP:500
#GENRE:Test
#YEAR:2026
#LANGUAGE:English
: 92 4 21 NoteA 
: 96 4 23 NoteB 
- 100
* 200 4 12 GoldA 
: 204 4 14 NoteC 
- 208
E
`;
      fs.writeFileSync(path.join(songDir, '000 - Sing Capture Song.txt'), chartContent);

      return {
        data_dir: testDataDir,
        library_dir: testSongsDir,
        fake_mics: [songAudioPath],
        rebuild: false,
      };
    },
    onBeforeSteps: async () => {
      const devices = await tools.audioDevices();
      const fakeDev = devices.find((d: any) => d.id.startsWith('fake:') || d.name.includes('Fake mic'));
      if (fakeDev) {
        await tools.evalJs(`
          const internals = window.__TAURI_INTERNALS__;
          await internals.invoke('mic_add', { deviceId: '${fakeDev.id}', channel: 1, color: 'cyan' });
        `);
      }

      await tools.waitFor('capture song in library', async () => {
        const state = await tools.appState();
        return state.library_song_count > 0;
      });

      await tools.pressPad({ button: 'south', delay_ms: 100 });
      await tools.waitFor(
        'get-ready screen',
        async () => (await tools.readScreen(false)).current_screen === 'get-ready'
      );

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
            trackNumber: (i < 4 ? 1 : 2),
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
      await sleep(500);
    },
    steps: [
      { name: 'sing-intro-prompt', act: size(1920, 1080) },
      {
        name: 'sing-gameplay-1920x1080',
        act: async () => {
          await tools.evalJs('window.__TAURI_INTERNALS__.invoke("sing_session_seek", { positionMs: 12400 })');
          await tools.settle(300);
        },
      },
      {
        name: 'sing-paused',
        act: async () => {
          await tools.press({ keys: ['p'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-pause-adjust-key',
        act: async () => {
          // Down to Key (row index 2), Enter starts adjusting, Right x2 sets key to +2
          await tools.press({ keys: ['ArrowDown', 'ArrowDown'], delay_ms: 80 });
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.press({ keys: ['ArrowRight', 'ArrowRight'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-pause-key-adjusted',
        act: async () => {
          // Enter finishes adjustment
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-pause-adjust-singers',
        act: async () => {
          await tools.press({ keys: ['ArrowDown'], delay_ms: 80 });
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.press({ keys: ['ArrowRight'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-pause-singers-adjusted',
        act: async () => {
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await tools.press({ keys: ['ArrowUp'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-confirm-restart',
        act: async () => {
          // Up to 'Restart song' (row index 1) and confirm
          await tools.press({ keys: ['ArrowUp'], delay_ms: 80 });
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-autopause-mic',
        act: async () => {
          // Cancel confirmation back to pause menu, then trigger mic disconnect
          await tools.press({ keys: ['Escape'], delay_ms: 80 });
          await tools.evalJs('window.__singSimulateMicAutoPause?.(2, false)');
          await sleep(500);
        },
      },
      {
        name: 'sing-resumed',
        act: async () => {
          await tools.press({ keys: ['Enter'], delay_ms: 80 });
          await sleep(500);
        },
      },
      {
        name: 'sing-break-prompt',
        act: async () => {
          await tools.evalJs('window.__TAURI_INTERNALS__.invoke("sing_session_seek", { positionMs: 17000 })');
          await tools.settle(300);
        },
      },
      {
        name: 'sing-seek-backward',
        act: async () => {
          await tools.evalJs('window.__TAURI_INTERNALS__.invoke("sing_session_seek", { positionMs: 12000 })');
          await tools.settle(300);
        },
      },
      {
        name: 'sing-overview-seek-75pct',
        act: async () => {
          await tools.evalJs(`
            const ov = document.querySelector('[aria-label="Song progress overview"]');
            if (ov) {
              const rect = ov.getBoundingClientRect();
              const evt = new MouseEvent('click', {
                clientX: rect.left + rect.width * 0.75,
                clientY: rect.top + rect.height * 0.5,
                bubbles: true,
              });
              ov.dispatchEvent(evt);
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-1mic-part',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const singers = [{
                player: { id: 'p1', name: 'Ana', color: 'cyan' },
                mic: { id: 'mic-1', number: 1, name: 'Mic 1', color: 'cyan', channel: 1, deviceId: '', deviceName: '' },
                trackNumber: 1,
              }];
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-2mic-part',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink'];
              const names = ['Ana', 'Ben'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: i + 1,
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-4mic-part',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink', 'yellow', 'purple'];
              const names = ['Ana', 'Ben', 'Chris', 'Dana'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: (i < 2 ? 1 : 2),
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-8mic-part',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink', 'yellow', 'purple', 'orange', 'green', 'blue', 'red'];
              const names = ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus', 'Hana'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: (i < 4 ? 1 : 2),
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-1mic-mic',
        act: async () => {
          await tools.evalJs(`
            await window.__TAURI_INTERNALS__.invoke('settings_update', {
              patch: { lane_mode: 'mic' }
            });
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const singers = [{
                player: { id: 'p1', name: 'Ana', color: 'cyan' },
                mic: { id: 'mic-1', number: 1, name: 'Mic 1', color: 'cyan', channel: 1, deviceId: '', deviceName: '' },
                trackNumber: 1,
              }];
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-2mic-mic',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink'];
              const names = ['Ana', 'Ben'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: i + 1,
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-4mic-mic',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink', 'yellow', 'purple'];
              const names = ['Ana', 'Ben', 'Chris', 'Dana'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: (i < 2 ? 1 : 2),
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'sing-8mic-mic',
        act: async () => {
          await tools.evalJs(`
            const curRoute = window.__shell.route;
            if (curRoute.setup) {
              const setup = curRoute.setup;
              const colors = ['cyan', 'pink', 'yellow', 'purple', 'orange', 'green', 'blue', 'red'];
              const names = ['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus', 'Hana'];
              const singers = names.map((name, i) => ({
                player: { id: 'p' + (i + 1), name, color: colors[i] },
                mic: { id: 'mic-' + (i + 1), number: i + 1, name: 'Mic ' + (i + 1), color: colors[i], channel: 1, deviceId: '', deviceName: '' },
                trackNumber: (i < 4 ? 1 : 2),
              }));
              window.__shell.exitSinging();
              window.__shell.openGetReady(setup.songId, setup.summary, setup.song);
              window.__shell.startSinging({ ...setup, singers });
            }
          `);
          await tools.settle(300);
        },
      },
      {
        name: 'size-1280x720',
        act: async () => {
          await tools.evalJs(`
            await window.__TAURI_INTERNALS__.invoke('settings_update', {
              patch: { lane_mode: 'part' }
            });
          `);
          await size(1280, 720)();
        },
      },
      {
        name: 'size-1728x1117',
        act: async () => {
          await size(1728, 1117)();
        },
      },
      {
        name: 'size-2560x1080',
        act: async () => {
          await size(2560, 1080)();
        },
      },
    ],
  },
  'get-ready': {
    library_size: 60,
    mustFillWindow: ['.enc-stage-frame'],
    steps: [
      {
        name: 'duet-2-mics-1920x1080',
        act: async () => {
          await size(1920, 1080)();
          await tools.evalJs(`window.__shell.openTab('library')`);
          await tools.settle();
          await tools.evalJs(`
            const duet = (window.__shell.songs || []).find(s => s.is_duet) || window.__shell.songs?.[0];
            if (duet) {
              window.__shell.openGetReady(duet.id, duet);
            }
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.35 });
          `);
          await tools.waitFor('get-ready mounted', async () => tools.evalJs('return !!window.__getReady'));
          await tools.evalJs(`window.__getReady?.setFocus?.('slot-1');`);
          await tools.settle();
        },
      },
      {
        name: 'duet-focus-part-2-after-right',
        act: async () => {
          await tools.press({ keys: ['ArrowRight'] });
          await tools.settle();
        },
      },
      {
        name: 'picker',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.openPicker(1, false);
          `);
          await tools.settle();
        },
      },
      {
        name: 'name-sheet-pad',
        act: async () => {
          await tools.pressPad({ button: 'right' });
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.openPicker(1, false);
          `);
          await tools.settle();
          await tools.evalJs(`
            const btn = document.querySelector('.enck-names-item.is-type');
            if (btn) btn.click();
          `);
          await tools.settle();
        },
      },
      {
        name: 'add-mic-list-one-lit',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
              { number: 3, device_id: 'scarlett:1', device_name: 'Scarlett 2i2', channel: 1, color: 'yellow', gain: 1, connected: true, status: 'connected', latency_ms: 30, calibrated: true },
              { number: 4, device_id: 'wireless:1', device_name: 'Wireless Mic', channel: 1, color: 'purple', gain: 1, connected: true, status: 'connected', latency_ms: 35, calibrated: true },
            ]);
            window.__getReady?.openAddList(0);
          `);
          await tools.settle();
          await tools.evalJs(`
            window.__setVoicedMics?.([3]);
            window.__setMicLevels?.({ 1: 0.65, 3: 0.85 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'add-mic-list-three-lit',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
              { number: 3, device_id: 'scarlett:1', device_name: 'Scarlett 2i2', channel: 1, color: 'yellow', gain: 1, connected: true, status: 'connected', latency_ms: 30, calibrated: true },
              { number: 4, device_id: 'wireless:1', device_name: 'Wireless Mic', channel: 1, color: 'purple', gain: 1, connected: true, status: 'connected', latency_ms: 35, calibrated: true },
              { number: 5, device_id: 'stage:1', device_name: 'Stage Mic', channel: 1, color: 'orange', gain: 1, connected: true, status: 'connected', latency_ms: 40, calibrated: true },
            ]);
            window.__getReady?.openAddList(0);
          `);
          await tools.settle();
          await tools.evalJs(`
            window.__setVoicedMics?.([3, 4, 5]);
            window.__setMicLevels?.({ 3: 0.85, 4: 0.72, 5: 0.60 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'picker-after-add',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.addMic(4, 0);
          `);
          await tools.settle();
        },
      },
      {
        name: 'lifted-slot-part-a',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.placeSlot?.();
            const duet = (window.__shell.songs || []).find(s => s.is_duet) || window.__shell.songs?.[0];
            if (duet) {
              window.__shell.openGetReady(duet.id, duet);
            }
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.35 });
          `);
          await tools.settle();
          await tools.evalJs(`
            window.__getReady?.pickUpSlot?.(1);
          `);
          await tools.settle();
        },
      },
      {
        name: 'lifted-slot-part-b',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.placeSlot?.();
            window.__getReady?.pickUpSlot?.(2);
          `);
          await tools.settle();
        },
      },
      {
        name: 'slot-mid-drag',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.placeSlot?.();
            window.__getReady?.pickUpSlot?.(1);
            const slot = document.querySelector('[data-singer-slot="1"]');
            if (slot) slot.classList.add('is-dragging');
            document.body.classList.add('dragging');
          `);
          await tools.settle();
        },
      },
      {
        name: 'after-remove',
        act: async () => {
          await tools.evalJs(`
            document.body.classList.remove('dragging');
            window.__getReady?.placeSlot?.();
            window.__getReady?.removeSlot?.(2);
          `);
          await tools.settle();
        },
      },
      {
        name: 'sound-card-preview-and-guide',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.placeSlot?.();
            window.__getReady?.setHasVocalTrack?.(true);
            window.__getReady?.setPreviewPlaying?.(true);
            window.__getReady?.setFocus?.('guide');
          `);
          await tools.settle();
        },
      },
      {
        name: 'sound-card-key-adjusting',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setFocus?.('key');
          `);
          await tools.settle();
          await tools.press({ keys: ['Enter'] });
          await tools.settle();
        },
      },
      {
        name: 'sound-card-guide-adjusting',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setHasVocalTrack?.(true);
            window.__getReady?.setFocus?.('guide');
          `);
          await tools.settle();
          await tools.press({ keys: ['Enter'] });
          await tools.settle();
        },
      },
      {
        name: 'vocal-split-waiting',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setHasVocalTrack?.(false);
            window.__getReady?.setVocalSplit?.({ state: 'waiting', readyInS: 180 });
            window.__getReady?.setFocus?.('vocals');
          `);
          await tools.settle();
        },
      },
      {
        name: 'vocal-split-not-queued',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setHasVocalTrack?.(false);
            window.__getReady?.setVocalSplit?.({ state: 'not-queued' });
            window.__getReady?.setFocus?.('vocals');
          `);
          await tools.settle();
        },
      },
      {
        name: 'vocal-split-ready',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setVocalSplit?.(null);
            window.__getReady?.setHasVocalTrack?.(true);
            window.__getReady?.setFocus?.('vocals');
          `);
          await tools.settle();
        },
      },
      {
        name: 'sound-card-singers-adjusting',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.closeOverlays();
            window.__getReady?.setFocus?.('singers');
          `);
          await tools.settle();
          await tools.press({ keys: ['Enter'] });
          await tools.settle();
        },
      },
      {
        name: 'solo-1920x1080',
        act: async () => {
          await tools.evalJs(`
            window.__getReady?.setVocalSplit?.(null);
            window.__getReady?.setHasVocalTrack?.(null);
            window.__getReady?.setPreviewPlaying?.(null);
            window.__getReady?.closeOverlays();
            const solo = (window.__shell.songs || []).find(s => !s.is_duet) || window.__shell.songs?.[0];
            if (solo) {
              window.__shell.openGetReady(solo.id, solo);
            }
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.35 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'three-parts-1920x1080',
        act: async () => {
          await tools.evalJs(`
            const trio = (window.__shell.songs || []).find(s => s.title === 'Trio Harmony' || s.title?.includes('Three Part')) || window.__shell.songs?.[0];
            if (trio) {
              window.__shell.openGetReady(trio.id, trio);
            }
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
              { number: 3, device_id: 'usb:3', device_name: 'USB Audio Device (3)', channel: 1, color: 'yellow', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65, 2: 0.35, 3: 0.5 });
            if (window.__getReady) {
              window.__getReady.setParts([
                { part_index: 0, name_from_file: 'Alpha', voice_label: 'Higher voice' },
                { part_index: 1, name_from_file: 'Beta', voice_label: null },
                { part_index: 2, name_from_file: 'Gamma', voice_label: 'Lower voice' },
              ]);
              window.__getReady.updateSlots([
                { mic_number: 1, part_index: 0, singer: 'Ana', difficulty: 'normal' },
                { mic_number: 2, part_index: 1, singer: 'Ben', difficulty: 'normal' },
                { mic_number: 3, part_index: 2, singer: 'Cleo', difficulty: 'normal' },
              ]);
            }
          `);
          await tools.settle();
        },
      },
      {
        name: '0-mics',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([]);
            window.__setMicLevels({});
          `);
          await tools.settle();
        },
      },
      {
        name: '8-mics',
        act: async () => {
          await tools.evalJs(`
            const colors = ['cyan', 'pink', 'yellow', 'purple', 'orange', 'green', 'blue', 'red'];
            window.__setConfiguredMics(colors.map((c, i) => ({
              number: i + 1,
              device_id: 'scarlett:1',
              device_name: 'Scarlett 18i20',
              channel: i + 1,
              color: c,
              gain: 1,
              connected: true,
              status: 'connected',
              latency_ms: 20,
              calibrated: true,
            })));
            window.__setMicLevels({ 1: 0.7, 2: 0.4, 3: 0.5, 4: 0.2 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'missing-mic',
        act: async () => {
          await tools.evalJs(`
            window.__setConfiguredMics([
              { number: 1, device_id: 'usb:1', device_name: 'USB Audio Device', channel: 1, color: 'cyan', gain: 1, connected: true, status: 'connected', latency_ms: 45, calibrated: true },
              { number: 2, device_id: 'usb:2', device_name: 'USB Audio Device (2)', channel: 1, color: 'pink', gain: 1, connected: false, status: 'missing', latency_ms: 45, calibrated: false },
            ]);
            window.__setMicLevels({ 1: 0.65 });
          `);
          await tools.settle();
        },
      },
      {
        name: 'size-1280x720',
        act: async () => {
          await size(1280, 720)();
          await tools.settle();
        },
      },
      {
        name: 'size-1728x1117',
        act: async () => {
          await size(1728, 1117)();
          await tools.settle();
        },
      },
      {
        name: 'size-2560x1080',
        act: async () => {
          await size(2560, 1080)();
          await tools.settle();
        },
      },
    ],
  },
};

/** Shows the final state of every transition, which a hidden window would otherwise never reach. */
const NO_MOTION = `
  if (!document.getElementById('capture-no-motion')) {
    const style = document.createElement('style');
    style.id = 'capture-no-motion';
    style.textContent = '*, *::before, *::after { transition: none !important; animation-duration: 0s !important; animation-delay: 0s !important; }';
    document.head.append(style);
  }
`;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const name = args.find((a) => !a.startsWith('--'));
  const screen = name ? screens[name] : undefined;
  if (!screen) {
    console.error(
      `Usage: just capture <screen> [--visible] [--size <count>]\nScreens: ${Object.keys(screens).join(', ')}`
    );
    process.exit(2);
  }
  const sizeIdx = args.indexOf('--size');
  if (sizeIdx !== -1 && args[sizeIdx + 1]) {
    const customSize = parseInt(args[sizeIdx + 1], 10);
    if (!isNaN(customSize) && customSize > 0) {
      screen.library_size = customSize;
    }
  }
  process.chdir(repoRoot);

  const started = Date.now();
  const outDir = path.join(repoRoot, 'target/evidence', path.basename(repoRoot), `capture-${name}`);
  fs.rmSync(outDir, { recursive: true, force: true });
  fs.mkdirSync(outDir, { recursive: true });
  const rows: string[] = [];
  const notes: string[] = [];
  const measured = new Map<string, string[]>();

  const shot = async (step: Step, index: number) => {
    await tools.evalJs(NO_MOTION);
    await sleep(SETTLE_MS);
    const file = path.join(outDir, `${String(index).padStart(2, '0')}-${step.name}.png`);
    const { saved_to } = await tools.screenshot(`${file}.full`);
    const full = fs.readFileSync(saved_to);
    fs.rmSync(saved_to);
    const reference =
      step.reference && screen.references ? path.join(screen.references, 'screens', `${step.reference}.png`) : null;
    const hasReference = reference !== null && fs.existsSync(reference);
    fs.writeFileSync(file, hasReference ? stackPngs(fs.readFileSync(reference), full, 1280) : shrinkPng(full, 1600));
    const { viewport, current_overlay } = await tools.readScreen(false);
    const overlay = current_overlay ? `, overlay ${current_overlay}` : '';
    const found = await measureProblems(screen.mustFillWindow);
    for (const problem of found) measured.set(problem, [...(measured.get(problem) ?? []), path.basename(file)]);
    rows.push(
      `- \`${path.basename(file)}\`: ${step.name}, ${viewport.width}x${viewport.height}${overlay}${hasReference ? ', reference on top, the app below' : ''}`
    );
  };

  try {
    let startOptions: tools.AppStartOptions = {
      ...withLibrarySize({ library_size: screen.library_size }),
      headless: !args.includes('--visible'),
      muted: true,
    };
    if (screen.customStart) {
      const custom = await screen.customStart();
      startOptions = { ...startOptions, ...custom, headless: !args.includes('--visible'), muted: true };
    }
    await tools.appStart(startOptions);

    if (screen.onBeforeSteps) {
      await screen.onBeforeSteps();
    } else {
      await shot({ name: 'first-launch' }, 0);
      const songs = await tools.waitFor(
        'library scan',
        async () => {
          const found = await tools.library(undefined, 1);
          return found.length > 0 ? found : false;
        },
        60000,
        500
      );
      await sleep(SETTLE_MS);
      const { visible_text } = await tools.readScreen(true);
      if (!songs || !visible_text?.includes(songs[0].title)) {
        notes.push(
          'The screen showed no songs after the scan finished, until it was reloaded. A real user would see this.'
        );
        await tools.evalJs('location.reload()');
        await sleep(3000);
      }
    }

    let index = 1;
    for (const step of screen.steps) {
      await step.act?.();
      await shot(step, index++);
    }

    const errors = tools.getLogs({ level: 'error', source: 'webview' }).lines;
    if (errors.length > 0) notes.push(`${errors.length} webview errors, first: ${errors[0].message.slice(0, 200)}`);
  } finally {
    await tools.appStop();
  }

  const problems = [
    ...notes,
    ...[...measured].map(
      ([problem, files]) =>
        `${problem} (in ${files.length === 1 ? files[0] : `${files.length} shots, first ${files[0]}`})`
    ),
  ];
  const report = [
    `# Capture of ${name}`,
    '',
    '## Measured problems',
    'These were measured, so they are facts. An empty list only means none of these checks failed.',
    ...(problems.length ? problems.map((p) => `- ${p}`) : ['- None']),
    '',
    '## Images',
    ...rows,
    '',
  ].join('\n');
  fs.writeFileSync(path.join(outDir, 'report.md'), report);
  console.log(report);
  console.log(`Folder: ${outDir}`);
  console.log(`Took ${Math.round((Date.now() - started) / 1000)}s`);
  process.exit(0);
}

main().catch((err) => {
  console.error(`Capture failed: ${err?.message ?? err}`);
  process.exit(1);
});
