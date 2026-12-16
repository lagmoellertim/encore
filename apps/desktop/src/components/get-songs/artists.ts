import type { StoreSong } from '../viewTypes.ts';
const genres = (song: StoreSong) => song.genre?.split(',').map((tag) => tag.trim()) ?? [];

const decadeOf = (song: StoreSong) => (song.year ? `${Math.floor(song.year / 10) * 10}s` : '');

const normalize = (text: string) => text.trim().toLowerCase().replace(/\s+/g, ' ');

export function sameArtist(a: string, b: string) {
  return normalize(a) === normalize(b);
}

// Prefer the selected recording's style, then another known song by the
// artist. A decade is a useful fallback when the source has no genre tags.
export function similarFilter(seed: StoreSong, catalog: StoreSong[]) {
  let genre = genres(seed).find(Boolean);
  if (!genre) {
    for (const song of catalog) {
      if (!sameArtist(song.artist, seed.artist)) continue;
      genre = genres(song).find(Boolean);
      if (genre) break;
    }
  }
  if (genre) return { genre, decade: '' };
  const decade = decadeOf(seed);
  return decade ? { genre: '', decade } : undefined;
}

export function similarSongs(seed: StoreSong, catalog: StoreSong[]) {
  const filter = similarFilter(seed, catalog);
  if (!filter) return;
  return {
    reason: filter.genre || filter.decade,
    songs: catalog.filter(
      (song) =>
        !sameArtist(song.artist, seed.artist) &&
        (filter.genre ? genres(song).includes(filter.genre) : decadeOf(song) === filter.decade)
    ),
  };
}
