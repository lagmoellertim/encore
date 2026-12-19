import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useShell } from '../../shell/ShellContext';
import { useSettings } from '../../hooks/useSettings';
import { GetSongsView } from './GetSongsView';
import type { DownloadJob, StoreFilters, StoreShelfData, StoreSong, StoreSort, StoreSource } from '../viewTypes';
import {
  storeSources,
  storeShelf,
  storeSearch,
  storePreviewPlay,
  previewStop,
  downloadsStart,
  downloadsCancel,
  downloadsRetry,
  downloadsRemove,
  downloadsClearFinished,
  downloadsList,
  getMediaUrlSync,
  listenStoreSourcesChanged,
  listenStoreCovers,
  listenDownloadsChanged,
} from '../../services/api';

const ALL_SORTS: StoreSort[] = ['newest', 'views', 'rating'];

function mapSong(s: StoreSong): StoreSong {
  return {
    ...s,
    cover: s.cover ? (getMediaUrlSync(s.cover) ?? s.cover) : null,
  };
}

async function loadFilteredPage(filters: StoreFilters, cursor?: string) {
  const page = await storeShelf('views', cursor, filters);
  return { songs: (page.songs as StoreSong[]).map(mapSong), nextCursor: page.nextCursor };
}

function mapJob(j: DownloadJob): DownloadJob {
  if (j.song && j.song.cover) {
    return {
      ...j,
      song: {
        ...j.song,
        cover: getMediaUrlSync(j.song.cover) ?? j.song.cover,
      },
    };
  }
  return j;
}

function applyCovers(songs: StoreSong[], coversMap: Map<string, { cover: string; color: string }>): StoreSong[] {
  let changed = false;
  const next = songs.map((s) => {
    const c = coversMap.get(s.key);
    if (c) {
      const resolved = getMediaUrlSync(c.cover) ?? c.cover;
      if (s.cover !== resolved || s.color !== c.color) {
        changed = true;
        return { ...s, cover: resolved, color: c.color };
      }
    }
    return s;
  });
  return changed ? next : songs;
}

export interface GetSongsScreenProps {
  initialTab?: 'discover' | 'downloads';
}

