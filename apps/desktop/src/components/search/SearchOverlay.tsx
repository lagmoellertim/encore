import { useState, useEffect, useRef, useCallback, useMemo } from 'react';
import { useInputDevice, type KeyboardLayer } from '../../design-system';
import {
  queryLibrary,
  setFavorite as apiSetFavorite,
  type SongSummary,
  getMediaUrlSync,
} from '../../services/api';
import { useShell } from '../../shell/ShellContext';
import { useAudioPreview } from '../../hooks/useAudioPreview';
import { SearchOverlayView, type SearchFocusRequest, type SearchSong } from './SearchOverlayView';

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

/** A library row as the View shows it: the IPC row plus its cover as an image URL. */
function toSearchSong(song: SongSummary): SearchSong {
  return { ...song, coverUrl: getMediaUrlSync(song.cover) ?? null };
}

/**
 * The search screen's container: loads results from Rust, listens for the screen's events,
 * saves the session for Get Ready, plays previews and renders SearchOverlayView.
 */
export function SearchOverlay({ onClose, onSelectSong }: SearchOverlayProps) {
  const { addToast } = useShell();
  const { device } = useInputDevice();

  const prefersReducedMotion =
    typeof window !== 'undefined' &&
    window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches;

  // Read once, on the first render: the session this screen opens with.
  const [start] = useState(() => {
    const returning = !!activeSession?.lastSelectedSongId;
    return {
      returning,
      pendingSongId: activeSession?.lastSelectedSongId ?? null,
      query: returning && activeSession ? activeSession.query : '',
      layer: returning && activeSession ? activeSession.layer : ('letters' as KeyboardLayer),
    };
  });
  const pendingSongIdRef = useRef<string | null>(start.pendingSongId);

  // Clear single-use restoration flag from activeSession
  if (activeSession) {
    activeSession.lastSelectedSongId = null;
  }

  const [query, setQuery] = useState<string>(start.query);
  const layerRef = useRef<KeyboardLayer>(start.layer);
  const [isClosing, setIsClosing] = useState<boolean>(false);
  const [results, setResults] = useState<SongSummary[]>([]);
  const [recentSongs, setRecentSongs] = useState<SongSummary[]>([]);
  const [totalMatches, setTotalMatches] = useState<number>(0);
  const [focusRequest, setFocusRequest] = useState<SearchFocusRequest | null>(null);
  const [previewSongId, setPreviewSongId] = useState<string | null>(null);

  const viewResults = useMemo(() => results.map(toSearchSong), [results]);
  const viewRecent = useMemo(() => recentSongs.map(toSearchSong), [recentSongs]);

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
                setFocusRequest({ index: idx, enter: true, leaveIfEmpty: false });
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

  // Perform search whenever query changes
  useEffect(() => {
    const trimmed = query.trim();
    if (!trimmed) {
      setResults([]);
      setTotalMatches(0);
      if (!pendingSongIdRef.current) {
        setFocusRequest({ index: 0, enter: false, leaveIfEmpty: false });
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
              setFocusRequest({ index: idx, enter: true, leaveIfEmpty: false });
            } else {
              setFocusRequest({ index: 0, enter: false, leaveIfEmpty: false });
            }
          } else {
            setFocusRequest({ index: 0, enter: false, leaveIfEmpty: true });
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

  const isQueryEmpty = !query.trim();
  const currentRows = isQueryEmpty ? recentSongs : results;
  const previewSong = useMemo(
    () => (previewSongId ? currentRows.find((s) => s.id === previewSongId) ?? null : null),
    [previewSongId, currentRows]
  );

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
  const playingSongId = isPreviewPlaying && previewSong ? previewSong.id : null;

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

  // Typing stops the preview, and the next results mustn't preview what lands under the pointer.
  const handleQuery = useCallback(
    (next: string) => {
      previewStop();
      setQuery(next);
    },
    [previewStop]
  );

  const handleLayerChange = useCallback((next: KeyboardLayer) => {
    layerRef.current = next;
  }, []);

  const handleSelectSong = useCallback(
    (song: SearchSong) => {
      if (song.broken_reason) {
        addToast(song.broken_reason, { type: 'error' });
        return;
      }
      previewStop();
      setSearchSession({
        query,
        layer: layerRef.current,
        lastSelectedSongId: song.id,
      });
      // The View only shows rows from currentRows, so the song is there.
      const full = currentRows.find((s) => s.id === song.id);
      if (full) onSelectSong(full);
    },
    [addToast, onSelectSong, previewStop, query, currentRows]
  );

  const toggleFavorite = useCallback((song: SearchSong) => {
    const nextFav = !song.is_favorite;
    apiSetFavorite(song.id, nextFav).catch(() => {});
    const updater = (s: SongSummary) =>
      s.id === song.id ? { ...s, is_favorite: nextFav } : s;
    setResults((prev) => prev.map(updater));
    setRecentSongs((prev) => prev.map(updater));
  }, []);

  return (
    <SearchOverlayView
      device={device}
      initialQuery={start.query}
      initialLayer={start.layer}
      startInResults={start.returning}
      results={viewResults}
      recentSongs={viewRecent}
      totalMatches={totalMatches}
      playingSongId={playingSongId}
      focusRequest={focusRequest}
      closing={isClosing}
      onQuery={handleQuery}
      onLayerChange={handleLayerChange}
      onPreviewChange={setPreviewSongId}
      onFastScroll={markScrolling}
      onSelectSong={handleSelectSong}
      onToggleFavorite={toggleFavorite}
      onClose={handleClose}
    />
  );
}
