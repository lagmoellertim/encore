import React, {
  useState,
  useEffect,
  useRef,
  useCallback,
  useMemo,
} from 'react';
import {
  SearchField,
  OnScreenKeyboard,
  SongRow,
  HintBar,
  cx,
  useInputDevice,
  type OnScreenKeyboardHandle,
  type KeyboardLayer,
  type KeyItem,
  type Hint,
} from '../../design-system';
import { useAction, useScope } from '../../input';
import {
  queryLibrary,
  setFavorite as apiSetFavorite,
  type SongSummary,
  getMediaUrlSync,
} from '../../services/api';
import { useShell } from '../../shell/ShellContext';
import { useAudioPreview } from '../../hooks/useAudioPreview';

export interface SearchSession {
  query: string;
  layer: KeyboardLayer;
  lastSelectedSongId: string | null;
}

let activeSession: SearchSession | null = null;

export function clearSearchSession() {
  activeSession = null;
}

export function setSearchSession(session: SearchSession) {
  activeSession = session;
}

export interface SearchOverlayProps {
  onClose: () => void;
  onSelectSong: (song: SongSummary) => void;
}

type SearchZone = 'keyboard' | 'field' | 'results';

function formatDuration(ms?: number | null): string {
  if (ms == null || isNaN(ms)) return '';
  const totalSec = Math.floor(ms / 1000);
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${String(sec).padStart(2, '0')}`;
}

export function SearchOverlay({ onClose, onSelectSong }: SearchOverlayProps) {
  const { addToast } = useShell();
  const { device } = useInputDevice();
  const isPadLayout = device === 'pad';

  const prefersReducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;

  // Scope isolation: search disables all library and shell actions
  useScope('search', true);

  const isReturningFromReady = useRef<boolean>(!!activeSession?.lastSelectedSongId);
  const pendingSongIdRef = useRef<string | null>(activeSession?.lastSelectedSongId ?? null);

  const [query, setQueryState] = useState<string>(
    activeSession?.lastSelectedSongId ? activeSession.query : ''
  );
  const [layer, setLayer] = useState<KeyboardLayer>(
    activeSession?.lastSelectedSongId ? activeSession.layer : 'letters'
  );
  const [zone, setZone] = useState<SearchZone>(
    isReturningFromReady.current ? 'results' : isPadLayout ? 'keyboard' : 'field'
  );
  const [isClosing, setIsClosing] = useState<boolean>(false);
  const [results, setResults] = useState<SongSummary[]>([]);
  const [recentSongs, setRecentSongs] = useState<SongSummary[]>([]);
  const [totalMatches, setTotalMatches] = useState<number>(0);
  const [focusedIndex, setFocusedIndex] = useState<number>(0);
  const [showRing, setShowRing] = useState<boolean>(true);
  const [scrollOffset, setScrollOffset] = useState<number>(0);

  // Clear single-use restoration flag from activeSession
  if (activeSession) {
    activeSession.lastSelectedSongId = null;
  }

  // Stored keyboard coordinate when entering results so returning restores exact key
  const [savedCoord, setSavedCoord] = useState<{ row: number; col: number }>({ row: 0, col: 0 });

  const inputRef = useRef<HTMLInputElement>(null);
  const keyboardRef = useRef<OnScreenKeyboardHandle>(null);
  const overlayRef = useRef<HTMLDivElement>(null);

  // Track initial layout mount device
  const hasMountedRef = useRef(false);
  useEffect(() => {
    if (!hasMountedRef.current) {
      hasMountedRef.current = true;
      if (isReturningFromReady.current) {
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

  // Load recently played songs on mount or when query becomes empty
  useEffect(() => {
    let cancelled = false;
    if (!query.trim()) {
      queryLibrary({ shelf: 'recent', sort: 'last_played', text: null, offset: 0, limit: 5 })
        .then((res) => {
          if (!cancelled) {
            setRecentSongs(res.songs);
            if (pendingSongIdRef.current) {
              const targetId = pendingSongIdRef.current;
              const idx = res.songs.findIndex((s) => s.id === targetId);
              if (idx >= 0) {
                pendingSongIdRef.current = null;
                setFocusedIndex(idx);
                setZone('results');
                setShowRing(true);
              }
            }
          }
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [query]);

  // Read, not depended on: switching input device or zone must not search again, which would
  // send focus and scroll back to the first result.
  const zoneRef = useRef(zone);
  zoneRef.current = zone;
  const isPadLayoutRef = useRef(isPadLayout);
  isPadLayoutRef.current = isPadLayout;

  // Perform search whenever query changes
  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      setResults([]);
      setTotalMatches(0);
      if (!pendingSongIdRef.current) {
        setFocusedIndex(0);
        setScrollOffset(0);
      }
      return;
    }

    let cancelled = false;
    queryLibrary({ shelf: 'all', sort: 'relevance', text: trimmed, offset: 0, limit: 100 })
      .then((res) => {
        if (!cancelled) {
          setResults(res.songs);
          setTotalMatches(res.total);
          if (pendingSongIdRef.current) {
            const targetId = pendingSongIdRef.current;
            pendingSongIdRef.current = null;
            const idx = res.songs.findIndex((s) => s.id === targetId);
            if (idx >= 0) {
              setFocusedIndex(idx);
              setZone('results');
              setShowRing(true);
            } else {
              setFocusedIndex(0);
              setScrollOffset(0);
            }
          } else {
            setFocusedIndex(0);
            setScrollOffset(0);
            if (res.songs.length === 0 && zoneRef.current === 'results') {
              setZone(isPadLayoutRef.current ? 'keyboard' : 'field');
              if (!isPadLayoutRef.current) inputRef.current?.focus();
            }
          }
        }
      })
      .catch(() => {
        if (!cancelled) {
          setResults([]);
          setTotalMatches(0);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [query]);

  // Current display rows
  const isQueryEmpty = !query.trim();
  const currentRows = isQueryEmpty ? recentSongs : results;
  const noMatches = !isQueryEmpty && results.length === 0;

  // Fast scrolling detection for preview
  const [isScrolling, setIsScrolling] = useState<boolean>(false);
  const scrollTimerRef = useRef<number | null>(null);

  const markScrolling = useCallback(() => {
    setIsScrolling(true);
    if (scrollTimerRef.current) {
      window.clearTimeout(scrollTimerRef.current);
    }
    scrollTimerRef.current = window.setTimeout(() => {
      setIsScrolling(false);
      scrollTimerRef.current = null;
    }, 200);
  }, []);

  const [hoveredIndex, setHoveredIndex] = useState<number | null>(null);

  const previewSong = useMemo(() => {
    if (zone === 'results') {
      return currentRows[focusedIndex] || null;
    }
    if (zone === 'field' && hoveredIndex !== null) {
      return currentRows[hoveredIndex] || null;
    }
    return null;
  }, [zone, currentRows, focusedIndex, hoveredIndex]);

  const previewTrack = useMemo(() => {
    if (!previewSong || previewSong.broken_reason) return null;
    return {
      audioPath: previewSong.mp3,
      vocalsPath: previewSong.vocals,
      previewAudioPath: previewSong.preview_mp3,
      startMs: previewSong.preview_start_ms,
      durationMs: previewSong.duration_ms,
      brokenReason: previewSong.broken_reason,
    };
  }, [previewSong]);

  const { isPlaying: isPreviewPlaying, stop: previewStop } = useAudioPreview(previewTrack, {
    debounceMs: 150,
    isScrolling,
  });

  const handleClose = useCallback(() => {
    previewStop();
    if (prefersReducedMotion) {
      clearSearchSession();
      onClose();
      return;
    }
    setIsClosing(true);
    window.setTimeout(() => {
      clearSearchSession();
      onClose();
    }, 120);
  }, [onClose, prefersReducedMotion, previewStop]);

  // Caret helpers for pad text editing
  const getCaret = useCallback(() => {
    const input = inputRef.current;
    return input?.selectionStart ?? query.length;
  }, [query.length]);

  // Typing stops the preview, and the next results mustn't preview what lands under the pointer.
  const stopPreviewForTyping = useCallback(() => {
    previewStop();
    setHoveredIndex(null);
  }, [previewStop]);

  const typeChar = useCallback(
    (ch: string) => {
      stopPreviewForTyping();
      const c = getCaret();
      const nextQuery = query.slice(0, c) + ch + query.slice(c);
      const nextCaret = c + ch.length;
      setQueryState(nextQuery);
      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(nextCaret, nextCaret);
      });
    },
    [getCaret, query, stopPreviewForTyping]
  );

  const deleteChar = useCallback(() => {
    stopPreviewForTyping();
    const c = getCaret();
    if (c > 0) {
      const nextQuery = query.slice(0, c - 1) + query.slice(c);
      const nextCaret = c - 1;
      setQueryState(nextQuery);
      requestAnimationFrame(() => {
        inputRef.current?.setSelectionRange(nextCaret, nextCaret);
      });
    }
  }, [getCaret, query, stopPreviewForTyping]);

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
    previewStop();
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
  }, [isPadLayout, savedCoord, previewStop]);

  const toggleFavorite = useCallback(
    (song: SongSummary) => {
      const nextFav = !song.is_favorite;
      apiSetFavorite(song.id, nextFav).catch(() => {});
      const updater = (s: SongSummary) =>
        s.id === song.id ? { ...s, is_favorite: nextFav } : s;
      setResults((prev) => prev.map(updater));
      setRecentSongs((prev) => prev.map(updater));
    },
    []
  );

  const handleSelectSong = useCallback(
    (song: SongSummary) => {
      if (song.broken_reason) {
        addToast(song.broken_reason, { type: 'error' });
        return;
      }
      previewStop();
      setSearchSession({
        query,
        layer,
        lastSelectedSongId: song.id,
      });
      onSelectSong(song);
    },
    [addToast, onSelectSong, previewStop, query, layer]
  );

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
        if (song) handleSelectSong(song);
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
        handleClose();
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
        if (song) toggleFavorite(song);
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
        markScrolling();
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
        markScrolling();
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
    markScrolling();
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
        isClosing && 'is-closing'
      )}
      style={{
        width: '1920px',
        height: '1080px',
        background: 'transparent',
      }}
      onClick={(e) => {
        // Clicking outside field and rows closes search
        if (e.target === overlayRef.current) {
          handleClose();
        }
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        if (zone === 'results') {
          leaveResults();
        } else {
          handleClose();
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
            stopPreviewForTyping();
            setQueryState(e.target.value);
          }}
          placeholder="Start typing…"
          focused={zone === 'field'}
          count={!isQueryEmpty && totalMatches > 0 ? totalMatches : undefined}
          showClose={!isPadLayout}
          onClose={handleClose}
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
            onLayerChange={setLayer}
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
                    art: (song as any).art,
                  }}
                  coverUrl={getMediaUrlSync(song.cover)}
                  titleRanges={song.title_matches}
                  artistRanges={song.artist_matches}
                  focused={isFoc && showRing}
                  favorite={song.is_favorite}
                  broken={!!song.broken_reason}
                  playing={isPreviewPlaying && previewSong?.id === song.id}
                  onToggleFavorite={() => toggleFavorite(song)}
                  onClick={() => handleSelectSong(song)}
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
