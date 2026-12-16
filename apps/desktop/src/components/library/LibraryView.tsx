import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
  type ReactNode,
} from 'react';
import { useAction, useInputDevice } from '../../input';
import type { Source } from '../../lib/source';
import type { DownloadJob, LibrarySection, SongDetail, SongSummary, StoreSong } from '../viewTypes';
import type { SongMap } from './libraryGrid';
import {
  DownloadsChip,
  Glyph,
  Hint,
  InSlots,
  SearchIcon,
  SortIcon,
  Icon,
  DropdownMenu,
  ConfirmDialog,
  StoreCard,
  TabTrack,
  cardColor,
  cx,
  type ScreenSlots,
  type SourceRowState,
  type StoreCardPrimaryState,
} from '../../design-system/encore';
import { VersionsOverlay } from '../get-songs/GetSongsView';
import { CoverShelf, COLS, type TileArrival } from './CoverShelf';
import { songInfo } from './songInfo';
import { KEY_COLS, LETTERS, NEAR_END, SearchPanel, WIDE_KEYS, libKey, srcKey, type SearchFocus } from './SearchPanel';
import { SongCard } from './SongCard';
import { PreviewLane, type LaneNote } from './PreviewLane';
import './library.css';

/*
 * The Library View, in Encore's language. It draws from props and reports through callbacks;
 * it never loads data, calls IPC, opens a tab or plays audio. The shelves of covers on the left, the focused song's
 * card on the right in its colour, search built in (it replaced the Search overlay). Songs on their way sit in the
 * shelves where they will be, dimmed with a ring, and the Downloads shelf (last, while anything waits, comes in or
 * failed) holds them and the failed ones (doc-33 part 9).
 *
 * The songs are paged: `totalSongs` tiles, `songMap` holds the ones loaded so far, and the shelf reports which
 * indices it draws (`onVisibleChange`) so the container loads them. Focus is an index; the container moves it with
 * `focusRequest` (after a load or a search pick) and keeps it with `onFocusChange`.
 *
 * Input: the app's actions. A sings (cancels a pending song, retries a failed one), X favorites (removes a failed
 * one), Y searches, B leaves search, LB RB walk the bar (Search, then the shelves), View opens the sort list, Menu
 * the focused song's menu (favorite, delete), LT RT jump a letter on the A–Z sorts, the random button picks a song.
 * On the keyboard
 * search is a text field to type in; on a pad an on-screen letter grid.
 */

/** What the View shows. Plain data, so a preview can build it without the app. */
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
  /** The letter sections of an A–Z sort; empty for the other sorts. */
  sections: LibrarySection[];
  /** Songs loaded so far, by index. Missing indices show a placeholder tile. */
  songMap: SongMap;
  isScanning: boolean;
  /** The focused song's detail (best score, favorite), when loaded. */
  songDetail: SongDetail | null;
  /** The focused song's difficulty, 1–5, from its notes (encore_core::song_difficulty); the card shows none until it is known. */
  songDifficulty?: { id: string; value: number } | null;
  /** Kept for the earlier overlay; search is part of the View now. */
  searchOpen?: boolean;
  previewPlaying: boolean;
  /** The focused song's notes for the card's preview lane (Part A), once loaded. */
  previewNotes?: { id: string; notes: LaneNote[] } | null;
  /** Where focus starts when the View mounts (from the session memory). */
  initialFocus: { index: number; col: number; scrollOffset: number };
  /** Set by the container to move focus after a load. A new token applies it once. */
  focusRequest: { index: number; scrollOffset: number; token: number } | null;
  /** Search results for the query last reported with `onSearch`. */
  searchResults?: SongSummary[];
  /** Quick picks while the search field is empty. */
  recentSearches?: string[];
  /** Songs in the whole library, for "in all N songs" while searching. */
  librarySize?: number;
  /** Search's sources part: the songs your ready sources have that you don't, the pages loaded so far. */
  sourceResults?: StoreSong[];
  /** A page of the sources' part is on its way (the first after the query settles, or the next). */
  sourcesLoading?: boolean;
  /** More pages of the sources' part can come. */
  sourcesMore?: boolean;
  /** False with no ready source: search shows no sources part. */
  sourcesReady?: boolean;
  /** Opens with search showing and this query (for previews). */
  startInSearch?: string | null;
  /** Every download job, from the app's downloads store. A tile with `download_job_id` draws its job. */
  jobs?: DownloadJob[];
  /** Song ids that came in a moment ago: their ring closes and their cover brightens. */
  freshSongs?: ReadonlySet<string>;
}

/** The shelf of songs on their way and failed ones; last in `shelves` while it has any. */
export const DOWNLOADS_SHELF = 'Downloads';

