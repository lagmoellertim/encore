import { sameArtist, similarSongs } from './artists';
import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { useAction, useInputDevice, useScope } from '../../input';
import {
  Button,
  Glyph,
  Hint,
  Icon,
  JobRow,
  failureText,
  OnScreenKeyboard,
  Overlay,
  RowCover,
  SearchIcon,
  Stars,
  StateBadge,
  StoreCard,
  StoreShelf,
  StoreTile,
  TabTrack,
  Toast,
  cardColor,
  cx,
} from '../../design-system/encore';
import type {
  DownloadJob,
  DownloadJobState,
  GetSongsViewProps,
  StoreSong,
  StoreSort,
  StoreVersion,
} from '../viewTypes';
import '../library/library.css';
import './get-songs.css';

/*
 * Get Songs View.
 * A pure View drawn from props with its own spatial navigation, input handling, and focus memory.
 * No IPC or services reachable (check-view-purity).
 */

type Tab = 'discover' | 'downloads';
type View = { kind: 'home' } | { kind: 'category'; shelfId: string } | { kind: 'search' };

const HOME_PAD = 14;

type Primary =
  | { kind: 'get' }
  | { kind: 'sing' }
  | { kind: 'waiting' }
  | { kind: 'running'; step: string; fraction: number }
  | { kind: 'retry'; message: string };

const PRIMARY_LABEL: Record<Primary['kind'], string> = {
  get: 'Get',
  sing: 'Sing',
  waiting: 'Waiting',
  running: 'Getting',
  retry: 'Retry',
};

const SHELF_TITLES: Record<StoreSort, string> = {
  newest: 'New songs',
  views: 'Popular',
  rating: 'Top rated',
};

export type { GetSongsViewProps };

