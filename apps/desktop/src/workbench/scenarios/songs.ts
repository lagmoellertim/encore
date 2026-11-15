import type { SongSummary } from '../../ipc/bindings';
import { coverAt, screenColorAt } from './covers';
import { SONG_SPECS as SPECS, type SongSpec } from './songList';

/*
 * Mock library songs, typed as the IPC library rows (SongSummary, from ipc/bindings.ts).
 * Titles and artists are real songs, listed in songList.ts. Covers are real album art, downloaded by
 * scripts/fetch-workbench-covers.ts into apps/desktop/.workbench/covers (see covers.ts), each song taking the cover
 * at its index. Everything here is deterministic: the same call gives the same songs on every load, so pinned frames
 * and captures stay stable.
 */

function durationMs(text: string): number {
  const [minutes, seconds] = text.split(':').map(Number);
  return (minutes * 60 + seconds) * 1000;
}

function slug(text: string): string {
  return text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '');
}

function toSong(spec: SongSpec, index: number, cycle: number): SongSummary {
  const title = cycle > 0 ? `${spec.title} (Vol. ${cycle + 1})` : spec.title;
  const path = `/mock/Karaoke/${slug(title)}-${index}`;
  const hasVideo = !!spec.video;
  return {
    id: `song-${index}`,
    path,
    title,
    artist: spec.artist,
    bpm: 90 + ((index * 13) % 80),
    duration_ms: durationMs(spec.duration),
    cover: coverAt(index),
    video: hasVideo ? `${path}/video.mp4` : null,
    mp3: `${path}/song.mp3`,
    vocals: null,
    preview_mp3: null,
    preview_start_ms: null,
    genre: spec.genre,
    year: spec.year,
    language: 'English',
    edition: null,
    has_video: hasVideo,
    note_count: 180 + ((index * 37) % 420),
    has_golden_notes: !!spec.golden,
    is_duet: !!spec.duet,
    p1_name: spec.duet ? 'Ana' : null,
    p2_name: spec.duet ? 'Ben' : null,
    is_favorite: !!spec.favorite,
    broken_reason: null,
    screen_color: screenColorAt(index),
  };
}

/** The 40 base songs: duets, with and without video, long titles and artists, favorites, golden notes. */
export const SONGS: SongSummary[] = SPECS.map((spec, i) => toSong(spec, i, 0));

/** The specs with long titles or artists: the Long option of the environment cycles through these. */
const LONG_SPECS = SPECS.filter((s) => s.title.length > 30 || s.artist.length > 26);

/**
 * `n` deterministic songs. Past the base songs, titles repeat with a "(Vol. n)" suffix. `long` cycles through the
 * long titles only.
 */
export function manySongs(n: number, options: { long?: boolean } = {}): SongSummary[] {
  const specs = options.long ? LONG_SPECS : SPECS;
  return Array.from({ length: n }, (_, i) => toSong(specs[i % specs.length], i, Math.floor(i / specs.length)));
}
