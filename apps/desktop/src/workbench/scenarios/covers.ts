/*
 * The workbench's cover art: the real covers in docs/screens/references/library/covers, the set the approved Library
 * reference uses. They are read in place through Vite (no copy in git) so they load in the dev server and in the build.
 * Songs take them by index and the list cycles, so the same song always gets the same cover.
 */
const COVER_FILES = import.meta.glob('../../../../../docs/screens/references/library/covers/*.png', {
  eager: true,
  query: '?url',
  import: 'default',
}) as Record<string, string>;

/** The covers in file-name order (s000.png, s001.png, …). */
export const COVERS: readonly string[] = Object.keys(COVER_FILES)
  .sort()
  .map((file) => COVER_FILES[file]);

/** The cover for song `index`: the covers in order, cycling past the end. */
export function coverAt(index: number): string {
  if (COVERS.length === 0) throw new Error('No workbench covers found in docs/screens/references/library/covers');
  return COVERS[index % COVERS.length];
}