export function GetSongsView(props: GetSongsViewProps) {
  const {
    sources,
    shelves,
    searchResults,
    jobs,
    previewPlaying = false,
    reduceMotion = false,
    still: propStill = false,
    cols = 7,
    start,
    openVersions: startVersions,
    loading = false,
    toasts = [],
    onGet,
    onCancel,
    onRetry,
    onRemove,
    onClearFinished,
    onSing,
    onBack,
    onOpenSettings,
    onSearch,
    onLoadMore,
    onLoadMoreResults,
    onFocusSong,
  } = props;

  const still = propStill || reduceMotion;
  const inputDevice = useInputDevice();
  const typing = inputDevice.glyphDevice === 'key';

  const usable = useMemo(
    () =>
      sources.filter((s) => {
        const legacy = s as typeof s & { readiness?: { ready: boolean } };
        return legacy.readiness ? legacy.readiness.ready : true;
      }),
    [sources]
  );
  const usableIds = useMemo(() => new Set(usable.map((s) => s.id)), [usable]);
  const multi = usable.length > 1;
  const sourceOnTiles = multi;
  const sourceName = (id: string) => sources.find((s) => s.id === id)?.name ?? id;

  const [tab, setTab] = useState<Tab>(start?.view === 'downloads' ? 'downloads' : 'discover');
  const [view, setView] = useState<View>(
    start?.view === 'category'
      ? { kind: 'category', shelfId: start.shelfId }
      : start?.view === 'search'
        ? { kind: 'search' }
        : { kind: 'home' }
  );

  type LegacySong = StoreSong & { id?: string; preview?: boolean; versions?: StoreVersion[] | number };
  type LegacyShelf = (typeof shelves)[number] & {
    results?: LegacySong[];
    from?: string[];
    id?: string;
    name?: string;
    why?: string;
  };
  type LegacyVersion = StoreVersion & { id?: string };
  type LegacyJob = DownloadJob & { id?: string };

  // Map of all songs by key or id
  const byKey = useMemo(() => {
    const m = new Map<string, StoreSong>();
    for (const s of shelves as LegacyShelf[]) {
      const list = s.songs ?? s.results ?? [];
      for (const r of list as LegacySong[]) {
        const k = r.key ?? r.id;
        if (k) m.set(k, r);
      }
    }
    if (searchResults) {
      for (const r of searchResults as LegacySong[]) {
        const k = r.key ?? r.id;
        if (k) m.set(k, r);
      }
    }
    for (const j of jobs) {
      if (j.song) {
        const k = j.song.key ?? (j.song as LegacySong).id;
        if (k) m.set(k, j.song);
      }
    }
    return m;
  }, [shelves, searchResults, jobs]);

  const songKey = (r: StoreSong | undefined) => (r ? (r.key ?? (r as LegacySong).id ?? '') : '');

  const jobOf = (r: StoreSong | undefined): DownloadJob | undefined => {
    if (!r) return undefined;
    const key = songKey(r);
    const versionIds = new Set(
      Array.isArray(r.versions) ? r.versions.map((v) => v.resultId ?? (v as LegacyVersion).id) : []
    );
    return jobs.find((j) => {
      const jKey = j.song ? songKey(j.song) : undefined;
      return jKey === key || versionIds.has(j.resultId) || j.resultId === key || (j as LegacyJob).id === key;
    });
  };

  const primary = (r: StoreSong | undefined): Primary => {
    if (!r) return { kind: 'get' };
    const j = jobOf(r);
    if (j?.state === 'running') return { kind: 'running', step: j.step, fraction: j.fraction ?? 0 };
    if (j?.state === 'waiting') return { kind: 'waiting' };
    if (j?.state === 'failed') return { kind: 'retry', message: failureText(j.step, j.message) };
    if (r.inLibrary != null || j?.state === 'done') return { kind: 'sing' };
    return { kind: 'get' };
  };

  /* ---- Discover: shelves ---- */
  const blocked = usable.length === 0;

  const [artistMenu, setArtistMenu] = useState<StoreSong | null>(null);
  const [relatedTo, setRelatedTo] = useState<StoreSong | null>(null);
  const [artistOnly, setArtistOnly] = useState('');
  const catalog = useMemo(
    () => Array.from(byKey.values()).filter((song) => usableIds.has(song.sourceId)),
    [byKey, usableIds]
  );
  const related = useMemo(() => (artistMenu ? similarSongs(artistMenu, catalog) : undefined), [artistMenu, catalog]);
  const shown = useMemo(() => {
    return (shelves as LegacyShelf[]).map((s) => {
      const rawSongs: StoreSong[] = s.songs ?? s.results ?? [];
      const fromSources: string[] = s.from
        ? s.from.filter((id) => usableIds.has(id))
        : usable.filter((src) => src.sorts.includes(s.sort)).map((src) => src.id);
      return {
        ...s,
        id: s.id ?? s.sort,
        name: s.name ?? SHELF_TITLES[s.sort] ?? s.sort,
        from: fromSources,
        results: rawSongs.filter((r) => usableIds.has(r.sourceId)),
      };
    });
  }, [shelves, usable, usableIds]);

  const rows = shown.filter((s) => loading || s.results.length);
  const focusRows = loading ? [] : rows.map((s, i) => (s.results.length ? i : -1)).filter((i) => i >= 0);
  const [rowAt, setRowAt] = useState(() => focusRows[0] ?? 0);
  const [colAt, setColAt] = useState<number[]>(() => rows.map(() => 0));
  const col = colAt[rowAt] ?? 0;
  // The column list starts empty while the shelves load, so a row past its end must grow it, or the move is lost.
  const setCol = (row: number, c: number) =>
    setColAt((prev) => {
      const next = prev.slice();
      while (next.length <= row) next.push(0);
      next[row] = c;
      return next;
    });

  /* ---- Category: See all full list ---- */
  const similar = useMemo(() => (relatedTo ? similarSongs(relatedTo, catalog) : undefined), [relatedTo, catalog]);
  const catShelf =
    view.kind === 'category' && view.shelfId === 'related' && similar && relatedTo
      ? {
          name: `More like ${relatedTo.artist}`,
          why: `Other artists · ${similar.reason}`,
          results: similar.songs,
          total: similar.songs.length,
          from: [],
          sort: 'newest' as const,
          more: false,
          id: 'related',
        }
      : view.kind === 'category'
        ? shown.find((s) => s.id === view.shelfId || s.sort === view.shelfId)
        : undefined;
  const catResults = catShelf?.id === 'related' ? catShelf.results : (catShelf?.results.slice(0, 40) ?? []);
  const [catAt, setCatAt] = useState(0);

  /* ---- Search ---- */
  const [query, setQuery] = useState(start?.view === 'search' ? start.query : '');
  const [searchZone, setSearchZone] = useState<'keys' | 'results'>(
    start?.view === 'search' && start.query ? 'results' : 'keys'
  );
  const [searchRow, setSearchRow] = useState(0);

  const results = useMemo(() => {
    if (searchResults !== undefined && searchResults !== null) {
      return artistOnly ? searchResults.filter((song) => sameArtist(song.artist, artistOnly)) : searchResults;
    }
    const q = query.trim().toLowerCase();
    if (!q) return [];
    const all = Array.from(byKey.values());
    return all
      .filter((r) => usableIds.has(r.sourceId))
      .filter((r) =>
        artistOnly
          ? sameArtist(r.artist, artistOnly)
          : r.title.toLowerCase().includes(q) || r.artist.toLowerCase().includes(q)
      )
      .slice(0, 30);
  }, [searchResults, query, byKey, usableIds, artistOnly]);

  const searching = tab === 'discover' && view.kind === 'search';
  useScope('gs-keys', searching && !typing && searchZone === 'keys');

  /* ---- Downloads ---- */
  const ORDER: Record<DownloadJobState, number> = { running: 0, waiting: 1, failed: 2, done: 3 };
  const jobList = useMemo(() => [...jobs].sort((a, b) => ORDER[a.state] - ORDER[b.state]), [jobs]);
  const [jobAt, setJobAt] = useState(0);
  const jobFocus = Math.min(jobAt, Math.max(0, jobList.length - 1));
  const activeJobs = jobs.filter((j) => j.state === 'running' || j.state === 'waiting').length;
  const failedJobs = jobs.filter((j) => j.state === 'failed').length;

  /* ---- Versions ---- */
  const [versionsOf, setVersionsOf] = useState<StoreSong | null>(() => {
    if (!startVersions) return null;
    return byKey.get(startVersions) ?? null;
  });
  const [versionAt, setVersionAt] = useState(0);

  const versionList = (r: StoreSong): StoreVersion[] => {
    if (Array.isArray(r.versions) && r.versions.length) return r.versions;
    return [
      {
        resultId: songKey(r) + '-v1',
        creator: r.creator ?? undefined,
        edition: r.edition ?? undefined,
        goldenNotes: r.goldenNotes ?? undefined,
        rating: r.rating ?? undefined,
        views: r.views ?? undefined,
      },
    ];
  };

  /* ---- Focused song ---- */
  const focused: StoreSong | undefined =
    tab === 'downloads'
      ? jobList[jobFocus] && (jobList[jobFocus].song ?? byKey.get(jobList[jobFocus].resultId))
      : view.kind === 'category'
        ? catResults[catAt]
        : view.kind === 'search'
          ? results[Math.min(searchRow, results.length - 1)]
          : blocked
            ? undefined
            : rows[rowAt]?.results[col];

  const fp = primary(focused);

  // Report focused song change to container
  const onFocusSongRef = useRef(onFocusSong);
  onFocusSongRef.current = onFocusSong;
  useEffect(() => {
    onFocusSongRef.current?.(focused ?? null);
  }, [focused]);

  // Preview playing state
  const isPreviewing = !!(
    previewPlaying &&
    (focused?.hasPreview || (focused as { preview?: boolean } | undefined)?.preview)
  );

  /* ---- Actions ---- */
  const get = (r: StoreSong, versionId?: string) => {
    const p = primary(r);
    if (p.kind === 'sing' && !versionId) {
      onSing(r.inLibrary ?? songKey(r));
      return;
    }
    const j = jobOf(r);
    // While the song waits or comes in, the primary button is Cancel
    if (!versionId && (j?.state === 'running' || j?.state === 'waiting')) {
      onCancel(j.id);
      return;
    }
    if (j?.state === 'running' || j?.state === 'waiting') return;
    onGet(r, versionId);
  };

  const openSearch = () => {
    if (blocked) return;
    setTab('discover');
    setView({ kind: 'search' });
    setSearchZone(typing ? 'results' : 'keys');
    setSearchRow(0);
  };

  const goHome = () => {
    setRelatedTo(null);
    if (artistOnly) {
      setArtistOnly('');
      setQuery('');
      onSearch?.('');
    }
    setView({ kind: 'home' });
  };

  const openVersions = (r: StoreSong | undefined) => {
    if (!r) return;
    const rawVersions = (r as LegacySong).versions;
    const count = Array.isArray(rawVersions) ? rawVersions.length : (rawVersions ?? 1);
    if (count < 2) return;
    setVersionAt(0);
    setVersionsOf(r);
  };

  const enabled = { enabled: !versionsOf && !artistMenu };

  const artistActions = artistMenu
    ? [
        {
          label: `More by ${artistMenu.artist}`,
          detail: 'Search all song sources',
          run: () => {
            openSearch();

            setArtistOnly(artistMenu.artist);
            setQuery(artistMenu.artist);
            setSearchZone('results');
            onSearch?.(artistMenu.artist);
          },
        },
        ...(related?.songs.length
          ? [
              {
                label: `More like ${artistMenu.artist}`,
                detail: `Other artists · ${related.reason}`,
                run: () => {
                  goHome();
                  setCatAt(0);
                  setRelatedTo(artistMenu);
                  setView({ kind: 'category', shelfId: 'related' });
                },
              },
            ]
          : []),
        ...(artistMenu.versions?.length > 1
          ? [{ label: 'Versions', detail: 'Choose a chart', run: () => openVersions(artistMenu) }]
          : []),
      ]
    : [];

  useAction(
    'move',
    (dir) => {
      hoveredRef.current = false;
      if (tab === 'downloads') {
        if (dir === 'up') setJobAt(Math.max(0, jobFocus - 1));
        if (dir === 'down') setJobAt(Math.min(jobList.length - 1, jobFocus + 1));
        return;
      }
      if (view.kind === 'search') {
        if (dir === 'up') setSearchRow((r) => Math.max(0, r - 1));
        else if (dir === 'down') {
          setSearchRow((r) => {
            const next = Math.min(results.length - 1, r + 1);
            if (next >= results.length - 3) onLoadMoreResults?.();
            return next;
          });
        } else if (dir === 'left' && !typing) setSearchZone('keys');
        return;
      }
      if (view.kind === 'category') {
        const n = catResults.length;
        if (dir === 'left') setCatAt((i) => Math.max(0, i - 1));
        if (dir === 'right') setCatAt((i) => Math.min(n - 1, i + 1));
        if (dir === 'up') setCatAt((i) => (i - cols >= 0 ? i - cols : i));
        if (dir === 'down') {
          setCatAt((i) => {
            const next = i + cols < n ? i + cols : i;
            if (next >= n - cols && catShelf?.more) onLoadMore?.(catShelf.sort);
            return next;
          });
        }
        return;
      }
      if (!focusRows.length) return;
      const row = rows[rowAt];
      if (dir === 'left') setCol(rowAt, Math.max(0, col - 1));
      if (dir === 'right') setCol(rowAt, Math.min(row.results.length, col + 1));
      if (dir === 'up' || dir === 'down') {
        const k = focusRows.indexOf(rowAt) + (dir === 'up' ? -1 : 1);
        if (k < 0 || k >= focusRows.length) return;
        const to = focusRows[k];
        setRowAt(to);
        setCol(to, Math.min(rows[to].results.length, col));
      }
    },
    enabled
  );

  useAction(
    'confirm',
    () => {
      hoveredRef.current = false;
      if (blocked && tab === 'discover' && view.kind === 'home') {
        onOpenSettings();
        return;
      }
      if (tab === 'downloads') {
        const j = jobList[jobFocus];
        const r = j && (j.song ?? byKey.get(j.resultId));
        if (!r) return;
        if (j.state === 'failed') onRetry(j.id);
        else if (j.state === 'done') onSing(j.songId ?? r.inLibrary ?? j.resultId);
        return;
      }
      if (view.kind === 'home' && rows[rowAt] && col === rows[rowAt].results.length) {
        setCatAt(0);
        setView({ kind: 'category', shelfId: rows[rowAt].id });
        return;
      }
      if (focused) get(focused);
    },
    enabled
  );

  useAction(
    'secondary',
    () => {
      hoveredRef.current = false;
      if (tab === 'downloads') {
        const j = jobList[jobFocus];
        if (j) {
          if (j.state === 'running' || j.state === 'waiting') onCancel(j.id);
          else onRemove(j.id);
        }
        return;
      }
      if (focused?.artist.trim()) setArtistMenu(focused);
      else openVersions(focused);
    },
    enabled
  );

  useAction('search', openSearch, enabled);
  useAction('menu', onOpenSettings, enabled);
  useAction('prev', () => (tab === 'discover' ? onBack() : setTab('discover')), enabled);
  useAction('next', () => setTab('downloads'), enabled);
  useAction('options', () => tab === 'downloads' && onClearFinished(), enabled);
  useAction(
    'back',
    () => {
      hoveredRef.current = false;
      if (tab === 'downloads') return setTab('discover');
      if (view.kind === 'search' && !artistOnly && !typing && searchZone === 'results') return setSearchZone('keys');
      if (view.kind !== 'home') return goHome();
      onBack();
    },
    enabled
  );

  useAction('back', goHome, { scope: 'gs-keys' });

  /* ---- Scrolling: keep focused tile in view without scrolling on hover ---- */
  const hoveredRef = useRef(false);
  const homeRef = useRef<HTMLDivElement | null>(null);
  const rowRefs = useRef<(HTMLDivElement | null)[]>([]);

  useLayoutEffect(() => {
    if (tab !== 'discover' || view.kind !== 'home') return;
    if (hoveredRef.current) {
      hoveredRef.current = false;
      return;
    }
    const box = homeRef.current;
    const rowEl = rowRefs.current[rowAt];
    if (!box || !rowEl) return;
    const behavior: ScrollBehavior = still ? 'instant' : 'smooth';
    box.scrollTo({ top: rowAt === 0 ? 0 : rowEl.offsetTop - HOME_PAD, behavior });
    const track = rowEl.querySelector<HTMLDivElement>('.gs-row-track');
    const tile = track?.children[col] as HTMLElement | undefined;
    if (track && tile) {
      const left = tile.offsetLeft - track.offsetLeft;
      const right = left + tile.offsetWidth;
      const w = track.clientWidth;
      const pitch = tile.offsetWidth + 20;
      if (right > track.scrollLeft + w - pitch * 0.5) track.scrollTo({ left: right - w + pitch * 0.5, behavior });
      else if (left < track.scrollLeft + pitch * 0.5)
        track.scrollTo({ left: Math.max(0, left - pitch * 0.5), behavior });
    }
  }, [tab, view.kind, rowAt, col, still]);

  const catRef = useRef<HTMLDivElement | null>(null);
  /* Search results and the Downloads list scroll inside their own box, so the focused row is kept in view there too. */
  const resultsRef = useRef<HTMLDivElement | null>(null);
  const jobsRef = useRef<HTMLDivElement | null>(null);
  const keepRowInView = (box: HTMLElement | null, row: Element | undefined) => {
    if (!box || !row) return;
    const b = box.getBoundingClientRect();
    const e = row.getBoundingClientRect();
    if (e.bottom > b.bottom) box.scrollTop += e.bottom - b.bottom + 8;
    else if (e.top < b.top) box.scrollTop -= b.top - e.top + 8;
  };
  useLayoutEffect(() => {
    if (tab !== 'discover' || view.kind !== 'search' || searchZone !== 'results') return;
    if (hoveredRef.current) {
      hoveredRef.current = false;
      return;
    }
    keepRowInView(resultsRef.current, resultsRef.current?.children[Math.min(searchRow, results.length - 1)]);
  }, [tab, view.kind, searchZone, searchRow, results.length]);

  useLayoutEffect(() => {
    if (tab !== 'downloads') return;
    if (hoveredRef.current) {
      hoveredRef.current = false;
      return;
    }
    keepRowInView(jobsRef.current, jobsRef.current?.children[jobFocus]);
  }, [tab, jobFocus, jobList.length]);

  useLayoutEffect(() => {
    if (view.kind !== 'category') return;
    if (hoveredRef.current) {
      hoveredRef.current = false;
      return;
    }
    const box = catRef.current;
    const tile = box?.querySelector<HTMLElement>(`[data-cat-index="${catAt}"]`);
    if (!box || !tile) return;
    const rowTop = (tile.offsetParent === box ? tile.offsetTop : 0) - HOME_PAD;
    box.scrollTo({ top: Math.max(0, rowTop - tile.offsetHeight - 26), behavior: still ? 'instant' : 'smooth' });
  }, [catAt, still, view.kind]);

  /* ---- Drawing ---- */
  const tabs = ['Discover', activeJobs ? `Downloads · ${activeJobs}` : 'Downloads'];
  const activeTab = tab === 'discover' ? tabs[0] : tabs[1];

  const top = (
    <header className="encl-top">
      <button type="button" className="enc-btn enc-pill-btn gs-back" onClick={onBack}>
        <Glyph action="back" />
        Library
      </button>
      <nav aria-label="Get songs">
        <button
          type="button"
          className={cx('enc-btn enc-pill-btn', searching && 'is-on', blocked && 'is-disabled')}
          aria-label="Search online"
          disabled={blocked}
          onClick={openSearch}
        >
          <SearchIcon />
          Search
        </button>
        <span className="enc-divider-v" aria-hidden="true" />
        <Glyph action="prev" kind="small-box" />
        <TabTrack
          tabs={tabs}
          active={searching ? null : activeTab}
          onPick={(t) => {
            setTab(t === tabs[0] ? 'discover' : 'downloads');
            if (t === tabs[0] && view.kind === 'search') goHome();
          }}
        />
        <Glyph action="next" kind="small-box" />
      </nav>
      <button
        type="button"
        className="enc-btn enc-pill-btn encl-settings"
        aria-label="Settings"
        onClick={onOpenSettings}
      >
        <Icon name="gear" size={22} />
        Settings
        <Glyph action="menu" kind="small-box" />
      </button>
    </header>
  );

  let body;
  if (tab === 'downloads') {
    body = (
      <section className="encl-left gs-left" aria-label="Downloads">
        <div className="encl-head">
          <div>
            <h2>Downloads</h2>
            <span className="encl-count">
              {jobs.length
                ? [activeJobs ? `${activeJobs} getting` : null, failedJobs ? `${failedJobs} failed` : null, '3 at once']
                    .filter(Boolean)
                    .join(' · ')
                : ''}
            </span>
          </div>
        </div>
        {jobList.length ? (
          <div className="gs-jobs" ref={jobsRef}>
            {jobList.map((j, i) => {
              const r = j.song ?? byKey.get(j.resultId);
              if (!r) return null;
              const on = i === jobFocus;
              return (
                <JobRow
                  key={j.id}
                  song={r}
                  job={j}
                  source={sourceName(r.sourceId)}
                  on={on}
                  focused={on}
                  onClick={() => {
                    if (on) {
                      if (j.state === 'failed') onRetry(j.id);
                      else if (j.state === 'done') onSing(j.songId ?? r.inLibrary ?? j.resultId);
                    } else {
                      setJobAt(i);
                    }
                  }}
                  onHover={() => {
                    hoveredRef.current = true;
                    setJobAt(i);
                  }}
                />
              );
            })}
          </div>
        ) : (
          <div className="encl-empty">
            Nothing downloading
            <p className="encl-empty-note">
              Songs you get show up here. Go back to Discover with <Glyph action="prev" />
            </p>
          </div>
        )}
      </section>
    );
  } else if (view.kind === 'search') {
    const searchFocusRow = Math.min(searchRow, results.length - 1);
    body = (
      <section className="encl-left gs-left" aria-label="Search online">
        <div className="encl-search" role="search">
          <div className="encl-field">
            <SearchIcon size={28} color="#F4EFE6" />
            {typing ? (
              <input
                autoFocus
                className="encl-query encl-query-input"
                value={query}
                placeholder={`Search ${usable.map((s) => s.name).join(' and ') || 'online'}`}
                aria-label="Song or artist"
                spellCheck={false}
                autoComplete="off"
                maxLength={40}
                onChange={(e) => {
                  const val = e.target.value;
                  setArtistOnly('');
                  setQuery(val);
                  setSearchRow(0);
                  onSearch?.(val);
                }}
              />
            ) : (
              <span className="encl-query" aria-live="polite">
                <span>{query}</span>
                {searchZone === 'keys' ? <span className="encl-caret" aria-hidden="true" /> : null}
                {!query ? <span className="encl-placeholder">Song or artist</span> : null}
              </span>
            )}
            <span className="encl-res-count">
              {query.trim() ? `${results.length} from ${usable.map((s) => s.name).join(', ')}` : ''}
            </span>
            <button type="button" className="enc-btn encl-close" onClick={goHome}>
              <Glyph action="back" />
              Close
            </button>
          </div>
          <div className={cx('encl-search-body', typing && 'is-typing')}>
            {typing ? null : (
              <div className={cx('gs-osk', searchZone !== 'keys' && 'is-idle')} onClick={() => setSearchZone('keys')}>
                <OnScreenKeyboard
                  scope="gs-keys"
                  onChar={(ch) => {
                    const next = (query + ch.toLowerCase()).slice(0, 24);
                    setArtistOnly('');
                    setQuery(next);
                    setSearchRow(0);
                    onSearch?.(next);
                  }}
                  onDelete={() => {
                    const next = query.slice(0, -1);
                    setArtistOnly('');
                    setQuery(next);
                    onSearch?.(next);
                  }}
                  onDone={() => results.length && setSearchZone('results')}
                />
                <p className="encl-help">Searches every song source at once. Press Done to go to the results.</p>
              </div>
            )}
            <div className="encl-results" aria-label="Results" ref={resultsRef}>
              {results.map((r, row) => {
                const on = row === searchFocusRow;
                const p = primary(r);
                const ringed = !versionsOf && on && (typing || searchZone === 'results');
                return (
                  <button
                    key={songKey(r)}
                    type="button"
                    className={cx('enc-btn encl-result', on && 'is-on')}
                    {...(ringed ? { 'data-focus': '' } : {})}
                    style={{ '--song-of-row': cardColor(r.color) } as CSSProperties}
                    onClick={() => {
                      setSearchZone('results');
                      if (on) get(r);
                      else setSearchRow(row);
                    }}
                    onMouseEnter={() => {
                      hoveredRef.current = true;
                      setSearchZone('results');
                      setSearchRow(row);
                    }}
                  >
                    <RowCover cover={r.cover} title={r.title} />
                    <span className="encl-result-text">
                      <span className="encl-result-title">{r.title}</span>
                      <span className="encl-result-sub">
                        {[r.artist, r.year, sourceName(r.sourceId)].filter(Boolean).join(' · ')}
                      </span>
                    </span>
                    <span className="gs-result-state">
                      {p.kind === 'running' ? (
                        `${p.step} ${Math.round(p.fraction * 100)}%`
                      ) : p.kind === 'get' ? (
                        r.duet ? (
                          'Duet'
                        ) : (
                          ''
                        )
                      ) : (
                        <StateBadge state={p} />
                      )}
                    </span>
                  </button>
                );
              })}
              {query.trim() && !results.length ? (
                <div className="encl-no-results">
                  Nothing on {usable.map((s) => s.name).join(' or ')} matches “{query}”. Try the artist's name, or fewer
                  words.
                </div>
              ) : null}
              {!query.trim() ? (
                <div className="encl-no-results">Type a title or an artist. Every song source is searched at once.</div>
              ) : null}
            </div>
          </div>
        </div>
      </section>
    );
  } else if (view.kind === 'category' && catShelf) {
    body = (
      <section className="encl-left gs-left" aria-label={catShelf.name}>
        <div className="encl-head">
          <div>
            <h2>{catShelf.name}</h2>
            <span className="encl-count">
              {catShelf.why ?? (multi ? `From ${catShelf.from.map(sourceName).join(' and ')}` : '')}
              {catShelf.total
                ? `${catShelf.why || multi ? ' · ' : ''}${catShelf.total.toLocaleString('en')} songs`
                : ''}
            </span>
          </div>
          <button type="button" className="enc-btn encl-sort" onClick={goHome}>
            <Glyph action="back" />
            <span>Discover</span>
          </button>
        </div>
        <div className="gs-cat" ref={catRef}>
          <div className="gs-cat-grid">
            {catResults.map((r, i) => (
              <div key={songKey(r)} data-cat-index={i}>
                <StoreTile
                  song={{
                    ...r,
                    inLibrary: !!r.inLibrary,
                  }}
                  state={primary(r)}
                  on={i === catAt}
                  focused={!versionsOf && i === catAt}
                  source={sourceOnTiles ? sourceName(r.sourceId) : undefined}
                  onClick={() => (i === catAt ? get(r) : setCatAt(i))}
                  onHover={() => {
                    hoveredRef.current = true;
                    setCatAt(i);
                  }}
                />
              </div>
            ))}
            {Array.from({ length: cols * 2 }, (_, i) => (
              <div key={`more-${i}`}>
                <StoreTile loading on={false} focused={false} />
              </div>
            ))}
          </div>
        </div>
      </section>
    );
  } else if (blocked) {
    body = (
      <section className="encl-left gs-left gs-blocked" aria-label="Get songs">
        <div className="gs-blocked-box">
          <span className="gs-blocked-icon">
            <Icon name="download" size={40} />
          </span>
          <h2>No songs here yet</h2>
          <p>Songs come from the source plugins in Settings › Plugins.</p>
          <Button variant="primary" action="confirm" focused onClick={onOpenSettings}>
            Open Settings
          </Button>
        </div>
      </section>
    );
  } else {
    body = (
      <section className="encl-left gs-left" aria-label="Discover">
        <div className="gs-home" ref={homeRef}>
          {rows.map((s, i) => {
            const isRowCurrent = i === rowAt;
            return (
              <StoreShelf
                key={s.id}
                ref={(el) => {
                  rowRefs.current[i] = el;
                }}
                title={s.name}
                why={s.why}
                sources={multi && !s.why ? s.from.map(sourceName) : undefined}
                total={s.total ?? undefined}
                loading={loading}
                empty={!s.results.length}
                current={isRowCurrent}
                cols={cols}
                focusedIndex={hoveredRef.current ? undefined : isRowCurrent ? col : undefined}
                showSeeAll={!loading}
                seeAllTotal={s.total ? `${s.total.toLocaleString('en')} songs` : 'More songs'}
                onSeeAll={() => {
                  setCatAt(0);
                  setView({ kind: 'category', shelfId: s.id });
                }}
                onHoverSeeAll={() => {
                  hoveredRef.current = true;
                  setRowAt(i);
                  setCol(i, s.results.length);
                }}
                still={still}
              >
                {loading
                  ? Array.from({ length: cols + 1 }, (_, k) => <StoreTile key={k} loading on={false} focused={false} />)
                  : s.results.map((r, k) => {
                      const isSelected = i === rowAt && k === col;
                      return (
                        <StoreTile
                          key={songKey(r)}
                          song={{
                            ...r,
                            inLibrary: !!r.inLibrary,
                          }}
                          state={primary(r)}
                          on={isSelected}
                          focused={!versionsOf && isSelected}
                          source={sourceOnTiles ? sourceName(r.sourceId) : undefined}
                          onClick={() => (isSelected ? get(r) : (setRowAt(i), setCol(i, k)))}
                          onHover={() => {
                            hoveredRef.current = true;
                            setRowAt(i);
                            setCol(i, k);
                          }}
                        />
                      );
                    })}
              </StoreShelf>
            );
          })}
        </div>
      </section>
    );
  }

  const card = focused ? (
    <StoreCard
      song={{
        ...focused,
        inLibrary: !!focused.inLibrary,
        versions: focused.versions?.length ?? 1,
      }}
      still={still}
      primary={fp}
      sourceName={sourceName(focused.sourceId)}
      previewing={isPreviewing}
      onPrimary={() => {
        if (fp.kind === 'running' || fp.kind === 'waiting') {
          const j = jobOf(focused);
          if (j) onCancel(j.id);
        } else if (tab === 'downloads' && fp.kind === 'sing') {
          onSing(focused.inLibrary ?? songKey(focused));
        } else if (fp.kind === 'sing') {
          onSing(focused.inLibrary ?? songKey(focused));
        } else if (fp.kind === 'retry') {
          const j = jobOf(focused);
          if (j) onRetry(j.id);
          else get(focused);
        } else {
          get(focused);
        }
      }}
      onArtist={tab === 'discover' && focused.artist.trim() ? () => setArtistMenu(focused) : undefined}
      onVersions={() => openVersions(focused)}
    />
  ) : view.kind === 'home' && tab === 'discover' && !blocked && rows[rowAt] && col === rows[rowAt].results.length ? (
    <aside className="encl-card gs-card gs-card-quiet" aria-label="See all">
      <div className="encl-card-empty">{rows[rowAt].name}</div>
      <p className="gs-card-note">
        {rows[rowAt].total ? `All ${rows[rowAt].total.toLocaleString('en')} songs` : 'Every song'}
        {multi ? ` from ${rows[rowAt].from.map(sourceName).join(' and ')}` : ''}, a page at a time.
      </p>
      <div className="encl-actions">
        <button
          type="button"
          className="enc-btn encl-sing"
          onClick={() => setView({ kind: 'category', shelfId: rows[rowAt].id })}
        >
          <Glyph action="confirm" className="encl-sing-badge" />
          <span>See all</span>
        </button>
      </div>
    </aside>
  ) : blocked && tab === 'discover' ? null : (
    <aside className="encl-card gs-card gs-card-quiet" aria-hidden="true" />
  );

  const job = tab === 'downloads' ? jobList[jobFocus] : undefined;
  const hints = (
    <footer className="enc-hints">
      <div>
        {tab === 'downloads' ? (
          <>
            {job?.state === 'done' ? <Hint action="confirm" label="Sing" main /> : null}
            {job?.state === 'failed' ? <Hint action="confirm" label="Retry" main /> : null}
            {job ? (
              <Hint
                action="secondary"
                label={job.state === 'running' || job.state === 'waiting' ? 'Cancel' : 'Remove'}
              />
            ) : null}
            {jobs.some((j) => j.state === 'done') ? <Hint action="options" label="Clear finished" /> : null}
          </>
        ) : blocked && view.kind === 'home' ? (
          <Hint action="confirm" label="Open Settings" main />
        ) : searching && !typing && searchZone === 'keys' ? (
          <>
            <Hint action="confirm" label="Type" main />
            <Hint action="search" label="Space" />
            <Hint action="secondary" label="Delete" />
            <Hint action="menu" label="Done" />
          </>
        ) : (
          <>
            {focused ? (
              <Hint
                action="confirm"
                label={fp.kind === 'running' || fp.kind === 'waiting' ? 'Cancel' : PRIMARY_LABEL[fp.kind]}
                main
              />
            ) : rows[rowAt] && view.kind === 'home' ? (
              <Hint action="confirm" label="See all" main />
            ) : null}
            {focused?.artist.trim() ? (
              <Hint action="secondary" label="More" />
            ) : focused &&
              (Array.isArray(focused.versions)
                ? focused.versions.length
                : (((focused as LegacySong).versions as number | undefined) ?? 1)) > 1 ? (
              <Hint action="secondary" label="Versions" />
            ) : null}
            {!searching ? <Hint action="search" label="Search" /> : null}
            {view.kind === 'home' ? <Hint action="options" label="Filters" /> : null}
          </>
        )}
      </div>
      <div>
        <Hint action={['prev', 'next']} label="Discover · Downloads" />
        <Hint
          action="back"
          label={
            tab === 'downloads'
              ? 'Discover'
              : view.kind === 'home'
                ? 'Library'
                : view.kind === 'search'
                  ? 'Close search'
                  : 'Discover'
          }
        />
      </div>
    </footer>
  );

  const vList = versionsOf ? versionList(versionsOf) : [];

  return (
    <div
      className={cx('enc encl gs', still && 'is-still')}
      data-screen="get-songs"
      style={{ '--song': focused ? cardColor(focused.color) : '#211D1A', '--gs-cols': cols } as CSSProperties}
    >
      {top}
      <div className="encl-main">
        {body}
        {card}
      </div>
      {hints}

      {artistMenu && (
        <Overlay title={artistMenu.artist} scope="gs-artist" onClose={() => setArtistMenu(null)}>
          <ArtistActions song={artistMenu} actions={artistActions} close={() => setArtistMenu(null)} />
        </Overlay>
      )}
      {versionsOf ? (
        <VersionsOverlay
          r={versionsOf}
          list={vList}
          at={versionAt}
          setAt={setVersionAt}
          onPick={(v) => {
            const chosen = versionsOf;
            setVersionsOf(null);
            onGet(chosen, v.resultId);
          }}
          onClose={() => setVersionsOf(null)}
        />
      ) : null}

      {toasts.length ? (
        <div className="enc enck-toasts">
          {toasts.slice(-3).map((t) => (
            <Toast key={t.id} message={t.message} tone="success" icon="check" onClick={() => setTab('downloads')} />
          ))}
        </div>
      ) : null}
    </div>
  );
}

