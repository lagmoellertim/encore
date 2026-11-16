import { useMemo, useRef, useState } from 'react';
import { LibraryView } from '../../../components/library/LibraryView';
import { createSource } from '../../../lib/source';
import type { SongSummary } from '../../../lib/libraryTypes';
import { defaultSort, orderSongs, randomIndex, sectionsOf, shelfSongs, sortFor, sortsFor, visibleShelves, type LibraryInput } from '../../mock/library';
import type { FlowNav, FlowScreen } from '../types';
import { setLibrary, setSearch, toggleFavorite, type World } from '../world';

/*
 * Library in the flow (bd-p2.31.4). The real LibraryView, fed from the world: shelves, sorts and sections come from
 * mock/library.ts, and favorites, recent songs and the focus memory live in the world, so they survive Get Ready
 * and Search. Calls that leave the screen go through the shell's transitions (nav.go, nav.openOverlay).
 */

type FocusRequest = { index: number; scrollOffset: number; token: number } | null;

function FlowLibrary({ world, nav, searchOpen }: { world: World; nav: FlowNav; searchOpen: boolean }) {
  const { library } = world;
  const input = useMemo<LibraryInput>(
    () => ({ songs: world.songs, favorites: world.favorites, recent: world.recent }),
    [world.songs, world.favorites, world.recent]
  );

  const shelves = useMemo(() => visibleShelves(input, library.shelf), [input, library.shelf]);
  const sorts = sortsFor(library.shelf);
  const sort = sorts.includes(library.sort) ? library.sort : defaultSort(library.shelf);
  const sortIndex = Math.max(0, sorts.indexOf(sort));
  const ordered = useMemo<SongSummary[]>(() => orderSongs(shelfSongs(input, library.shelf), sort), [input, library.shelf, sort]);
  const sections = useMemo(() => sectionsOf(ordered, sort), [ordered, sort]);
  const songMap = useMemo(() => new Map(ordered.map((song, i) => [i, song] as const)), [ordered]);
  const previewProgress = useMemo(() => createSource(0), []);

  // Where focus starts: the song last focused or opened, or the first song when it is not on this shelf.
  const [initialFocus] = useState(() => ({
    index: Math.max(0, ordered.findIndex((s) => s.id === library.focusSongId)),
    col: 0,
    scrollOffset: library.scrollOffset,
  }));

  // The container's focus requests in the app: a shelf or sort change, or a favorite removed from Favorites, starts at the top.
  const [focusRequest, setFocusRequest] = useState<FocusRequest>(null);
  const tokenRef = useRef(0);
  const toTop = () => {
    tokenRef.current += 1;
    setFocusRequest({ index: 0, scrollOffset: 0, token: tokenRef.current });
  };

  const indexOf = (songId: string) => ordered.findIndex((s) => s.id === songId);

  return (
    <LibraryView
      shelves={shelves}
      activeShelf={library.shelf}
      sorts={sorts}
      sortIndex={sortIndex}
      currentSort={sort}
      totalSongs={ordered.length}
      sections={sections}
      songMap={songMap}
      isScanning={false}
      songDetail={null}
      searchOpen={searchOpen}
      previewPlaying={false}
      previewProgress={previewProgress}
      initialFocus={initialFocus}
      focusRequest={focusRequest}
      onSelectShelf={(shelf) => {
        const next = sortFor(shelf, library.sort);
        nav.updateWorld((w) => setLibrary(w, { shelf, sort: next, focusSongId: null, scrollOffset: 0 }));
        toTop();
      }}
      onSortChange={(_index, label) => {
        nav.updateWorld((w) => setLibrary(w, { sort: label, focusSongId: null, scrollOffset: 0 }));
        toTop();
      }}
      onFocusChange={(index, _col, scrollOffset) => {
        const songId = ordered[index]?.id ?? null;
        if (songId === library.focusSongId && scrollOffset === library.scrollOffset) return;
        nav.updateWorld((w) => setLibrary(w, { focusSongId: songId, scrollOffset }));
      }}
      onVisibleChange={() => {}}
      onFastScrollChange={() => {}}
      onSing={(song) => {
        nav.updateWorld((w) => setLibrary(w, { focusSongId: song.id }));
        nav.go({ type: 'OPEN_GET_READY', songId: song.id, summary: song, from: 'library' });
      }}
      onToggleFavorite={(song) => {
        nav.updateWorld((w) => toggleFavorite(w, song.id));
        if (library.shelf === 'Favorites' && song.is_favorite) toTop();
      }}
      onRandom={async (currentSongId) => randomIndex(ordered.length, currentSongId ? indexOf(currentSongId) : null)}
      onOpenSearch={() => {
        nav.updateWorld((w) => setSearch(w, { query: '', returnSongId: null }));
        nav.openOverlay('search');
      }}
      onOpenSettings={() => nav.go({ type: 'SWITCH_TAB', tab: 'settings' })}
      onOpenGetSongs={() => nav.go({ type: 'SWITCH_TAB', tab: 'get-songs' })}
    />
  );
}

export const screen: FlowScreen = {
  route: 'library',
  render: (world, nav, shell) => <FlowLibrary world={world} nav={nav} searchOpen={shell.overlays.includes('search')} />,
};