/** What the View reports or asks the container to do. */
export interface LibraryViewCallbacks {
  onSelectShelf: (shelf: string) => void;
  /** The new sort index into `sorts`, and its name. */
  onSortChange: (index: number, label: string) => void;
  onFocusChange: (index: number, col: number, scrollOffset: number) => void;
  onVisibleChange: (indices: number[]) => void;
  onFastScrollChange: (scrolling: boolean) => void;
  onSing: (song: SongSummary) => void;
  /** Sings a song known only by id: a source result whose download finished. */
  onSingId?: (songId: string) => void;
  onToggleFavorite: (song: SongSummary) => void;
  /** Delete song in the song menu, once the question is answered: the container moves its files to the Trash. */
  onDeleteSong?: (song: SongSummary) => void;
  /** Picks a random song index in the shelf, or null when there is none. */
  onRandom: (currentSongId: string | null) => Promise<number | null>;
  /** Kept for the earlier overlay; search opens inside the View. */
  onOpenSearch?: () => void;
  /** Browse the online catalog from the shelf bar. */
  onOpenGetSongs?: () => void;
  /** Cancel, retry or remove a download job (a pending or failed tile). */
  onCancelJob?: (jobId: string) => void;
  onRetryJob?: (jobId: string) => void;
  onRemoveJob?: (jobId: string) => void;
  /** Search's sources part nears its end: load the next page (the container ignores it while one is on its way). */
  onLoadMoreSources?: () => void;
  /** Get a song from a source (A on a source row, or a version picked in Versions). */
  onGetSource?: (song: StoreSong, resultId?: string) => void;
  /** Back on the shelves: to the main menu. Closing the search comes first. */
  onBack?: () => void;
  /** The search query changed: the container answers with `searchResults`. */
  onSearch?: (query: string) => void;
  /** The song the card shows (the focused search result, or the grid's song), or null for an empty card. The container previews and loads its lane and difficulty. */
  onCardSongChange?: (song: SongSummary | null) => void;
  /** The focused search row on a source, or null. The container plays its preview and reports it in `previewPlaying`. */
  onSourceCardChange?: (song: StoreSong | null) => void;
}

export interface LibraryViewProps extends LibraryViewData, LibraryViewCallbacks {
  /** The event running now, shown as a chip at the top right; a click opens its scores. */
  event?: { name: string; songs: number } | null;
  onOpenEvent?: () => void;
  /** Preview progress, 0 to 1, from a source the container keeps up to date. */
  previewProgress?: Source<number>;
  /** Rendered above the screen, inside its root. */
  children?: ReactNode;
  /** Holds animations still (a canvas frame). */
  still?: boolean;
  /** False while another screen has the input (the song stage). Default true. */
  active?: boolean;
  /** Draw into the song stage's frame instead of a screen of its own. */
  frame?: ScreenSlots;
  /** The preview's position in song time, from a source the container keeps up to date (the card's lane). */
  previewPosition?: Source<number>;
}

type Mode = 'shelf' | 'search';
/** The search stop's key in the bar's TabTrack (no shelf has this name). */
const SEARCH_STOP = '\u0000search';
type SearchRow = { kind: 'lib'; key: string; song: SongSummary } | { kind: 'src'; key: string; song: StoreSong };

const busy = (job: DownloadJob | undefined) => !!job && (job.state === 'waiting' || job.state === 'running');

function primaryOf(job: DownloadJob): StoreCardPrimaryState {
  if (job.state === 'running') return { kind: 'running', step: job.step, fraction: job.fraction ?? 0 };
  if (job.state === 'waiting') return 'waiting';
  if (job.state === 'failed') return { kind: 'retry', message: job.message };
  return 'sing';
}