/* ------------------------------------------------------------------------------------------------ versions */

export function VersionsOverlay({
  r,
  list,
  at,
  setAt,
  onPick,
  onClose,
}: {
  r: StoreSong;
  list: StoreVersion[];
  at: number;
  setAt: (i: number) => void;
  onPick: (v: StoreVersion) => void;
  onClose: () => void;
}) {
  return (
    <Overlay title={`Versions of ${r.title}`} scope="gs-versions" onClose={onClose}>
      <VersionsInner r={r} list={list} at={at} setAt={setAt} onPick={onPick} onClose={onClose} />
    </Overlay>
  );
}

function VersionsInner({
  r,
  list,
  at,
  setAt,
  onPick,
  onClose,
}: {
  r: StoreSong;
  list: StoreVersion[];
  at: number;
  setAt: (i: number) => void;
  onPick: (v: StoreVersion) => void;
  onClose: () => void;
}) {
  useAction(
    'move',
    (dir) =>
      dir === 'up' ? setAt(Math.max(0, at - 1)) : dir === 'down' ? setAt(Math.min(list.length - 1, at + 1)) : undefined,
    { scope: 'gs-versions' }
  );
  useAction('confirm', () => list[at] && onPick(list[at]), { scope: 'gs-versions' });
  useAction('back', onClose, { scope: 'gs-versions' });

  return (
    <div className="gs-versions" style={{ '--song': cardColor(r.color) } as CSSProperties}>
      <div className="gs-versions-head">
        {r.cover ? <img src={r.cover} alt="" /> : null}
        <div>
          <span className="encl-overline">{list.length} versions</span>
          <h2>{r.title}</h2>
          <span className="gs-versions-artist">{r.artist}</span>
        </div>
      </div>
      <div className="gs-versions-list">
        {list.map((v, i) => (
          <button
            key={v.resultId ?? (v as StoreVersion & { id?: string }).id}
            type="button"
            className={cx('enc-btn enck-row gs-version', i === at && 'is-focus')}
            {...(i === at ? { 'data-focus': '' } : {})}
            onClick={() => onPick(v)}
            onMouseEnter={() => setAt(i)}
          >
            <span className="enck-row-label">
              <span className="enck-row-title">
                {v.creator ? `Charted by ${v.creator}` : `Version ${i + 1}`}
                {i === 0 ? <span className="gs-best">Best</span> : null}
              </span>
              <span className="enck-row-sub">
                {[
                  v.edition,
                  v.goldenNotes ? 'Golden notes' : v.goldenNotes === false ? 'No golden notes' : null,
                  v.views != null ? `${v.views.toLocaleString('en')} views` : null,
                ]
                  .filter(Boolean)
                  .join(' · ')}
              </span>
            </span>
            {v.rating != null ? <Stars rating={v.rating} size={20} /> : null}
          </button>
        ))}
      </div>
      <footer className="enc-hints">
        <div>
          <Hint action="confirm" label="Get this version" main />
        </div>
        <div>
          <span className="enc-hint" onClick={onClose}>
            <Glyph action="back" />
            Close
          </span>
        </div>
      </footer>
    </div>
  );
}

