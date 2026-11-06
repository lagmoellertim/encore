import React, { useState, useEffect, useMemo, useRef, useCallback } from 'react';
import {
  Screen,
  ShelfBar,
  SongTile,
  SongDetailCard,
  ScreenColor,
  JumpFlash,
  SectionLabel,
  SectionDivider,
  Icon,
  cx,
  type Hint,
  useInputDevice,
} from '../../design-system';
import { useShell } from '../../shell/ShellContext';
import { useAction } from '../../input';
import {
  queryLibrary,
  getLibraryShelves,
  getLibrarySections,
  getLibrarySong,
  getLibrarySongPosition,
  getLibraryRandomSong,
  setFavorite as apiSetFavorite,
  type ShelfInfo,
  type LibrarySection,
  type SongSummary,
  type SongDetail,
} from '../../services/api';
import { events } from '../../ipc/bindings';
import { QuickJumpOverlay } from '../songs/QuickJumpOverlay';
import { useAudioPreview } from '../../hooks/useAudioPreview';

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

const SORT_STOPS = [
  'Relevance',
  'Title A–Z',
  'Artist A–Z',
  'Newest first',
  'Oldest first',
  'Recently added',
];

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
const VIEWPORT_HEIGHT = 800;
/** Room around the grid for the focus ring, which sits 8 px outside the cover. */
const RING_BLEED = 12;
/** Fades over the grid, measured from its top and bottom edges. */
const TOP_FADE_END = 48;
const BOTTOM_FADE = 34;
const RING_OUTSET = 8;
const OVERSCAN_PX = 600;

interface VirtualRow {
  rowIndex: number;
  y: number;
  sectionIndex: number;
  startIndex: number;
  count: number;
}

interface GridSection {
  label: string;
  y: number;
  firstIndex: number;
  count: number;
  firstRowIndex: number;
  rowCount: number;
}

interface LibrarySessionMemory {
  activeShelf: string;
  activeSort: string;
  focusedSongId: string | null;
  focusedIndex: number;
  focusedCol: number;
  scrollOffset: number;
  lastSungSongId: string | null;
}

const sessionMemory: LibrarySessionMemory = {
  activeShelf: 'All songs',
  activeSort: 'Relevance',
  focusedSongId: null,
  focusedIndex: 0,
  focusedCol: 0,
  scrollOffset: 0,
  lastSungSongId: null,
};

