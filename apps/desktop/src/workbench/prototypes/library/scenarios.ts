import type { LibrarySection, SongSummary } from '../../../lib/libraryTypes';
import { SORT_STOPS } from '../../../components/library/libraryGrid';
import { SONGS, manySongs } from '../../scenarios';
import type { Scenario } from '../../registry';
import type { LibraryViewData } from '../../../components/library/LibraryView';

/* Mock library data for the Library View. Titles and artists are the scenario songs' invented ones. */

export const LIBRARY_SHELVES = ['All songs', 'Favorites', 'Recently played', 'New', 'Duets', 'Never sung'];

const LAST_PLAYED = 'Last played';

/** Songs in the order the sort puts them in. Relevance and Last played keep the given order. */
function sortSongs(songs: SongSummary[], sort: string): SongSummary[] {
  const copy = [...songs];
  switch (sort) {
    case 'Title A–Z':
      return copy.sort((a, b) => a.title.localeCompare(b.title));
    case 'Artist A–Z':
      return copy.sort((a, b) => a.artist.localeCompare(b.artist));
    case 'Newest first':
      return copy.sort((a, b) => (b.year ?? -1) - (a.year ?? -1));
    case 'Oldest first':
      return copy.sort((a, b) => (a.year ?? Infinity) - (b.year ?? Infinity));
    default:
      return copy;
  }
}

/** The side label of a song for a sectioned sort. */
function labelOf(song: SongSummary, sort: string, index: number, total: number): string {
  if (sort === 'Title A–Z' || sort === 'Artist A–Z') {
    const first = (sort === 'Title A–Z' ? song.title : song.artist).charAt(0).toUpperCase();
    return /[A-Z]/.test(first) ? first : '#';
  }
  if (sort === 'Newest first' || sort === 'Oldest first') {
    return song.year === null ? 'Unknown year' : `${Math.floor(song.year / 10) * 10}s`;
  }
  if (index < total / 3) return 'This week';
  if (index < (2 * total) / 3) return 'This month';
  return 'Earlier';
}

/** Contiguous groups of songs with the same label, as the query returns them. */
function sectionsOf(songs: SongSummary[], sort: string): LibrarySection[] {
  const sections: LibrarySection[] = [];
  songs.forEach((song, i) => {
    const label = labelOf(song, sort, i, songs.length);
    const last = sections[sections.length - 1];
    if (last && last.label === label) {
      last.count += 1;
    } else {
      sections.push({ label, offset: i, count: 1 });
    }
  });
  return sections;
}

/** The View's data for a shelf, a sort and a list of songs. */
export function libraryData(
  songs: SongSummary[],
  options: { shelf?: string; sort?: string; scanning?: boolean } = {}
): LibraryViewData {
  const shelf = options.shelf ?? 'All songs';
  const sorts = shelf === 'Recently played' ? [LAST_PLAYED, ...SORT_STOPS] : SORT_STOPS;
  const sortIndex = Math.max(0, sorts.indexOf(options.sort ?? 'Relevance'));
  const currentSort = sorts[sortIndex];
  const sectioned = currentSort !== 'Relevance' && currentSort !== LAST_PLAYED;
  const ordered = sectioned ? sortSongs(songs, currentSort) : songs;
  return {
    shelves: LIBRARY_SHELVES,
    activeShelf: shelf,
    sorts,
    sortIndex,
    currentSort,
    totalSongs: ordered.length,
    sections: sectioned ? sectionsOf(ordered, currentSort) : [],
    songMap: new Map(ordered.map((song, i) => [i, song] as const)),
    isScanning: !!options.scanning,
    songDetail: null,
    searchOpen: false,
    previewPlaying: false,
    initialFocus: { index: 0, col: 0, scrollOffset: 0 },
    focusRequest: null,
  };
}

/** The songs a shelf holds, from the base set. Deterministic, like the songs themselves. */
function shelfSongs(shelf: string): SongSummary[] {
  switch (shelf) {
    case 'Favorites':
      return SONGS.filter((s) => s.is_favorite);
    case 'Recently played':
      return SONGS.filter((_, i) => i % 4 === 1);
    case 'New':
      return SONGS.filter((s) => (s.year ?? 0) >= 2020);
    case 'Duets':
      return SONGS.filter((s) => s.is_duet);
    case 'Never sung':
      return SONGS.filter((_, i) => i % 3 === 2);
    default:
      return SONGS;
  }
}

/** Long titles and artists, so the tile and card ellipsis show. */
const LONG = SONGS.filter((s) => s.title.length > 30 || s.artist.length > 26);

/** Favorites set on a third of the songs, on the All songs shelf. */
const FAVORITED = SONGS.map((s, i) => (i % 3 === 0 ? { ...s, is_favorite: true } : s));

export const LIBRARY_SCENARIOS: Scenario<LibraryViewData>[] = [
  { id: 'songs-40', label: '40 songs', props: libraryData(SONGS) },
  { id: 'songs-10000', label: '10,000 songs', props: libraryData(manySongs(10000)) },
  { id: 'empty', label: 'Empty library', props: libraryData([]) },
  { id: 'scanning', label: 'Scan in progress', props: libraryData([], { scanning: true }) },
  { id: 'long-text', label: 'Long titles and artists', props: libraryData(LONG) },
  { id: 'favorites-set', label: 'Favorites set', props: libraryData(FAVORITED) },
  { id: 'sort-title', label: 'Sort: Title A–Z', props: libraryData(SONGS, { sort: 'Title A–Z' }) },
  { id: 'sort-artist', label: 'Sort: Artist A–Z', props: libraryData(SONGS, { sort: 'Artist A–Z' }) },
  { id: 'sort-newest', label: 'Sort: Newest first', props: libraryData(SONGS, { sort: 'Newest first' }) },
  { id: 'sort-oldest', label: 'Sort: Oldest first', props: libraryData(SONGS, { sort: 'Oldest first' }) },
  { id: 'sort-added', label: 'Sort: Recently added', props: libraryData(SONGS, { sort: 'Recently added' }) },
  { id: 'sort-last-played', label: 'Sort: Last played', props: libraryData(shelfSongs('Recently played'), { shelf: 'Recently played', sort: LAST_PLAYED }) },
  { id: 'shelf-all', label: 'Shelf: All songs', props: libraryData(SONGS, { shelf: 'All songs' }) },
  { id: 'shelf-favorites', label: 'Shelf: Favorites', props: libraryData(shelfSongs('Favorites'), { shelf: 'Favorites' }) },
  { id: 'shelf-recent', label: 'Shelf: Recently played', props: libraryData(shelfSongs('Recently played'), { shelf: 'Recently played' }) },
  { id: 'shelf-new', label: 'Shelf: New', props: libraryData(shelfSongs('New'), { shelf: 'New' }) },
  { id: 'shelf-duets', label: 'Shelf: Duets', props: libraryData(shelfSongs('Duets'), { shelf: 'Duets' }) },
  { id: 'shelf-never', label: 'Shelf: Never sung', props: libraryData(shelfSongs('Never sung'), { shelf: 'Never sung' }) },
];
