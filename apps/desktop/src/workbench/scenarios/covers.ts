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

/** The cover for song `index`: the base songs' covers in order, cycling past the end. */
export function coverAt(index: number): string {
  return `/__workbench/covers/s${String(index % COVER_COUNT).padStart(3, '0')}.jpg`;
}