export function LibraryScreen() {
  const { openGetReady, openTab, addToast } = useShell();
  const { device, glyphDevice } = useInputDevice();

  const [shelfCounts, setShelfCounts] = useState<Record<string, number>>({});
  const [activeShelf, setActiveShelf] = useState<string>(sessionMemory.activeShelf);

  const visibleShelves = useMemo(() => {
    if (Object.keys(shelfCounts).length === 0) {
      return DEFAULT_SHELVES;
    }
    return DEFAULT_SHELVES.filter(
      (s) => s === 'All songs' || s === activeShelf || (shelfCounts[s] ?? 0) > 0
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

  const [focusedIndex, setFocusedIndex] = useState<number>(sessionMemory.focusedIndex);
  const [focusedCol, setFocusedCol] = useState<number>(sessionMemory.focusedCol);
  const [focusedZone, setFocusedZone] = useState<'grid' | 'topline'>('grid');
  const [focusedTopLineItem, setFocusedTopLineItem] = useState<number>(0);
  const [scrollOffset, setScrollOffset] = useState<number>(sessionMemory.scrollOffset);
  const [flashLabel, setFlashLabel] = useState<string | null>(null);
  const [isSearchOpen, setIsSearchOpen] = useState<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [songDetail, setSongDetail] = useState<SongDetail | null>(null);
  const [isScanning, setIsScanning] = useState<boolean>(false);
  const [isFastScrolling, setIsFastScrolling] = useState<boolean>(false);

  const flashTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const scrollEndTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const gridContainerRef = useRef<HTMLDivElement | null>(null);
  const fetchingPagesRef = useRef<Set<number>>(new Set());
  const isRestoringOnMountRef = useRef<boolean>(true);

  const triggerFlash = useCallback((label: string) => {
    setFlashLabel(label);
    if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
    flashTimerRef.current = setTimeout(() => {
      setFlashLabel(null);
    }, 500);
  }, []);

  // Grid layout calculation
  // Stage reference width 1920, content width 1728
  // Grid viewport width = 1224 px
  const layout = useMemo(() => {
    const numCols = isSectioned ? 5 : 6;
    const tw = isSectioned ? 192 : 180;
    const th = tw + 74;
    const gx = 28;
    const gy = 40;
    const rh = th + gy;
    const gutWidth = isSectioned ? 150 : 0;
    const dividerHeight = 78;

    const rows: VirtualRow[] = [];
    const secs: GridSection[] = [];

    let currentY = 10;

    if (!isSectioned) {
      const totalRows = Math.ceil(totalSongs / numCols);
      for (let r = 0; r < totalRows; r++) {
        const startIndex = r * numCols;
        const count = Math.min(numCols, totalSongs - startIndex);
        rows.push({
          rowIndex: r,
          y: currentY,
          sectionIndex: -1,
          startIndex,
          count,
        });
        currentY += (r < totalRows - 1) ? rh : th;
      }
    } else {
      sections.forEach((sec, sIdx) => {
        if (sIdx > 0) {
          currentY += dividerHeight;
        }
        const secFirstRow = rows.length;
        const secRows = Math.ceil(sec.count / numCols);

        secs.push({
          label: sec.label,
          y: currentY,
          firstIndex: sec.offset,
          count: sec.count,
          firstRowIndex: secFirstRow,
          rowCount: secRows,
        });

        for (let r = 0; r < secRows; r++) {
          const startIndex = sec.offset + r * numCols;
          const count = Math.min(numCols, sec.count - r * numCols);
          rows.push({
            rowIndex: rows.length,
            y: currentY,
            sectionIndex: sIdx,
            startIndex,
            count,
          });
          currentY += (r < secRows - 1) ? rh : th;
        }
      });
    }

    const totalHeight = currentY + 16;

    return {
      rows,
      sections: secs,
      totalHeight,
      numCols,
      tw,
      th,
      gx,
      gy,
      rh,
      gutWidth,
    };
  }, [totalSongs, sections, isSectioned]);

  const { rows, sections: gridSections, totalHeight, numCols, tw, th, gx, rh, gutWidth } = layout;

  // Helper to get row, col, x, y for any song index
  const getSongPosition = useCallback(
    (songIdx: number): { row: number; col: number; x: number; y: number } | null => {
      if (songIdx < 0 || songIdx >= totalSongs) return null;
      if (!isSectioned) {
        const row = Math.floor(songIdx / numCols);
        const col = songIdx % numCols;
        const r = rows[row];
        if (!r) return null;
        return {
          row,
          col,
          x: 2 + col * (tw + gx),
          y: r.y,
        };
      }

      // Sectioned: binary search section
      let low = 0;
      let high = gridSections.length - 1;
      let targetSec: GridSection | null = null;
      while (low <= high) {
        const mid = (low + high) >> 1;
        const s = gridSections[mid];
        if (songIdx < s.firstIndex) {
          high = mid - 1;
        } else if (songIdx >= s.firstIndex + s.count) {
          low = mid + 1;
        } else {
          targetSec = s;
          break;
        }
      }

      if (!targetSec) return null;

      const relIndex = songIdx - targetSec.firstIndex;
      const rowInSec = Math.floor(relIndex / numCols);
      const col = relIndex % numCols;
      const rowIndex = targetSec.firstRowIndex + rowInSec;
      const r = rows[rowIndex];
      if (!r) return null;

      return {
        row: rowIndex,
        col,
        x: gutWidth + col * (tw + gx),
        y: r.y,
      };
    },
    [totalSongs, isSectioned, numCols, rows, tw, gx, gutWidth, gridSections]
  );

  // Update session memory on changes
  useEffect(() => {
    sessionMemory.activeShelf = activeShelf;
    sessionMemory.activeSort = currentSort;
    sessionMemory.focusedIndex = focusedIndex;
    sessionMemory.focusedCol = focusedCol;
    sessionMemory.scrollOffset = scrollOffset;
    sessionMemory.focusedSongId = songMap.get(focusedIndex)?.id || null;
  }, [activeShelf, currentSort, focusedIndex, focusedCol, scrollOffset, songMap]);

  // Adjust sort when shelf switches to/from Recently played
  useEffect(() => {
    if (activeShelf === 'Recently played' && currentSort === 'Relevance') {
      const lpIdx = availableSorts.indexOf('Last played');
      if (lpIdx >= 0) setActiveSortIndex(lpIdx);
    } else if (activeShelf !== 'Recently played' && currentSort === 'Last played') {
      setActiveSortIndex(0);
    }
  }, [activeShelf, currentSort, availableSorts]);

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
        setFocusedIndex(restoredIdx);
        setScrollOffset(sessionMemory.scrollOffset);
      } else {
        setFocusedIndex(0);
        setScrollOffset(0);
      }
    } catch (e) {
      console.warn('Failed to query library:', e);
    }
  }, [activeShelf, currentSort, isSectioned]);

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

  useEffect(() => {
    return () => {
      if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
      if (scrollEndTimerRef.current) clearTimeout(scrollEndTimerRef.current);
    };
  }, []);

  // Virtualization window calculation
  const { minRow, maxRow, visibleSongIndices, visibleSections } = useMemo(() => {
    if (rows.length === 0 || totalSongs === 0) {
      return { minRow: 0, maxRow: 0, visibleSongIndices: [], visibleSections: [] };
    }

    const startY = Math.max(0, scrollOffset - OVERSCAN_PX);
    const endY = scrollOffset + VIEWPORT_HEIGHT + OVERSCAN_PX;

    let minR = 0;
    let maxR = rows.length - 1;

    let l = 0;
    let h = rows.length - 1;
    while (l <= h) {
      const m = (l + h) >> 1;
      if (rows[m].y + rh >= startY) {
        minR = m;
        h = m - 1;
      } else {
        l = m + 1;
      }
    }

    l = minR;
    h = rows.length - 1;
    while (l <= h) {
      const m = (l + h) >> 1;
      if (rows[m].y <= endY) {
        maxR = m;
        l = m + 1;
      } else {
        h = m - 1;
      }
    }

    const indices: number[] = [];
    for (let r = minR; r <= maxR; r++) {
      const row = rows[r];
      for (let c = 0; c < row.count; c++) {
        indices.push(row.startIndex + c);
      }
    }

    // Always include focusedIndex so focus ring is never lost
    if (focusedIndex >= 0 && focusedIndex < totalSongs && !indices.includes(focusedIndex)) {
      indices.push(focusedIndex);
    }

    const vSecs = gridSections.filter((sec) => {
      const secEndY = sec.y + sec.rowCount * rh;
      return secEndY >= startY && sec.y <= endY;
    });

    return {
      minRow: minR,
      maxRow: maxR,
      visibleSongIndices: indices,
      visibleSections: vSecs,
    };
  }, [rows, totalSongs, scrollOffset, rh, focusedIndex, gridSections]);

  // On-demand page fetching for visible / needed items
  useEffect(() => {
    if (totalSongs === 0) return;

    const neededPages = new Set<number>();
    visibleSongIndices.forEach((idx) => {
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
  }, [visibleSongIndices, totalSongs, activeShelf, currentSort, songMap]);

  // Focused song
  const focusedSong = songMap.get(focusedIndex) || null;

  // Track preview for focused song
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

  const { isPlaying: isPreviewPlaying, progress: previewProgress } = useAudioPreview(previewTrack, {
    enabled: !isSearchOpen,
    debounceMs: 600,
    isScrolling: isFastScrolling,
  });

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

  const getViewHeight = useCallback(
    () => (gridContainerRef.current?.clientHeight ?? VIEWPORT_HEIGHT + RING_BLEED) - RING_BLEED,
    []
  );

  // Adjust scroll when focusedIndex changes
  const adjustScroll = useCallback(
    (index: number) => {
      const pos = getSongPosition(index);
      if (!pos || rows.length === 0) return;
      const r = rows[pos.row];
      if (!r) return;

      // Keep the whole tile and its ring clear of the fades at both edges.
      const viewHeight = getViewHeight();
      setScrollOffset((prev) => {
        let next = prev;
        if (pos.row === 0) {
          next = 0;
        } else {
          if (r.y + th + BOTTOM_FADE > next + viewHeight) {
            next = r.y + th + BOTTOM_FADE - viewHeight;
          }
          if (r.y - TOP_FADE_END - RING_OUTSET < next) {
            next = Math.max(0, r.y - TOP_FADE_END - RING_OUTSET);
          }
        }
        return next;
      });
    },
    [getSongPosition, getViewHeight, rows, th]
  );

  // Hover moves logical focus but never scrolls; with the mouse, the wheel does that.
  useEffect(() => {
    if (device === 'mouse') return;
    adjustScroll(focusedIndex);
  }, [focusedIndex, adjustScroll, device]);

  // Cycle Sort
  const cycleSort = useCallback(() => {
    const nextIdx = (activeSortIndex + 1) % availableSorts.length;
    setActiveSortIndex(nextIdx);
    const label = availableSorts[nextIdx];
    triggerFlash(label);
    setFocusedIndex(0);
    setFocusedCol(0);
    setScrollOffset(0);
    setFocusedZone('grid');
    sessionMemory.activeSort = label;
    sessionMemory.focusedIndex = 0;
    sessionMemory.focusedCol = 0;
    sessionMemory.scrollOffset = 0;
    sessionMemory.focusedSongId = null;
  }, [activeSortIndex, availableSorts, triggerFlash]);

  // Shelf switching
  const selectShelf = useCallback((shelf: string) => {
    setActiveShelf(shelf);
    setFocusedIndex(0);
    setFocusedCol(0);
    setScrollOffset(0);
    setFocusedZone('grid');
    sessionMemory.activeShelf = shelf;
    sessionMemory.focusedIndex = 0;
    sessionMemory.focusedCol = 0;
    sessionMemory.scrollOffset = 0;
    sessionMemory.focusedSongId = null;
  }, []);

  const prevShelf = useCallback(() => {
    const curIdx = visibleShelves.indexOf(activeShelf);
    if (curIdx > 0) {
      selectShelf(visibleShelves[curIdx - 1]);
    }
  }, [visibleShelves, activeShelf, selectShelf]);

  const nextShelf = useCallback(() => {
    const curIdx = visibleShelves.indexOf(activeShelf);
    if (curIdx >= 0 && curIdx < visibleShelves.length - 1) {
      selectShelf(visibleShelves[curIdx + 1]);
    }
  }, [visibleShelves, activeShelf, selectShelf]);

  // Toggle favorite
  const toggleFavorite = useCallback(
    async (song?: SongSummary) => {
      const target = song || focusedSong;
      if (!target) return;
      const nextVal = !target.is_favorite;
      const targetId = target.id;

      try {
        await apiSetFavorite(targetId, nextVal);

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
    [focusedSong, activeShelf, reloadLibrary]
  );

  // Sing song (opens get-ready)
  const handleSingSong = useCallback(
    (song?: SongSummary) => {
      const target = song || focusedSong;
      if (!target) return;
      if (target.broken_reason) {
        addToast('This song cannot be played: broken or missing files', { type: 'error' });
        return;
      }
      sessionMemory.lastSungSongId = target.id;
      sessionMemory.focusedSongId = target.id;
      sessionMemory.activeShelf = activeShelf;
      sessionMemory.activeSort = currentSort;
      sessionMemory.focusedIndex = focusedIndex;
      sessionMemory.focusedCol = focusedCol;
      sessionMemory.scrollOffset = scrollOffset;
      openGetReady(target.id, target);
    },
    [focusedSong, openGetReady, addToast, activeShelf, currentSort, focusedIndex, focusedCol, scrollOffset]
  );

  // Random song
  const handleRandom = useCallback(async () => {
    if (totalSongs === 0) return;
    const shelfId = SHELF_TO_ID[activeShelf] || 'all';
    const sortId = SORT_TO_ID[currentSort] || 'relevance';

    try {
      const randomId = await getLibraryRandomSong(shelfId, focusedSong?.id || null);
      if (randomId) {
        const pos = await getLibrarySongPosition({ song_id: randomId, shelf: shelfId, sort: sortId });
        if (pos !== null && pos !== undefined && pos >= 0 && pos < totalSongs) {
          setFocusedIndex(pos);
          const p = getSongPosition(pos);
          if (p) setFocusedCol(p.col);
          setFocusedZone('grid');
          adjustScroll(pos);
          return;
        }
      }
    } catch {
      // Fallback local random pick
    }

    const newIdx = Math.floor(Math.random() * totalSongs);
    setFocusedIndex(newIdx);
    const p = getSongPosition(newIdx);
    if (p) setFocusedCol(p.col);
    setFocusedZone('grid');
    adjustScroll(newIdx);
  }, [totalSongs, activeShelf, currentSort, focusedSong?.id, getSongPosition, adjustScroll]);

  // Section / Page jumps
  const jumpSection = useCallback(
    (dir: number) => {
      if (!isSectioned || gridSections.length === 0) {
        // Relevance / no sections: page jump (2 rows)
        const pos = getSongPosition(focusedIndex);
        if (!pos) return;
        const targetRow = Math.max(0, Math.min(rows.length - 1, pos.row + dir * 2));
        const r = rows[targetRow];
        if (r && r.count > 0) {
          const col = Math.min(focusedCol, r.count - 1);
          const targetSongIndex = r.startIndex + col;
          setFocusedIndex(targetSongIndex);
          setFocusedCol(col);
          setFocusedZone('grid');
        }
        return;
      }

      // Section jump
      let curSec = 0;
      gridSections.forEach((s, idx) => {
        if (s.firstIndex <= focusedIndex) curSec = idx;
      });
      const nextSec = Math.max(0, Math.min(gridSections.length - 1, curSec + dir));
      const targetSongIndex = gridSections[nextSec].firstIndex;
      setFocusedIndex(targetSongIndex);
      const pos = getSongPosition(targetSongIndex);
      if (pos) setFocusedCol(pos.col);
      setFocusedZone('grid');
      triggerFlash(gridSections[nextSec].label);
    },
    [isSectioned, gridSections, getSongPosition, focusedIndex, rows, focusedCol, triggerFlash]
  );

  // Total top-line items count: visible shelves (N), Sort (1), Search (1), Gear (1)
  const totalTopLineItems = visibleShelves.length + 3;

  // Move Actions (directional)
  const handleNavigate = useCallback(
    (direction: 'up' | 'down' | 'left' | 'right') => {
      if (focusedZone === 'topline') {
        if (direction === 'left') {
          setFocusedTopLineItem((prev) => Math.max(0, prev - 1));
        } else if (direction === 'right') {
          setFocusedTopLineItem((prev) => Math.min(totalTopLineItems - 1, prev + 1));
        } else if (direction === 'down') {
          setFocusedZone('grid');
        }
        return;
      }

      // Inside grid
      const pos = getSongPosition(focusedIndex);
      if (!pos || rows.length === 0) return;

      if (direction === 'left') {
        if (pos.col > 0) {
          setFocusedIndex(focusedIndex - 1);
          setFocusedCol(pos.col - 1);
        }
      } else if (direction === 'right') {
        const curRow = rows[pos.row];
        if (curRow && pos.col < curRow.count - 1) {
          setFocusedIndex(focusedIndex + 1);
          setFocusedCol(pos.col + 1);
        }
      } else if (direction === 'up') {
        if (pos.row === 0) {
          // Up from any column of the top row reaches Search
          setFocusedZone('topline');
          setFocusedTopLineItem(visibleShelves.length + 1);
        } else {
          const prevRow = rows[pos.row - 1];
          if (prevRow) {
            const targetCol = Math.min(focusedCol, prevRow.count - 1);
            setFocusedIndex(prevRow.startIndex + targetCol);
          }
        }
      } else if (direction === 'down') {
        if (pos.row < rows.length - 1) {
          const nextRow = rows[pos.row + 1];
          if (nextRow) {
            const targetCol = Math.min(focusedCol, nextRow.count - 1);
            setFocusedIndex(nextRow.startIndex + targetCol);
          }
        }
      }
    },
    [focusedZone, totalTopLineItems, visibleShelves.length, getSongPosition, focusedIndex, rows, focusedCol]
  );

  // Action Registrations
  useAction('move', (dir) => handleNavigate(dir), { scope: 'screen' });

  useAction(
    'confirm',
    () => {
      if (focusedZone === 'topline') {
        if (focusedTopLineItem < visibleShelves.length) {
          selectShelf(visibleShelves[focusedTopLineItem]);
        } else if (focusedTopLineItem === visibleShelves.length) {
          cycleSort();
        } else if (focusedTopLineItem === visibleShelves.length + 1) {
          setIsSearchOpen(true);
        } else if (focusedTopLineItem === visibleShelves.length + 2) {
          openTab('settings');
        }
      } else {
        handleSingSong();
      }
    },
    { scope: 'screen' }
  );

  useAction(
    'back',
    () => {
      if (focusedZone === 'topline') {
        setFocusedZone('grid');
      }
    },
    { scope: 'screen' }
  );

  useAction('secondary', () => toggleFavorite(), { scope: 'screen' });
  useAction('search', () => setIsSearchOpen(true), { scope: 'screen' });
  useAction('options', () => cycleSort(), { scope: 'screen' });
  useAction('random', () => handleRandom(), { scope: 'screen' });
  useAction('menu', () => handleRandom(), { scope: 'screen' });
  useAction('prev', () => prevShelf(), { scope: 'screen' });
  useAction('next', () => nextShelf(), { scope: 'screen' });
  useAction('jumpPrev', () => jumpSection(-1), { scope: 'screen' });
  useAction('jumpNext', () => jumpSection(1), { scope: 'screen' });

  // Wheel scrolling
  const handleWheel = (e: React.WheelEvent) => {
    setIsFastScrolling(true);
    if (scrollEndTimerRef.current) clearTimeout(scrollEndTimerRef.current);
    scrollEndTimerRef.current = setTimeout(() => {
      setIsFastScrolling(false);
    }, 400);

    setScrollOffset((prev) => {
      const maxScroll = Math.max(0, totalHeight + BOTTOM_FADE - getViewHeight());
      return Math.max(0, Math.min(maxScroll, prev + e.deltaY));
    });
  };

  const jumpLabel = isSectioned
    ? currentSort.includes('A–Z')
      ? 'A–Z'
      : currentSort.includes('first')
      ? 'Decade'
      : 'Section'
    : 'Page';

  const jumpKeys = glyphDevice === 'key' ? ['PgUp', 'PgDn'] : ['LT', 'RT'];

  const hints: Hint[] =
    focusedZone === 'topline'
      ? [
          { action: 'confirm', label: 'Select' },
          { action: 'search', label: 'Search' },
          { action: 'random', label: 'Random', onClick: handleRandom },
          { action: 'options', label: 'Sort' },
        ]
      : [
          { action: 'confirm', label: 'Sing' },
          { action: 'secondary', label: 'Favorite' },
          { action: 'search', label: 'Search' },
          { action: 'random', label: 'Random', onClick: handleRandom },
          { action: 'options', label: 'Sort' },
          { keys: jumpKeys, label: jumpLabel },
        ];

  if (typeof window !== 'undefined') {
    (window as any).__libraryState = {
      shelfIndex: visibleShelves.indexOf(activeShelf),
      activeShelf,
      sortIndex: SORT_STOPS.indexOf(currentSort),
      currentSort,
      totalSongs,
      renderedTilesCount: visibleSongIndices.length,
      songMap,
      songs: Array.from(songMap.values()),
      focusedIndex,
      focusedCol,
      focusedZone,
      focusedTopLineItem,
      handleSingSong,
      handleRandom,
      cycleSort,
      selectShelf,
    };
  }

  // Top line render
  const renderTopLine = () => (
    <div
      style={{
        width: '100%',
        height: 52,
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
      }}
    >
      <ShelfBar
        shelves={visibleShelves}
        activeShelf={activeShelf}
        onSelectShelf={selectShelf}
        focusedShelf={
          focusedZone === 'topline' && focusedTopLineItem < visibleShelves.length
            ? visibleShelves[focusedTopLineItem]
            : null
        }
      />
      <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
        {/* Sort Button */}
        <button
          type="button"
          data-action="sort"
          data-focus-id="topline-sort"
          className={cx(
            'ah-topline-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === visibleShelves.length &&
              'ah-focused'
          )}
          onClick={cycleSort}
          aria-label={`Sort: ${currentSort}`}
        >
          <Icon name="sort" size={24} />
          <span>{currentSort}</span>
        </button>

        {/* Search Button */}
        <button
          type="button"
          data-action="search"
          data-focus-id="topline-search"
          className={cx(
            'ah-topline-icon-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === visibleShelves.length + 1 &&
              'ah-focused'
          )}
          onClick={() => setIsSearchOpen(true)}
          aria-label="Search"
        >
          <Icon name="search" size={28} />
        </button>

        {/* Settings Button */}
        <button
          type="button"
          data-action="settings"
          data-focus-id="topline-settings"
          className={cx(
            'ah-topline-icon-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === visibleShelves.length + 2 &&
              'ah-focused'
          )}
          onClick={() => openTab('settings')}
          aria-label="Settings"
        >
          <Icon name="gear" size={28} />
        </button>
      </div>
    </div>
  );

  const topFade =
    scrollOffset > 0
      ? `transparent 0, transparent ${RING_BLEED + 24}px, #000 ${RING_BLEED + TOP_FADE_END}px`
      : '#000 0';
  const maskStyle = `linear-gradient(to bottom, ${topFade}, #000 calc(100% - ${BOTTOM_FADE}px), transparent 100%)`;

  const prefersReducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;

  return (
    <div className="w-full h-full relative" data-screen-type="new-stage">
      {/* Full-window screen color background */}
      <ScreenColor color={focusedSong?.screen_color || null} />

      <Screen variant="library" topLine={renderTopLine()} hints={hints}>
        <div className="w-full h-full relative">
          {/* Grid Viewport */}
          <div
            ref={gridContainerRef}
            id="view"
            data-ring-bleed
            onWheel={handleWheel}
            style={{
              position: 'absolute',
              left: -RING_BLEED,
              top: -RING_BLEED,
              width: 1224 + RING_BLEED * 2,
              height: `calc(100% + ${RING_BLEED}px)`,
              overflow: 'hidden',
              WebkitMaskImage: maskStyle,
              maskImage: maskStyle,
            }}
          >
            <div
              id="content"
              style={{
                position: 'absolute',
                left: RING_BLEED,
                top: RING_BLEED,
                width: 1224,
                height: totalHeight,
                transform: `translateY(-${scrollOffset}px)`,
                transition: prefersReducedMotion ? 'none' : 'transform 200ms cubic-bezier(.2,.8,.2,1)',
              }}
            >
              {totalSongs === 0 ? (
                <div
                  style={{
                    display: 'flex',
                    alignItems: 'center',
                    justifyContent: 'center',
                    height: 400,
                    fontSize: 24,
                    color: 'var(--ink-muted)',
                  }}
                >
                  {isScanning
                    ? 'Scanning songs...'
                    : activeShelf === 'All songs'
                    ? 'No songs found'
                    : 'No songs in this shelf'}
                </div>
              ) : (
                <>
                  {/* Virtualized Section labels and dividers */}
                  {isSectioned &&
                    visibleSections.map((sec, sIdx) => (
                      <React.Fragment key={`sec-${sec.label}-${sec.firstIndex}`}>
                        {sec.firstIndex > 0 && (
                          <SectionDivider top={sec.y - 40} width={1220} style={{ left: 0 }} />
                        )}
                        <SectionLabel label={sec.label} top={sec.y} width={140} style={{ left: 0 }} />
                      </React.Fragment>
                    ))}

                  {/* Virtualized Song Tiles */}
                  {visibleSongIndices.map((idx) => {
                    const pos = getSongPosition(idx);
                    if (!pos) return null;
                    const song = songMap.get(idx);
                    const isFoc = focusedZone === 'grid' && focusedIndex === idx;

                    return (
                      <div
                        key={`tile-${idx}`}
                        data-tile-index={idx}
                        data-song-id={song?.id}
                        style={{
                          position: 'absolute',
                          left: pos.x,
                          top: pos.y,
                          width: tw,
                        }}
                      >
                        {song ? (
                          <SongTile
                            song={song}
                            focused={isFoc}
                            width={tw}
                            onClick={() => {
                              setFocusedIndex(idx);
                              setFocusedCol(pos.col);
                              setFocusedZone('grid');
                              handleSingSong(song);
                            }}
                            onMouseEnter={() => {
                              if (device === 'mouse') {
                                setFocusedIndex(idx);
                                setFocusedCol(pos.col);
                              }
                            }}
                            onToggleFavorite={() => toggleFavorite(song)}
                          />
                        ) : (
                          <div
                            className="ah-tile-skeleton"
                            style={{
                              width: tw,
                              height: tw + 74,
                              borderRadius: 'var(--radius-lg, 18px)',
                              backgroundColor: 'rgba(255, 255, 255, 0.04)',
                            }}
                          />
                        )}
                      </div>
                    );
                  })}
                </>
              )}
            </div>
          </div>

          {/* Song Detail Card */}
          <SongDetailCard
            song={focusedSong}
            detail={songDetail}
            bestScore={songDetail?.best_score}
            previewProgress={previewProgress}
            isPlayingPreview={isPreviewPlaying}
          />

          {/* Jump / Sort Flash Label */}
          <JumpFlash label={flashLabel} />
        </div>
      </Screen>

      {/* QuickJumpOverlay for search */}
      <QuickJumpOverlay
        isOpen={isSearchOpen}
        onClose={() => setIsSearchOpen(false)}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        onSelectLetter={(letter) => {
          setIsSearchOpen(false);
          if (letter === '#') {
            const sec = gridSections.find((s) => s.label === '#');
            if (sec) {
              setFocusedIndex(sec.firstIndex);
              adjustScroll(sec.firstIndex);
              setFocusedZone('grid');
            }
          } else {
            const sec = gridSections.find((s) => s.label.toUpperCase() === letter.toUpperCase());
            if (sec) {
              setFocusedIndex(sec.firstIndex);
              adjustScroll(sec.firstIndex);
              setFocusedZone('grid');
            }
          }
        }}
        totalMatches={totalSongs}
      />
    </div>
  );
}