export function GetSongsScreen({ initialTab }: GetSongsScreenProps) {
  const { openGetReady, openTab } = useShell();
  const { settings } = useSettings();

  const [sources, setSources] = useState<StoreSource[]>([]);
  const [shelves, setShelves] = useState<StoreShelfData[]>([]);
  const [jobs, setJobs] = useState<DownloadJob[]>([]);
  const [searchResults, setSearchResults] = useState<StoreSong[] | null>(null);
  const [previewPlaying, setPreviewPlaying] = useState<boolean>(false);

  const previewTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const previewPlayingRef = useRef<boolean>(false);
  const shelfCursorsRef = useRef<Record<string, string | null>>({});
  const searchCursorRef = useRef<string | null>(null);
  const searchFilters = useRef<StoreFilters | undefined>(undefined);
  const currentQueryRef = useRef<string>('');

  // 1. Initial load of sources & downloads
  useEffect(() => {
    storeSources()
      .then((srcs) => {
        setSources(srcs as StoreSource[]);
      })
      .catch((err) => console.warn('Failed to load store sources:', err));

    downloadsList()
      .then((jl) => {
        setJobs((jl as DownloadJob[]).map(mapJob));
      })
      .catch((err) => console.warn('Failed to load downloads list:', err));
  }, []);

  // 2. Listen to backend events
  useEffect(() => {
    let unlistenSources: (() => void) | undefined;
    let unlistenCovers: (() => void) | undefined;
    let unlistenDownloads: (() => void) | undefined;

    listenStoreSourcesChanged((e) => {
      setSources(e.sources as StoreSource[]);
    })
      .then((fn) => {
        unlistenSources = fn;
      })
      .catch(console.warn);

    listenStoreCovers((e) => {
      const coverMap = new Map(e.covers.map((c) => [c.key, { cover: c.cover, color: c.color }]));
      setShelves((prev) =>
        prev.map((sh) => ({
          ...sh,
          songs: applyCovers(sh.songs, coverMap),
        }))
      );
      setSearchResults((prev) => (prev ? applyCovers(prev, coverMap) : null));
      setJobs((prev) =>
        prev.map((j) => {
          if (j.song) {
            const c = coverMap.get(j.song.key);
            if (c) {
              const resolved = getMediaUrlSync(c.cover) ?? c.cover;
              if (j.song.cover !== resolved || j.song.color !== c.color) {
                return { ...j, song: { ...j.song, cover: resolved, color: c.color } };
              }
            }
          }
          return j;
        })
      );
    })
      .then((fn) => {
        unlistenCovers = fn;
      })
      .catch(console.warn);

    listenDownloadsChanged((e) => {
      setJobs((e.jobs as DownloadJob[]).map(mapJob));
    })
      .then((fn) => {
        unlistenDownloads = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlistenSources) unlistenSources();
      if (unlistenCovers) unlistenCovers();
      if (unlistenDownloads) unlistenDownloads();
    };
  }, []);

  // 3. Load shelves when sources change
  useEffect(() => {
    const readySources = sources.filter((s) => (s.readiness ? s.readiness.ready : true));
    if (readySources.length === 0) {
      setShelves([]);
      return;
    }

    const supportedSorts = ALL_SORTS.filter((sort) =>
      readySources.some((src) => src.sorts && src.sorts.includes(sort))
    );

    if (supportedSorts.length === 0) {
      setShelves([]);
      return;
    }

    // Initialize shelves with loading state
    setShelves(
      supportedSorts.map((sort) => ({
        sort,
        songs: [],
        more: false,
        loading: true,
      }))
    );

    let cancelled = false;
    supportedSorts.forEach((sort) => {
      shelfCursorsRef.current[sort] = null;
      storeShelf(sort, null)
        .then((res) => {
          if (cancelled) return;
          shelfCursorsRef.current[sort] = res.songs.length.toString();
          setShelves((prev) =>
            prev.map((sh) =>
              sh.sort === sort
                ? {
                    ...sh,
                    songs: (res.songs as StoreSong[]).map(mapSong),
                    total: res.total != null ? res.total : undefined,
                    more: res.more,
                    loading: false,
                  }
                : sh
            )
          );
        })
        .catch((err) => {
          if (cancelled) return;
          console.warn(`Failed to fetch shelf ${sort}:`, err);
          setShelves((prev) => prev.map((sh) => (sh.sort === sort ? { ...sh, loading: false } : sh)));
        });
    });

    return () => {
      cancelled = true;
    };
  }, [sources]);

  // 4. Load more songs on a shelf
  const handleLoadMore = useCallback((sort: StoreSort) => {
    setShelves((prev) => prev.map((sh) => (sh.sort === sort ? { ...sh, loading: true } : sh)));
    const cursor = shelfCursorsRef.current[sort] ?? null;
    storeShelf(sort, cursor)
      .then((res) => {
        const nextOffset = ((cursor ? parseInt(cursor, 10) : 0) + res.songs.length).toString();
        shelfCursorsRef.current[sort] = nextOffset;

        setShelves((prev) =>
          prev.map((sh) => {
            if (sh.sort !== sort) return sh;
            const existingKeys = new Set(sh.songs.map((s) => s.key));
            const newSongs = (res.songs as StoreSong[]).filter((s) => !existingKeys.has(s.key));
            return {
              ...sh,
              songs: [...sh.songs, ...newSongs],
              total: res.total != null ? res.total : sh.total,
              more: res.more,
              loading: false,
            };
          })
        );
      })
      .catch((err) => {
        console.warn(`Failed to load more for shelf ${sort}:`, err);
        setShelves((prev) => prev.map((sh) => (sh.sort === sort ? { ...sh, loading: false } : sh)));
      });
  }, []);

  // 5. Search
  const handleSearch = useCallback((query: string, filters?: StoreFilters) => {
    searchFilters.current = filters;
    searchCursorRef.current = null;
    currentQueryRef.current = query;
    const trimmed = query.trim();
    if (!trimmed) {
      setSearchResults(null);
      searchCursorRef.current = null;
      return;
    }

    storeSearch(trimmed, null, false, filters)
      .then((res) => {
        if (filters !== searchFilters.current || currentQueryRef.current.trim() !== trimmed) return;
        setSearchResults((res.songs as StoreSong[]).map(mapSong));
        searchCursorRef.current = res.nextCursor ?? null;
      })
      .catch((err) => {
        if (filters !== searchFilters.current || currentQueryRef.current.trim() !== trimmed) return;
        console.warn('Failed to perform store search:', err);
        setSearchResults([]);
        searchCursorRef.current = null;
      });
  }, []);

  const handleLoadMoreResults = useCallback(() => {
    const cursor = searchCursorRef.current;
    const query = currentQueryRef.current.trim();
    if (!cursor || !query) return;

    const filters = searchFilters.current;
    storeSearch(query, cursor, false, filters)
      .then((res) => {
        if (filters !== searchFilters.current || currentQueryRef.current.trim() !== query) return;
        searchCursorRef.current = res.nextCursor ?? null;
        setSearchResults((prev) => {
          if (!prev) return res.songs as StoreSong[];
          const existingKeys = new Set(prev.map((s) => s.key));
          const newSongs = (res.songs as StoreSong[]).filter((s) => !existingKeys.has(s.key));
          return [...prev, ...newSongs];
        });
      })
      .catch((err) => console.warn('Failed to load more search results:', err));
  }, []);

  // 6. Preview audio management (150ms debounce)
  const handleFocusSong = useCallback((song: StoreSong | null) => {
    if (previewTimerRef.current) {
      clearTimeout(previewTimerRef.current);
      previewTimerRef.current = null;
    }

    if (previewPlayingRef.current) {
      previewStop().catch(console.warn);
      previewPlayingRef.current = false;
      setPreviewPlaying(false);
    }

    if (song && (song.hasPreview || (song as unknown as { preview?: boolean }).preview)) {
      const sourceId = song.sourceId;
      const resultId = song.versions?.[0]?.resultId ?? song.key;
      const timer = setTimeout(() => {
        previewPlayingRef.current = true;
        storePreviewPlay(sourceId, resultId)
          .then(() => {
            if (previewTimerRef.current === timer) setPreviewPlaying(true);
          })
          .catch((err) => {
            console.warn('Failed to play store preview:', err);
          });
      }, 150);
      previewTimerRef.current = timer;
    }
  }, []);

  // Cleanup preview on unmount
  useEffect(() => {
    return () => {
      if (previewTimerRef.current) {
        clearTimeout(previewTimerRef.current);
        previewTimerRef.current = null;
      }
      if (previewPlayingRef.current) {
        previewStop().catch(console.warn);
      }
    };
  }, []);

  // 7. Download actions
  const handleGet = useCallback((song: StoreSong, resultId?: string) => {
    const targetResultId = resultId || song.versions?.[0]?.resultId || song.key;
    downloadsStart(song.sourceId, targetResultId).catch(console.warn);
  }, []);

  const handleCancel = useCallback((id: string) => {
    downloadsCancel(id).catch(console.warn);
  }, []);

  const handleRetry = useCallback((id: string) => {
    downloadsRetry(id).catch(console.warn);
  }, []);

  const handleRemove = useCallback((id: string) => {
    downloadsRemove(id).catch(console.warn);
  }, []);

  const handleClearFinished = useCallback(() => {
    downloadsClearFinished().catch(console.warn);
  }, []);

  // 8. Navigation
  const handleSing = useCallback(
    (songId: string) => {
      openGetReady(songId);
    },
    [openGetReady]
  );

  const handleBack = useCallback(() => {
    openTab('library');
  }, [openTab]);

  const usableCount = useMemo(() => sources.filter((s) => (s.readiness ? s.readiness.ready : true)).length, [sources]);

  const handleOpenSettings = useCallback(() => {
    if (usableCount === 0) {
      openTab('settings', { section: 'plugins' });
    } else {
      openTab('settings');
    }
  }, [usableCount, openTab]);

  // Expose test hooks for automated test suites
  useEffect(() => {
    window.__getSongs = {
      setSources: (s: StoreSource[]) => setSources(s),
      setJobs: (j: DownloadJob[]) => setJobs(j),
      setShelves: (sh: StoreShelfData[]) => setShelves(sh),
      sources,
      shelves,
      jobs,
      searchResults,
    };
    return () => {
      delete window.__getSongs;
    };
  }, [sources, shelves, jobs, searchResults]);

  return (
    <GetSongsView
      sources={sources}
      shelves={shelves}
      searchResults={searchResults}
      jobs={jobs}
      previewPlaying={previewPlaying}
      reduceMotion={settings.reduce_motion}
      start={initialTab === 'downloads' ? { view: 'downloads' } : { view: 'discover' }}
      onLoadMore={handleLoadMore}
      loadFilteredPage={sources.some((s) => s.sorts.includes('views')) ? loadFilteredPage : undefined}
      onSearch={handleSearch}
      onLoadMoreResults={handleLoadMoreResults}
      onFocusSong={handleFocusSong}
      onGet={handleGet}
      onCancel={handleCancel}
      onRetry={handleRetry}
      onRemove={handleRemove}
      onClearFinished={handleClearFinished}
      onSing={handleSing}
      onBack={handleBack}
      onOpenSettings={handleOpenSettings}
    />
  );
}
