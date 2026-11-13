import { useState, useMemo } from 'react';
import type { SongSummary } from '../../../ipc/bindings';
import { registerPrototype } from '../../registry';
import { SearchOverlayView, type SearchFocusRequest, type SearchSong } from '../../../components/search/SearchOverlayView';
import { useInputDevice } from '../../../design-system';
import { matchSongs } from '../../mock/library';
import { songsWith } from '../../environment';
import { SEARCH_SCENARIOS } from './scenarios';

/* Search overlay (doc-25): the View as the Approved entry, with no ideas of its own. */

/** What a scenario gives the screen: the library it searches, the recently played songs and the starting query. */
export interface SearchScenarioProps {
  songs: SongSummary[];
  recent: SongSummary[];
  initialQuery: string;
}

const noop = () => {};
const log = (what: string) => console.info(`[workbench] search: ${what}`);

/**
 * Plays the container's part for the workbench: it searches the scenario's songs as the query
 * changes, keeps favorites, and logs what the app would do on leaving the screen. Audio is not
 * played here, so previews and fast scrolling do nothing.
 */
function SearchWorkbench({ songs, recent, initialQuery }: SearchScenarioProps) {
  const { device } = useInputDevice();
  const [query, setQuery] = useState(initialQuery);
  const [favorites, setFavorites] = useState(() => new Set(songs.filter((s) => s.is_favorite).map((s) => s.id)));

  const withFavorites = (song: SongSummary): SearchSong => ({
    ...song,
    is_favorite: favorites.has(song.id),
    coverUrl: song.cover,
  });

  const [focusRequest, setFocusRequest] = useState<SearchFocusRequest | null>(null);
  const results = useMemo(() => matchSongs(songs, query.trim()), [songs, query]);
  const viewResults = useMemo(() => results.map(withFavorites), [results, favorites]);
  const viewRecent = useMemo(() => recent.map(withFavorites), [recent, favorites]);

  return (
    <SearchOverlayView
      device={device}
      initialQuery={initialQuery}
      initialLayer="letters"
      startInResults={false}
      results={viewResults}
      recentSongs={viewRecent}
      totalMatches={results.length}
      playingSongId={null}
      focusRequest={focusRequest}
      closing={false}
      onQuery={setQuery}
      onLayerChange={noop}
      onPreviewChange={noop}
      onFastScroll={noop}
      onSelectSong={(song) => {
        // The app opens Get Ready here. The frame highlights the song instead, and logs nothing.
        const index = Math.max(0, results.findIndex((s) => s.id === song.id));
        setFocusRequest({ index, enter: true, leaveIfEmpty: false });
      }}
      onToggleFavorite={(song) =>
        setFavorites((prev) => {
          const next = new Set(prev);
          if (next.has(song.id)) next.delete(song.id);
          else next.add(song.id);
          return next;
        })
      }
      onClose={() => log('close (the app closes search)')}
    />
  );
}

/**
 * The View keeps the query and focus as its own state, so a different scenario must mount it fresh.
 * The starting query and library size tell the five scenarios apart.
 */
function SearchScreen(props: SearchScenarioProps) {
  return <SearchWorkbench key={`${props.initialQuery}|${props.songs.length}`} {...props} />;
}

registerPrototype<SearchScenarioProps>({
  id: 'search',
  title: 'Search',
  flowOrder: 1,
  scenarios: SEARCH_SCENARIOS,
  ideas: [],
  approved: SearchScreen,
  environment: (props, env) => {
    const songs = songsWith(props.songs, env);
    return songs === props.songs ? props : { ...props, songs, recent: songs.slice(0, 5) };
  },
});