function ArtistActions({
  song,
  actions,
  close,
}: {
  song: StoreSong;
  actions: { label: string; detail: string; run: () => void }[];
  close: () => void;
}) {
  const [at, setAt] = useState(0);
  const pick = (index: number) => {
    close();
    actions[index].run();
  };
  useAction(
    'move',
    (dir) => {
      if (dir === 'up') setAt((i) => Math.max(0, i - 1));
      if (dir === 'down') setAt((i) => Math.min(actions.length - 1, i + 1));
    },
    { scope: 'gs-artist' }
  );
  useAction('confirm', () => pick(at), { scope: 'gs-artist' });
  return (
    <section className="gs-versions gs-artist-actions" style={{ '--song': cardColor(song.color) } as CSSProperties}>
      <div className="gs-versions-head">
        <RowCover cover={song.cover} title={song.title} />
        <div>
          <h2>{song.artist}</h2>
          <span className="gs-versions-artist">{song.title}</span>
        </div>
      </div>
      {actions.map(({ label, detail }, i) => (
        <button
          type="button"
          key={label}
          className={cx('enc-btn enck-row', i === at && 'is-focus')}
          {...(i === at ? { 'data-focus': '' } : {})}
          onMouseMove={() => setAt(i)}
          onClick={() => pick(i)}
        >
          <span className="enck-row-label">
            <span className="enck-row-title">{label}</span>
            <span className="enck-row-sub">{detail}</span>
          </span>
        </button>
      ))}
      <button className="enc-btn enc-pill-btn" type="button" onClick={close}>
        <Glyph action="back" /> Back
      </button>
    </section>
  );
}
