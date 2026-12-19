type SearchSong = {
  key: string;
  searchRank?: [number, number] | null;
  views?: number | null;
};

/** Reuse the backend match tier and edit distance across pages. Source-only
 * matches have no rank and retain their original order after ranked songs. */
export function mergeSearchPages<T extends SearchSong>(previous: T[], page: T[]): T[] {
  const songs = new Map(previous.map((song) => [song.key, song]));
  for (const song of page) {
    const existing = songs.get(song.key);
    if (!existing) songs.set(song.key, song);
    else if ((song.views ?? 0) > (existing.views ?? 0)) {
      songs.set(song.key, { ...existing, views: song.views });
    }
  }
  return [...songs.values()].sort((a, b) => {
    const left = a.searchRank;
    const right = b.searchRank;
    if (!left || !right) return Number(!!right) - Number(!!left);
    return left[0] - right[0] || left[1] - right[1] || (b.views ?? 0) - (a.views ?? 0);
  });
}
