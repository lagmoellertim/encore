import type { StoreShelfData, StoreSong } from '../viewTypes.ts';
const decadeOf = (song: StoreSong) => (song.year ? `${Math.floor(song.year / 10) * 10}s` : '');

export const byViews = (a: StoreSong, b: StoreSong) => (b.views ?? -1) - (a.views ?? -1);

// New arrivals and Top rated can contribute songs far below the next
// popularity page. Only show the range we've actually paged through.
export function rankedDecade(songs: StoreSong[], popular?: StoreShelfData, extra?: StoreShelfData) {
  if (extra?.songs.length) {
    const merged = new Map(songs.map((song) => [song.key, song]));
    for (const song of extra.songs) merged.set(song.key, song);
    songs = [...merged.values()].sort(byViews);
  }
  if (!popular?.more || extra?.more === false) return songs;
  let floor = Infinity;
  for (const song of [...popular.songs, ...(extra?.songs ?? [])]) {
    if (song.views != null) floor = Math.min(floor, song.views);
  }
  if (!Number.isFinite(floor)) return songs;
  return songs.filter((song) => song.views != null && song.views >= floor);
}

const normalize = (text: string) => text.trim().toLowerCase().replace(/\s+/g, ' ');

// Decades are assembled from source pages. Continue with popular songs first,
// then use the other feeds (including sources without a popularity sort).
export function decadePaging(shelves: StoreShelfData[]) {
  const next = shelves.find((s) => !s.id && s.more);
  return {
    sort: next?.sort ?? 'newest',
    more: !!next,
    loading: shelves.some((s) => !s.id && s.loading),
  } as const;
}

// Keep source-specific versions and download IDs intact. Only the mixed shelves need
// a representative when several plugins list the same recording.
export function discoveryShelves(shelves: StoreShelfData[], artists: string[], viewed: string[]) {
  const popular = shelves.find((s) => s.sort === 'views');
  const newest = shelves.find((s) => s.sort === 'newest');
  const rated = shelves.find((s) => s.sort === 'rating');
  const pool = new Map<string, StoreSong>();
  const ordered = [popular, newest, rated].filter((s): s is StoreShelfData => !!s);
  for (const shelf of ordered) {
    for (const song of shelf.songs) {
      const key = `${normalize(song.artist)}\0${normalize(song.title)}`;
      const previous = pool.get(key);
      if (
        !previous ||
        (song.inLibrary && !previous.inLibrary) ||
        (!previous.inLibrary && !previous.hasPreview && song.hasPreview)
      )
        pool.set(key, song);
    }
  }
  const songs = Array.from(pool.values());
  const fresh = songs.filter((s) => !s.inLibrary);
  const known = new Set(artists.map(normalize).filter(Boolean));
  const result: StoreShelfData[] = [];
  const collection = (
    id: string,
    name: string,
    why: string,
    picks: StoreSong[],
    paging?: ReturnType<typeof decadePaging>
  ) => {
    if (!picks.length) return;
    result.push({
      id,
      name,
      why,
      sort: 'newest',
      songs: picks,
      from: [...new Set(picks.map((s) => s.sourceId))],
      loading: false,
      more: false,
      total: picks.length,
      ...paging,
    });
  };
  const sourceRow = (shelf: StoreShelfData | undefined, name: string) => {
    if (!shelf) return;
    result.push({
      ...shelf,
      name,
      songs: [...shelf.songs.filter((s) => !s.inLibrary), ...shelf.songs.filter((s) => s.inLibrary)],
    });
  };
  sourceRow(popular, 'Crowd pleasers');
  collection(
    'familiar',
    'More from artists you sing',
    'From favorites and recent plays',
    fresh.filter((s) => known.has(normalize(s.artist)))
  );
  sourceRow(newest, 'New arrivals');
  const decades = [...new Set(songs.map(decadeOf).filter(Boolean))].sort().reverse();
  const paging = decadePaging(ordered);
  for (const decade of decades) {
    const picks = songs.filter((s) => decadeOf(s) === decade);
    if (picks.length >= 3 && picks.length < songs.length)
      collection(`decade-${decade}`, decade, 'Throwbacks', picks.sort(byViews), paging);
  }
  sourceRow(rated, 'Top rated');
  const byKey = new Map(songs.map((s) => [s.key, s]));
  collection(
    'viewed',
    'Recently viewed',
    'On this device',
    viewed.flatMap((key) => byKey.get(key) ?? [])
  );
  return result;
}
