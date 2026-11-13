import type { SongSummary } from '../../ipc/bindings';

/*
 * Mock library songs, typed as the IPC library rows (SongSummary, from ipc/bindings.ts).
 * Titles and artists are invented. Covers are generated SVG placeholders in the style of the Gallery's
 * SONGS (a field with one disc), never album art. Everything here is deterministic: the same call gives
 * the same songs on every load, so pinned frames and captures stay stable.
 */

export interface PlaceholderArt {
  bg: string;
  fg: string;
  cx: number;
  cy: number;
  cs: number;
}

const ARTS: PlaceholderArt[] = [
  { bg: '#2B2D7A', fg: '#FF8A5B', cx: 50, cy: 50, cs: 30 },
  { bg: '#0F5257', fg: '#F2E86D', cx: 38, cy: 48, cs: 22 },
  { bg: '#5B1A3A', fg: '#7FD1FF', cx: 50, cy: 36, cs: 26 },
  { bg: '#1E3D2F', fg: '#FFB3C7', cx: 64, cy: 52, cs: 24 },
  { bg: '#3D1E3A', fg: '#B3FFC7', cx: 50, cy: 64, cs: 20 },
  { bg: '#520F1E', fg: '#E8F26D', cx: 42, cy: 44, cs: 28 },
];

/** A generated SVG cover as a data URI. The media helpers pass data: URIs through untouched. */
export function placeholderCover(art: PlaceholderArt): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">` +
    `<rect width="100" height="100" fill="${art.bg}"/>` +
    `<circle cx="${art.cx}" cy="${art.cy}" r="${art.cs}" fill="${art.fg}"/>` +
    `</svg>`;
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

const COVERS = ARTS.map(placeholderCover);

interface SongSpec {
  title: string;
  artist: string;
  year: number;
  /** m:ss */
  duration: string;
  genre: string;
  video?: boolean;
  duet?: boolean;
  favorite?: boolean;
  golden?: boolean;
}

