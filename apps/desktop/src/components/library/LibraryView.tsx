import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { useAction, useInputDevice } from '../../input';
import type { Source } from '../../lib/source';
import type { DownloadJob, LibrarySection, SongDetail, SongSummary } from '../viewTypes';
import type { SongMap } from './libraryGrid';
import {
  DownloadsChip,
  Glyph,
  Hint,
  InSlots,
  SearchIcon,
  SortIcon,
  StoreCard,
  TabTrack,
  cardColor,
  cx,
  type ScreenSlots,
  type StoreCardPrimaryState,
} from '../../design-system/encore';
import { CoverShelf, COLS, type TileArrival } from './CoverShelf';
import { songInfo } from './songInfo';
import { KEY_COLS, LETTERS, SearchPanel, WIDE_KEYS, type SearchFocus } from './SearchPanel';
import { SongCard } from './SongCard';
import { PreviewLane, type LaneNote } from './PreviewLane';
import './library.css';

/*
 * The Library View, in Encore's language. It draws from props and reports through callbacks;
 * it never loads data, calls IPC, opens a tab or plays audio. The shelves of covers on the left, the focused song's
 * card on the right in its colour, search built in (it replaced the Search overlay). Songs on their way sit in the
 * shelves where they will be, dimmed with a ring, and the Downloads shelf (last, while anything waits, comes in or
 * failed) holds them and the failed ones (doc-33 part 9). No Get songs for now: Menu does nothing here.
 *
 * The songs are paged: `totalSongs` tiles, `songMap` holds the ones loaded so far, and the shelf reports which
 * indices it draws (`onVisibleChange`) so the container loads them. Focus is an index; the container moves it with
 * `focusRequest` (after a load or a search pick) and keeps it with `onFocusChange`.
 *
 * Input: the app's actions. A sings (cancels a pending song, retries a failed one), X favorites (removes a failed
 * one), Y searches, B leaves search, LB RB walk the bar (Search, then the shelves), View cycles the sort, LT RT jump
 * a letter on the A–Z sorts, the random button picks a song. On the keyboard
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
  onToggleFavorite: (song: SongSummary) => void;
  /** Picks a random song index in the shelf, or null when there is none. */
  onRandom: (currentSongId: string | null) => Promise<number | null>;
  /** Kept for the earlier overlay; search opens inside the View. */
  onOpenSearch?: () => void;
  /** Kept for the earlier top line; Get songs has no pill or button in the Library for now. */
  onOpenGetSongs?: () => void;
  /** Cancel, retry or remove a download job (a pending or failed tile). */
  onCancelJob?: (jobId: string) => void;
  onRetryJob?: (jobId: string) => void;
  onRemoveJob?: (jobId: string) => void;
  /** Back on the shelves: to the main menu. Closing the search comes first. */
  onBack?: () => void;
  /** The search query changed: the container answers with `searchResults`. */
  onSearch?: (query: string) => void;
  /** The song the card shows (the focused search result, or the grid's song), or null for an empty card. The container previews and loads its lane and difficulty. */
  onCardSongChange?: (song: SongSummary | null) => void;
}

