import { useState, useEffect, useMemo, useRef, useCallback } from 'react';
import { useShell } from '../../shell/ShellContext';
import {
  queryLibrary,
  getLibraryShelves,
  getLibrarySections,
  getLibrarySong,
  getLibrarySongPosition,
  getLibraryRandomSong,
  setFavorite as apiSetFavorite,
  getSongDifficulty,
  loadSongDetails,
  type LibrarySection,
  type SongSummary,
  type SongDetail,
} from '../../services/api';
import { events } from '../../ipc/bindings';
import { useAudioPreview } from '../../hooks/useAudioPreview';
import { useSettings } from '../../hooks/useSettings';
import { createSource } from '../../lib/source';
import { LibraryView, type LibraryViewData } from './LibraryView';
import type { LaneNote } from './PreviewLane';
import type { ScreenSlots } from '../../design-system/encore';
import { SORT_STOPS } from './libraryGrid';

/*
 * The Library container (doc-24). It loads the shelves, sections and songs, listens to scan events,
 * plays previews, opens Get Ready, Settings and Search, and renders LibraryView with what it has.
 * The View owns focus, scroll and input; this file owns everything that touches data and the app.
 */

const DEFAULT_SHELVES = [
  'All songs',
  'Favorites',
  'Recently played',
  'New',
  'Duets',
  'Never sung',
];

const SHELF_TO_ID: Record<string, string> = {
  'All songs': 'all',
  'Favorites': 'favorites',
  'Recently played': 'recent',
  'New': 'new',
  'Duets': 'duets',
  'Never sung': 'never_sung',
};

const SORT_TO_ID: Record<string, string> = {
  'Relevance': 'relevance',
  'Title A–Z': 'title',
  'Artist A–Z': 'artist',
  'Newest first': 'year_desc',
  'Oldest first': 'year_asc',
  'Recently added': 'added',
  'Last played': 'last_played',
};

const PAGE_SIZE = 100;

interface LibrarySessionMemory {
  activeShelf: string;
  activeSort: string;
  focusedSongId: string | null;
  focusedIndex: number;
  focusedCol: number;
  scrollOffset: number;
  lastSungSongId: string | null;
}

/** Kept for the session across Settings, Get Ready and Results. Resets on launch. */
const sessionMemory: LibrarySessionMemory = {
  activeShelf: 'All songs',
  activeSort: 'Relevance',
  focusedSongId: null,
  focusedIndex: 0,
  focusedCol: 0,
  scrollOffset: 0,
  lastSungSongId: null,
};

interface FocusState {
  index: number;
  col: number;
  scrollOffset: number;
}

