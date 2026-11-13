import type { SongSummary } from '../../../lib/libraryTypes';
import { SONGS, manySongs } from '../../scenarios';
import type { Scenario } from '../../registry';
import type { LibraryScenarioProps } from './LibraryApproved';

/* Mock library states for the Library View. The screen computes its shelves, sorts and sections from these songs (mock/library.ts). */

/** The songs a scenario's Recently played shelf holds: every fourth song, most recent first. */
const RECENT = SONGS.filter((_, i) => i % 4 === 1).map((s) => s.id);

/** Long titles and artists, so the tile and card ellipsis show. */
const LONG = SONGS.filter((s) => s.title.length > 30 || s.artist.length > 26);

/** Favorites set on a third of the songs. */
const FAVORITED = SONGS.map((s, i) => (i % 3 === 0 ? { ...s, is_favorite: true } : s));

function scenario(songs: SongSummary[], extra: Partial<LibraryScenarioProps> = {}): LibraryScenarioProps {
  return { songs, recent: RECENT, ...extra };
}

export const LIBRARY_SCENARIOS: Scenario<LibraryScenarioProps>[] = [
  { id: 'songs-40', label: '40 songs', props: scenario(SONGS) },
  { id: 'songs-10000', label: '10,000 songs', props: scenario(manySongs(10000)) },
  { id: 'empty', label: 'Empty library', props: scenario([]) },
  { id: 'scanning', label: 'Scan in progress', props: scenario([], { scanning: true }) },
  { id: 'long-text', label: 'Long titles and artists', props: scenario(LONG) },
  { id: 'favorites-set', label: 'Favorites set', props: scenario(FAVORITED) },
  { id: 'sort-title', label: 'Sort: Title A–Z', props: scenario(SONGS, { sort: 'Title A–Z' }) },
  { id: 'sort-artist', label: 'Sort: Artist A–Z', props: scenario(SONGS, { sort: 'Artist A–Z' }) },
  { id: 'sort-newest', label: 'Sort: Newest first', props: scenario(SONGS, { sort: 'Newest first' }) },
  { id: 'sort-oldest', label: 'Sort: Oldest first', props: scenario(SONGS, { sort: 'Oldest first' }) },
  { id: 'sort-added', label: 'Sort: Recently added', props: scenario(SONGS, { sort: 'Recently added' }) },
  { id: 'sort-last-played', label: 'Sort: Last played', props: scenario(SONGS, { shelf: 'Recently played', sort: 'Last played' }) },
  { id: 'shelf-all', label: 'Shelf: All songs', props: scenario(SONGS, { shelf: 'All songs' }) },
  { id: 'shelf-favorites', label: 'Shelf: Favorites', props: scenario(SONGS, { shelf: 'Favorites' }) },
  { id: 'shelf-recent', label: 'Shelf: Recently played', props: scenario(SONGS, { shelf: 'Recently played' }) },
  { id: 'shelf-new', label: 'Shelf: New', props: scenario(SONGS, { shelf: 'New' }) },
  { id: 'shelf-duets', label: 'Shelf: Duets', props: scenario(SONGS, { shelf: 'Duets' }) },
  { id: 'shelf-never', label: 'Shelf: Never sung', props: scenario(SONGS, { shelf: 'Never sung' }) },
];