export interface LibraryViewProps extends LibraryViewData, LibraryViewCallbacks {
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
  const results = useMemo(
    () => (mode === 'search' && query.trim() ? (props.searchResults ?? []).slice(0, 7) : []),
    [mode, query, props.searchResults]
  );
  // The card shows a search result only while one has focus; in the field or the letter grid it is empty.
  const focusedResult =
    mode === 'search' && searchFocus.zone === 'results'
      ? (results[Math.min(results.length - 1, searchFocus.row)] ?? null)
      : null;
  const cardSong = mode === 'search' ? focusedResult : shelfPlayable;
  const cardReport = useRef(props.onCardSongChange);
  cardReport.current = props.onCardSongChange;
  useEffect(() => cardReport.current?.(cardSong), [cardSong?.id]);
  // What Enter sings and what F favorites, so the hints show only keys that do something. In search, Enter in the
  // field sings the first result; F favorites only a focused result.
  const singTarget =
    mode === 'search'
      ? searchFocus.zone === 'results'
        ? focusedResult
        : typing
          ? (results[0] ?? null)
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
    const row = results.indexOf(song);
    if (row >= 0) setSearchFocus({ zone: 'results', row });
    props.onSing(song);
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
  const cycleSort = () => {
    if (!sorts.length) return;
    const next = (sortIndex + 1) % sorts.length;
    props.onSortChange(next, sorts[next]);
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
          : results.length
            ? { zone: 'results', row: 0 }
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
      return results.length ? { zone: 'results', row: Math.min(row, results.length - 1) } : { zone: 'keys', key };
    }
    if (dir === 'up') return { zone: 'keys', key: row > 0 ? key - KEY_COLS : key };
    const below = key + KEY_COLS;
    if (below < LETTERS.length) return { zone: 'keys', key: below };
    return {
      zone: 'keys',
      key: LETTERS.length + Math.min(WIDE_KEYS.length - 1, Math.round((col / (KEY_COLS - 1)) * (WIDE_KEYS.length - 1))),
    };
  };

  const input = { enabled: props.active !== false };
  useAction(
    'move',
    (dir) => {
      if (mode === 'search') {
        if (typing) {
          // The text field keeps Left and Right; Up and Down move between the field and the results.
          const row = searchFocus.zone === 'results' ? searchFocus.row : -1;
          if (dir === 'down' && results.length)
            setSearchFocus({ zone: 'results', row: Math.min(results.length - 1, row + 1) });
          if (dir === 'up' && row > 0) setSearchFocus({ zone: 'results', row: row - 1 });
          else if (dir === 'up' && row === 0) setSearchFocus({ zone: 'keys', key: 0 });
          return;
        }
        if (searchFocus.zone === 'keys') setSearchFocus(moveInKeys(searchFocus.key, dir));
        else if (dir === 'left')
          setSearchFocus({ zone: 'keys', key: Math.min(KEY_COUNT - 1, searchFocus.row * KEY_COLS + KEY_COLS - 1) });
        else if (dir === 'up') setSearchFocus({ zone: 'results', row: Math.max(0, searchFocus.row - 1) });
        else if (dir === 'down')
          setSearchFocus({ zone: 'results', row: Math.min(results.length - 1, searchFocus.row + 1) });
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
        const row = searchFocus.zone === 'results' ? searchFocus.row : 0;
        if (searchFocus.zone === 'keys' && !typing) pressKey(searchFocus.key);
        else if (results[row]) pickResult(results[row]);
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
        if (searchFocus.zone === 'results' && focusedResult) props.onToggleFavorite(focusedResult);
        else if (!typing) pressKey(LETTERS.length + 1);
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
  // LB RB walk the bar: Search, then the shelves (Downloads last). LB from the first shelf opens search.
  useAction(
    'prev',
    () => {
      if (mode === 'search') return;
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
  // Sort, Random and Jump don't apply on Downloads. Menu is bound to nothing here.
  useAction('options', () => mode === 'shelf' && !onDownloads && cycleSort(), input);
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

  const heading = mode === 'search' ? 'Search' : activeShelf;
  const count =
    mode === 'search'
      ? props.librarySize != null
        ? `in all ${props.librarySize.toLocaleString('en')} songs`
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
        <Glyph action="prev" kind="small-box" />
        <div className="encl-bar">
          <button
            type="button"
            className={cx('enc-btn encl-search-stop', mode === 'search' && 'is-on')}
            aria-label="Search all songs"
            onClick={openSearch}
          >
            <SearchIcon />
          </button>
          <TabTrack
            tabs={shelves}
            active={mode === 'shelf' ? activeShelf : null}
            onPick={(s) => {
              setMode('shelf');
              props.onSelectShelf(s);
            }}
          />
        </div>
        <Glyph action="next" kind="small-box" />
      </nav>
      <div className="encl-top-right">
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
    <section className="encl-left" aria-label="Library">
      <div className="encl-head">
        <div key={`h-${activeShelf}`} className={enterClass}>
          <h2>{heading}</h2>
          <span className="encl-count">{count}</span>
        </div>
        {mode === 'shelf' && !onDownloads && sorts.length ? (
          <button type="button" className="enc-btn encl-sort" onClick={cycleSort} aria-label={`Sort: ${currentSort}`}>
            <span className="encl-sort-icon" aria-hidden="true">
              <SortIcon />
            </span>
            <span>Sort</span>
            <span className="encl-sort-value">{currentSort}</span>
          </button>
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
          results={results}
          recent={props.recentSearches ?? []}
          focus={searchFocus}
          typing={typing}
          onType={typeQuery}
          onKey={pressKey}
          onUseRecent={typeQuery}
          onPickResult={pickResult}
          onClose={() => setMode('shelf')}
        />
      ) : null}
      {props.children}
    </section>
  );
  const card = shelfJob ? (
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
        {mode === 'shelf' ? <Hint action="search" label="Search" /> : <Hint action="back" label="Close search" />}
        {mode === 'shelf' && props.onBack ? <Hint action="back" label="Main menu" /> : null}
      </div>
      <div>
        {mode === 'shelf' ? <Hint action={['prev', 'next']} label="Shelves" /> : null}
        {mode === 'shelf' && !onDownloads && sections.length ? (
          <Hint action={['jumpPrev', 'jumpNext']} label="Jump A–Z" />
        ) : null}
        {mode === 'shelf' && !onDownloads ? <Hint action="random" label="Random song" /> : null}
      </div>
    </footer>
  );
  const songColor = {
    '--song': cardSong ? cardColor(cardSong) : shelfJob ? cardColor(shelfJob.song.color) : '#211D1A',
  } as CSSProperties;

  if (props.frame) {
    return (
      <InSlots
        slots={props.frame}
        pieces={{ top, body, card, hints }}
        className={cx('encl-scope', still && 'is-still')}
        style={songColor}
        data={{ 'data-resting': 'full' }}
      />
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
    </div>
  );
}