export function LibraryView(props: LibraryViewProps) {
  const { shelves, activeShelf, totalSongs, songMap, sections, sorts, sortIndex, currentSort, songDetail } = props;
  const still = props.still || props.reduceMotion;
  // On the keyboard, search is a text field to type in; on a controller, an on-screen letter grid.
  const typing = useInputDevice().glyphDevice === 'key';

  const [mode, setMode] = useState<Mode>(props.startInSearch != null ? 'search' : 'shelf');
  const [index, setIndex] = useState(() => Math.max(0, props.initialFocus.index));
  const [query, setQuery] = useState(props.startInSearch ?? '');
  const [searchFocus, setSearchFocus] = useState<SearchFocus>({ zone: 'keys', key: 0 });

  // The container moves focus after a load or a search pick; each token applies once.
  const appliedToken = useRef<number | null>(null);
  useLayoutEffect(() => {
    const r = props.focusRequest;
    if (!r || r.token === appliedToken.current) return;
    appliedToken.current = r.token;
    setIndex(Math.max(0, Math.min(Math.max(0, totalSongs - 1), r.index)));
  }, [props.focusRequest, totalSongs]);
  // A shorter list (a new shelf or sort) keeps focus inside it until the container asks for a place.
  const at = Math.max(0, Math.min(index, Math.max(0, totalSongs - 1)));

  // For the harness (test-shell, test-library-*): where the Library is, as the earlier View exposed it.
  useEffect(() => {
    (window as unknown as { __libraryState?: unknown }).__libraryState = {
      shelfIndex: shelves.indexOf(activeShelf),
      focusedIndex: at,
      focusedCol: at % COLS,
      totalSongs,
      currentSort,
    };
  }, [shelves, activeShelf, at, totalSongs, currentSort]);

  const focusReport = useRef(props.onFocusChange);
  focusReport.current = props.onFocusChange;
  useEffect(() => focusReport.current(at, at % COLS, 0), [at]);

  // Search queries go to the container, which answers with searchResults.
  const searchReport = useRef(props.onSearch);
  searchReport.current = props.onSearch;
  useEffect(() => {
    if (mode === 'search') searchReport.current?.(query.trim());
  }, [mode, query]);

  const shelfSong = songMap.get(at);
  const onDownloads = activeShelf === DOWNLOADS_SHELF;
  const jobs = props.jobs;
  const jobById = useMemo(() => new Map((jobs ?? []).map((j) => [j.id, j] as const)), [jobs]);
  const fresh = props.freshSongs;
  // A tile's download: its job, a waiting stand-in while the store hasn't listed the job yet, or a fresh arrival.
  const arrivalOf = (song: SongSummary): TileArrival | undefined => {
    const job = song.download_job_id ? jobById.get(song.download_job_id) : undefined;
    if (job && job.state !== 'done') return { state: job.state, step: job.step, fraction: job.fraction };
    if (song.pending) return { state: 'waiting', step: '' };
    if (fresh?.has(song.id)) return { state: 'done', step: '', fresh: true };
    return undefined;
  };
  // The focused tile's job when it is on its way or failed: the card is the job's song, A cancels or retries.
  const shelfJob: DownloadJob | undefined = (() => {
    if (mode !== 'shelf' || !shelfSong) return undefined;
    const job = shelfSong.download_job_id ? jobById.get(shelfSong.download_job_id) : undefined;
    if (job && job.state !== 'done') return job;
    if (shelfSong.pending && shelfSong.download_job_id) {
      return {
        id: shelfSong.download_job_id,
        song: {
          key: shelfSong.id,
          sourceId: '',
          sourceName: '',
          title: shelfSong.title,
          artist: shelfSong.artist,
          cover: shelfSong.cover,
          color: shelfSong.screen_color ?? '',
          hasPreview: false,
          versions: [],
          inLibrary: null,
        },
        resultId: '',
        state: 'waiting',
        step: '',
        warnings: [],
      };
    }
    return undefined;
  })();
  const shelfPlayable = shelfSong && !shelfJob && !shelfSong.pending ? shelfSong : null;
  // Search: your songs (without the ones on their way), then the sources' part, as one list of rows.
  const q = mode === 'search' ? query.trim() : '';
  const libResults = useMemo(
    () =>
      q
        ? (props.searchResults ?? []).filter((s) => {
            if (s.pending) return false;
            const job = s.download_job_id ? jobById.get(s.download_job_id) : undefined;
            return !job || job.state === 'done';
          })
        : [],
    [q, props.searchResults, jobById]
  );
  const sourcesReady = props.sourcesReady !== false;
  const srcResults = useMemo(
    () => (q && sourcesReady ? (props.sourceResults ?? []) : []),
    [q, sourcesReady, props.sourceResults]
  );
  // A source song's job: the last one for its key.
  const jobOfSrc = useMemo(() => {
    const m = new Map<string, DownloadJob>();
    for (const j of jobs ?? []) m.set(j.song.key, j);
    return m;
  }, [jobs]);
  const rows = useMemo<SearchRow[]>(
    () => [
      ...libResults.map((song) => ({ kind: 'lib' as const, key: libKey(song), song })),
      ...srcResults.map((song) => ({ kind: 'src' as const, key: srcKey(song), song })),
    ],
    [libResults, srcResults]
  );
  const focusRow = searchFocus.zone === 'results' ? rows.findIndex((r) => r.key === searchFocus.key) : -1;
  const focusedRow: SearchRow | undefined = mode === 'search' && focusRow >= 0 ? rows[focusRow] : undefined;
  const toRow = (row: number): SearchFocus =>
    rows.length
      ? { zone: 'results', key: rows[Math.max(0, Math.min(rows.length - 1, row))].key }
      : { zone: 'keys', key: 0 };
  // A focused row that left the list (a new query): focus goes to the row now at its place, or back to the field.
  const lastFocusRow = useRef(0);
  if (focusRow >= 0) lastFocusRow.current = focusRow;
  useEffect(() => {
    if (searchFocus.zone !== 'results' || focusRow >= 0) return;
    setSearchFocus(rows.length ? toRow(lastFocusRow.current) : { zone: 'keys', key: 0 });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [searchFocus, focusRow, rows.length]);
  // Near the end of the sources' rows, the next page comes by itself.
  const loadMore = useRef(props.onLoadMoreSources);
  loadMore.current = props.onLoadMoreSources;
  useEffect(() => {
    if (focusedRow?.kind !== 'src') return;
    if (rows.length - 1 - focusRow < NEAR_END) loadMore.current?.();
  }, [focusedRow?.kind, focusRow, rows.length]);

  const focusedResult = focusedRow?.kind === 'lib' ? focusedRow.song : null;
  const focusedSource = focusedRow?.kind === 'src' ? focusedRow.song : null;
  const srcJob = focusedSource ? jobOfSrc.get(focusedSource.key) : undefined;
  const [versionsOf, setVersionsOf] = useState<StoreSong | null>(null);
  const [versionAt, setVersionAt] = useState(0);
  const canVersions = (s: StoreSong | null) => !!s && s.versions.length > 1 && !jobOfSrc.get(s.key);
  const openVersions = (s: StoreSong | null) => {
    if (!s || !canVersions(s)) return;
    setVersionAt(0);
    setVersionsOf(s);
  };
  // A on a source row gets it (focus stays), A again cancels, Retry when it failed.
  const actOnSource = (song: StoreSong) => {
    const job = jobOfSrc.get(song.key);
    if (job && busy(job)) props.onCancelJob?.(job.id);
    else if (job?.state === 'failed') props.onRetryJob?.(job.id);
    else if (job?.state === 'done' && job.songId) props.onSingId?.(job.songId);
    else if (!job) props.onGetSource?.(song);
  };
  const srcState = (song: StoreSong): SourceRowState => {
    const job = jobOfSrc.get(song.key);
    if (!job) return 'get';
    if (job.state === 'running') return { kind: 'running', step: job.step, fraction: job.fraction ?? 0 };
    if (job.state === 'waiting') return 'waiting';
    if (job.state === 'failed') return 'failed';
    return 'sing';
  };
  const ownCount =
    props.librarySize != null
      ? Math.max(0, props.librarySize - (jobs ?? []).filter((j) => j.state !== 'done').length)
      : null;
  // The card shows a search result only while one has focus; in the field or the letter grid it is empty.
  const cardSong = mode === 'search' ? focusedResult : shelfPlayable;
  const cardReport = useRef(props.onCardSongChange);
  cardReport.current = props.onCardSongChange;
  useEffect(() => cardReport.current?.(cardSong), [cardSong?.id]);
  const sourceReport = useRef(props.onSourceCardChange);
  sourceReport.current = props.onSourceCardChange;
  const sourceCardSong = mode === 'search' ? focusedSource : null;
  useEffect(() => sourceReport.current?.(sourceCardSong), [sourceCardSong?.key]);
  // What Enter sings and what F favorites, so the hints show only keys that do something. In search, Enter in the
  // field sings the first result; F favorites only a focused result.
  const singTarget =
    mode === 'search'
      ? searchFocus.zone === 'results'
        ? focusedResult
        : typing && rows[0]?.kind === 'lib'
          ? rows[0].song
          : null
      : shelfPlayable;
  const favoriteTarget = mode === 'search' ? focusedResult : shelfPlayable;
  const detail = songDetail && cardSong && songDetail.song.id === cardSong.id ? songDetail : null;
  const info = useMemo(
    () =>
      cardSong
        ? songInfo(
            cardSong,
            detail?.best_score,
            props.songDifficulty?.id === cardSong.id ? props.songDifficulty.value : 0
          )
        : null,
    [cardSong, detail, props.songDifficulty]
  );
  const favorite = detail ? detail.is_favorite : !!cardSong?.is_favorite;

  const pressKey = (k: number) => {
    setSearchFocus({ zone: 'keys', key: k });
    if (k < LETTERS.length) setQuery((q) => (q + LETTERS[k].toLowerCase()).slice(0, 24));
    else if (WIDE_KEYS[k - LETTERS.length] === 'Space') setQuery((q) => (q + ' ').slice(0, 24));
    else if (WIDE_KEYS[k - LETTERS.length] === 'Delete') setQuery((q) => q.slice(0, -1));
    else setQuery('');
  };
  // Picking a result sings it, as A on a grid song does. Search stays open behind Get Ready, with its query and
  // this result focused, so Back from Get Ready returns there.
  const pickResult = (song: SongSummary) => {
    setSearchFocus({ zone: 'results', key: libKey(song) });
    props.onSing(song);
  };
  const pickRow = (key: string) => {
    const row = rows.find((r) => r.key === key);
    if (!row) return;
    if (row.kind === 'lib') pickResult(row.song);
    else actOnSource(row.song);
  };
  const openSearch = () => {
    setMode('search');
    setQuery('');
    setSearchFocus({ zone: 'keys', key: 0 });
  };
  // Typing puts focus back in the field, so the card empties until a result is focused again.
  const typeQuery = (text: string) => {
    setQuery(text);
    setSearchFocus({ zone: 'keys', key: 0 });
  };
  const jumpLetter = (d: number) => {
    if (!sections.length) return;
    const cur = sections.findIndex((s) => at >= s.offset && at < s.offset + s.count);
    const target = sections[cur + d];
    if (target) setIndex(target.offset);
  };
  // The sort button (or View on a pad, S on a keyboard) opens a list of the sorts to pick one straight away.
  const [sortMenu, setSortMenu] = useState(false);
  const pickSort = (i: number) => {
    setSortMenu(false);
    if (i !== sortIndex && sorts[i] !== undefined) props.onSortChange(i, sorts[i]);
  };
  const canSort = mode === 'shelf' && !onDownloads && sorts.length > 0;
  // The song menu (Menu on a pad, M on a keyboard, right-click with the mouse): favorite or delete a song. Menu and
  // M open it beside the focused tile or search result, a right-click at the pointer; Delete asks first.
  const [songMenu, setSongMenu] = useState<{ id: string; cursor?: { x: number; y: number } } | null>(null);
  const leftRef = useRef<HTMLElement | null>(null);
  const [menuAt, setMenuAt] = useState<{
    x: number;
    y: number;
    w: number;
    h: number;
    flip: boolean;
    up: boolean;
    below: boolean;
  } | null>(null);
  useLayoutEffect(() => {
    const box = leftRef.current;
    if (!songMenu || !box) return setMenuAt(null);
    // Rects are in window pixels; the stage scales the 1920×1080 layout, so divide by its scale.
    const b = box.getBoundingClientRect();
    const scale = b.width / box.offsetWidth || 1;
    let r = { left: songMenu.cursor?.x ?? 0, top: songMenu.cursor?.y ?? 0, width: 0, height: 0 };
    let row = false;
    if (!songMenu.cursor) {
      const item = box.querySelector<HTMLElement>('[data-tile-index][data-focus], .encl-result[data-focus]');
      if (!item) return setMenuAt(null);
      r = item.getBoundingClientRect();
      row = item.classList.contains('encl-result');
    }
    const x = (r.left - b.left) / scale;
    const y = (r.top - b.top) / scale;
    const w = r.width / scale;
    const h = r.height / scale;
    // Beside a tile, on the side with room. Under a search result (over it near the bottom), from its left end: beside
    // it the list would cover the letter grid or leave the panel. At the pointer it opens down and right, or up and
    // left.
    const LIST_W = 280;
    const LIST_H = 160;
    const right = x + w + LIST_W <= box.offsetWidth;
    const below = row || (!songMenu.cursor && !right && x - LIST_W < 0);
    setMenuAt({
      x,
      y,
      w,
      h,
      flip: !below && !right,
      below,
      up: songMenu.cursor ? y + LIST_H > box.offsetHeight : below && y + h + LIST_H > box.offsetHeight,
    });
  }, [songMenu]);
  const [confirmDelete, setConfirmDelete] = useState<SongSummary | null>(null);
  const menuSong = favoriteTarget;
  // Focus moving to another song closes its menu.
  useEffect(() => {
    if (songMenu && songMenu.id !== menuSong?.id) setSongMenu(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [menuSong?.id]);
  const openMenuAtPointer = (e: MouseEvent) => {
    const item = (e.target as Element).closest<HTMLElement>('[data-tile-index], .encl-result');
    if (!item) return;
    let id: string | undefined;
    if (item.dataset.tileIndex !== undefined) {
      const k = Number(item.dataset.tileIndex);
      const song = songMap.get(k);
      if (!song || song.pending || song.download_job_id) return;
      if (k !== at) setIndex(k);
      id = song.id;
    } else if (item.dataset.rowKey) {
      // A library result (source rows have no menu): focus it, as the pointer would.
      const key = item.dataset.rowKey;
      const row = rows.find((r) => r.key === key);
      if (row?.kind !== 'lib') return;
      if (focusedResult?.id !== row.song.id) setSearchFocus({ zone: 'results', key });
      id = row.song.id;
    }
    if (!id) return;
    e.preventDefault();
    setSongMenu({ id, cursor: { x: e.clientX, y: e.clientY } });
  };
  const songMenuItems = [favorite ? 'Remove from favorites' : 'Add to favorites', 'Delete song'];
  const pickSongMenu = (i: number) => {
    setSongMenu(null);
    if (!menuSong) return;
    if (i === 0) props.onToggleFavorite(menuSong);
    else if (i === 1 && props.onDeleteSong) setConfirmDelete(menuSong);
  };

  /* ---- Input ---- */
  const KEY_COUNT = LETTERS.length + WIDE_KEYS.length;
  const letterRows = Math.ceil(LETTERS.length / KEY_COLS);
  const moveInKeys = (key: number, dir: string): SearchFocus => {
    if (key >= LETTERS.length) {
      const w = key - LETTERS.length;
      if (dir === 'left') return { zone: 'keys', key: LETTERS.length + Math.max(0, w - 1) };
      if (dir === 'right')
        return w < WIDE_KEYS.length - 1
          ? { zone: 'keys', key: key + 1 }
          : rows.length
            ? toRow(0)
            : { zone: 'keys', key };
      if (dir === 'up')
        return {
          zone: 'keys',
          key: Math.min(LETTERS.length - 1, (letterRows - 1) * KEY_COLS + Math.round((w * (KEY_COLS - 1)) / 2)),
        };
      return { zone: 'keys', key };
    }
    const row = Math.floor(key / KEY_COLS);
    const col = key % KEY_COLS;
    if (dir === 'left') return { zone: 'keys', key: col > 0 ? key - 1 : key };
    if (dir === 'right') {
      if (col < KEY_COLS - 1 && key + 1 < LETTERS.length) return { zone: 'keys', key: key + 1 };
      return rows.length ? toRow(row) : { zone: 'keys', key };
    }
    if (dir === 'up') return { zone: 'keys', key: row > 0 ? key - KEY_COLS : key };
    const below = key + KEY_COLS;
    if (below < LETTERS.length) return { zone: 'keys', key: below };
    return {
      zone: 'keys',
      key: LETTERS.length + Math.min(WIDE_KEYS.length - 1, Math.round((col / (KEY_COLS - 1)) * (WIDE_KEYS.length - 1))),
    };
  };

  // Versions and the delete question hold the input while they are open.
  const input = { enabled: props.active !== false && !versionsOf && !confirmDelete };
  useAction(
    'move',
    (dir) => {
      if (mode === 'search') {
        if (typing) {
          // The text field keeps Left and Right; Up and Down move between the field and the results.
          const row = focusRow;
          if (dir === 'down' && rows.length) setSearchFocus(toRow(row + 1));
          if (dir === 'up' && row > 0) setSearchFocus(toRow(row - 1));
          else if (dir === 'up' && row === 0) setSearchFocus({ zone: 'keys', key: 0 });
          return;
        }
        if (searchFocus.zone === 'keys') setSearchFocus(moveInKeys(searchFocus.key, dir));
        else if (dir === 'left')
          setSearchFocus({
            zone: 'keys',
            key: Math.min(KEY_COUNT - 1, Math.min(Math.max(0, focusRow), letterRows - 1) * KEY_COLS + KEY_COLS - 1),
          });
        else if (dir === 'up') setSearchFocus(toRow(focusRow - 1));
        else if (dir === 'down') setSearchFocus(toRow(focusRow + 1));
        return;
      }
      if (!totalSongs) return;
      if (dir === 'left' && at > 0) setIndex(at - 1);
      else if (dir === 'right' && at < totalSongs - 1) setIndex(at + 1);
      else if (dir === 'up' && at - COLS >= 0) setIndex(at - COLS);
      else if (dir === 'down' && at + COLS < totalSongs) setIndex(at + COLS);
    },
    input
  );
  useAction(
    'confirm',
    () => {
      if (mode === 'search') {
        if (searchFocus.zone === 'keys' && !typing) pressKey(searchFocus.key);
        else if (focusedRow) pickRow(focusedRow.key);
        else if (searchFocus.zone === 'keys' && rows[0]?.kind === 'lib') pickResult(rows[0].song);
      } else if (shelfJob) {
        if (busy(shelfJob)) props.onCancelJob?.(shelfJob.id);
        else if (shelfJob.state === 'failed') props.onRetryJob?.(shelfJob.id);
      } else if (shelfPlayable) props.onSing(shelfPlayable);
    },
    input
  );
  useAction('back', () => (mode !== 'shelf' ? setMode('shelf') : props.onBack?.()), input);
  useAction(
    'secondary',
    () => {
      if (mode === 'search') {
        if (focusedResult) props.onToggleFavorite(focusedResult);
        else if (focusedSource) openVersions(focusedSource);
        else if (searchFocus.zone === 'keys' && !typing) pressKey(LETTERS.length + 1);
      } else if (shelfJob) {
        if (shelfJob.state === 'failed') props.onRemoveJob?.(shelfJob.id);
      } else if (shelfPlayable) props.onToggleFavorite(shelfPlayable);
    },
    input
  );
  useAction(
    'search',
    () => {
      if (mode === 'search') {
        if (!typing) pressKey(LETTERS.length);
      } else openSearch();
    },
    input
  );
  // LB/RB walk the bar: Discover, Search, then the shelves.
  useAction(
    'prev',
    () => {
      if (mode === 'search') {
        if (!typing) props.onOpenGetSongs?.();
        return;
      }
      const i = shelves.indexOf(activeShelf);
      if (i > 0) props.onSelectShelf(shelves[i - 1]);
      else openSearch();
    },
    input
  );
  useAction(
    'next',
    () => {
      // With a keyboard, E is a letter in the field, so only the pad's RB leaves search this way.
      if (mode === 'search') {
        if (!typing) setMode('shelf');
        return;
      }
      const i = shelves.indexOf(activeShelf);
      if (i < shelves.length - 1) props.onSelectShelf(shelves[i + 1]);
    },
    input
  );
  // Sort, Random and Jump don't apply on Downloads.
  useAction('options', () => canSort && setSortMenu(true), input);
  useAction('menu', () => menuSong && setSongMenu({ id: menuSong.id }), input);
  useAction(
    'random',
    () => {
      if (mode !== 'shelf' || onDownloads) return;
      void props.onRandom(shelfSong?.id ?? null).then((k) => k != null && setIndex(k));
    },
    input
  );
  useAction('jumpPrev', () => mode === 'shelf' && !onDownloads && jumpLetter(-1), input);
  useAction('jumpNext', () => mode === 'shelf' && !onDownloads && jumpLetter(1), input);

  /* ---- Drawing ---- */
  // A new shelf slides in from the side it sits on, relative to the one before.
  const lastShelf = useRef(activeShelf);
  const enterFrom = useRef<'left' | 'right' | null>(null);
  if (lastShelf.current !== activeShelf) {
    enterFrom.current = shelves.indexOf(activeShelf) >= shelves.indexOf(lastShelf.current) ? 'right' : 'left';
    lastShelf.current = activeShelf;
  }
  const enterClass = enterFrom.current ? `enc-enter-${enterFrom.current}` : undefined;

  const coming = (jobs ?? []).filter(busy);
  const failed = (jobs ?? []).filter((j) => j.state === 'failed');
  const comingFraction = coming.length
    ? coming.reduce((sum, j) => sum + (j.state === 'running' ? (j.fraction ?? 0) : 0), 0) / coming.length
    : 0;
  const openDownloads = () => {
    setMode('shelf');
    if (!onDownloads) props.onSelectShelf(DOWNLOADS_SHELF);
  };

  // Many shelves don't fit the window: the track scrolls inside the bar and keeps the chosen shelf in view.
  const shelvesRef = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => {
    const box = shelvesRef.current;
    if (!box) return;
    if (mode !== 'shelf') {
      box.scrollLeft = 0;
      return;
    }
    const b = Array.from(box.querySelectorAll<HTMLButtonElement>('.enc-track > button')).find(
      (x) => x.textContent === activeShelf
    );
    if (!b) return;
    const left = b.offsetLeft - 24;
    const right = b.offsetLeft + b.offsetWidth + 24 - box.clientWidth;
    if (box.scrollLeft > left) box.scrollLeft = Math.max(0, left);
    else if (box.scrollLeft < right) box.scrollLeft = right;
  }, [mode, activeShelf, shelves]);

  const heading = mode === 'search' ? 'Search' : activeShelf;
  const count =
    mode === 'search'
      ? props.librarySize != null
        ? `your ${props.librarySize.toLocaleString('en')} songs and your song sources`
        : ''
      : onDownloads
        ? [coming.length ? `${coming.length} coming in` : '', failed.length ? `${failed.length} failed` : '']
            .filter(Boolean)
            .join(' · ')
        : props.isScanning && !totalSongs
          ? 'Looking for songs…'
          : `${totalSongs.toLocaleString('en')} ${totalSongs === 1 ? 'song' : 'songs'}`;

  const top = (
    <header className="encl-top">
      <nav aria-label="Search and shelves">
        {props.onOpenGetSongs ? (
          <button type="button" className="enc-btn enc-pill-btn" onClick={props.onOpenGetSongs}>
            {mode === 'search' && !typing ? <Glyph action="prev" kind="small-box" /> : null}
            Discover
          </button>
        ) : null}
        <Glyph action="prev" kind="small-box" />
        <div className="encl-bar">
          {/* Search is the bar's first stop: the same pill slides to it from the shelf, as between shelves. */}
          <div className="encl-shelves" ref={shelvesRef}>
            <TabTrack
              tabs={shelves}
              lead={{ key: SEARCH_STOP, content: <SearchIcon />, label: 'Search all songs' }}
              active={mode === 'search' ? SEARCH_STOP : activeShelf}
              onPick={(s) => {
                if (s === SEARCH_STOP) return openSearch();
                setMode('shelf');
                props.onSelectShelf(s);
              }}
            />
          </div>
        </div>
        <Glyph action="next" kind="small-box" />
      </nav>
      <div className="encl-top-right">
        {props.event ? (
          <button
            type="button"
            className="enc-btn enc-pill-btn encl-event"
            aria-label={`Event running: ${props.event.name}, ${props.event.songs} songs. Show the scores`}
            onClick={props.onOpenEvent}
          >
            <span className="encl-event-dot" aria-hidden="true" />
            <span className="encl-event-name">{props.event.name}</span>
            <span className="encl-event-count">{props.event.songs}</span>
          </button>
        ) : null}
        {coming.length || failed.length ? (
          <DownloadsChip
            coming={coming.length}
            failed={failed.length}
            fraction={comingFraction}
            on={onDownloads && mode === 'shelf'}
            onClick={openDownloads}
          />
        ) : null}
      </div>
    </header>
  );
  const body = (
    <section className="encl-left" aria-label="Library" ref={leftRef} onContextMenu={openMenuAtPointer}>
      <div className="encl-head">
        <div key={`h-${activeShelf}`} className={enterClass}>
          <h2>{heading}</h2>
          <span className="encl-count">{count}</span>
        </div>
        {canSort ? (
          <div className="encl-sort">
            {/* One button opens the list, as View does. */}
            <button
              type="button"
              className={cx('enc-btn encl-sort-button', sortMenu && 'is-open')}
              aria-label={`Sort: ${currentSort}. Choose a sort`}
              aria-haspopup="listbox"
              aria-expanded={sortMenu}
              onClick={() => setSortMenu((o) => !o)}
            >
              <SortIcon />
              <span className="encl-sort-label">Sort</span>
              <span className="encl-sort-value">{currentSort}</span>
              <Icon name="down" size={18} strokeWidth={2.4} className="encl-sort-chevron" />
            </button>
            {sortMenu ? (
              <DropdownMenu
                label="Sort by"
                options={sorts}
                selected={sortIndex}
                scope="library-sort"
                toggle="options"
                onPick={pickSort}
                onClose={() => setSortMenu(false)}
              />
            ) : null}
          </div>
        ) : null}
      </div>

      {mode === 'shelf' ? (
        totalSongs ? (
          <div key={`s-${activeShelf}`} className={cx('encl-enter', enterClass)}>
            <CoverShelf
              total={totalSongs}
              songs={songMap}
              index={at}
              sections={sections}
              still={still}
              // A click on a focused pending tile does nothing: cancelling is A or the card's button.
              onPick={(k) => (k !== at ? setIndex(k) : shelfPlayable ? props.onSing(shelfPlayable) : undefined)}
              onHover={setIndex}
              active={props.active !== false}
              onVisible={props.onVisibleChange}
              onGliding={props.onFastScrollChange}
              arrivalOf={arrivalOf}
            />
          </div>
        ) : (
          <div key={`s-${activeShelf}`} className={cx('encl-empty', enterClass)}>
            {props.isScanning ? 'Looking for songs…' : 'Nothing on this shelf yet'}
            <p className="encl-empty-note">
              {activeShelf === 'Favorites' ? (
                <>
                  Press <Glyph action="secondary" /> on any song to keep it here.
                </>
              ) : (
                <>
                  Pick another shelf with <Glyph action={['prev', 'next']} />
                </>
              )}
            </p>
          </div>
        )
      ) : null}

      {mode === 'search' ? (
        <SearchPanel
          query={query}
          libResults={libResults}
          srcResults={srcResults}
          srcLoading={sourcesReady && !!q && !!props.sourcesLoading}
          srcMore={!!props.sourcesMore}
          sourcesReady={sourcesReady}
          ownCount={ownCount}
          stateOf={srcState}
          recent={props.recentSearches ?? []}
          focus={searchFocus}
          typing={typing}
          still={!!still}
          onType={typeQuery}
          onKey={pressKey}
          onUseRecent={typeQuery}
          onFocusRow={(key) => setSearchFocus({ zone: 'results', key })}
          onPickRow={pickRow}
          onNearEnd={() => loadMore.current?.()}
          onClose={() => setMode('shelf')}
        />
      ) : null}
      {songMenu && menuAt && songMenu.id === menuSong?.id ? (
        <div
          className={cx(
            'encl-song-menu-anchor',
            songMenu.cursor && 'at-pointer',
            menuAt.flip && 'is-flipped',
            menuAt.below && 'is-below',
            menuAt.up && 'is-up'
          )}
          style={{ left: menuAt.x, top: menuAt.y, width: menuAt.w, height: menuAt.h }}
        >
          <DropdownMenu
            label={menuSong ? `${menuSong.title}: song menu` : 'Song menu'}
            heading={false}
            options={songMenuItems}
            selected={-1}
            scope="library-song-menu"
            onPick={pickSongMenu}
            onClose={() => setSongMenu(null)}
          />
        </div>
      ) : null}
      {props.children}
    </section>
  );
  const sourceCard = focusedSource ? (
    <StoreCard
      key={focusedSource.key}
      // No source tag on the cover: the Library never names a site ("" beats the song's sourceName and sourceId).
      song={{
        ...focusedSource,
        genre: focusedSource.genre ?? undefined,
        year: focusedSource.year ?? undefined,
        versions: srcJob ? 1 : focusedSource.versions.length,
        inLibrary: false,
      }}
      sourceName=""
      primary={srcJob ? primaryOf(srcJob) : 'get'}
      previewing={props.previewPlaying}
      still={!!still}
      onPrimary={() => actOnSource(focusedSource)}
      onVersions={() => openVersions(focusedSource)}
    />
  ) : null;
  const card = sourceCard ? (
    sourceCard
  ) : shelfJob ? (
    <StoreCard
      key={shelfJob.id}
      // No source tag on the cover (the Library never names a site), no Versions for a song already on its way.
      song={{
        ...shelfJob.song,
        genre: shelfJob.song.genre ?? undefined,
        year: shelfJob.song.year ?? undefined,
        versions: 1,
        inLibrary: false,
      }}
      sourceName=""
      versions={1}
      primary={primaryOf(shelfJob)}
      still={!!still}
      onPrimary={() => {
        if (busy(shelfJob)) props.onCancelJob?.(shelfJob.id);
        else if (shelfJob.state === 'failed') props.onRetryJob?.(shelfJob.id);
      }}
    />
  ) : cardSong && info ? (
    <SongCard
      song={cardSong}
      info={info}
      favorite={favorite}
      previewing={props.previewPlaying}
      primaryLabel="Sing"
      onPrimary={() => props.onSing(cardSong)}
      onToggleFavorite={() => props.onToggleFavorite(cardSong)}
      lane={
        <PreviewLane
          notes={!cardSong.broken_reason && props.previewNotes?.id === cardSong.id ? props.previewNotes.notes : null}
          startMs={cardSong.preview_start_ms ?? cardSong.duration_ms * 0.3}
          position={props.previewPosition}
          playing={props.previewPlaying}
          still={!!still}
        />
      }
    />
  ) : (
    <aside className="encl-card is-empty" aria-hidden="true" />
  );
  const hints = (
    <footer className="enc-hints">
      <div>
        {shelfJob && busy(shelfJob) ? <Hint action="confirm" label="Cancel" main /> : null}
        {shelfJob?.state === 'failed' ? <Hint action="confirm" label="Retry" main /> : null}
        {shelfJob?.state === 'failed' ? <Hint action="secondary" label="Remove" /> : null}
        {singTarget ? <Hint action="confirm" label="Sing" main /> : null}
        {favoriteTarget ? <Hint action="secondary" label="Favorite" /> : null}
        {focusedSource && !srcJob ? <Hint action="confirm" label="Get" main /> : null}
        {focusedSource && srcJob && busy(srcJob) ? <Hint action="confirm" label="Cancel" main /> : null}
        {focusedSource && srcJob?.state === 'failed' ? <Hint action="confirm" label="Retry" main /> : null}
        {canVersions(focusedSource) ? <Hint action="secondary" label="Versions" /> : null}
        {mode === 'shelf' ? <Hint action="search" label="Search" /> : <Hint action="back" label="Close search" />}
        {mode === 'shelf' && props.onBack ? <Hint action="back" label="Main menu" /> : null}
      </div>
      <div>
        {mode === 'shelf' ? <Hint action={['prev', 'next']} label="Shelves" /> : null}
        {mode === 'shelf' && !onDownloads && sections.length ? (
          <Hint action={['jumpPrev', 'jumpNext']} label="Jump A–Z" />
        ) : null}
        {/* Random has no pad button (Menu is the song menu), so a pad shows no hint for it. */}
        {mode === 'shelf' && !onDownloads && typing ? <Hint action="random" label="Random song" /> : null}
        {canSort ? <Hint action="options" label="Sort by" /> : null}
        {menuSong ? <Hint action="menu" label="More" /> : null}
      </div>
    </footer>
  );
  const songColor = {
    '--song': cardSong
      ? cardColor(cardSong)
      : focusedSource
        ? cardColor(focusedSource.color)
        : shelfJob
          ? cardColor(shelfJob.song.color)
          : '#211D1A',
  } as CSSProperties;

  const versions = versionsOf ? (
    <VersionsOverlay
      r={versionsOf}
      list={versionsOf.versions}
      at={versionAt}
      setAt={setVersionAt}
      onPick={(v) => {
        props.onGetSource?.(versionsOf, v.resultId);
        setVersionsOf(null);
      }}
      onClose={() => setVersionsOf(null)}
    />
  ) : null;

  const deleteQuestion = confirmDelete ? (
    <ConfirmDialog
      title="Delete song"
      message={`Delete “${confirmDelete.title}” by ${confirmDelete.artist}? Its files go to the Trash.`}
      confirmLabel="Delete"
      onConfirm={() => {
        const song = confirmDelete;
        setConfirmDelete(null);
        props.onDeleteSong?.(song);
      }}
      onCancel={() => setConfirmDelete(null)}
    />
  ) : null;

  if (props.frame) {
    return (
      <>
        <InSlots
          slots={props.frame}
          pieces={{ top, body, card, hints }}
          className={cx('encl-scope', still && 'is-still')}
          style={songColor}
          data={{ 'data-resting': 'full' }}
        />
        {versions}
        {deleteQuestion}
      </>
    );
  }
  return (
    <div className={cx('enc encl', still && 'is-still')} data-screen="library" data-resting="full" style={songColor}>
      {top}
      <div className="encl-main">
        {body}
        {card}
      </div>
      {hints}
      {versions}
      {deleteQuestion}
    </div>
  );
}
