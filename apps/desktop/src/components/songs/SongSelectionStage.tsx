import React, { useState, useEffect, useMemo, useRef } from 'react';
import { Music, Search, Mic, Calendar, Disc, Sparkles } from 'lucide-react';
import {
  SongSummary,
  MicConfig,
  PlayerConfig,
  PitchDifficulty,
} from '../../types';
import { SongCard } from './SongCard';
import { QuickJumpOverlay } from './QuickJumpOverlay';
import { AiSyncModal } from '../AiSyncModal';
import { useAudioPreview } from '../../hooks/useAudioPreview';
import { useGameInput } from '../../hooks/useGameInput';
import { gameSound } from '../../audio/gameAudio';
import { PrimarySortMode, SubCategoryFilter, NavZone } from '../shell/TopGameBar';

export interface SongGroup {
  id: string;
  label: string;
  songs: SongSummary[];
}

interface SongSelectionStageProps {
  songs: SongSummary[];
  mics: MicConfig[];
  players: PlayerConfig[];
  pitchDifficulty: PitchDifficulty;
  onChangePitchDifficulty: (difficulty: PitchDifficulty) => void;
  onRefreshLibrary: () => void;
  primarySort: PrimarySortMode;
  subFilter: SubCategoryFilter;
  onSelectSubFilter?: (filter: SubCategoryFilter) => void;
  onSelectSongForReady: (song: SongSummary) => void;
  isSearchOpen?: boolean;
  onOpenSearch?: () => void;
  onCloseSearch?: () => void;
  focusedZone?: NavZone;
  onZoneChange?: (zone: NavZone) => void;
  onRequestFocusCarousel?: () => void;
}

