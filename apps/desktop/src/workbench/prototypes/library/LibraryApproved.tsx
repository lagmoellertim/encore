import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { LibraryView, type LibraryViewData } from '../../../components/library/LibraryView';
import type { SongSummary } from '../../../lib/libraryTypes';
import { createSource } from '../../../lib/source';
import type { ScreenSlots } from '../../../design-system/encore';
import { useFramePaused } from '../../paused';
import { melodyOf } from './laneMelody';
import {
  defaultSort,
  matchSongs,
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

export function LibraryApproved({
  songs,
  recent,
  scanning,
  shelf: startShelf,
  sort: startSort,
  active,
  frame,
  onSing,
  previewPlaying,
  onMenu,
}: LibraryScenarioProps & {
  /** False while Get Ready has the input (the song stage journey). */
  active?: boolean;
  /** Draws into the song stage's frame (the journey). */
  frame?: ScreenSlots;
  /** Replaces the logged Sing (the journey moves on to Get Ready). */
  onSing?: (song: SongSummary) => void;
  /** Plays a pretend preview: the "Previewing chorus" chip and a moving preview lane. */
  previewPlaying?: boolean;
  /** Replaces what Menu does (the View reports it as onOpenSettings); doc-33 decision 11 puts Get songs there. */
  onMenu?: () => void;
}) {
  const still = useFramePaused();
  const [query, setQuery] = useState('');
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
  const [focusIndex, setFocusIndex] = useState(0);
  const focused = songMap.get(focusIndex) ?? null;
  // The card's lane: the song's mock melody, and a pretend preview clock (the workbench plays no audio).
  const previewNotes = useMemo(() => (focused ? { id: focused.id, notes: melodyOf(focused).parts[0] } : null), [focused]);
  const position = useMemo(() => createSource(0), []);
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    setPlaying(false);
    if (!focused) return;
    const start = melodyOf(focused).previewStartMs;
    position.set(start);
    if (!previewPlaying || still) return;
    let timer = 0;
    const rest = window.setTimeout(() => {
      const at = performance.now();
      setPlaying(true);
      timer = window.setInterval(() => position.set(start + performance.now() - at), 250);
    }, 150);
    return () => {
      window.clearTimeout(rest);
      window.clearInterval(timer);
    };
  }, [focused, previewPlaying, still, position]);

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
    previewPlaying: playing,
    previewNotes,
    initialFocus: { index: 0, col: 0, scrollOffset: 0 },
    focusRequest,
    searchResults: query ? matchSongs(songs, query) : [],
    recentSearches: [...new Set(songs.map((x) => x.artist.split(/\s+/)[0]).filter((w) => w.length > 2))].slice(0, 3),
    librarySize: songs.length,
  };

  return (
    <LibraryView
      {...data}
      previewProgress={progress}
      previewPosition={position}
      onSelectShelf={(next) => {
        setShelf(next);
        setSort(sortFor(next, sort));
        toTop();
      }}
      onSortChange={(_index, label) => {
        setSort(label);
        toTop();
      }}
      onFocusChange={setFocusIndex}
      onVisibleChange={() => {}}
      onFastScrollChange={() => {}}
      onSing={(song) => (onSing ? onSing(song) : log('sing', song.id))}
      onToggleFavorite={(song) => {
        const on = !song.is_favorite;
        setFavorites((prev) => (on ? [...prev, song.id] : prev.filter((id) => id !== song.id)));
        if (shelf === 'Favorites' && !on) toTop();
      }}
      onRandom={async (currentSongId) => {
        const current = currentSongId ? ordered.findIndex((s) => s.id === currentSongId) : null;
        return randomIndex(ordered.length, current === -1 ? null : current);
      }}
      onOpenSettings={() => log('open settings')}
      onOpenGetSongs={() => (onMenu ? onMenu() : log('open get songs'))}
      onSearch={setQuery}
      onPickSearchResult={(song) => {
        // Shown on All songs, as the app's container does.
        const all = orderSongs(shelfSongs(input, 'All songs'), shelf === 'All songs' ? currentSort : defaultSort('All songs'));
        if (shelf !== 'All songs') {
          setShelf('All songs');
          setSort(defaultSort('All songs'));
        }
        tokenRef.current += 1;
        setFocusRequest({ index: Math.max(0, all.findIndex((x) => x.id === song.id)), scrollOffset: 0, token: tokenRef.current });
      }}
      still={still}
      active={active}
      frame={frame}
    />
  );
}
