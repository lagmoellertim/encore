import React, { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import {
  SearchField,
  OnScreenKeyboard,
  SongRow,
  HintBar,
  cx,
  type Device,
  type OnScreenKeyboardHandle,
  type KeyboardLayer,
  type KeyItem,
  type Hint,
} from '../../design-system';
import { useAction, useScope } from '../../input';

/**
 * A library row as the search screen shows it. Its fields are the ones it reads from the IPC
 * SongSummary (ipc/bindings.ts), which the container passes through; the View can't import ipc/
 * itself (test-view-purity), so the container checks the match at compile time. coverUrl is the
 * cover already resolved to an image URL.
 */
export interface SearchSong {
  id: string;
  title: string;
  artist: string;
  year: number | null;
  duration_ms: number;
  is_favorite: boolean;
  broken_reason: string | null;
  title_matches?: [number, number][];
  artist_matches?: [number, number][];
  coverUrl: string | null;
}

/**
 * Asks the View to move focus. The container sends a new object each time it wants a move, and
 * the View applies each one once. `enter` moves focus into the results (returning from Get Ready,
 * or a restored song). `leaveIfEmpty` sends focus back to the keyboard or field when the results
 * come back empty.
 */
export interface SearchFocusRequest {
  index: number;
  enter: boolean;
  leaveIfEmpty: boolean;
}

export interface SearchOverlayViewProps {
  /** The last input device used. The pad layout shows the on-screen keyboard. */
  device: Device;
  /** The query and keyboard layer the screen opens with. */
  initialQuery: string;
  initialLayer: KeyboardLayer;
  /** The screen opens with focus on a result (returning from Get Ready). */
  startInResults: boolean;
  /** Matches for the current query, in rank order. */
  results: SearchSong[];
  /** Recently played songs, shown for an empty query. */
  recentSongs: SearchSong[];
  /** Total matches for the current query, for the live count. */
  totalMatches: number;
  /** The song whose preview is playing, if any. */
  playingSongId: string | null;
  /** Moves focus after the container has new results or restores a song. */
  focusRequest: SearchFocusRequest | null;
  /** The close fade is playing. */
  closing: boolean;
  /** The query changed. The container searches. */
  onQuery: (query: string) => void;
  onLayerChange: (layer: KeyboardLayer) => void;
  /** The song that the focus or hover is on, for its preview. Null when none. */
  onPreviewChange: (songId: string | null) => void;
  /** A page or wheel scroll, so the preview waits until scrolling stops. */
  onFastScroll: () => void;
  onSelectSong: (song: SearchSong) => void;
  onToggleFavorite: (song: SearchSong) => void;
  onClose: () => void;
}

type SearchZone = 'keyboard' | 'field' | 'results';

function formatDuration(ms?: number | null): string {
  if (ms == null || isNaN(ms)) return '';
  const totalSec = Math.floor(ms / 1000);
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${String(sec).padStart(2, '0')}`;
}

export function SearchOverlayView({
  device,
  initialQuery,
  initialLayer,
  startInResults,
  results,
  recentSongs,
  totalMatches,
  playingSongId,
  focusRequest,
  closing,
  onQuery,
  onLayerChange,
  onPreviewChange,
  onFastScroll,
  onSelectSong,
  onToggleFavorite,
  onClose,
}: SearchOverlayViewProps) {
  const isPadLayout = device === 'pad';

  // Scope isolation: search disables all library and shell actions
  useScope('search', true);

  const [query, setQueryState] = useState<string>(initialQuery);
  const [layer, setLayer] = useState<KeyboardLayer>(initialLayer);
  const [zone, setZone] = useState<SearchZone>(
    startInResults ? 'results' : isPadLayout ? 'keyboard' : 'field'
  );
  const [focusedIndex, setFocusedIndex] = useState<number>(0);
  const [showRing, setShowRing] = useState<boolean>(true);
  const [scrollOffset, setScrollOffset] = useState<number>(0);
  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);

  // Stored keyboard coordinate when entering results so returning restores exact key
  const [savedCoord, setSavedCoord] = useState<{ row: number; col: number }>({ row: 0, col: 0 });

  const inputRef = useRef<HTMLInputElement>(null);
  const keyboardRef = useRef<OnScreenKeyboardHandle>(null);
  const overlayRef = useRef<HTMLDivElement>(null);

  const updateQuery = useCallback(
    (next: string) => {
      setQueryState(next);
      onQuery(next);
    },
    [onQuery]
  );

  // Track initial layout mount device
  const hasMountedRef = useRef(false);
  useEffect(() => {
    if (!hasMountedRef.current) {
      hasMountedRef.current = true;
      if (startInResults) {
        setZone('results');
        setShowRing(true);
      } else if (device === 'pad') {
        setZone('keyboard');
        setShowRing(true);
      } else {
        setZone('field');
        inputRef.current?.focus();
      }
    }
  }, [device]);

  // When device changes between pad and key/mouse, switch zone if currently on keyboard/field
  useEffect(() => {
    if (device === 'pad') {
      if (zone === 'field') {
        setZone('keyboard');
        setShowRing(true);
      } else if (zone === 'results') {
        setShowRing(true);
      }
    } else {
      if (zone === 'keyboard') {
        setZone('field');
        inputRef.current?.focus();
      } else if (device === 'mouse' && zone === 'results') {
        setShowRing(false);
      }
    }
  }, [device, zone]);

  // The container's requests: a new result set, or a song to focus after returning
  useEffect(() => {
    if (!focusRequest) return;
    if (focusRequest.enter) {
      setFocusedIndex(focusRequest.index);
      setZone('results');
      setShowRing(true);
      return;
    }
    setFocusedIndex(focusRequest.index);
    setScrollOffset(0);
    if (focusRequest.leaveIfEmpty && results.length === 0 && zone === 'results') {
      setZone(isPadLayout ? 'keyboard' : 'field');
      if (!isPadLayout) inputRef.current?.focus();
    }
    // Only a new request moves focus, not every change of the results.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focusRequest]);

  // Current display rows
  const isQueryEmpty = !query.trim();
  const currentRows = isQueryEmpty ? recentSongs : results;
  const noMatches = !isQueryEmpty && results.length === 0;

  const previewSong = useMemo(() => {
    if (zone === 'results') {
      return currentRows[focusedIndex] || null;
    }
    if (zone === 'field' && hoveredIndex !== null) {
      return currentRows[hoveredIndex] || null;
    }
    return null;
  }, [zone, currentRows, focusedIndex, hoveredIndex]);

  // The container starts, stops and debounces the preview from this id.
  const previewId = previewSong?.id ?? null;
  useEffect(() => {
    onPreviewChange(previewId);
  }, [previewId, onPreviewChange]);

  const getCaret = useCallback(() => {
    const input = inputRef.current;
    return input?.selectionStart ?? query.length;
  }, [query.length]);

  const typeChar = useCallback(
    (ch: string) => {
      setHoveredIndex(null);
      const c = getCaret();
      const nextQuery = query.slice(0, c) + ch + query.slice(c);
      const nextCaret = c + ch.length;
      updateQuery(nextQuery);
      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(nextCaret, nextCaret);
      });
    },
    [getCaret, query, updateQuery]
  );

  const deleteChar = useCallback(() => {
    setHoveredIndex(null);
    const c = getCaret();
    if (c > 0) {
      const nextQuery = query.slice(0, c - 1) + query.slice(c);
      const nextCaret = c - 1;
      updateQuery(nextQuery);
      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(nextCaret, nextCaret);
      });
    }
  }, [getCaret, query, updateQuery]);

  // Adjust scroll offset to keep focused row in view
  const adjustScroll = useCallback(
    (index: number) => {
      const labelH = isQueryEmpty && recentSongs.length > 0 ? 46 : 0;
      const y = labelH + index * 136;
      const vh = 760;
      setScrollOffset((prev) => {
        if (index === 0) return 0;
        let next = prev;
        if (y - 16 < next) next = Math.max(0, y - 16);
        if (y + 124 + 16 > next + vh) next = y + 140 - vh;
        return next;
      });
    },
    [isQueryEmpty, recentSongs.length]
  );

  const enterResults = useCallback(
    (index: number = 0) => {
      if (currentRows.length === 0) return;
      if (keyboardRef.current) {
        setSavedCoord(keyboardRef.current.getCoord());
      }
      setZone('results');
      setFocusedIndex(index);
      setShowRing(true);
      adjustScroll(index);
      inputRef.current?.blur();
    },
    [currentRows.length, adjustScroll]
  );

  const leaveResults = useCallback(() => {
    setHoveredIndex(null);
    if (isPadLayout) {
      setZone('keyboard');
      setShowRing(true);
      keyboardRef.current?.setCoord(savedCoord);
    } else {
      setZone('field');
      setShowRing(true);
      inputRef.current?.focus();
    }
  }, [isPadLayout, savedCoord]);

  // ---------- Action Handlers ----------

  // Move (D-pad / Left stick / Arrow keys)
  useAction(
    'move',
    (dir) => {
      if (zone === 'keyboard') {
        if (dir === 'left') keyboardRef.current?.moveLeft();
        else if (dir === 'right') keyboardRef.current?.moveRight();
        else if (dir === 'up') keyboardRef.current?.moveUp();
        else if (dir === 'down') keyboardRef.current?.moveDown();
      } else if (zone === 'field') {
        if (dir === 'down' && currentRows.length > 0) {
          enterResults(0);
        }
      } else if (zone === 'results') {
        const n = currentRows.length;
        if (dir === 'down') {
          if (focusedIndex < n - 1) {
            const next = focusedIndex + 1;
            setFocusedIndex(next);
            setShowRing(true);
            adjustScroll(next);
          }
        } else if (dir === 'up') {
          if (focusedIndex === 0) {
            leaveResults();
          } else {
            const prev = focusedIndex - 1;
            setFocusedIndex(prev);
            setShowRing(true);
            adjustScroll(prev);
          }
        } else if (dir === 'left') {
          leaveResults();
        }
      }
    },
    { scope: 'search' }
  );

  // Confirm (A button on pad / Enter on keyboard)
  useAction(
    'confirm',
    () => {
      if (zone === 'keyboard') {
        keyboardRef.current?.pressCurrentKey();
      } else if (zone === 'field') {
        if (currentRows.length > 0) {
          enterResults(0);
        }
      } else if (zone === 'results') {
        const song = currentRows[focusedIndex];
        if (song) onSelectSong(song);
      }
    },
    { scope: 'search' }
  );

  // Back (B button on pad / Esc or Backspace on keyboard)
  useAction(
    'back',
    () => {
      if (zone === 'results') {
        leaveResults();
      } else {
        onClose();
      }
    },
    { scope: 'search' }
  );

  // Secondary (X button on pad / F on keyboard)
  useAction(
    'secondary',
    () => {
      if (zone === 'keyboard') {
        deleteChar();
      } else if (zone === 'results') {
        const song = currentRows[focusedIndex];
        if (song) onToggleFavorite(song);
      }
    },
    { scope: 'search' }
  );

  // LT / Page Up (jumpPrev)
  useAction(
    'jumpPrev',
    () => {
      if (zone === 'keyboard') {
        keyboardRef.current?.toggleLayer();
      } else if (zone === 'results') {
        onFastScroll();
        const next = Math.max(0, focusedIndex - 5);
        setFocusedIndex(next);
        setShowRing(true);
        adjustScroll(next);
      }
    },
    { scope: 'search' }
  );

  // RT / Page Down (jumpNext)
  useAction(
    'jumpNext',
    () => {
      if (zone === 'keyboard') {
        typeChar(' ');
      } else if (zone === 'results') {
        onFastScroll();
        const next = Math.min(currentRows.length - 1, focusedIndex + 5);
        setFocusedIndex(next);
        setShowRing(true);
        adjustScroll(next);
      }
    },
    { scope: 'search' }
  );

  // LB: Move cursor left
  useAction(
    'prev',
    () => {
      if (zone === 'keyboard') {
        const input = inputRef.current;
        if (input) {
          const cur = input.selectionStart ?? query.length;
          const next = Math.max(0, cur - 1);
          input.setSelectionRange(next, next);
        }
      }
    },
    { scope: 'search' }
  );

  // RB: Move cursor right
  useAction(
    'next',
    () => {
      if (zone === 'keyboard') {
        const input = inputRef.current;
        if (input) {
          const cur = input.selectionStart ?? query.length;
          const next = Math.min(query.length, cur + 1);
          input.setSelectionRange(next, next);
        }
      }
    },
    { scope: 'search' }
  );

  // Search (Y button on pad): returns from results to keyboard; does nothing on grid/field
  useAction(
    'search',
    () => {
      if (zone === 'results') {
        leaveResults();
      }
    },
    { scope: 'search' }
  );

  // Menu and View do nothing in search
  useAction('menu', () => {}, { scope: 'search' });
  useAction('options', () => {}, { scope: 'search' });

  // Key press on on-screen keyboard
  const handleOskKeyPress = useCallback(
    (key: KeyItem) => {
      if (key.id === 'del') {
        deleteChar();
      } else if (key.id === 'done') {
        if (currentRows.length > 0) {
          enterResults(0);
        }
      } else if (key.id === 'layer') {
        // Handled by OSK internal toggle
      } else if (key.ch != null) {
        typeChar(key.ch);
      }
    },
    [currentRows.length, deleteChar, enterResults, typeChar]
  );

  // Wheel scrolling in results
  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    onFastScroll();
    const maxOffset = Math.max(0, currentRows.length * 136 - 760);
    setScrollOffset((prev) => Math.max(0, Math.min(maxOffset, prev + e.deltaY)));
  };

  const lastPointerRef = useRef<{ x: number; y: number } | null>(null);
  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      lastPointerRef.current = { x: e.clientX, y: e.clientY };
    };
    window.addEventListener('mousemove', onMove, true);
    return () => window.removeEventListener('mousemove', onMove, true);
  }, []);

  // Row mouse hover: moves logical selection without lime ring
  const handleRowHover = (index: number, e: React.MouseEvent) => {
    // Rows that move under a resting pointer fire this too. While the pad or keys drive the list,
    // or typing changes the results, that isn't hovering. In mouse mode it is: the wheel scrolled
    // this row under the pointer, so selection and preview follow it. The dev harness's own events
    // are untrusted.
    const last = lastPointerRef.current;
    if (device !== 'mouse' && e.nativeEvent.isTrusted && last?.x === e.clientX && last?.y === e.clientY) return;
    lastPointerRef.current = { x: e.clientX, y: e.clientY };

    setHoveredIndex(index);
    if (zone === 'results' && (device === 'mouse' || device === 'key')) {
      setFocusedIndex(index);
      setShowRing(false);
    }
  };

  // Dynamic Hint bar items
  const hints: Hint[] = useMemo(() => {
    if (zone === 'results') {
      if (isPadLayout) {
        return [
          { action: 'confirm', label: 'Sing' },
          { action: 'secondary', label: 'Favorite' },
          { actions: ['jumpPrev', 'jumpNext'], label: 'Page' },
          { actions: ['search', 'back'], label: 'Keyboard' },
        ];
      }
      return [
        { action: 'confirm', label: 'Sing' },
        { action: 'favorite', label: 'Favorite' },
        { action: 'move', label: 'Field' },
        { action: 'back', label: 'Field' },
      ];
    }

    if (zone === 'keyboard') {
      return [
        { action: 'confirm', label: 'Type' },
        { action: 'secondary', label: 'Delete' },
        { action: 'jumpNext', label: 'Space' },
        { action: 'jumpPrev', label: layer === 'digits' ? 'ABC' : '123' },
        { actions: ['prev', 'next'], label: 'Cursor' },
        { action: 'back', label: 'Close' },
      ];
    }

    // zone === 'field'
    const fieldHints: Hint[] = [];
    if (currentRows.length > 0) {
      fieldHints.push({ action: 'move', label: 'Results' });
    }
    fieldHints.push({ action: 'back', label: 'Close' });
    return fieldHints;
  }, [zone, isPadLayout, currentRows.length, layer]);

  return (
    <div
      ref={overlayRef}
      className={cx(
        'ah-search-overlay absolute inset-0 z-20 pointer-events-auto select-none overflow-hidden',
        closing && 'is-closing'
      )}
      style={{
        width: '1920px',
        height: '1080px',
        background: 'transparent',
      }}
      onClick={(e) => {
        // Clicking outside field and rows closes search
        if (e.target === overlayRef.current) {
          onClose();
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        if (zone === 'results') {
          leaveResults();
        } else {
          onClose();
        }
      }}
    >
      {/* Search Field (Top of Safe Area: left 96px, top 56px, width 1728px, height 104px) */}
      <div
        className="absolute left-[96px] top-[56px] w-[1728px] h-[104px]"
        onClick={(e) => e.stopPropagation()}
      >
        <SearchField
          id="search-input"
          inputRef={inputRef}
          value={query}
          onChange={(e) => {
            setHoveredIndex(null);
            updateQuery(e.target.value);
          }}
          placeholder="Start typing…"
          focused={zone === 'field'}
          count={!isQueryEmpty && totalMatches > 0 ? totalMatches : undefined}
          showClose={!isPadLayout}
          onClose={onClose}
        />
      </div>

      {/* On-screen Keyboard (Pad only: left 96px, top 184px, width 712px) */}
      {isPadLayout && (
        <div
          className="absolute left-[96px] top-[184px] w-[712px]"
          onClick={(e) => e.stopPropagation()}
        >
          <OnScreenKeyboard
            ref={keyboardRef}
            layer={layer}
            onLayerChange={(next) => {
              setLayer(next);
              onLayerChange(next);
            }}
            focused={zone === 'keyboard'}
            onKeyPress={handleOskKeyPress}
            onLeaveRight={() => {
              if (currentRows.length > 0) {
                enterResults(0);
              }
            }}
          />
        </div>
      )}

      {/* Results View */}
      <div
        className={cx(
          'absolute top-[172px] h-[798px] overflow-hidden',
          isPadLayout ? 'left-[836px] w-[1000px]' : 'left-[84px] w-[1752px]'
        )}
        style={{
          WebkitMaskImage:
            'linear-gradient(to bottom, #000 calc(100% - 34px), transparent 100%)',
          maskImage:
            'linear-gradient(to bottom, #000 calc(100% - 34px), transparent 100%)',
        }}
        onWheel={handleWheel}
        onMouseLeave={() => setHoveredIndex(null)}
        onClick={(e) => {
          // If clicked inside the empty background of results view, don't close
          e.stopPropagation();
        }}
      >
        {/* Results List */}
        <div
          className="absolute left-[12px] right-[12px] top-[12px] transition-transform duration-150 ease-out"
          style={{
            transform: `translateY(-${scrollOffset}px)`,
          }}
        >
          {/* Recently Played Label */}
          {isQueryEmpty && recentSongs.length > 0 && (
            <div className="text-[24px] font-extrabold text-[#F5F2FA] h-[46px] flex items-center mb-1">
              Recently played
            </div>
          )}

          {/* Song Rows */}
          {currentRows.map((song, i) => {
            const isFoc = zone === 'results' && i === focusedIndex;
            return (
              <div key={song.id} className="mb-[12px]">
                <SongRow
                  song={{
                    title: song.title,
                    artist: song.artist,
                    year: song.year ?? undefined,
                    duration: formatDuration(song.duration_ms),
                    favorite: song.is_favorite,
                    broken: !!song.broken_reason,
                  }}
                  coverUrl={song.coverUrl}
                  titleRanges={song.title_matches}
                  artistRanges={song.artist_matches}
                  focused={isFoc && showRing}
                  favorite={song.is_favorite}
                  broken={!!song.broken_reason}
                  playing={playingSongId === song.id}
                  onToggleFavorite={() => onToggleFavorite(song)}
                  onClick={() => onSelectSong(song)}
                  onMouseEnter={(e) => handleRowHover(i, e)}
                />
              </div>
            );
          })}
        </div>

        {/* No Results Message */}
        {noMatches && (
          <div className="absolute inset-0 flex items-center justify-center text-center text-[36px] font-bold text-[#F5F2FA] p-8">
            No songs match ‘{query.trim()}’
          </div>
        )}
      </div>

      {/* Hint Bar (left 96px, top 982px, width 1728px, height 54px) */}
      <div className="absolute left-[96px] top-[982px] w-[1728px] h-[54px] pointer-events-none">
        <HintBar hints={hints} />
      </div>
    </div>
  );
}