export const SongSelectionStage: React.FC<SongSelectionStageProps> = ({
  songs,
  primarySort,
  subFilter,
  onSelectSubFilter,
  onRefreshLibrary,
  onSelectSongForReady,
  isSearchOpen = false,
  onOpenSearch,
  onCloseSearch,
  focusedZone = 'carousel',
  onZoneChange,
  onRequestFocusCarousel,
}) => {
  const [searchQuery, setSearchQuery] = useState('');
  const [letterFilter, setLetterFilter] = useState<string | null>(null);
  const [focusedTrackIdx, setFocusedTrackIdx] = useState(0);
  const [focusedGroupIdx, setFocusedGroupIdx] = useState(0);
  const [localSearchOpen, setLocalSearchOpen] = useState(false);
  const [aiSyncSong, setAiSyncSong] = useState<SongSummary | null>(null);

  const isSearchActive = isSearchOpen || localSearchOpen;
  const closeSearch = () => {
    setLocalSearchOpen(false);
    onCloseSearch?.();
  };
  const openSearch = () => {
    setLocalSearchOpen(true);
    onOpenSearch?.();
  };

  // Filter and group songs according to primarySort
  const { groups, flattenedSongs, songPosMap, cardPositions, groupXPositions, flatIndexMap } = useMemo(() => {
    let filtered = [...songs];

    // 1. Sub-category filters
    if (subFilter === 'duets') {
      filtered = filtered.filter((s) => s.is_duet);
    } else if (subFilter === 'to_begin') {
      filtered = filtered.filter((s) => s.bpm <= 120 && s.note_count < 300);
    } else if (subFilter === 'timeless') {
      filtered = filtered.filter((s) => (s.year || 2020) < 2000);
    } else if (subFilter === 'local_top') {
      filtered = filtered.filter((s) => s.has_golden_notes);
    }

    // 2. Letter filter
    if (letterFilter) {
      if (letterFilter === '#') {
        filtered = filtered.filter((s) => /^[0-9\W]/.test(s.title || s.artist));
      } else {
        const char = letterFilter.toLowerCase();
        filtered = filtered.filter(
          (s) =>
            s.title.toLowerCase().startsWith(char) ||
            s.artist.toLowerCase().startsWith(char)
        );
      }
    }

    // 3. Search query
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase().trim();
      filtered = filtered.filter(
        (s) =>
          s.title.toLowerCase().includes(q) ||
          s.artist.toLowerCase().includes(q) ||
          (s.genre && s.genre.toLowerCase().includes(q))
      );
    }

    // 4. Grouping by primarySort
    let resultGroups: SongGroup[] = [];

    if (primarySort === 'title') {
      // Sort alphabetically by title
      filtered.sort((a, b) => a.title.localeCompare(b.title));

      const map = new Map<string, SongSummary[]>();
      for (const s of filtered) {
        const first = (s.title || '').trim().charAt(0).toUpperCase();
        const key = /^[A-Z]$/.test(first) ? first : '#';
        if (!map.has(key)) map.set(key, []);
        map.get(key)!.push(s);
      }

      // Sort keys: '#' first, then A-Z
      const sortedKeys = Array.from(map.keys()).sort((a, b) => {
        if (a === '#') return -1;
        if (b === '#') return 1;
        return a.localeCompare(b);
      });

      resultGroups = sortedKeys.map((key) => ({
        id: `title-${key}`,
        label: key,
        songs: map.get(key)!,
      }));
    } else if (primarySort === 'artist') {
      // Group by artist name
      const map = new Map<string, SongSummary[]>();
      for (const s of filtered) {
        const artist = (s.artist || 'Unknown Artist').trim();
        if (!map.has(artist)) map.set(artist, []);
        map.get(artist)!.push(s);
      }

      const sortedArtists = Array.from(map.keys()).sort((a, b) => a.localeCompare(b));

      resultGroups = sortedArtists.map((artist) => {
        const groupSongs = map.get(artist)!;
        groupSongs.sort((a, b) => a.title.localeCompare(b.title));
        return {
          id: `artist-${artist}`,
          label: artist,
          songs: groupSongs,
        };
      });
    } else if (primarySort === 'year') {
      // Group by year (or Unknown)
      const map = new Map<string, SongSummary[]>();
      for (const s of filtered) {
        const yearKey = s.year && s.year > 1900 ? String(s.year) : 'Unknown';
        if (!map.has(yearKey)) map.set(yearKey, []);
        map.get(yearKey)!.push(s);
      }

      // Chronological sort: known years ascending, Unknown at end
      const sortedYears = Array.from(map.keys()).sort((a, b) => {
        if (a === 'Unknown') return 1;
        if (b === 'Unknown') return -1;
        return Number(a) - Number(b);
      });

      resultGroups = sortedYears.map((yr) => {
        const groupSongs = map.get(yr)!;
        groupSongs.sort((a, b) => a.artist.localeCompare(b.artist));
        return {
          id: `year-${yr}`,
          label: yr,
          songs: groupSongs,
        };
      });
    } else if (primarySort === 'genre') {
      // Group by genre
      const map = new Map<string, SongSummary[]>();
      for (const s of filtered) {
        const genre = (s.genre || 'Other').trim();
        if (!map.has(genre)) map.set(genre, []);
        map.get(genre)!.push(s);
      }

      const sortedGenres = Array.from(map.keys()).sort((a, b) => {
        if (a === 'Other') return 1;
        if (b === 'Other') return -1;
        return a.localeCompare(b);
      });

      resultGroups = sortedGenres.map((g) => {
        const groupSongs = map.get(g)!;
        groupSongs.sort((a, b) => a.artist.localeCompare(b.artist));
        return {
          id: `genre-${g}`,
          label: g,
          songs: groupSongs,
        };
      });
    } else {
      // 'recommended': Single stream with clear header
      resultGroups = [
        {
          id: 'rec-all',
          label: 'Recommended',
          songs: filtered,
        },
      ];
    }

    // Flatten and build position map
    const flat: SongSummary[] = [];
    const flatMap = new Map<string, number>();
    const posMap = new Map<number, { groupIdx: number; localIdx: number }>();
    const cardXPositions: number[] = [];
    const groupXPositions: number[] = [];

    const CARD_WIDTH = 188;
    const CARD_GAP = 20;
    const GROUP_GAP = 36;

    let currentX = 0;

    resultGroups.forEach((group, gIdx) => {
      const groupStartX = currentX;
      groupXPositions[gIdx] = groupStartX;
      const numCols = Math.ceil(group.songs.length / 2);

      group.songs.forEach((song, lIdx) => {
        const flatIdx = flat.length;
        flat.push(song);
        flatMap.set(song.id, flatIdx);
        posMap.set(flatIdx, { groupIdx: gIdx, localIdx: lIdx });

        const colInGroup = Math.floor(lIdx / 2);
        const cardX = groupStartX + colInGroup * (CARD_WIDTH + CARD_GAP);
        cardXPositions[flatIdx] = cardX;
      });

      const groupCardsWidth = numCols * CARD_WIDTH + Math.max(0, numCols - 1) * CARD_GAP;
      currentX = groupStartX + groupCardsWidth + GROUP_GAP;
    });

    return {
      groups: resultGroups,
      flattenedSongs: flat,
      songPosMap: posMap,
      cardPositions: cardXPositions,
      groupXPositions,
      flatIndexMap: flatMap,
    };
  }, [songs, subFilter, letterFilter, searchQuery, primarySort]);

  const activeSong: SongSummary | null =
    flattenedSongs.length > 0
      ? flattenedSongs[Math.min(focusedTrackIdx, flattenedSongs.length - 1)]
      : null;

  // Audio snippet preview - ALWAYS with vocals included
  useAudioPreview(
    activeSong
      ? {
          audioPath: activeSong.mp3,
          vocalsPath: activeSong.vocals,
          previewAudioPath: activeSong.preview_mp3,
          startMs: activeSong.preview_start_ms,
        }
      : null,
    {
      enabled: !isSearchActive && Boolean(activeSong),
      debounceMs: 350,
      maxVolume: 0.35,
    }
  );

  // Reset focus on filter switch
  useEffect(() => {
    setFocusedTrackIdx(0);
  }, [primarySort, subFilter, letterFilter, searchQuery]);

  // Helper to find flat index from group and local indexes
  const findFlatIdx = (gIdx: number, lIdx: number) => {
    let count = 0;
    for (let i = 0; i < gIdx; i++) {
      count += groups[i].songs.length;
    }
    return count + lIdx;
  };

  // 2-Row Grid Navigation with synthesized zero-latency audio feedback across groups
  useGameInput({
    enabled: !isSearchActive && (focusedZone === 'carousel' || focusedZone === 'group_headers'),
    onNavigate: (dir) => {
      if (flattenedSongs.length === 0) return;

      if (focusedZone === 'group_headers') {
        const numGroups = groups.length;
        if (numGroups === 0) return;

        if (dir === 'left') {
          gameSound.playNavigate();
          const nextGIdx = (focusedGroupIdx - 1 + numGroups) % numGroups;
          setFocusedGroupIdx(nextGIdx);
          const firstFlat = findFlatIdx(nextGIdx, 0);
          if (firstFlat >= 0 && firstFlat < flattenedSongs.length) {
            setFocusedTrackIdx(firstFlat);
          }
        } else if (dir === 'right') {
          gameSound.playNavigate();
          const nextGIdx = (focusedGroupIdx + 1) % numGroups;
          setFocusedGroupIdx(nextGIdx);
          const firstFlat = findFlatIdx(nextGIdx, 0);
          if (firstFlat >= 0 && firstFlat < flattenedSongs.length) {
            setFocusedTrackIdx(firstFlat);
          }
        } else if (dir === 'down') {
          gameSound.playNavigate();
          onZoneChange?.('carousel');
          const firstFlat = findFlatIdx(focusedGroupIdx, 0);
          if (firstFlat >= 0 && firstFlat < flattenedSongs.length) {
            setFocusedTrackIdx(firstFlat);
          }
        } else if (dir === 'up') {
          gameSound.playNavigate();
          onZoneChange?.('sub_filters');
        }
        return;
      }

      // Here focusedZone === 'carousel'
      const pos = songPosMap.get(focusedTrackIdx);
      if (!pos) return;

      const { groupIdx, localIdx } = pos;
      const currentGroup = groups[groupIdx];
      const row = localIdx % 2; // 0 = top, 1 = bottom
      const col = Math.floor(localIdx / 2);
      const groupCols = Math.ceil(currentGroup.songs.length / 2);

      let targetFlatIdx: number | null = null;

      if (dir === 'right') {
        // Move to next column
        if (col + 1 < groupCols) {
          // Inside same group
          const nextLocal = (col + 1) * 2 + row;
          if (nextLocal < currentGroup.songs.length) {
            targetFlatIdx = findFlatIdx(groupIdx, nextLocal);
          } else {
            // Only row 0 exists in this column
            targetFlatIdx = findFlatIdx(groupIdx, (col + 1) * 2);
          }
        } else if (groupIdx + 1 < groups.length) {
          // Move to first column of next group
          const nextGroup = groups[groupIdx + 1];
          const nextLocal = row < nextGroup.songs.length ? row : 0;
          targetFlatIdx = findFlatIdx(groupIdx + 1, nextLocal);
        }
      } else if (dir === 'left') {
        // Move to prev column
        if (col > 0) {
          // Inside same group
          const prevLocal = (col - 1) * 2 + row;
          targetFlatIdx = findFlatIdx(groupIdx, prevLocal);
        } else if (groupIdx > 0) {
          // Move to last column of prev group
          const prevGroup = groups[groupIdx - 1];
          const prevGroupCols = Math.ceil(prevGroup.songs.length / 2);
          const targetCol = prevGroupCols - 1;
          const prevLocal =
            targetCol * 2 + row < prevGroup.songs.length
              ? targetCol * 2 + row
              : targetCol * 2;
          targetFlatIdx = findFlatIdx(groupIdx - 1, prevLocal);
        }
      } else if (dir === 'down') {
        // Move from row 0 to row 1
        if (row === 0) {
          const nextLocal = localIdx + 1;
          if (nextLocal < currentGroup.songs.length) {
            targetFlatIdx = findFlatIdx(groupIdx, nextLocal);
          }
        }
      } else if (dir === 'up') {
        // Move from row 1 to row 0
        if (row === 1) {
          const prevLocal = localIdx - 1;
          targetFlatIdx = findFlatIdx(groupIdx, prevLocal);
        } else if (row === 0) {
          // Reached top row of cards: move to horizontal group header!
          gameSound.playNavigate();
          setFocusedGroupIdx(groupIdx);
          onZoneChange?.('group_headers');
          return;
        }
      }

      if (targetFlatIdx !== null && targetFlatIdx >= 0 && targetFlatIdx < flattenedSongs.length) {
        gameSound.playNavigate();
        setFocusedTrackIdx(targetFlatIdx);
      }
    },
    onConfirm: () => {
      if (focusedZone === 'group_headers') {
        gameSound.playConfirm();
        onZoneChange?.('carousel');
        const firstFlat = findFlatIdx(focusedGroupIdx, 0);
        if (firstFlat >= 0 && firstFlat < flattenedSongs.length) {
          setFocusedTrackIdx(firstFlat);
        }
        return;
      }
      if (activeSong) {
        gameSound.playConfirm();
        onSelectSongForReady(activeSong);
      }
    },
    onActionX: () => {
      // Shuffle / Surprise Me
      if (flattenedSongs.length > 1) {
        gameSound.playConfirm();
        const rand = Math.floor(Math.random() * flattenedSongs.length);
        setFocusedTrackIdx(rand);
      }
    },
    onActionY: () => {
      gameSound.playConfirm();
      openSearch();
    },
    onCancel: () => {
      if (focusedZone === 'group_headers') {
        gameSound.playCancel();
        onZoneChange?.('carousel');
        return;
      }
      if (letterFilter !== null) {
        gameSound.playCancel();
        setLetterFilter(null);
      } else if (subFilter !== 'for_you') {
        gameSound.playCancel();
        onSelectSubFilter?.('for_you');
      }
    },
  });

  const stageViewportRef = useRef<HTMLDivElement>(null);
  const sliderTrackRef = useRef<HTMLDivElement>(null);
  const [scrollOffset, setScrollOffset] = useState<number>(0);
  const isMouseDrivenRef = useRef(false);
  const [isDragging, setIsDragging] = useState(false);
  const [isWheelActive, setIsWheelActive] = useState(false);
  const wheelTimerRef = useRef<NodeJS.Timeout | null>(null);
  const dragStartXRef = useRef(0);
  const dragStartScrollRef = useRef(0);
  const hasDraggedRef = useRef(false);
  const isSliderDraggingRef = useRef(false);

  // Measure visible viewport width
  const [viewportWidth, setViewportWidth] = useState(1200);

  useEffect(() => {
    const updateWidth = () => {
      if (stageViewportRef.current) {
        setViewportWidth(stageViewportRef.current.clientWidth);
      }
    };
    updateWidth();
    window.addEventListener('resize', updateWidth);
    return () => window.removeEventListener('resize', updateWidth);
  }, []);

  const totalTrackWidth = cardPositions[cardPositions.length - 1] ?? 0;
  const maxScrollOffset = Math.max(0, totalTrackWidth + 260 - viewportWidth);

  // Synchronize scroll when navigation comes from Keyboard / Controller
  useEffect(() => {
    if (isMouseDrivenRef.current || isSliderDraggingRef.current) {
      isMouseDrivenRef.current = false;
      return;
    }
    const targetX = cardPositions[focusedTrackIdx] ?? 0;
    const targetOffset = Math.max(0, targetX - 220);
    setScrollOffset(Math.min(maxScrollOffset, targetOffset));
  }, [focusedTrackIdx, cardPositions, maxScrollOffset]);

  // Scroll to group when browsing group headers
  useEffect(() => {
    if (focusedZone === 'group_headers' && groupXPositions[focusedGroupIdx] !== undefined) {
      const targetX = groupXPositions[focusedGroupIdx];
      const targetOffset = Math.max(0, targetX - 60);
      setScrollOffset(Math.min(maxScrollOffset, targetOffset));
    }
  }, [focusedZone, focusedGroupIdx, groupXPositions, maxScrollOffset]);

  // Reset scroll and focus when filter changes
  useEffect(() => {
    setFocusedTrackIdx(0);
    setFocusedGroupIdx(0);
    setScrollOffset(0);
  }, [primarySort, subFilter, letterFilter, searchQuery]);

  // Smooth mouse wheel / trackpad horizontal scrolling
  const handleWheel = (e: React.WheelEvent) => {
    const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (Math.abs(delta) < 0.5) return;

    setIsWheelActive(true);
    if (wheelTimerRef.current) clearTimeout(wheelTimerRef.current);
    wheelTimerRef.current = setTimeout(() => {
      setIsWheelActive(false);
    }, 150);

    setScrollOffset((prev) => {
      const next = prev + delta * 1.25;
      return Math.max(0, Math.min(maxScrollOffset, next));
    });
  };

  // Mouse drag-to-scroll handling
  const handleStageMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    dragStartXRef.current = e.clientX;
    dragStartScrollRef.current = scrollOffset;
    hasDraggedRef.current = false;
    setIsDragging(true);
  };

  const handleStageMouseMove = (e: React.MouseEvent) => {
    if (!isDragging) return;
    const deltaX = e.clientX - dragStartXRef.current;
    if (Math.abs(deltaX) > 4) {
      hasDraggedRef.current = true;
    }
    const nextOffset = Math.max(0, Math.min(maxScrollOffset, dragStartScrollRef.current - deltaX));
    setScrollOffset(nextOffset);
  };

  const handleStageMouseUp = () => {
    if (isDragging) {
      setIsDragging(false);
    }
  };

  useEffect(() => {
    const onGlobalMouseUp = () => {
      setIsDragging(false);
      isSliderDraggingRef.current = false;
    };
    window.addEventListener('mouseup', onGlobalMouseUp);
    return () => window.removeEventListener('mouseup', onGlobalMouseUp);
  }, []);

  // Bottom scrub slider handling
  const handleSliderScrub = (clientX: number) => {
    if (!sliderTrackRef.current || maxScrollOffset <= 0) return;
    const rect = sliderTrackRef.current.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (clientX - rect.left) / rect.width));
    const nextOffset = ratio * maxScrollOffset;
    setScrollOffset(nextOffset);

    const approxX = nextOffset + 240;
    const closestIdx = cardPositions.findIndex((pos) => pos >= approxX);
    if (closestIdx >= 0) {
      isMouseDrivenRef.current = true;
      setFocusedTrackIdx(closestIdx);
    }
  };

  const handleSliderMouseDown = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    isSliderDraggingRef.current = true;
    handleSliderScrub(e.clientX);

    const onMove = (moveEv: MouseEvent) => {
      if (isSliderDraggingRef.current) {
        handleSliderScrub(moveEv.clientX);
      }
    };
    const onUp = () => {
      isSliderDraggingRef.current = false;
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  };

  const totalContentWidth = totalTrackWidth + 260;
  const thumbWidthPct = Math.max(12, Math.min(100, (viewportWidth / Math.max(1, totalContentWidth)) * 100));
  const thumbLeftPct = maxScrollOffset > 0 ? (scrollOffset / maxScrollOffset) * (100 - thumbWidthPct) : 0;

  return (
    <div className="flex-1 flex flex-col relative z-10 overflow-hidden select-none">
      {/* Main Full-Bleed 2-Row Hardware-Accelerated Carousel Stage */}
      <div
        ref={stageViewportRef}
        onWheel={handleWheel}
        onMouseDown={handleStageMouseDown}
        onMouseMove={handleStageMouseMove}
        onMouseUp={handleStageMouseUp}
        className={`flex-1 flex flex-col justify-center px-8 xl:px-12 py-2 min-h-0 overflow-hidden relative select-none ${
          isDragging ? 'cursor-grabbing' : 'cursor-default'
        }`}
      >
        <div className="w-full flex items-center overflow-visible relative py-1">
          {flattenedSongs.length === 0 ? (
            <div className="w-full flex flex-col items-center justify-center text-center p-12 space-y-3">
              <Music className="w-16 h-16 text-white/20 animate-pulse" />
              <h3 className="text-xl font-black text-white uppercase tracking-wider">
                {searchQuery || letterFilter ? 'No Tracks Matched' : 'No Songs Found'}
              </h3>
              <p className="text-xs text-slate-300 max-w-sm">
                Try switching the category or clearing the search filter.
              </p>
              {(searchQuery || letterFilter) && (
                <button
                  type="button"
                  onClick={() => {
                    setSearchQuery('');
                    setLetterFilter(null);
                  }}
                  className="px-4 py-1.5 rounded-full bg-white/15 hover:bg-white/25 text-white text-xs font-bold uppercase tracking-wider cursor-pointer"
                >
                  Clear Filter
                </button>
              )}
            </div>
          ) : (
            <div
              className="flex items-start"
              style={{
                transform: `translate3d(-${scrollOffset}px, 0, 0)`,
                transition: isDragging || isWheelActive || isSliderDraggingRef.current
                  ? 'none'
                  : 'transform 260ms cubic-bezier(0.16, 1, 0.3, 1)',
                willChange: 'transform',
              }}
            >
              {groups.map((group, gIdx) => {
                const showHeader = Boolean(group.label);
                return (
                  <div
                    key={group.id}
                    className="flex flex-col flex-shrink-0"
                    style={{ marginRight: 36 }}
                  >
                    {/* Horizontal Group Header Title above the group's cards */}
                    {showHeader && (
                      <div className="flex items-center pb-2 pt-0.5">
                        <button
                          type="button"
                          onClick={() => {
                            onRequestFocusCarousel?.();
                            setFocusedGroupIdx(gIdx);
                            onZoneChange?.('group_headers');
                            const firstFlat = findFlatIdx(gIdx, 0);
                            if (firstFlat >= 0 && firstFlat < flattenedSongs.length) {
                              setFocusedTrackIdx(firstFlat);
                            }
                          }}
                          className={`flex items-center space-x-2 px-3.5 py-1.5 rounded-full text-xs font-black uppercase tracking-wider transition-all duration-150 cursor-pointer ${
                            focusedZone === 'group_headers' && focusedGroupIdx === gIdx
                              ? 'ring-2 ring-cyan-400 bg-cyan-500/20 text-white scale-105 shadow-[0_0_18px_rgba(34,211,238,0.5)] border border-cyan-400/50'
                              : 'bg-white/[0.08] hover:bg-white/15 text-white/80 hover:text-white border border-white/10'
                          }`}
                        >
                          {(primarySort === 'recommended' || !primarySort) && (
                            <>
                              <Sparkles className="w-3.5 h-3.5 text-cyan-400 flex-shrink-0" />
                              <span className="text-xs font-black text-white tracking-wide">
                                {group.label}
                              </span>
                            </>
                          )}
                          {primarySort === 'title' && (
                            <span className="text-sm font-black text-cyan-300 font-sans tracking-wide">
                              {group.label}
                            </span>
                          )}
                          {primarySort === 'artist' && (
                            <>
                              <Mic className="w-3.5 h-3.5 text-cyan-400 flex-shrink-0" />
                              <span className="text-xs font-black text-white truncate max-w-[200px] tracking-wide">
                                {group.label}
                              </span>
                            </>
                          )}
                          {primarySort === 'year' && (
                            <>
                              <Calendar className="w-3.5 h-3.5 text-violet-400 flex-shrink-0" />
                              <span className="text-xs font-black text-white font-mono tracking-wide">
                                {group.label}
                              </span>
                            </>
                          )}
                          {primarySort === 'genre' && (
                            <>
                              <Disc className="w-3.5 h-3.5 text-pink-400 flex-shrink-0" />
                              <span className="text-xs font-black text-white tracking-wide">
                                {group.label}
                              </span>
                            </>
                          )}
                          <span className="text-[10px] text-white/50 font-mono font-bold pl-0.5">
                            • {group.songs.length} {group.songs.length === 1 ? 'TRACK' : 'TRACKS'}
                          </span>
                        </button>
                      </div>
                    )}

                    {/* 2-Row Grid for this group */}
                    <div className="grid grid-rows-2 grid-flow-col gap-x-5 gap-y-4 auto-cols-max items-start py-1">
                      {group.songs.map((song, lIdx) => {
                        const flatIdx = flatIndexMap.get(song.id) ?? findFlatIdx(gIdx, lIdx);
                        const isFocused = focusedZone === 'carousel' && flatIdx === focusedTrackIdx;

                        return (
                          <SongCard
                            key={song.id}
                            song={song}
                            isFocused={isFocused}
                            onClick={() => {
                              if (hasDraggedRef.current) {
                                return;
                              }
                              onRequestFocusCarousel?.();
                              setFocusedTrackIdx(flatIdx);
                              gameSound.playConfirm();
                              onSelectSongForReady(song);
                            }}
                            onMouseEnter={() => {
                              if (isDragging || isSliderDraggingRef.current) return;
                              isMouseDrivenRef.current = true;
                              onRequestFocusCarousel?.();
                              setFocusedTrackIdx(flatIdx);
                            }}
                          />
                        );
                      })}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Interactive Bottom Slider Scrub Track */}
        {maxScrollOffset > 0 && (
          <div className="w-full flex items-center justify-center py-2 relative z-20">
            <div
              ref={sliderTrackRef}
              onMouseDown={handleSliderMouseDown}
              className="w-64 sm:w-80 md:w-96 h-1.5 rounded-full bg-white/10 hover:bg-white/20 relative cursor-pointer group transition-all"
              title="Click or drag to scrub tracks"
            >
              <div
                className="absolute top-0 bottom-0 rounded-full bg-cyan-400 shadow-[0_0_12px_rgba(34,211,238,0.6)] group-hover:brightness-125 transition-all duration-75"
                style={{
                  left: `${thumbLeftPct}%`,
                  width: `${thumbWidthPct}%`,
                }}
              />
            </div>
          </div>
        )}
      </div>

      {/* Quick Jump & Search Overlay */}
      <QuickJumpOverlay
        isOpen={isSearchActive}
        onClose={closeSearch}
        searchQuery={searchQuery}
        onSearchChange={setSearchQuery}
        onSelectLetter={(letter) => setLetterFilter(letter)}
        totalMatches={flattenedSongs.length}
      />

      {/* AI Sync Modal */}
      {aiSyncSong && (
        <AiSyncModal
          song={aiSyncSong}
          onClose={() => setAiSyncSong(null)}
          onSyncComplete={() => {
            setAiSyncSong(null);
            onRefreshLibrary();
          }}
        />
      )}
    </div>
  );
};
