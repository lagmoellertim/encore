import * as fs from 'node:fs';
import * as path from 'node:path';
import { shrinkPng } from './png.ts';
import { ensureTestLibrary } from './test-library.ts';
import * as tools from './tools.ts';

/** The checkout this harness belongs to. Paths such as target/ are relative to it. */
export const repoRoot = path.resolve(import.meta.dirname, '../..');

/** Screenshots taken through the MCP server or CLI are a ticket's evidence, kept per worktree. */
const evidenceDir = path.join(repoRoot, 'target/evidence', path.basename(repoRoot));

/** Generates a library of the given size, for checking grids and scrolling with many songs. */
export function withLibrarySize<T extends { library_dir?: string; library_size?: number }>({ library_size, ...options }: T) {
  if (!library_size) return options;
  const library_dir = path.resolve(`target/test-songs-${library_size}`);
  ensureTestLibrary(library_dir, library_size);
  return { ...options, library_dir };
}

/** Saves a full-size screenshot as evidence, and returns its path with a smaller copy for viewing. */
export async function captureEvidence(args: { name?: string; save_to?: string }) {
  const file = args.name ? `${args.name.replace(/[^\w.-]+/g, '-')}.png` : `screenshot_${Date.now()}.png`;
  const res = await tools.screenshot(args.save_to ?? path.join(evidenceDir, file));
  return { ...res, preview: shrinkPng(fs.readFileSync(res.saved_to), 1600) };
}
