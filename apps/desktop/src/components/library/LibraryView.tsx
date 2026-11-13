import React, { useState, useEffect, useMemo, useRef, useCallback, type ReactNode } from 'react';
import {
  Screen,
  SongTile,
  ScreenColor,
  JumpFlash,
  SectionLabel,
  SectionDivider,
  cx,
  type Hint,
  useInputDevice,
} from '../../design-system';
import { useAction } from '../../input';
import type { LibrarySection, SongDetail, SongSummary } from '../../lib/libraryTypes';
import type { Source } from '../../lib/source';
import {
  BOTTOM_FADE,
  RING_BLEED,
  RING_OUTSET,
  SORT_STOPS,
  TOP_FADE_END,
  VIEWPORT_HEIGHT,
  buildLayout,
  positionOf,
  visibleRange,
  type SongMap,
} from './libraryGrid';
import { LibraryTopLine } from './LibraryTopLine';
import { LibraryDetail } from './LibraryDetail';

/*
 * The Library View (doc-24). It draws from props and reports through callbacks. It owns the focus,
 * the scroll and the input mapping, because those are how the screen looks and moves. It never
 * loads data, calls IPC, opens a tab or plays audio: the container does all of that.
 */

/** What the View shows. Plain data, so the workbench can build it from scenarios. */
export interface LibraryViewData {
  /** The app's reduce-motion setting, from the container. */
  reduceMotion?: boolean;
  /** Visible shelves, in order. */
  shelves: string[];
  activeShelf: string;
  /** Sorts for this shelf, and the index and name of the one in use. */
  sorts: string[];
  sortIndex: number;
  currentSort: string;
  totalSongs: number;
  /** Side-label sections for a sorted shelf; empty for Relevance and Last played. */
  sections: LibrarySection[];
  /** Songs loaded so far, by index. Missing indices show a skeleton tile. */
  songMap: SongMap;
  isScanning: boolean;
  songDetail: SongDetail | null;
  /** The search overlay is open above the screen, so the screen is hidden. */
  searchOpen: boolean;
  previewPlaying: boolean;
  /** Where focus starts when the View mounts (from the session memory). */
  initialFocus: { index: number; col: number; scrollOffset: number };
  /** Set by the container to move focus after a load. A new token applies it once. */
  focusRequest: { index: number; scrollOffset: number; token: number } | null;
}

/** What the View reports or asks the container to do. */
export interface LibraryViewCallbacks {
  onSelectShelf: (shelf: string) => void;
  /** The new sort index into `sorts`, and its name. */
  onSortChange: (index: number, label: string) => void;
  onFocusChange: (index: number, col: number, scrollOffset: number) => void;
  onVisibleChange: (indices: number[]) => void;
  onFastScrollChange: (scrolling: boolean) => void;
  onSing: (song: SongSummary) => void;
  onToggleFavorite: (song: SongSummary) => void;
  /** Picks a random song index in the shelf, or null when there is none. */
  onRandom: (currentSongId: string | null) => Promise<number | null>;
  onOpenSearch: () => void;
  onOpenSettings: () => void;
}

export interface LibraryViewProps extends LibraryViewData, LibraryViewCallbacks {
  /** Preview progress, 0 to 1, from a source the container keeps up to date. */
  previewProgress: Source<number>;
  /** Rendered above the screen, inside its root. The container puts the search overlay here. */
  children?: ReactNode;
}

