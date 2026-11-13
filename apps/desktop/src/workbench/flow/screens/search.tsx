import { useMemo, useState } from 'react';
import { SearchOverlayView, type SearchFocusRequest, type SearchSong } from '../../../components/search/SearchOverlayView';
import { useInputDevice } from '../../../design-system';
import type { SongSummary } from '../../../lib/libraryTypes';
import { matchSongs, withFavorites, type LibraryInput } from '../../mock/library';
import type { FlowNav, FlowScreen } from '../types';
import { setSearch, toggleFavorite, type World } from '../world';

/*
 * Search in the flow (bd-p2.31.4): the real SearchOverlayView over the world's songs. The query and the song that
 * focus returns to live in the world, so Get Ready and back bring the search back as it was. Choosing a song opens
 * its Get Ready with from: search, as the app does.
 */

const RECENT_COUNT = 5;

function toSearchSong(song: SongSummary): SearchSong {
  return { ...song, coverUrl: song.cover };
}

function FlowSearch({ world, nav }: { world: World; nav: FlowNav }) {
  const { device } = useInputDevice();
  const { search } = world;
  const [query, setQuery] = useState(search.query);

  const input = useMemo<LibraryInput>(
    () => ({ songs: world.songs, favorites: world.favorites, recent: world.recent }),
    [world.songs, world.favorites, world.recent]
  );
  const songs = useMemo(() => withFavorites(input), [input]);
  const trimmed = query.trim();
  const matches = useMemo(() => (trimmed ? matchSongs(songs, trimmed) : []), [songs, trimmed]);
  const recent = useMemo(() => {
    const byId = new Map(songs.map((s) => [s.id, s] as const));
    return world.recent.slice(0, RECENT_COUNT).map((id) => byId.get(id)).filter((s): s is SongSummary => !!s);
  }, [songs, world.recent]);
  const rows = trimmed ? matches : recent;

  // Returning from Get Ready focuses the song that was opened, as the app does.
  const returnIndex = search.returnSongId ? rows.findIndex((s) => s.id === search.returnSongId) : -1;
  const [focusRequest] = useState<SearchFocusRequest | null>(() =>
    returnIndex >= 0 ? { index: returnIndex, enter: true, leaveIfEmpty: false } : null
  );

  return (
    <div className="wb-flow-layer">
      <SearchOverlayView
        device={device}
        initialQuery={search.query}
        initialLayer="letters"
        startInResults={returnIndex >= 0}
        results={matches.map(toSearchSong)}
        recentSongs={recent.map(toSearchSong)}
        totalMatches={matches.length}
        playingSongId={null}
        focusRequest={focusRequest}
        closing={false}
        onQuery={(next) => {
          setQuery(next);
          nav.updateWorld((w) => setSearch(w, { query: next, returnSongId: null }));
        }}
        onLayerChange={() => {}}
        onPreviewChange={() => {}}
        onFastScroll={() => {}}
        onSelectSong={(song) => {
          const full = songs.find((s) => s.id === song.id);
          if (!full) return;
          nav.updateWorld((w) => setSearch(w, { query, returnSongId: full.id }));
          nav.go({ type: 'OPEN_GET_READY', songId: full.id, summary: full, from: 'search' });
        }}
        onToggleFavorite={(song) => nav.updateWorld((w) => toggleFavorite(w, song.id))}
        onClose={() => nav.closeOverlay()}
      />
    </div>
  );
}

export const screen: FlowScreen = {
  route: 'search',
  render: (world, nav) => <FlowSearch world={world} nav={nav} />,
};
