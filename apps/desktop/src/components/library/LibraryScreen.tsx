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

interface GridRow {
  y: number;
  items: { col: number; songIndex: number }[];
  sectionIndex: number;
}

interface GridSection {
  label: string;
  y: number;
  firstIndex: number;
}

export function LibraryScreen() {
  const { openGetReady, openTab, addToast } = useShell();
  const { device } = useInputDevice();

  const [shelves, setShelves] = useState<string[]>(DEFAULT_SHELVES);
  const [activeShelf, setActiveShelf] = useState<string>('All songs');
  const [activeSortIndex, setActiveSortIndex] = useState<number>(0);
  const [songs, setSongs] = useState<SongSummary[]>([]);
  const [sections, setSections] = useState<LibrarySection[]>([]);
  const [focusedIndex, setFocusedIndex] = useState<number>(0);
  const [focusedCol, setFocusedCol] = useState<number>(0);
  const [focusedZone, setFocusedZone] = useState<'grid' | 'topline'>('grid');
  const [focusedTopLineItem, setFocusedTopLineItem] = useState<number>(0);
  const [scrollOffset, setScrollOffset] = useState<number>(0);
  const [flashLabel, setFlashLabel] = useState<string | null>(null);
  const [isSearchOpen, setIsSearchOpen] = useState<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>('');
  const [songDetail, setSongDetail] = useState<SongDetail | null>(null);
  const [isScanning, setIsScanning] = useState<boolean>(false);
  const [isFastScrolling, setIsFastScrolling] = useState<boolean>(false);

  const flashTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const scrollEndTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const gridContainerRef = useRef<HTMLDivElement | null>(null);

  const availableSorts = useMemo(() => {
    if (activeShelf === 'Recently played') {
      return ['Last played', ...SORT_STOPS];
    }
    return SORT_STOPS;
  }, [activeShelf]);

  const currentSort = availableSorts[activeSortIndex % availableSorts.length] || 'Relevance';
  const isSectioned = currentSort !== 'Relevance' && currentSort !== 'Last played';

  const triggerFlash = useCallback((label: string) => {
    setFlashLabel(label);
    if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
    flashTimerRef.current = setTimeout(() => {
      setFlashLabel(null);
    }, 300);
  }, []);

  // Load shelves & initial songs
  const reloadLibrary = useCallback(async () => {
    const shelfId = SHELF_TO_ID[activeShelf] || 'all';
    const sortId = SORT_TO_ID[currentSort] || 'relevance';

    try {
      const res = await queryLibrary({
        shelf: shelfId,
        sort: sortId,
        text: null,
        offset: 0,
        limit: 10000,
      });
      setSongs(res.songs || []);

      if (isSectioned) {
        const secs = await getLibrarySections({ shelf: shelfId, sort: sortId, text: null }).catch(() => []);
        setSections(secs || []);
      } else {
        setSections([]);
      }
    } catch (e) {
      console.warn('Failed to query library:', e);
    }
  }, [activeShelf, currentSort, isSectioned]);

  useEffect(() => {
    reloadLibrary();
  }, [reloadLibrary]);

  // Load shelves list
  useEffect(() => {
    getLibraryShelves().then((sh) => {
      if (sh && sh.length > 0) {
        // Keep known standard order but verify
        setShelves(DEFAULT_SHELVES);
      }
    }).catch(() => {});
  }, []);

  // Listen to scan progress to reload on scan completion
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    events.libraryScanProgress.listen((e) => {
      if (e.payload) {
        setIsScanning(!e.payload.done);
        if (e.payload.done) {
          reloadLibrary();
        }
      }
    }).then((fn) => {
      unlisten = fn;
    }).catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [reloadLibrary]);

  useEffect(() => {
    return () => {
      if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
    };
  }, []);

  // Focused song
  const focusedSong = songs[focusedIndex] || null;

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
    getLibrarySong(focusedSong.id).then((det) => {
      if (!cancelled) setSongDetail(det);
    }).catch(() => {
      if (!cancelled) setSongDetail(null);
    });
    return () => {
      cancelled = true;
    };
  }, [focusedSong?.id]);

  // Layout calculation
  // Stage reference width 1920, content width 1728
  // Grid viewport width = 1224 px, available width with 10px safety margins = 1204 px
  const { gridRows, gridSections, songPositions, totalHeight, cols, tileWidth, gapX, gut } = useMemo(() => {
    const availWidth = 1204;
    const gutWidth = isSectioned ? 140 : 0;
    const tw = isSectioned ? 188 : 176;
    const gx = 24;
    const gy = 40;
    const th = tw + 74;
    const rh = th + gy;
    const numCols = Math.max(1, Math.floor((availWidth - gutWidth + gx) / (tw + gx)));

    const rows: GridRow[] = [];
    const secs: GridSection[] = [];
    const positions: { row: number; col: number; x: number; y: number }[] = [];

    let currentY = 10;

    if (!isSectioned) {
      for (let j = 0; j < songs.length; j += numCols) {
        const rowItems: { col: number; songIndex: number }[] = [];
        const rowIndex = rows.length;
        const rowSongs = songs.slice(j, j + numCols);
        rowSongs.forEach((_, colIdx) => {
          const songIdx = j + colIdx;
          rowItems.push({ col: colIdx, songIndex: songIdx });
          positions[songIdx] = {
            row: rowIndex,
            col: colIdx,
            x: 10 + gutWidth + colIdx * (tw + gx),
            y: currentY,
          };
        });
        rows.push({ y: currentY, items: rowItems, sectionIndex: -1 });
        currentY += (j + numCols < songs.length) ? rh : th;
      }
    } else {
      // Build sections from backend or fallback to group by first character
      let rawSecs: { label: string; firstIndex: number; count: number }[] = [];
      if (sections.length > 0) {
        rawSecs = sections.map((s) => ({ label: s.label, firstIndex: s.offset, count: s.count }));
      } else {
        // Fallback local grouping
        let currentLabel: string | null = null;
        songs.forEach((s, idx) => {
          const key = currentSort.includes('Artist') ? s.artist : s.title;
          const clean = key.replace(/^(the|a) /i, '');
          const c = (clean[0] || '#').toUpperCase();
          const lab = /[A-Z]/.test(c) ? c : '#';
          if (lab !== currentLabel) {
            rawSecs.push({ label: lab, firstIndex: idx, count: 0 });
            currentLabel = lab;
          }
          rawSecs[rawSecs.length - 1].count++;
        });
      }

      rawSecs.forEach((sec, secIdx) => {
        if (secIdx > 0) {
          currentY += 38; // space before divider
          currentY += 2; // divider line
          currentY += 38; // space after divider
        }
        secs.push({ label: sec.label, y: currentY, firstIndex: sec.firstIndex });

        const secSongs = songs.slice(sec.firstIndex, sec.firstIndex + sec.count);
        for (let j = 0; j < secSongs.length; j += numCols) {
          const rowItems: { col: number; songIndex: number }[] = [];
          const rowIndex = rows.length;
          const chunk = secSongs.slice(j, j + numCols);
          chunk.forEach((_, colIdx) => {
            const songIdx = sec.firstIndex + j + colIdx;
            rowItems.push({ col: colIdx, songIndex: songIdx });
            positions[songIdx] = {
              row: rowIndex,
              col: colIdx,
              x: 10 + gutWidth + colIdx * (tw + gx),
              y: currentY,
            };
          });
          rows.push({ y: currentY, items: rowItems, sectionIndex: secIdx });
          currentY += (j + numCols < secSongs.length) ? rh : th;
        }
      });
    }

    return {
      gridRows: rows,
      gridSections: secs,
      songPositions: positions,
      totalHeight: currentY + 16,
      cols: numCols,
      tileWidth: tw,
      gapX: gx,
      gut: gutWidth,
    };
  }, [songs, sections, isSectioned, currentSort]);

  // Adjust scroll when focusedIndex changes
  const adjustScroll = useCallback((index: number) => {
    const pos = songPositions[index];
    if (!pos || gridRows.length === 0) return;
    const r = gridRows[pos.row];
    if (!r) return;

    const viewportHeight = 800;
    setScrollOffset((prev) => {
      let next = prev;
      if (pos.row === 0) {
        next = 0;
      } else {
        if (r.y - 10 < next) {
          next = Math.max(0, r.y - 10);
        }
        if (r.y + (tileWidth + 74) + 16 > next + viewportHeight) {
          next = r.y + (tileWidth + 74) + 16 - viewportHeight;
        }
      }
      return next;
    });
  }, [songPositions, gridRows, tileWidth]);

  useEffect(() => {
    adjustScroll(focusedIndex);
  }, [focusedIndex, adjustScroll]);

  // Cycle Sort
  const cycleSort = useCallback(() => {
    const nextIdx = (activeSortIndex + 1) % availableSorts.length;
    setActiveSortIndex(nextIdx);
    const label = availableSorts[nextIdx];
    triggerFlash(label);
    setFocusedIndex(0);
    setFocusedCol(0);
    setScrollOffset(0);
  }, [activeSortIndex, availableSorts, triggerFlash]);

  // Shelf switching
  const selectShelf = useCallback((shelf: string) => {
    setActiveShelf(shelf);
    setFocusedIndex(0);
    setFocusedCol(0);
    setScrollOffset(0);
    setFocusedZone('grid');
  }, []);

  const prevShelf = useCallback(() => {
    const curIdx = shelves.indexOf(activeShelf);
    if (curIdx > 0) {
      selectShelf(shelves[curIdx - 1]);
    }
  }, [shelves, activeShelf, selectShelf]);

  const nextShelf = useCallback(() => {
    const curIdx = shelves.indexOf(activeShelf);
    if (curIdx >= 0 && curIdx < shelves.length - 1) {
      selectShelf(shelves[curIdx + 1]);
    }
  }, [shelves, activeShelf, selectShelf]);

  // Toggle favorite on focused song
  const toggleFavorite = useCallback(async (song?: SongSummary) => {
    const target = song || focusedSong;
    if (!target) return;
    const nextVal = !target.is_favorite;
    try {
      await apiSetFavorite(target.id, nextVal);
      setSongs((prev) =>
        prev.map((s) => (s.id === target.id ? { ...s, is_favorite: nextVal } : s))
      );
    } catch (e) {
      console.warn('Failed to set favorite:', e);
    }
  }, [focusedSong]);

  // Sing song (opens get-ready)
  const handleSingSong = useCallback((song?: SongSummary) => {
    const target = song || focusedSong;
    if (!target) return;
    if (target.broken_reason) {
      addToast('This song cannot be played: broken or missing files', { type: 'error' });
      return;
    }
    openGetReady(target.id, target);
  }, [focusedSong, openGetReady, addToast]);

  // Random song
  const handleRandom = useCallback(() => {
    if (songs.length === 0) return;
    const valid = songs.filter((s, idx) => idx !== focusedIndex && !s.broken_reason);
    const pick = valid.length > 0 ? valid[Math.floor(Math.random() * valid.length)] : songs[0];
    const newIdx = songs.indexOf(pick);
    if (newIdx >= 0) {
      setFocusedIndex(newIdx);
      const pos = songPositions[newIdx];
      if (pos) setFocusedCol(pos.col);
      setFocusedZone('grid');
    }
  }, [songs, focusedIndex, songPositions]);

  // Section / Page jumps
  const jumpSection = useCallback((dir: number) => {
    if (!isSectioned || gridSections.length === 0) {
      // Relevance / no sections: page jump (2 rows)
      const pos = songPositions[focusedIndex];
      if (!pos) return;
      const targetRow = Math.max(0, Math.min(gridRows.length - 1, pos.row + dir * 2));
      const r = gridRows[targetRow];
      if (r && r.items.length > 0) {
        let best = r.items[0];
        r.items.forEach((it) => {
          if (Math.abs(it.col - focusedCol) < Math.abs(best.col - focusedCol)) {
            best = it;
          }
        });
        setFocusedIndex(best.songIndex);
        setFocusedCol(best.col);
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
    const pos = songPositions[targetSongIndex];
    if (pos) setFocusedCol(pos.col);
    triggerFlash(gridSections[nextSec].label);
  }, [isSectioned, gridSections, songPositions, focusedIndex, gridRows, focusedCol, triggerFlash]);

  // Total top-line items count: shelves (N), Sort (1), Search (1), Gear (1)
  const totalTopLineItems = shelves.length + 3;

  // Move Actions (directional)
  const handleNavigate = useCallback((direction: 'up' | 'down' | 'left' | 'right') => {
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
    const pos = songPositions[focusedIndex];
    if (!pos || gridRows.length === 0) return;

    if (direction === 'left') {
      const curRow = gridRows[pos.row];
      const p = curRow.items.findIndex((it) => it.songIndex === focusedIndex);
      if (p > 0) {
        setFocusedIndex(curRow.items[p - 1].songIndex);
        setFocusedCol(curRow.items[p - 1].col);
      }
    } else if (direction === 'right') {
      const curRow = gridRows[pos.row];
      const p = curRow.items.findIndex((it) => it.songIndex === focusedIndex);
      if (p < curRow.items.length - 1) {
        setFocusedIndex(curRow.items[p + 1].songIndex);
        setFocusedCol(curRow.items[p + 1].col);
      }
    } else if (direction === 'up') {
      if (pos.row === 0) {
        // Go to search button on top line
        setFocusedZone('topline');
        setFocusedTopLineItem(shelves.length + 1); // Search button
      } else {
        const prevRow = gridRows[pos.row - 1];
        let best = prevRow.items[0];
        prevRow.items.forEach((it) => {
          if (Math.abs(it.col - focusedCol) < Math.abs(best.col - focusedCol)) {
            best = it;
          }
        });
        setFocusedIndex(best.songIndex);
      }
    } else if (direction === 'down') {
      if (pos.row < gridRows.length - 1) {
        const nextRow = gridRows[pos.row + 1];
        let best = nextRow.items[0];
        nextRow.items.forEach((it) => {
          if (Math.abs(it.col - focusedCol) < Math.abs(best.col - focusedCol)) {
            best = it;
          }
        });
        setFocusedIndex(best.songIndex);
      }
    }
  }, [focusedZone, focusedTopLineItem, totalTopLineItems, shelves.length, songPositions, focusedIndex, gridRows, focusedCol]);

  // Action Registrations
  useAction('move', (dir) => handleNavigate(dir), { scope: 'screen' });

  useAction('confirm', () => {
    if (focusedZone === 'topline') {
      if (focusedTopLineItem < shelves.length) {
        selectShelf(shelves[focusedTopLineItem]);
      } else if (focusedTopLineItem === shelves.length) {
        cycleSort();
      } else if (focusedTopLineItem === shelves.length + 1) {
        setIsSearchOpen(true);
      } else if (focusedTopLineItem === shelves.length + 2) {
        openTab('settings');
      }
    } else {
      handleSingSong();
    }
  }, { scope: 'screen' });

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
      const maxScroll = Math.max(0, totalHeight - 768);
      return Math.max(0, Math.min(maxScroll, prev + e.deltaY));
    });
  };

  // Keyboard shortcut fallback for 's', 'r', 'f' when not trapped
  useEffect(() => {
    const handleKey = (e: KeyboardEvent) => {
      if (isSearchOpen || (e.target as HTMLElement)?.tagName === 'INPUT') return;
      if (e.key === 's' || e.key === 'S') {
        e.preventDefault();
        cycleSort();
      } else if (e.key === 'r' || e.key === 'R') {
        e.preventDefault();
        handleRandom();
      } else if (e.key === 'PageUp') {
        e.preventDefault();
        jumpSection(-1);
      } else if (e.key === 'PageDown') {
        e.preventDefault();
        jumpSection(1);
      }
    };
    window.addEventListener('keydown', handleKey);
    return () => window.removeEventListener('keydown', handleKey);
  }, [isSearchOpen, cycleSort, handleRandom, jumpSection]);

  const jumpLabel = isSectioned
    ? currentSort.includes('A–Z')
      ? 'A–Z'
      : currentSort.includes('first')
      ? 'Decade'
      : 'Section'
    : 'Page';

  const hints: Hint[] =
    focusedZone === 'topline'
      ? [
          { action: 'confirm', label: 'Select' },
          { action: 'search', label: 'Search' },
          { action: 'random', label: 'Random' },
          { action: 'options', label: 'Sort' },
        ]
      : [
          { action: 'confirm', label: 'Sing' },
          { action: 'secondary', label: 'Favorite' },
          { action: 'search', label: 'Search' },
          { action: 'random', label: 'Random' },
          { action: 'options', label: 'Sort' },
          { action: 'jumpNext', label: jumpLabel },
        ];

  if (typeof window !== 'undefined') {
    (window as any).__libraryState = {
      shelfIndex: shelves.indexOf(activeShelf),
      activeShelf,
      sortIndex: SORT_STOPS.indexOf(currentSort),
      currentSort,
      songs,
      focusedIndex,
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
        shelves={shelves}
        activeShelf={activeShelf}
        onSelectShelf={selectShelf}
        focusedShelf={
          focusedZone === 'topline' && focusedTopLineItem < shelves.length
            ? shelves[focusedTopLineItem]
            : null
        }
      />
      <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
        {/* Sort Button */}
        <button
          type="button"
          data-action="sort"
          className={cx(
            'ah-topline-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === shelves.length &&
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
          className={cx(
            'ah-topline-icon-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === shelves.length + 1 &&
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
          className={cx(
            'ah-topline-icon-btn',
            'ah-int',
            focusedZone === 'topline' &&
              focusedTopLineItem === shelves.length + 2 &&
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
    scrollOffset > 0 ? 'transparent 0, transparent 24px, #000 48px' : '#000 0';
  const maskStyle = `linear-gradient(to bottom, ${topFade}, #000 calc(100% - 34px), transparent 100%)`;

  return (
    <div className="w-full h-full relative" data-screen-type="new-stage">
      {/* Full-window screen color background */}
      <ScreenColor color={focusedSong?.screen_color || null} />

      <Screen
        variant="library"
        topLine={renderTopLine()}
        hints={hints}
        hintEnd={
          device === 'mouse' ? (
            <button
              type="button"
              className="hover:text-white cursor-pointer"
              onClick={handleRandom}
              style={{ background: 'none', border: 'none', padding: 0, font: 'inherit', color: 'inherit' }}
            >
              Random
            </button>
          ) : undefined
        }
      >
        <div className="w-full h-full relative">
          {/* Grid Viewport */}
          <div
            ref={gridContainerRef}
            id="view"
            onWheel={handleWheel}
            style={{
              position: 'absolute',
              left: 0,
              top: 0,
              width: 1224,
              height: '100%',
              overflow: 'hidden',
              WebkitMaskImage: maskStyle,
              maskImage: maskStyle,
            }}
          >
            <div
              id="content"
              style={{
                position: 'absolute',
                left: 0,
                top: 0,
                width: 1224,
                height: totalHeight,
                transform: `translateY(-${scrollOffset}px)`,
                transition: 'transform 200ms cubic-bezier(.2,.8,.2,1)',
              }}
            >
              {songs.length === 0 ? (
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
                  {/* Section labels and dividers */}
                  {isSectioned &&
                    gridSections.map((sec, sIdx) => (
                      <React.Fragment key={`sec-${sec.label}-${sIdx}`}>
                        {sIdx > 0 && (
                          <SectionDivider top={sec.y - 40} width={1186} style={{ left: 10 }} />
                        )}
                        <SectionLabel label={sec.label} top={sec.y} width={120} style={{ left: 10 }} />
                      </React.Fragment>
                    ))}

                  {/* Song Tiles */}
                  {songs.map((song, idx) => {
                    const pos = songPositions[idx];
                    if (!pos) return null;
                    const isFoc = focusedZone === 'grid' && focusedIndex === idx;

                    return (
                      <div
                        key={song.id}
                        style={{
                          position: 'absolute',
                          left: pos.x,
                          top: pos.y,
                          width: tileWidth,
                        }}
                      >
                        <SongTile
                          song={song}
                          focused={isFoc}
                          width={tileWidth}
                          onClick={() => {
                            setFocusedIndex(idx);
                            setFocusedCol(pos.col);
                            setFocusedZone('grid');
                            handleSingSong(song);
                          }}
                          onMouseEnter={() => {
                            setFocusedIndex(idx);
                            setFocusedCol(pos.col);
                            setFocusedZone('grid');
                          }}
                          onToggleFavorite={() => toggleFavorite(song)}
                        />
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
            const idx = songs.findIndex((s) => !/^[A-Z]/i.test(s.title));
            if (idx >= 0) {
              setFocusedIndex(idx);
              setFocusedZone('grid');
            }
          } else {
            const idx = songs.findIndex((s) =>
              s.title.toUpperCase().startsWith(letter)
            );
            if (idx >= 0) {
              setFocusedIndex(idx);
              setFocusedZone('grid');
            }
          }
        }}
        totalMatches={songs.length}
      />
    </div>
  );
}
