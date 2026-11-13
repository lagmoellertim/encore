import { useCallback, useMemo, useRef, useState } from 'react';
import { LibraryView, type LibraryViewData } from '../../../components/library/LibraryView';
import type { SongSummary } from '../../../lib/libraryTypes';
import { createSource } from '../../../lib/source';
import {
  defaultSort,
  orderSongs,
  randomIndex,
  sectionsOf,
  shelfSongs,
  sortFor,
  sortsFor,
  visibleShelves,
  type LibraryInput,
} from '../../mock/library';

/*
 * The Approved entry: the real LibraryView, fed from mock/library.ts. Choosing a shelf or sort, favoriting and
 * random change what the frame shows. Calls that would leave the screen are logged.
 */

/** What a Library scenario gives the screen: its songs, its recently played songs, and where it starts. */
export interface LibraryScenarioProps {
  songs: SongSummary[];
  /** Song ids of Recently played, most recent first. */
  recent: string[];
  scanning?: boolean;
  shelf?: string;
  sort?: string;
}

function log(name: string, detail?: unknown) {
  console.info(`[workbench library] ${name}`, detail ?? '');
}

type FocusRequest = LibraryViewData['focusRequest'];

export function LibraryApproved({ songs, recent, scanning, shelf: startShelf, sort: startSort }: LibraryScenarioProps) {
  // A still preview level: the workbench plays no audio.
  const progress = useMemo(() => createSource(0.3), []);
  const [favorites, setFavorites] = useState<string[]>(() => songs.filter((s) => s.is_favorite).map((s) => s.id));
  const [shelf, setShelf] = useState(startShelf ?? 'All songs');
  const [sort, setSort] = useState(startSort ?? defaultSort(startShelf ?? 'All songs'));
  const [focusRequest, setFocusRequest] = useState<FocusRequest>(null);
  const tokenRef = useRef(0);

  const input = useMemo<LibraryInput>(() => ({ songs, favorites, recent }), [songs, favorites, recent]);
  const sorts = sortsFor(shelf);
  const currentSort = sorts.includes(sort) ? sort : defaultSort(shelf);
  const ordered = useMemo(() => orderSongs(shelfSongs(input, shelf), currentSort), [input, shelf, currentSort]);
  const sections = useMemo(() => sectionsOf(ordered, currentSort), [ordered, currentSort]);
  const songMap = useMemo(() => new Map(ordered.map((song, i) => [i, song] as const)), [ordered]);

  // A shelf or sort change starts at the top, as the app's container does.
  const toTop = useCallback(() => {
    tokenRef.current += 1;
    setFocusRequest({ index: 0, scrollOffset: 0, token: tokenRef.current });
  }, []);

  const data: LibraryViewData = {
    shelves: visibleShelves(input, shelf),
    activeShelf: shelf,
    sorts,
    sortIndex: Math.max(0, sorts.indexOf(currentSort)),
    currentSort,
    totalSongs: ordered.length,
    sections,
    songMap,
    isScanning: !!scanning,
    songDetail: null,
    searchOpen: false,
    previewPlaying: false,
    initialFocus: { index: 0, col: 0, scrollOffset: 0 },
    focusRequest,
  };

  return (
    <LibraryView
      {...data}
      previewProgress={progress}
      onSelectShelf={(next) => {
        setShelf(next);
        setSort(sortFor(next, sort));
        toTop();
      }}
      onSortChange={(_index, label) => {
        setSort(label);
        toTop();
      }}
      onFocusChange={() => {}}
      onVisibleChange={() => {}}
      onFastScrollChange={() => {}}
      onSing={(song) => log('sing', song.id)}
      onToggleFavorite={(song) => {
        const on = !song.is_favorite;
        setFavorites((prev) => (on ? [...prev, song.id] : prev.filter((id) => id !== song.id)));
        if (shelf === 'Favorites' && !on) toTop();
      }}
      onRandom={async (currentSongId) => {
        const current = currentSongId ? ordered.findIndex((s) => s.id === currentSongId) : null;
        return randomIndex(ordered.length, current === -1 ? null : current);
      }}
      onOpenSearch={() => log('open search')}
      onOpenSettings={() => log('open settings')}
    />
  );
}
