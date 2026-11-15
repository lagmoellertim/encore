import { SONG_SPECS } from './songList';

/*
 * The workbench's album art: the real cover of each base song, downloaded by scripts/fetch-workbench-covers.ts into
 * apps/desktop/.workbench/covers (git-ignored, no image in git). The dev server serves that folder at
 * /__workbench/covers (vite.config.ts), so a cover is a URL and not an import. Run the script once before the
 * workbench; a cover that was never downloaded shows as a broken image. The workbench is dev only, so the release
 * build never reads these.
 * Songs take the cover at their index, and the list cycles past the base songs, so the same song always gets the same
 * cover.
 */
const COVER_COUNT = SONG_SPECS.length;

/**
 * Each base song's screen color, as the app computes it from the cover (extract_screen_color_from_file in
 * crates/karaoke-store/src/color.rs), run over the downloaded covers on 2026-11-13. Re-run it if the covers change.
 * Most real covers give a muted color; only a few give a vivid one.
 */
const SCREEN_COLORS = [
  '#253035', '#42454e', '#484749', '#514c43', '#4b4e48', '#343f5b', '#362a2d', '#55494f', '#362a2a', '#322d25',
  '#6d3b2d', '#323231', '#583b21', '#362b29', '#2d2e30', '#005a88', '#48463b', '#6d4d26', '#8d3456', '#302d2b',
  '#744841', '#4d4747', '#544b43', '#362b27', '#2e2d30', '#544950', '#363f46', '#312b34', '#564946', '#362a2d',
  '#a3232b', '#714c2a', '#362b26', '#315678', '#685031', '#504641', '#744a2f', '#564a45', '#362b29', '#303233',
];

/** The screen color for song `index`, cycling past the base songs like its cover. */
export function screenColorAt(index: number): string {
  return SCREEN_COLORS[index % SCREEN_COLORS.length];
}

/** The cover for song `index`: the base songs' covers in order, cycling past the end. */
export function coverAt(index: number): string {
  return `/__workbench/covers/s${String(index % COVER_COUNT).padStart(3, '0')}.jpg`;
}