const SPECS: SongSpec[] = [
  { title: 'Midnight Ferris Wheel', artist: 'Juno Vale', year: 2019, duration: '3:42', genre: 'Pop', video: true },
  { title: 'Paper Crowns', artist: 'The Lanterns', year: 2008, duration: '3:10', genre: 'Indie', video: true },
  { title: 'Neon Harbour', artist: 'Sola & Kit', year: 1986, duration: '4:05', genre: 'Synth Pop' },
  { title: 'Slow Satellites', artist: 'Marlow', year: 1997, duration: '4:22', genre: 'Rock' },
  { title: 'Velvet Sunset Boulevard', artist: 'Nova Pines', year: 2014, duration: '3:58', genre: 'Pop', video: true, favorite: true },
  { title: 'Golden Skies Over Fremont', artist: 'The Porch Lights', year: 2001, duration: '3:33', genre: 'Rock' },
  { title: 'Electric Echo', artist: 'Aura', year: 2022, duration: '3:12', genre: 'Dance', video: true, golden: true },
  { title: 'Silent River', artist: 'Juno Vale', year: 2011, duration: '5:01', genre: 'Soul' },
  { title: 'Solar Flare', artist: 'Marlow', year: 2020, duration: '2:58', genre: 'Pop', video: true },
  { title: 'Dancing in the Parking Lot After Closing Time', artist: 'Harbor & the Hollow Tides', year: 2016, duration: '4:44', genre: 'Pop' },
  { title: 'Hallelujah Radio', artist: 'Ben Oduya', year: 1992, duration: '3:27', genre: 'Gospel' },
  { title: 'Lights Out in Lisbon', artist: 'Sola & Kit', year: 2005, duration: '3:49', genre: 'Pop', duet: true },
  { title: 'Glass Hearts (Acoustic at the Old Mill)', artist: 'Nova Pines', year: 2018, duration: '3:15', genre: 'Folk' },
  { title: 'Summer Ferry', artist: 'The Lanterns', year: 2012, duration: '2:41', genre: 'Indie', video: true },
  { title: 'Red Stairs', artist: 'Lia Okafor', year: 2023, duration: '3:36', genre: 'Pop' },
  { title: 'Tiny Cathedral', artist: 'Marlow', year: 1999, duration: '4:10', genre: 'Rock', video: true },
  { title: 'Dial Tone Romance', artist: 'Aura', year: 1984, duration: '3:20', genre: 'Synth Pop' },
  { title: 'Coffee and Thunder', artist: 'The Porch Lights', year: 2009, duration: '3:55', genre: 'Folk' },
  { title: 'Keep the Porchlight On for Me Tonight', artist: 'Harmony Vaughn & Dell Sparrow', year: 2017, duration: '4:02', genre: 'Country', duet: true },
  { title: 'Parallel Parking', artist: 'Juno Vale', year: 2021, duration: '3:04', genre: 'Pop' },
  { title: 'Honey on the Radiator', artist: 'Nova Pines', year: 2015, duration: '3:31', genre: 'Pop', video: true },
  { title: 'Last Train to Cedar Falls', artist: 'Marlow', year: 1988, duration: '4:50', genre: 'Rock' },
  { title: 'Caramel Sky', artist: 'Lia Okafor', year: 2024, duration: '2:49', genre: 'Pop', video: true, favorite: true },
  { title: 'Sunday Kitchen Radio', artist: 'Ben Oduya', year: 2002, duration: '3:17', genre: 'Soul' },
  { title: 'Neon Lighthouse (Remix Edit)', artist: 'Sola & Kit', year: 2019, duration: '3:38', genre: 'Dance', golden: true },
  { title: 'Hurricane Lullaby', artist: 'Aura', year: 2007, duration: '4:33', genre: 'Rock', video: true },
  { title: 'Lost in the Arcade', artist: 'The Lanterns', year: 1994, duration: '3:02', genre: 'Rock' },
  { title: 'Paper Boats', artist: 'Nova Pines', year: 2010, duration: '3:46', genre: 'Folk' },
  { title: 'Mirror Ball Mornings', artist: 'Juno Vale', year: 2013, duration: '3:59', genre: 'Pop', duet: true },
  { title: 'Gravel Road Saints', artist: 'Dell Sparrow', year: 2004, duration: '4:15', genre: 'Country' },
  { title: 'Thunderclap Sunday', artist: 'The Porch Lights', year: 2020, duration: '3:23', genre: 'Rock', video: true },
  { title: 'Quiet Storm Forecast', artist: 'Lia Okafor', year: 1996, duration: '4:28', genre: 'Soul' },
  { title: 'The Long Way to the Coast Road Diner', artist: 'Marlow & the Second Shift', year: 2016, duration: '5:12', genre: 'Rock' },
  { title: 'Marigold', artist: 'Aura', year: 2025, duration: '3:05', genre: 'Pop', video: true },
  { title: 'Bluebird Express', artist: 'Ben Oduya', year: 1979, duration: '3:40', genre: 'Disco' },
  { title: 'Static Hearts', artist: 'Sola & Kit', year: 2000, duration: '3:28', genre: 'Pop', duet: true },
  { title: 'Pocket Full of Stars', artist: 'Nova Pines', year: 2023, duration: '2:57', genre: 'Pop' },
  { title: 'Orbit Me Slowly', artist: 'Juno Vale', year: 2018, duration: '3:47', genre: 'Synth Pop', golden: true },
  { title: 'Harbourlight', artist: 'The Lanterns', year: 2006, duration: '4:09', genre: 'Indie', video: true },
  { title: 'Give Me the Night, Give Me the Lights, Give Me the Chorus', artist: 'Electric Parade Orchestra Live', year: 2021, duration: '6:02', genre: 'Pop' },
];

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
    cover: COVERS[index % COVERS.length],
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
    screen_color: null,
  };
}

/** The 40 hand-picked songs: duets, with and without video, long titles and artists, favorites, golden notes. */
export const SONGS: SongSummary[] = SPECS.map((spec, i) => toSong(spec, i, 0));

/** The specs with long titles or artists: the Long option of the environment cycles through these. */
const LONG_SPECS = SPECS.filter((s) => s.title.length > 30 || s.artist.length > 26);

/**
 * `n` deterministic songs. Past the base songs, titles repeat with a "(Vol. n)" suffix. `long` cycles through the
 * long titles only; `noCovers` leaves the cover art out.
 */
export function manySongs(n: number, options: { long?: boolean; noCovers?: boolean } = {}): SongSummary[] {
  const specs = options.long ? LONG_SPECS : SPECS;
  return Array.from({ length: n }, (_, i) => {
    const song = toSong(specs[i % specs.length], i, Math.floor(i / specs.length));
    return options.noCovers ? { ...song, cover: null } : song;
  });
}
