import type { StoreFilters, StoreSong } from '../viewTypes.ts';

export const clearFilters = { duet: false, missing: false, language: '', genre: '', decade: '' };
export type Filters = typeof clearFilters;

export function sourceFilters({
  decade,
  language,
  genre,
}: Pick<Filters, 'decade' | 'language' | 'genre'>): StoreFilters | undefined {
  if (!decade && !language && !genre) return;
  return {
    decade: decade ? parseInt(decade, 10) : undefined,
    language: language || undefined,
    genre: genre || undefined,
  };
}

const genres = (song: StoreSong) => song.genre?.split(',').map((tag) => tag.trim()) ?? [];

const decadeOf = (song: StoreSong) => (song.year ? `${Math.floor(song.year / 10) * 10}s` : '');

export function matches(song: StoreSong, filters: Filters) {
  return (
    (!filters.duet || song.duet) &&
    (!filters.missing || !song.inLibrary) &&
    (!filters.language || song.languages?.includes(filters.language)) &&
    (!filters.genre || genres(song).includes(filters.genre)) &&
    (!filters.decade || decadeOf(song) === filters.decade)
  );
}

export function filterChoices(songs: StoreSong[]) {
  const choices = (values: string[]) => [...new Set(values.filter(Boolean))].sort();
  return {
    language: choices(songs.flatMap((s) => s.languages ?? [])),
    genre: choices(songs.flatMap(genres)),
    decade: choices(songs.map(decadeOf)).reverse(),
  };
}