/** `frame` and `active` come from the song stage (SongStageScreen), which draws Library and Get Ready as one screen. */
export function LibraryScreen({ frame, active }: { frame?: ScreenSlots; active?: boolean } = {}) {
  const { openGetReady, openTab, addToast, topOverlay } = useShell();
  const { settings } = useSettings();

  const [shelfCounts, setShelfCounts] = useState<Record<string, number>>({});
  const [activeShelf, setActiveShelf] = useState<string>(sessionMemory.activeShelf);

  const visibleShelves = useMemo(() => {
    if (Object.keys(shelfCounts).length === 0) {
      return DEFAULT_SHELVES;
    }
    return DEFAULT_SHELVES.filter(
      (s) => s === 'All songs' || s === 'Favorites' || s === activeShelf || (shelfCounts[s] ?? 0) > 0
    );
  }, [activeShelf, shelfCounts]);

  const availableSorts = useMemo(() => {
    if (activeShelf === 'Recently played') {
      return ['Last played', ...SORT_STOPS];
    }
    return SORT_STOPS;
  }, [activeShelf]);

  const [activeSortIndex, setActiveSortIndex] = useState<number>(() => {
    const idx = availableSorts.indexOf(sessionMemory.activeSort);
    return idx >= 0 ? idx : 0;
  });

  const currentSort = availableSorts[activeSortIndex % availableSorts.length] || 'Relevance';
  const isSectioned = currentSort !== 'Relevance' && currentSort !== 'Last played';

  const [totalSongs, setTotalSongs] = useState<number>(0);
  const [sections, setSections] = useState<LibrarySection[]>([]);
  const [songMap, setSongMap] = useState<Map<number, SongSummary>>(new Map());

  // Where focus starts on mount, and where the View reports it to.
  const [initialFocus] = useState<FocusState>(() => ({
    index: sessionMemory.focusedIndex,
    col: sessionMemory.focusedCol,
    scrollOffset: sessionMemory.scrollOffset,
  }));
  const [focus, setFocus] = useState<FocusState>(initialFocus);
  const [focusRequest, setFocusRequest] = useState<LibraryViewData['focusRequest']>(null);
  const focusTokenRef = useRef(0);
  const [visibleIndices, setVisibleIndices] = useState<number[]>([]);
  const [isScanning, setIsScanning] = useState<boolean>(false);
  const [isFastScrolling, setIsFastScrolling] = useState<boolean>(false);
  const [songDetail, setSongDetail] = useState<SongDetail | null>(null);
  const [songDifficultyOf, setSongDifficultyOf] = useState<{ id: string; value: number } | null>(null);
  const [previewNotes, setPreviewNotes] = useState<{ id: string; notes: LaneNote[] } | null>(null);

  const fetchingPagesRef = useRef<Set<number>>(new Set());
  const isRestoringOnMountRef = useRef<boolean>(true);

  const requestFocus = useCallback((index: number, scrollOffset: number) => {
    focusTokenRef.current += 1;
    setFocusRequest({ index, scrollOffset, token: focusTokenRef.current });
  }, []);

  // Reload library structure (shelves, sections, initial query)
  const reloadLibrary = useCallback(async () => {
    const shelfId = SHELF_TO_ID[activeShelf] || 'all';
    const sortId = SORT_TO_ID[currentSort] || 'relevance';

    fetchingPagesRef.current.clear();
    setSongMap(new Map());

    try {
      let totalCount = 0;
      let initialSongs: SongSummary[] = [];

      if (isSectioned) {
        const secs = await getLibrarySections({ shelf: shelfId, sort: sortId, text: null }).catch(() => []);
        setSections(secs || []);
        totalCount = (secs || []).reduce((acc, s) => acc + s.count, 0);
        setTotalSongs(totalCount);

        // Fetch first page
        if (totalCount > 0) {
          const res = await queryLibrary({
            shelf: shelfId,
            sort: sortId,
            text: null,
            offset: 0,
            limit: PAGE_SIZE,
          });
          initialSongs = res.songs || [];
        }
      } else {
        setSections([]);
        const res = await queryLibrary({
          shelf: shelfId,
          sort: sortId,
          text: null,
          offset: 0,
          limit: PAGE_SIZE,
        });
        initialSongs = res.songs || [];
        totalCount = res.total;
        setTotalSongs(totalCount);
      }

      // Populate initial page into cache
      if (initialSongs.length > 0) {
        setSongMap((prev) => {
          const next = new Map(prev);
          initialSongs.forEach((s, idx) => {
            next.set(idx, s);
          });
          return next;
        });
      }

      // Focus memory restoration
      const targetId =
        sessionMemory.lastSungSongId ||
        (isRestoringOnMountRef.current ? sessionMemory.focusedSongId : null);
      sessionMemory.lastSungSongId = null;
      isRestoringOnMountRef.current = false;

      let restoredIdx = -1;
      if (targetId && totalCount > 0) {
        const foundPos = await getLibrarySongPosition({
          song_id: targetId,
          shelf: shelfId,
          sort: sortId,
        }).catch(() => null);
        if (foundPos !== null && foundPos !== undefined && foundPos >= 0 && foundPos < totalCount) {
          restoredIdx = foundPos;
        }
      }

      if (restoredIdx >= 0) {
        requestFocus(restoredIdx, sessionMemory.scrollOffset);
      } else {
        requestFocus(0, 0);
      }
    } catch (e) {
      console.warn('Failed to query library:', e);
    }
  }, [activeShelf, currentSort, isSectioned, requestFocus]);

  // Keep the session memory current
  useEffect(() => {
    sessionMemory.activeShelf = activeShelf;
    sessionMemory.activeSort = currentSort;
    sessionMemory.focusedIndex = focus.index;
    sessionMemory.focusedCol = focus.col;
    sessionMemory.scrollOffset = focus.scrollOffset;
    sessionMemory.focusedSongId = songMap.get(focus.index)?.id || null;
  }, [activeShelf, currentSort, focus, songMap]);

  // Adjust sort when shelf switches to/from Recently played
  useEffect(() => {
    if (activeShelf === 'Recently played' && currentSort === 'Relevance') {
      const lpIdx = availableSorts.indexOf('Last played');
      if (lpIdx >= 0) setActiveSortIndex(lpIdx);
    } else if (activeShelf !== 'Recently played' && currentSort === 'Last played') {
      setActiveSortIndex(0);
    }
  }, [activeShelf, currentSort, availableSorts]);

  useEffect(() => {
    reloadLibrary();
  }, [reloadLibrary]);

  // Load shelves list & counts
  useEffect(() => {
    getLibraryShelves()
      .then((sh) => {
        if (sh && sh.length > 0) {
          const counts: Record<string, number> = {};
          for (const item of sh) {
            counts[item.label] = item.count;
          }
          setShelfCounts(counts);
        }
      })
      .catch(() => {});
  }, []);

  // Poll periodically while totalSongs === 0 so a background scan on launch updates immediately
  useEffect(() => {
    if (totalSongs > 0) return;
    const interval = setInterval(() => {
      reloadLibrary();
      getLibraryShelves()
        .then((sh) => {
          if (sh && sh.length > 0) {
            const counts: Record<string, number> = {};
            for (const item of sh) {
              counts[item.label] = item.count;
            }
            setShelfCounts(counts);
          }
        })
        .catch(() => {});
    }, 1000);
    return () => clearInterval(interval);
  }, [totalSongs, reloadLibrary]);

  // Listen to scan progress to reload on scan completion
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    events.libraryScanProgress
      .listen((e) => {
        if (e.payload) {
          setIsScanning(!e.payload.done);
          if (e.payload.done) {
            reloadLibrary();
            getLibraryShelves()
              .then((sh) => {
                if (sh && sh.length > 0) {
                  const counts: Record<string, number> = {};
                  for (const item of sh) {
                    counts[item.label] = item.count;
                  }
                  setShelfCounts(counts);
                }
              })
              .catch(() => {});
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [reloadLibrary]);

  // On-demand page fetching for the rows the View shows
  useEffect(() => {
    if (totalSongs === 0) return;

    const neededPages = new Set<number>();
    visibleIndices.forEach((idx) => {
      neededPages.add(Math.floor(idx / PAGE_SIZE));
    });

    // Prefetch previous & next pages
    Array.from(neededPages).forEach((p) => {
      if (p > 0) neededPages.add(p - 1);
      if ((p + 1) * PAGE_SIZE < totalSongs) neededPages.add(p + 1);
    });

    const shelfId = SHELF_TO_ID[activeShelf] || 'all';
    const sortId = SORT_TO_ID[currentSort] || 'relevance';

    neededPages.forEach((page) => {
      if (fetchingPagesRef.current.has(page)) return;

      const pageStart = page * PAGE_SIZE;
      const pageEnd = Math.min(totalSongs, pageStart + PAGE_SIZE);
      let hasMissing = false;
      for (let i = pageStart; i < pageEnd; i++) {
        if (!songMap.has(i)) {
          hasMissing = true;
          break;
        }
      }

      if (!hasMissing) return;

      fetchingPagesRef.current.add(page);
      queryLibrary({
        shelf: shelfId,
        sort: sortId,
        text: null,
        offset: pageStart,
        limit: PAGE_SIZE,
      })
        .then((res) => {
          fetchingPagesRef.current.delete(page);
          const loaded = res.songs || [];
          if (loaded.length > 0) {
            setSongMap((prev) => {
              const next = new Map(prev);
              loaded.forEach((song, i) => {
                next.set(pageStart + i, song);
              });
              return next;
            });
          }
        })
        .catch((err) => {
          fetchingPagesRef.current.delete(page);
          console.warn(`Failed to fetch page ${page}:`, err);
        });
    });
  }, [visibleIndices, totalSongs, activeShelf, currentSort, songMap]);

  // Focused song, as the View last reported it
  const focusedSong = songMap.get(focus.index) || null;

  // Preview for the focused song. Its progress goes to the View through a source, not a prop.
  const previewTrack = useMemo(() => {
    if (!focusedSong) return null;
    return {
      audioPath: focusedSong.mp3,
      vocalsPath: focusedSong.vocals,
      previewAudioPath: focusedSong.preview_mp3,
      startMs: focusedSong.preview_start_ms,
      durationMs: focusedSong.duration_ms,
      brokenReason: focusedSong.broken_reason,
    };
  }, [focusedSong]);

  const { isPlaying: isPreviewPlaying, progress: previewProgressValue, positionMs: previewPositionValue } = useAudioPreview(previewTrack, {
    // Library stays mounted under Get Ready on the song stage; its preview only plays while it is the screen.
    enabled: active !== false && topOverlay !== 'search',
    debounceMs: 150,
    isScrolling: isFastScrolling,
  });

  const previewProgress = useMemo(() => createSource(0), []);
  useEffect(() => {
    previewProgress.set(previewProgressValue);
  }, [previewProgress, previewProgressValue]);
  // The card's preview lane runs on between these updates.
  const previewPosition = useMemo(() => createSource(0), []);
  useEffect(() => {
    previewPosition.set(previewPositionValue);
  }, [previewPosition, previewPositionValue]);

  // Fetch song details for card
  useEffect(() => {
    if (!focusedSong) {
      setSongDetail(null);
      return;
    }
    let cancelled = false;
    getLibrarySong(focusedSong.id)
      .then((det) => {
        if (!cancelled) setSongDetail(det);
      })
      .catch(() => {
        if (!cancelled) setSongDetail(null);
      });
    return () => {
      cancelled = true;
    };
  }, [focusedSong?.id]);

  // The card's difficulty is rated from the song's notes, which Rust does (encore_core::song_difficulty) for the focused song only.
  useEffect(() => {
    if (!focusedSong) {
      setSongDifficultyOf(null);
      return;
    }
    let cancelled = false;
    const { id, path } = focusedSong;
    getSongDifficulty(path).then((value) => {
      if (!cancelled) setSongDifficultyOf({ id, value });
    });
    return () => {
      cancelled = true;
    };
  }, [focusedSong?.id]);

  // The card's preview lane draws the focused song's Part A notes. They load once focus rests, like the preview.
  useEffect(() => {
    if (!focusedSong || focusedSong.broken_reason || isFastScrolling) return;
    let cancelled = false;
    const { id, path } = focusedSong;
    const timer = window.setTimeout(() => {
      loadSongDetails(path)
        .then((song) => {
          const notes: LaneNote[] = (song.parts[0]?.lines ?? []).flatMap((line) =>
            line.notes.map((n) => ({ start_ms: n.start_ms, end_ms: n.end_ms, pitch: n.pitch })),
          );
          if (!cancelled) setPreviewNotes({ id, notes });
        })
        .catch(() => {});
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [focusedSong?.id, isFastScrolling]);

  // Favorite: writes it, then updates the counts and the loaded rows
  const toggleFavorite = useCallback(
    async (song: SongSummary) => {
      const targetId = song.id;
      // The card's heart shows the loaded detail when there is one, so toggle from what it shows.
      const shown = songDetail && songDetail.song.id === targetId ? songDetail.is_favorite : song.is_favorite;
      const nextVal = !shown;

      try {
        await apiSetFavorite(targetId, nextVal);
        setSongDetail((d) => (d && d.song.id === targetId ? { ...d, is_favorite: nextVal } : d));

        setShelfCounts((prev) => {
          const cur = prev['Favorites'] ?? 0;
          return { ...prev, Favorites: nextVal ? cur + 1 : Math.max(0, cur - 1) };
        });

        if (activeShelf === 'Favorites' && !nextVal) {
          reloadLibrary();
        } else {
          setSongMap((prev) => {
            const next = new Map(prev);
            prev.forEach((val, k) => {
              if (val.id === targetId) {
                next.set(k, { ...val, is_favorite: nextVal });
              }
            });
            return next;
          });
        }
      } catch (e) {
        console.warn('Failed to set favorite:', e);
      }
    },
    [activeShelf, reloadLibrary, songDetail]
  );

  // Sing song (opens get-ready)
  const handleSingSong = useCallback(
    (song: SongSummary) => {
      if (song.broken_reason) {
        addToast('This song cannot be played: broken or missing files', { type: 'error' });
        return;
      }
      sessionMemory.lastSungSongId = song.id;
      sessionMemory.focusedSongId = song.id;
      sessionMemory.activeShelf = activeShelf;
      sessionMemory.activeSort = currentSort;
      sessionMemory.focusedIndex = focus.index;
      sessionMemory.focusedCol = focus.col;
      sessionMemory.scrollOffset = focus.scrollOffset;
      openGetReady(song.id, song);
    },
    [openGetReady, addToast, activeShelf, currentSort, focus]
  );

  // Random: the index of a song in the shelf other than the one in focus, or null when there are none
  const pickRandom = useCallback(
    async (currentSongId: string | null): Promise<number | null> => {
      if (totalSongs === 0) return null;
      const shelfId = SHELF_TO_ID[activeShelf] || 'all';
      const sortId = SORT_TO_ID[currentSort] || 'relevance';

      try {
        const randomId = await getLibraryRandomSong(shelfId, currentSongId);
        if (randomId) {
          const pos = await getLibrarySongPosition({ song_id: randomId, shelf: shelfId, sort: sortId });
          if (pos !== null && pos !== undefined && pos >= 0 && pos < totalSongs) {
            return pos;
          }
        }
      } catch {
        // Fallback local random pick
      }

      return Math.floor(Math.random() * totalSongs);
    },
    [totalSongs, activeShelf, currentSort]
  );

  // Search is part of the View (Encore): the query comes in, results go back; a picked song is shown on All songs.
  const [searchResults, setSearchResults] = useState<SongSummary[]>([]);
  const searchSeq = useRef(0);
  const handleSearch = useCallback((query: string) => {
    const seq = ++searchSeq.current;
    if (!query) {
      setSearchResults([]);
      return;
    }
    queryLibrary({ shelf: 'all', sort: 'relevance', text: query, offset: 0, limit: 50 })
      .then((res) => seq === searchSeq.current && setSearchResults(res.songs || []))
      .catch(() => seq === searchSeq.current && setSearchResults([]));
  }, []);
  const handlePickSearchResult = useCallback(
    async (song: SongSummary) => {
      if (activeShelf !== 'All songs') {
        // The shelf change reloads the list and restores focus to this song.
        sessionMemory.lastSungSongId = song.id;
        setActiveShelf('All songs');
        return;
      }
      const pos = await getLibrarySongPosition({ song_id: song.id, shelf: 'all', sort: SORT_TO_ID[currentSort] || 'relevance' }).catch(() => null);
      if (pos != null && pos >= 0) requestFocus(pos, 0);
    },
    [activeShelf, currentSort, requestFocus]
  );
  // Quick picks while the search field is empty (the last songs sung), and the library's size.
  const [recentSearches, setRecentSearches] = useState<string[]>([]);
  const [librarySize, setLibrarySize] = useState<number | undefined>(undefined);
  useEffect(() => {
    queryLibrary({ shelf: 'recent', sort: 'last_played', text: null, offset: 0, limit: 3 })
      .then((res) => setRecentSearches((res.songs || []).map((x) => x.title)))
      .catch(() => {});
    queryLibrary({ shelf: 'all', sort: 'relevance', text: null, offset: 0, limit: 1 })
      .then((res) => setLibrarySize(res.total))
      .catch(() => {});
  }, [totalSongs]);

  const openSettings = useCallback(() => openTab('settings'), [openTab]);

  const handleFocusChange = useCallback((index: number, col: number, scrollOffset: number) => {
    setFocus({ index, col, scrollOffset });
  }, []);

  return (
    <LibraryView
      reduceMotion={settings.reduce_motion}
      shelves={visibleShelves}
      activeShelf={activeShelf}
      sorts={availableSorts}
      sortIndex={activeSortIndex}
      currentSort={currentSort}
      totalSongs={totalSongs}
      sections={sections}
      songMap={songMap}
      isScanning={isScanning}
      songDetail={songDetail}
      songDifficulty={songDifficultyOf}
      previewPlaying={isPreviewPlaying}
      previewProgress={previewProgress}
      previewPosition={previewPosition}
      previewNotes={previewNotes}
      initialFocus={initialFocus}
      focusRequest={focusRequest}
      onSelectShelf={setActiveShelf}
      onSortChange={(index) => setActiveSortIndex(index)}
      onFocusChange={handleFocusChange}
      onVisibleChange={setVisibleIndices}
      onFastScrollChange={setIsFastScrolling}
      onSing={handleSingSong}
      onToggleFavorite={toggleFavorite}
      onRandom={pickRandom}
      onOpenSettings={openSettings}
      onOpenGetSongs={() => openTab('get-songs')}
      searchResults={searchResults}
      recentSearches={recentSearches}
      librarySize={librarySize}
      onSearch={handleSearch}
      onPickSearchResult={handlePickSearchResult}
      frame={frame}
      active={active}
    />
  );
}
