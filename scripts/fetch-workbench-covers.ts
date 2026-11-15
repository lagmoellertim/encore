/*
 * Downloads the album cover of every workbench song into apps/desktop/.workbench/covers (git-ignored, no image is
 * committed). The songs are read from apps/desktop/src/workbench/scenarios/songList.ts, so the folder follows the list.
 *
 *   node scripts/fetch-workbench-covers.ts
 *
 * Source: the iTunes Search API (https://performance-partners.apple.com/search-api). Only the song title and the artist
 * name are sent, nothing about the user. Each result's 100 px artwork URL is asked for at 600 px. The API allows about
 * 20 requests a minute, so requests are spaced out. Files are named by song index: s000.jpg, s001.jpg, …
 * The folder also gets covers.json: for each index, the song, the matched iTunes track and the artwork URL.
 *
 * Exits with 1 when a cover could not be found, after writing every cover that was. The workbench falls back to the
 * placeholder PNGs for a missing cover (vite.config.ts).
 */

import * as fs from 'node:fs';
import * as path from 'node:path';
import { fileURLToPath } from 'node:url';
import { SONG_SPECS, type SongSpec } from '../apps/desktop/src/workbench/scenarios/songList.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const OUT_DIR = path.join(here, '..', 'apps', 'desktop', '.workbench', 'covers');
const SEARCH_URL = 'https://itunes.apple.com/search';
const SPACING_MS = 3500;
const ATTEMPTS = 4;
const USER_AGENT = 'encore-workbench-covers/1.0';

interface ItunesTrack {
  trackName?: string;
  artistName?: string;
  collectionName?: string;
  artworkUrl100?: string;
}

interface CoverRecord {
  index: number;
  title: string;
  artist: string;
  file: string | null;
  match: { trackName: string; artistName: string; collectionName: string | null; artworkUrl: string } | null;
  error?: string;
}

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Lower-case, no accents or punctuation, so "Beyoncé" and "Beyonce" compare equal. */
function normalize(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
}

/** The first credited artist: "Queen & David Bowie" gives "queen". */
function leadArtist(artist: string): string {
  return normalize(artist.split(/ & | and | feat\. /)[0]);
}

/** Picks the track whose artist matches the song's lead artist, else the first result. */
function pickTrack(spec: SongSpec, tracks: ItunesTrack[]): { track: ItunesTrack; artistMatched: boolean } | null {
  const withArt = tracks.filter((t) => t.artworkUrl100);
  if (withArt.length === 0) return null;
  const lead = leadArtist(spec.artist);
  const byArtist = withArt.find((t) => normalize(t.artistName ?? '').includes(lead));
  return byArtist ? { track: byArtist, artistMatched: true } : { track: withArt[0], artistMatched: false };
}

async function search(term: string): Promise<ItunesTrack[]> {
  const url = `${SEARCH_URL}?${new URLSearchParams({ term, entity: 'song', limit: '10' })}`;
  let lastError = '';
  for (let attempt = 1; attempt <= ATTEMPTS; attempt++) {
    const res = await fetch(url, { headers: { 'User-Agent': USER_AGENT } });
    if (res.ok) {
      const body = (await res.json()) as { results?: ItunesTrack[] };
      return body.results ?? [];
    }
    lastError = `HTTP ${res.status}`;
    if (res.status !== 403 && res.status !== 429 && res.status < 500) break;
    await sleep(SPACING_MS * attempt * 2);
  }
  throw new Error(`search failed (${lastError})`);
}

async function download(url: string, file: string): Promise<void> {
  const res = await fetch(url, { headers: { 'User-Agent': USER_AGENT } });
  if (!res.ok) throw new Error(`artwork HTTP ${res.status}`);
  const bytes = Buffer.from(await res.arrayBuffer());
  if (bytes.length < 1024) throw new Error(`artwork too small (${bytes.length} bytes)`);
  fs.writeFileSync(file, bytes);
}

async function main(): Promise<void> {
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const records: CoverRecord[] = [];

  for (let index = 0; index < SONG_SPECS.length; index++) {
    const spec = SONG_SPECS[index];
    const record: CoverRecord = { index, title: spec.title, artist: spec.artist, file: null, match: null };
    records.push(record);
    if (index > 0) await sleep(SPACING_MS);
    try {
      const picked = pickTrack(spec, await search(`${spec.title} ${spec.artist}`));
      if (!picked) throw new Error('no result with artwork');
      const { track } = picked;
      const artworkUrl = (track.artworkUrl100 ?? '').replace(/\/\d+x\d+bb\./, '/600x600bb.');
      const file = `s${String(index).padStart(3, '0')}.jpg`;
      await download(artworkUrl, path.join(OUT_DIR, file));
      record.file = file;
      record.match = {
        trackName: track.trackName ?? '',
        artistName: track.artistName ?? '',
        collectionName: track.collectionName ?? null,
        artworkUrl,
      };
      const note = picked.artistMatched ? '' : '  (no artist match, first result used)';
      console.log(`s${String(index).padStart(3, '0')} ${spec.title} - ${spec.artist}: ${track.trackName} - ${track.artistName}${note}`);
    } catch (error) {
      record.error = error instanceof Error ? error.message : String(error);
      console.log(`s${String(index).padStart(3, '0')} ${spec.title} - ${spec.artist}: FAILED, ${record.error}`);
    }
  }

  fs.writeFileSync(path.join(OUT_DIR, 'covers.json'), `${JSON.stringify(records, null, 2)}\n`);
  const failed = records.filter((r) => !r.file);
  console.log(`\n${records.length - failed.length} of ${records.length} covers written to ${path.relative(process.cwd(), OUT_DIR)}`);
  if (failed.length > 0) {
    console.log(`Missing: ${failed.map((r) => `s${String(r.index).padStart(3, '0')}`).join(', ')}`);
    process.exitCode = 1;
  }
}

await main();