export function LibraryView({
  reduceMotion,
  shelves,
  activeShelf,
  sorts,
  sortIndex,
  currentSort,
  totalSongs,
  sections,
  songMap,
  isScanning,
  songDetail,
  searchOpen,
  previewPlaying,
  previewProgress,
  initialFocus,
  focusRequest,
  onSelectShelf,
  onSortChange,
  onFocusChange,
  onVisibleChange,
  onFastScrollChange,
  onSing,
  onToggleFavorite,
  onRandom,
  onOpenSearch,
  onOpenSettings,
  children,
}: LibraryViewProps) {
  const { device } = useInputDevice();

  const [focusedIndex, setFocusedIndex] = useState<number>(initialFocus.index);
  const [focusedCol, setFocusedCol] = useState<number>(initialFocus.col);
  const [focusedZone, setFocusedZone] = useState<'grid' | 'topline'>('grid');
  const [focusedTopLineItem, setFocusedTopLineItem] = useState<number>(0);
  const [scrollOffset, setScrollOffset] = useState<number>(initialFocus.scrollOffset);
  const [flashLabel, setFlashLabel] = useState<string | null>(null);
  const [isFastScrolling, setIsFastScrolling] = useState<boolean>(false);

  const flashTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const scrollEndTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const gridContainerRef = useRef<HTMLDivElement | null>(null);

  const triggerFlash = useCallback((label: string) => {
    setFlashLabel(label);
    if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
    flashTimerRef.current = setTimeout(() => {
      setFlashLabel(null);
    }, 500);
  }, []);

  useEffect(() => {
    return () => {
      if (flashTimerRef.current) clearTimeout(flashTimerRef.current);
      if (scrollEndTimerRef.current) clearTimeout(scrollEndTimerRef.current);
    };
  }, []);

  const isSectioned = currentSort !== 'Relevance' && currentSort !== 'Last played';

  const layout = useMemo(
    () => buildLayout(totalSongs, sections, isSectioned),
    [totalSongs, sections, isSectioned]
  );
  const { rows, sections: gridSections, totalHeight, numCols, tw, th, rh } = layout;

  const getSongPosition = useCallback((songIdx: number) => positionOf(layout, songIdx), [layout]);

  const { visibleSongIndices, visibleSections } = useMemo(
    () => visibleRange(layout, scrollOffset, focusedIndex),
    [layout, scrollOffset, focusedIndex]
  );

  // Reports to the container. The callbacks stay out of the deps: a container re-render gives new
  // callback identities, and listing them would report again on every render.
  useEffect(() => {
    onVisibleChange(visibleSongIndices);
  }, [visibleSongIndices]);

  useEffect(() => {
    onFocusChange(focusedIndex, focusedCol, scrollOffset);
  }, [focusedIndex, focusedCol, scrollOffset]);

  useEffect(() => {
    onFastScrollChange(isFastScrolling);
  }, [isFastScrolling]);

  // The container moved focus after a load (session memory, rescan, or a first song).
  useEffect(() => {
    if (!focusRequest) return;
    setFocusedIndex(focusRequest.index);
    setScrollOffset(focusRequest.scrollOffset);
  }, [focusRequest]);

  const focusedSong = songMap.get(focusedIndex) || null;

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
    const nextIdx = (sortIndex + 1) % sorts.length;
    const label = sorts[nextIdx];
    onSortChange(nextIdx, label);
    triggerFlash(label);
    setFocusedIndex(0);
    setFocusedCol(0);
    setScrollOffset(0);
    setFocusedZone('grid');
  }, [sortIndex, sorts, onSortChange, triggerFlash]);

  // Shelf switching
  const selectShelf = useCallback(
    (shelf: string) => {
      onSelectShelf(shelf);
      setFocusedIndex(0);
      setFocusedCol(0);
      setScrollOffset(0);
      setFocusedZone('grid');
    },
    [onSelectShelf]
  );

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

  // Sing song (the container opens Get Ready)
  const handleSingSong = useCallback(
    (song?: SongSummary) => {
      const target = song || focusedSong;
      if (!target) return;
      onSing(target);
    },
    [focusedSong, onSing]
  );

  // Random song
  const handleRandom = useCallback(async () => {
    if (totalSongs === 0) return;
    const newIdx = await onRandom(focusedSong?.id ?? null);
    if (newIdx === null) return;
    setFocusedIndex(newIdx);
    const p = getSongPosition(newIdx);
    if (p) setFocusedCol(p.col);
    setFocusedZone('grid');
    adjustScroll(newIdx);
  }, [totalSongs, focusedSong?.id, onRandom, getSongPosition, adjustScroll]);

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
  const totalTopLineItems = shelves.length + 3;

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
          setFocusedTopLineItem(shelves.length + 1);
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
    [focusedZone, totalTopLineItems, shelves.length, getSongPosition, focusedIndex, rows, focusedCol]
  );

  // Action Registrations
  useAction('move', (dir) => handleNavigate(dir), { scope: 'screen' });

  useAction(
    'confirm',
    () => {
      if (focusedZone === 'topline') {
        if (focusedTopLineItem < shelves.length) {
          selectShelf(shelves[focusedTopLineItem]);
        } else if (focusedTopLineItem === shelves.length) {
          cycleSort();
        } else if (focusedTopLineItem === shelves.length + 1) {
          onOpenSearch();
        } else if (focusedTopLineItem === shelves.length + 2) {
          onOpenSettings();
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

  useAction(
    'secondary',
    () => {
      if (focusedSong) onToggleFavorite(focusedSong);
    },
    { scope: 'screen' }
  );
  useAction('search', onOpenSearch, { scope: 'screen' });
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
    }, 200);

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
          { actions: ['jumpPrev', 'jumpNext'], label: jumpLabel },
        ];

  if (typeof window !== 'undefined') {
    (window as any).__libraryState = {
      shelfIndex: shelves.indexOf(activeShelf),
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
      <ScreenColor color={focusedSong?.screen_color || null} reduceMotionSetting={reduceMotion} />

      <div className={cx('w-full h-full relative', searchOpen && 'hidden')}>
        <Screen
          variant="library"
          topLine={
            <LibraryTopLine
              shelves={shelves}
              activeShelf={activeShelf}
              currentSort={currentSort}
              focusedItem={focusedZone === 'topline' ? focusedTopLineItem : null}
              onSelectShelf={selectShelf}
              onCycleSort={cycleSort}
              onOpenSearch={onOpenSearch}
              onOpenSettings={onOpenSettings}
            />
          }
          hints={hints}
        >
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
                      visibleSections.map((sec) => (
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
                              onToggleFavorite={() => onToggleFavorite(song)}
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
            <LibraryDetail
              song={focusedSong}
              detail={songDetail}
              bestScore={songDetail?.best_score}
              previewProgress={previewProgress}
              isPlayingPreview={previewPlaying}
            />

            {/* Jump / Sort Flash Label */}
            <JumpFlash label={flashLabel} />
          </div>
        </Screen>
      </div>

      {children}
    </div>
  );
}
