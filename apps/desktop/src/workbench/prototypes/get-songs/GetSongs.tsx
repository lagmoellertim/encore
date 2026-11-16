import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { useAction, useScope } from '../../../input';
import {
  Button,
  Glyph,
  Hint,
  Icon,
  Marquee,
  OnScreenKeyboard,
  Overlay,
  SearchIcon,
  TabTrack,
  Toast,
  cardColor,
  cx,
  minutes,
  useInputDevice,
} from '../../../design-system/encore';
import '../../../components/library/library.css';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';
import type { GetSongsScenarioProps, StoreJob, StoreResult, StoreShelf, StoreVersion } from './types';
import './get-songs.css';

/*
 * Get Songs, "Store" idea (exploration, 2026-11-15). The Library's sibling: the same top line, covers on the left and
 * the focused song's card on the right in its colour, so getting a song feels like browsing your own.
 *
 * - Discover: one shelf per browse category of each source ("Recently added", "Most viewed"), a row of covers each,
 *   ending in a See all tile that opens the whole category as a grid.
 * - Search (Y): one query to every source at once, results in one list with the source on each row.
 * - Downloads (RB): the queue, each job with its step and progress; Sing on a finished one, Retry on a failed one.
 *
 * A gets the focused song and leaves focus where it is, so ten songs are ten presses. X lists its versions. The jobs
 * run in this prototype (the knob "Download speed"), steps as doc-30's download manager names them; a finished song
 * becomes "In library" and a toast says so. Calls that would leave the screen are logged.
 */

function log(name: string, detail?: unknown) {
  console.info(`[workbench get-songs] ${name}`, detail ?? '');
}

type Tab = 'discover' | 'downloads';
type View = { kind: 'home' } | { kind: 'category'; shelfId: string } | { kind: 'search' };

/** Per-tick progress of each step at Normal speed; the host's steps (Checking, Adding) are quick. */
const STEP_RATE: Record<string, number> = { Notes: 0.2, Audio: 0.035, Video: 0.025, Checking: 0.15, 'Adding to library': 0.3 };
const TICK_MS = 200;
/** The scrolling boxes' inner padding (get-songs.css), which keeps the focus outline inside their clip. */
const HOME_PAD = 14;
const TOAST_MS = 4000;

function stepsOf(r: StoreResult | undefined): string[] {
  // The plugin fetches a video when the song links one; only a source that knows there is none skips the step.
  return ['Notes', 'Audio', ...(r?.hasVideo === false ? [] : ['Video']), 'Checking', 'Adding to library'];
}

/** Five stars from a 0–1 rating, half stars rounded down. */
function Stars({ rating, size = 18 }: { rating: number; size?: number }) {
  const n = Math.round(rating * 5);
  return (
    <span className="gs-stars" role="img" aria-label={`Rated ${n} of 5`}>
      {[1, 2, 3, 4, 5].map((k) => (
        <Icon key={k} name="star" size={size} filled={k <= n} strokeWidth={2.2} className={k <= n ? 'is-on' : undefined} />
      ))}
    </span>
  );
}

/** What the primary button does for a song, from its job and library state. */
type Primary = { kind: 'get' } | { kind: 'sing' } | { kind: 'waiting' } | { kind: 'running'; step: string; fraction: number } | { kind: 'retry'; message: string };

function primaryOf(r: StoreResult | undefined, job: StoreJob | undefined, inLib: boolean): Primary {
  if (job?.state === 'running') return { kind: 'running', step: job.step, fraction: job.fraction ?? 0 };
  if (job?.state === 'waiting') return { kind: 'waiting' };
  if (job?.state === 'failed') return { kind: 'retry', message: `${job.step}: ${job.message ?? 'failed'}` };
  if (inLib || job?.state === 'done' || r?.inLibrary) return { kind: 'sing' };
  return { kind: 'get' };
}

const PRIMARY_LABEL: Record<Primary['kind'], string> = { get: 'Get', sing: 'Sing', waiting: 'Waiting', running: 'Getting', retry: 'Retry' };

/* ------------------------------------------------------------------------------------------------ tile */

function StateBadge({ p }: { p: Primary }) {
  if (p.kind === 'sing')
    return (
      <span className="gs-badge is-in">
        <Icon name="check" size={16} strokeWidth={3} />
        In library
      </span>
    );
  if (p.kind === 'waiting') return <span className="gs-badge">Waiting</span>;
  if (p.kind === 'retry')
    return (
      <span className="gs-badge is-failed">
        <Icon name="warning" size={16} strokeWidth={2.6} />
        Failed
      </span>
    );
  return null;
}

function Tile({
  r,
  p,
  on,
  focused,
  source,
  onClick,
  onHover,
}: {
  r: StoreResult | null;
  p: Primary;
  on: boolean;
  focused: boolean;
  source?: string;
  onClick?: () => void;
  onHover?: () => void;
}) {
  if (!r)
    return (
      <span className="encl-tile is-loading gs-tile" aria-hidden="true">
        <span className="encl-art" />
        <span className="gs-skel" />
      </span>
    );
  return (
    <button
      type="button"
      className={cx('enc-btn encl-tile gs-tile', on && 'is-on')}
      style={{ '--song': cardColor(r.color) } as CSSProperties}
      {...(focused ? { 'data-focus': '' } : {})}
      aria-label={`${r.title} by ${r.artist}`}
      onClick={onClick}
      onMouseEnter={onHover}
    >
      <span className="gs-art-wrap">
        {r.cover ? <img className="encl-art" src={r.cover} alt="" /> : <NoCover title={r.title} className="encl-art" />}
        <StateBadge p={p} />
        {p.kind === 'running' ? (
          <span className="gs-tile-progress" aria-label={`${p.step} ${Math.round(p.fraction * 100)}%`}>
            <i style={{ width: `${Math.max(4, p.fraction * 100)}%` }} />
          </span>
        ) : null}
      </span>
      <span className="encl-tile-text">
        <span className="encl-tile-title">
          <Marquee active={on}>{r.title}</Marquee>
        </span>
        <span className="encl-tile-artist">
          <Marquee active={on}>{source ? `${r.artist} · ${source}` : r.artist}</Marquee>
        </span>
      </span>
    </button>
  );
}

function SeeAllTile({ shelf, on, focused, onClick, onHover }: { shelf: StoreShelf; on: boolean; focused: boolean; onClick: () => void; onHover: () => void }) {
  return (
    <button type="button" className={cx('enc-btn encl-tile gs-tile gs-seeall', on && 'is-on')} {...(focused ? { 'data-focus': '' } : {})} onClick={onClick} onMouseEnter={onHover}>
      <span className="encl-art gs-seeall-art">
        <Icon name="forward" size={40} strokeWidth={2.4} />
        <span>See all</span>
      </span>
      <span className="encl-tile-text">
        <span className="encl-tile-title">{shelf.total ? `${shelf.total.toLocaleString('en')} songs` : 'More songs'}</span>
      </span>
    </button>
  );
}

/* ------------------------------------------------------------------------------------------------ card */

/** A cover's place when the source gives none: the title's first letter on a quiet tile. */
function NoCover({ title, className }: { title: string; className: string }) {
  return (
    <span className={cx(className, 'gs-nocover')} aria-hidden="true">
      {title.trim().charAt(0).toUpperCase()}
    </span>
  );
}

/** The card's facts, in order of use, from what the result has; at most three. */
function factsOf(r: StoreResult): { label: string; value: ReactNode }[] {
  const out: { label: string; value: ReactNode }[] = [];
  if (r.rating != null) out.push({ label: 'Rating', value: <Stars rating={r.rating} /> });
  if (r.views != null) out.push({ label: 'Views', value: r.views.toLocaleString('en') });
  if (r.creator) out.push({ label: 'Charted by', value: <span className="gs-fact-text">{r.creator}</span> });
  if ((r.versions ?? 1) > 1) out.push({ label: 'Versions', value: r.versions });
  return out.slice(0, 3);
}

function StoreCard({
  r,
  p,
  sourceName,
  previewing,
  onPrimary,
  onVersions,
}: {
  r: StoreResult;
  p: Primary;
  sourceName: string;
  /** Its sample is playing (decision 13): the Library's "Previewing" chip on the cover. */
  previewing: boolean;
  onPrimary: () => void;
  onVersions: () => void;
}) {
  const versions = r.versions ?? 1;
  const meta = [r.genre, r.year, r.durationMs ? minutes(r.durationMs) : null].filter(Boolean);
  const chips = [
    ...(r.languages ?? []),
    r.edition,
    r.goldenNotes ? 'Golden notes' : null,
    r.duet === true ? 'Duet' : r.duet === false ? 'Solo' : null,
    r.hasVideo ? 'Video' : null,
  ].filter((c): c is string => !!c);
  const facts = factsOf(r);
  // What only the notes file tells: the song's length and parts. Said once, so a sparse card doesn't look broken.
  const later = r.durationMs == null && r.duet == null && p.kind !== 'sing';
  return (
    <aside className="encl-card gs-card" aria-label="Selected song">
      <div className="encl-cover gs-cover">
        {r.cover ? <img src={r.cover} alt={`Cover of ${r.title}`} /> : <NoCover title={r.title} className="encl-cover-none" />}
        <span className="gs-source-tag">{sourceName}</span>
        {previewing ? (
          <div className="encl-previewing">
            <span className="encl-eq" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
            Previewing
          </div>
        ) : null}
      </div>

      <div className="encl-meta">
        {meta.length ? (
          <div className="encl-meta-line">
            {meta.map((m, i) => (
              <span key={i}>
                {i > 0 ? <span aria-hidden="true">·&nbsp;&nbsp;</span> : null}
                {m}
              </span>
            ))}
          </div>
        ) : null}
        <h1 className="encl-title" data-card-title>
          <Marquee key={r.id}>{r.title}</Marquee>
        </h1>
        <div className="encl-artist">
          <Marquee key={r.id}>{r.artist}</Marquee>
        </div>
      </div>

      {chips.length ? (
        <div className="gs-chips">
          {chips.map((f) => (
            <span key={f}>{f}</span>
          ))}
        </div>
      ) : null}

      {facts.length ? (
        <dl className="encl-facts">
          {facts.map((f) => (
            <div key={f.label}>
              <dt>{f.label}</dt>
              <dd>{f.value}</dd>
            </div>
          ))}
        </dl>
      ) : null}

      {later ? <p className="gs-card-later">Length and duet parts show once the song is in your library.</p> : null}
      {p.kind === 'retry' ? <div className="gs-card-error">{p.message}</div> : null}

      <div className="encl-actions">
        <button type="button" className={cx('enc-btn encl-sing gs-primary', `is-${p.kind}`)} onClick={onPrimary} disabled={p.kind === 'waiting' || p.kind === 'running'}>
          {p.kind === 'running' ? <i className="gs-primary-fill" style={{ width: `${p.fraction * 100}%` }} aria-hidden="true" /> : null}
          {p.kind === 'running' || p.kind === 'waiting' ? (
            <span className="gs-primary-spin" aria-hidden="true">
              <Icon name="download" size={22} strokeWidth={2.6} />
            </span>
          ) : (
            <Glyph action="confirm" className="encl-sing-badge" />
          )}
          <span>{p.kind === 'running' ? p.step : PRIMARY_LABEL[p.kind]}</span>
          {p.kind === 'running' ? <span className="gs-primary-pct">{Math.round(p.fraction * 100)}%</span> : null}
        </button>
        {versions > 1 ? (
          <button type="button" className="enc-btn encl-fav" onClick={onVersions} aria-label={`${versions} versions`}>
            <Glyph action="secondary" onSong />
            Versions
          </button>
        ) : null}
      </div>
    </aside>
  );
}

/* ------------------------------------------------------------------------------------------------ screen */

export function GetSongs({
  sources,
  shelves,
  catalog,
  versions,
  jobs: startJobs,
  start,
  loading,
  failures = {},
  openVersions: startVersions,
  knobs,
  onBackToLibrary,
  onOpenSettings,
}: IdeaProps<GetSongsScenarioProps> & {
  /** Back to the Library (the Library prototype's way in); logged when missing. */
  onBackToLibrary?: () => void;
  /** Menu on Get Songs opens Settings (doc-33 decision 11: Menu on the Library opens Get Songs); logged when missing. */
  onOpenSettings?: () => void;
}) {
  const backToLibrary = () => (onBackToLibrary ? onBackToLibrary() : log('back to Library'));
  const openSettings = () => (onOpenSettings ? onOpenSettings() : log('open Settings'));
  const paused = useFramePaused();
  const typing = useInputDevice().glyphDevice === 'key';
  const cols = Number(knobs.cols ?? 7);
  const speed = String(knobs.speed ?? 'Normal');
  const atOnce = Number(knobs.atOnce ?? 3);
  // A source that isn't ready is left out: no shelves, no search, no word about it here (Settings › Plugins says why).
  const usable = useMemo(() => sources.filter((s) => s.readiness.ready), [sources]);
  const usableIds = useMemo(() => new Set(usable.map((s) => s.id)), [usable]);
  const multi = usable.length > 1;
  const sourceOnTiles = knobs.sourceOnTiles === 'Always' || (knobs.sourceOnTiles !== 'Never' && multi);
  const sourceName = (id: string) => sources.find((s) => s.id === id)?.name ?? id;

  const [tab, setTab] = useState<Tab>(start.view === 'downloads' ? 'downloads' : 'discover');
  const [view, setView] = useState<View>(start.view === 'category' ? { kind: 'category', shelfId: start.shelfId } : start.view === 'search' ? { kind: 'search' } : { kind: 'home' });
  const [jobs, setJobs] = useState<StoreJob[]>(startJobs);
  const [added, setAdded] = useState<Set<string>>(() => new Set(startJobs.filter((j) => j.state === 'done').map((j) => j.resultId)));
  const [toasts, setToasts] = useState<{ id: number; message: string; at: number }[]>([]);
  const toastId = useRef(0);

  // Every result by id, from the shelves and the catalog.
  const byId = useMemo(() => {
    const m = new Map<string, StoreResult>();
    for (const r of catalog) m.set(r.id, r);
    for (const s of shelves) for (const r of s.results) m.set(r.id, r);
    return m;
  }, [catalog, shelves]);
  const jobOf = (id: string) => jobs.find((j) => j.resultId === id);
  const primary = (r: StoreResult | undefined) => primaryOf(r, r ? jobOf(r.id) : undefined, !!r && added.has(r.id));

  /* ---- the download queue, run here as Rust would run it ---- */
  useEffect(() => {
    if (paused || speed === 'Paused') return;
    const factor = speed === 'Slow' ? 0.33 : speed === 'Fast' ? 3 : 1;
    const t = window.setInterval(() => {
      setJobs((prev) => {
        let running = prev.filter((j) => j.state === 'running').length;
        const finished: string[] = [];
        const next = prev.map((j) => {
          if (j.state === 'waiting' && running < atOnce) {
            running += 1;
            return { ...j, state: 'running' as const, step: 'Notes', fraction: 0 };
          }
          if (j.state !== 'running') return j;
          const r = byId.get(j.resultId);
          const fail = failures[j.resultId];
          const f = (j.fraction ?? 0) + (STEP_RATE[j.step] ?? 0.1) * factor;
          if (fail && fail[0] === j.step && f > 0.35) return { ...j, state: 'failed' as const, message: fail[1], fraction: undefined };
          if (f < 1) return { ...j, fraction: f };
          const steps = stepsOf(r);
          const at = steps.indexOf(j.step);
          if (at < steps.length - 1) return { ...j, step: steps[at + 1], fraction: 0 };
          finished.push(j.resultId);
          return { ...j, state: 'done' as const, step: 'Added', fraction: undefined, warnings: r && (r.hasVideo === false || (r.hasVideo == null && r.title.length % 3 === 0)) ? ['Added without video'] : undefined };
        });
        if (finished.length) {
          setAdded((a) => new Set([...a, ...finished]));
          const now = Date.now();
          setToasts((ts) => [
            ...ts,
            ...finished.map((id) => ({ id: ++toastId.current, message: `Song added: ${byId.get(id)?.title ?? 'a song'}`, at: now })),
          ]);
        }
        return next;
      });
    }, TICK_MS);
    return () => window.clearInterval(t);
  }, [paused, speed, atOnce, byId, failures]);

  // Toasts leave after 4 s; a canvas frame keeps them.
  useEffect(() => {
    if (paused || !toasts.length) return;
    const t = window.setTimeout(() => setToasts((ts) => ts.filter((x) => Date.now() - x.at < TOAST_MS)), 500);
    return () => window.clearTimeout(t);
  }, [paused, toasts]);

  const get = (r: StoreResult, versionId?: string) => {
    const j = jobOf(r.id);
    const p = primary(r);
    if (p.kind === 'sing' && !versionId) return log('sing (opens Get Ready)', r.id);
    if (j && (j.state === 'running' || j.state === 'waiting')) return;
    log('get', { result: r.id, version: versionId ?? 'best' });
    setAdded((a) => {
      if (!a.has(r.id)) return a;
      const n = new Set(a);
      n.delete(r.id);
      return n;
    });
    setJobs((prev) => [...prev.filter((x) => x.resultId !== r.id), { resultId: r.id, state: 'waiting', step: 'Waiting' }]);
  };
  const cancel = (id: string) => setJobs((prev) => prev.filter((j) => j.resultId !== id));

  /* ---- discover: shelves ---- */
  const blocked = usable.length ? null : 'none';
  // Hide songs you have: a filter on every shelf (the host knows inLibrary). Songs finished here stay, so focus
  // doesn't jump when a download lands.
  const hideOwned = !!knobs.hideOwned;
  const shown = useMemo(
    () =>
      shelves.map((s) => ({
        ...s,
        from: s.from.filter((id) => usableIds.has(id)),
        results: s.results.filter((r) => usableIds.has(r.sourceId) && !(hideOwned && r.inLibrary)),
      })),
    [shelves, hideOwned, usableIds]
  );
  const rows = shown.filter((s) => loading || s.results.length);
  const focusRows = loading ? [] : rows.map((s, i) => (s.results.length ? i : -1)).filter((i) => i >= 0);
  const [rowAt, setRowAt] = useState(() => focusRows[0] ?? 0);
  const [colAt, setColAt] = useState<number[]>(() => rows.map(() => 0));
  const col = colAt[rowAt] ?? 0;
  const setCol = (row: number, c: number) => setColAt((prev) => prev.map((v, i) => (i === row ? c : v)));

  /* ---- category: the whole list ---- */
  const catShelf = view.kind === 'category' ? shown.find((s) => s.id === view.shelfId) : undefined;
  const catResults = useMemo(() => {
    if (!catShelf) return [];
    // The first pages of the shelf's query: the shelf, then more from the same sources.
    const seen = new Set(catShelf.results.map((r) => r.id));
    const more = catalog.filter((r) => catShelf.from.includes(r.sourceId) && !seen.has(r.id) && !(hideOwned && r.inLibrary));
    return [...catShelf.results, ...(catShelf.query.artists ? [] : more)].slice(0, 40);
  }, [catShelf, catalog, hideOwned]);
  const [catAt, setCatAt] = useState(0);

  /* ---- search ---- */
  const [query, setQuery] = useState(start.view === 'search' ? start.query : '');
  const [searchZone, setSearchZone] = useState<'keys' | 'results'>(start.view === 'search' && start.query ? 'results' : 'keys');
  const [searchRow, setSearchRow] = useState(0);
  const results = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return catalog.filter((r) => usableIds.has(r.sourceId)).filter((r) => r.title.toLowerCase().includes(q) || r.artist.toLowerCase().includes(q)).slice(0, 30);
  }, [catalog, query, usableIds]);
  const searching = tab === 'discover' && view.kind === 'search';
  // The on-screen letters take the pad while they have focus.
  useScope('gs-keys', searching && !typing && searchZone === 'keys');

  /* ---- downloads ---- */
  const ORDER: Record<StoreJob['state'], number> = { running: 0, waiting: 1, failed: 2, done: 3 };
  const jobList = useMemo(() => [...jobs].sort((a, b) => ORDER[a.state] - ORDER[b.state]), [jobs]); // eslint-disable-line react-hooks/exhaustive-deps
  const [jobAt, setJobAt] = useState(0);
  const jobFocus = Math.min(jobAt, Math.max(0, jobList.length - 1));
  const activeJobs = jobs.filter((j) => j.state === 'running' || j.state === 'waiting').length;
  const failedJobs = jobs.filter((j) => j.state === 'failed').length;

  /* ---- versions ---- */
  const [versionsOf, setVersionsOf] = useState<StoreResult | null>(() => (startVersions ? catalog.find((r) => r.id === startVersions) ?? null : null));
  const [versionAt, setVersionAt] = useState(0);
  const versionList = (r: StoreResult): StoreVersion[] =>
    versions[r.id] ?? [{ id: `${r.id}-v1`, creator: r.creator, edition: r.edition, goldenNotes: r.goldenNotes, rating: r.rating, views: r.views }];

  /* ---- the focused song ---- */
  const focused: StoreResult | undefined =
    tab === 'downloads'
      ? jobList[jobFocus] && byId.get(jobList[jobFocus].resultId)
      : view.kind === 'category'
        ? catResults[catAt]
        : view.kind === 'search'
          ? results[Math.min(searchRow, results.length - 1)]
          : blocked
            ? undefined
            : rows[rowAt]?.results[col];
  const fp = primary(focused);

  // The sample: once a song with one keeps focus as long as the Library waits before its chorus, it plays until focus
  // moves (decision 13). The workbench plays no audio; the chip shows when it would. The knob holds it on for a frame.
  const PREVIEW_REST_MS = 700;
  const [previewKey, setPreviewKey] = useState<string | null>(null);
  const focusKey = focused?.preview ? `${tab}:${focused.id}` : null;
  useEffect(() => {
    setPreviewKey(null);
    if (!focusKey || paused) return;
    const t = window.setTimeout(() => setPreviewKey(focusKey), PREVIEW_REST_MS);
    return () => window.clearTimeout(t);
  }, [focusKey, paused]);
  const previewing = !!focused?.preview && (knobs.samplePlaying === true || previewKey === focusKey);

  /* ---- input ---- */
  const enabled = { enabled: !versionsOf };
  const openSearch = () => {
    // Search needs a source that can answer; while the only one prepares, there's none.
    if (!usable.length) return;
    setTab('discover');
    setView({ kind: 'search' });
    setSearchZone(typing ? 'results' : 'keys');
    setSearchRow(0);
  };
  const goHome = () => setView({ kind: 'home' });
  const openVersions = (r: StoreResult | undefined) => {
    if (!r || (r.versions ?? 1) < 2) return;
    setVersionAt(0);
    setVersionsOf(r);
  };

  useAction(
    'move',
    (dir) => {
      if (tab === 'downloads') {
        if (dir === 'up') setJobAt(Math.max(0, jobFocus - 1));
        if (dir === 'down') setJobAt(Math.min(jobList.length - 1, jobFocus + 1));
        return;
      }
      if (view.kind === 'search') {
        if (dir === 'up') setSearchRow((r) => Math.max(0, r - 1));
        else if (dir === 'down') setSearchRow((r) => Math.min(results.length - 1, r + 1));
        else if (dir === 'left' && !typing) setSearchZone('keys');
        return;
      }
      if (view.kind === 'category') {
        const n = catResults.length;
        if (dir === 'left') setCatAt((i) => Math.max(0, i - 1));
        if (dir === 'right') setCatAt((i) => Math.min(n - 1, i + 1));
        if (dir === 'up') setCatAt((i) => (i - cols >= 0 ? i - cols : i));
        if (dir === 'down') setCatAt((i) => (i + cols < n ? i + cols : i));
        return;
      }
      if (!focusRows.length) return;
      const row = rows[rowAt];
      if (dir === 'left') setCol(rowAt, Math.max(0, col - 1));
      if (dir === 'right') setCol(rowAt, Math.min(row.results.length, col + 1)); // the last place is See all
      if (dir === 'up' || dir === 'down') {
        const k = focusRows.indexOf(rowAt) + (dir === 'up' ? -1 : 1);
        if (k < 0 || k >= focusRows.length) return;
        const to = focusRows[k];
        setRowAt(to);
        // Keep the column where it was on screen, as far as the next row reaches.
        setCol(to, Math.min(rows[to].results.length, col));
      }
    },
    enabled
  );
  useAction(
    'confirm',
    () => {
      if (blocked && tab === 'discover' && view.kind === 'home') return log('open Settings › Plugins');
      if (tab === 'downloads') {
        const j = jobList[jobFocus];
        const r = j && byId.get(j.resultId);
        if (!r) return;
        if (j.state === 'failed') get(r);
        else if (j.state === 'done') log('sing (opens Get Ready)', r.id);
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
      if (tab === 'downloads') {
        const j = jobList[jobFocus];
        if (j) cancel(j.resultId);
        return;
      }
      openVersions(focused);
    },
    enabled
  );
  useAction('search', openSearch, enabled);
  useAction('menu', openSettings, enabled);
  // LB on Discover goes back to the Library: Get songs is the last entry of the Library's shelf track (doc-33 decision 11).
  useAction('prev', () => (tab === 'discover' ? backToLibrary() : setTab('discover')), enabled);
  useAction('next', () => setTab('downloads'), enabled);
  useAction('options', () => tab === 'downloads' && setJobs((prev) => prev.filter((j) => j.state !== 'done')), enabled);
  useAction(
    'back',
    () => {
      if (tab === 'downloads') return setTab('discover');
      if (view.kind === 'search' && !typing && searchZone === 'results') return setSearchZone('keys');
      if (view.kind !== 'home') return goHome();
      backToLibrary();
    },
    enabled
  );
  // On the letter grid: B closes search, Menu (Done) goes to the results.
  useAction('back', goHome, { scope: 'gs-keys' });

  /* ---- scrolling: keep the focused tile in view ---- */
  const still = paused;
  const homeRef = useRef<HTMLDivElement | null>(null);
  const rowRefs = useRef<(HTMLDivElement | null)[]>([]);
  useLayoutEffect(() => {
    if (tab !== 'discover' || view.kind !== 'home') return;
    const box = homeRef.current;
    const rowEl = rowRefs.current[rowAt];
    if (!box || !rowEl) return;
    const behavior: ScrollBehavior = still ? 'instant' : 'smooth';
    // The focused shelf's heading sits at the top of the box (offsetTop is from the box, which is positioned); the
    // first shelf never scrolls.
    box.scrollTo({ top: rowAt === 0 ? 0 : rowEl.offsetTop - HOME_PAD, behavior });
    const track = rowEl.querySelector<HTMLDivElement>('.gs-row-track');
    const tile = track?.children[col] as HTMLElement | undefined;
    if (track && tile) {
      const left = tile.offsetLeft - track.offsetLeft;
      const right = left + tile.offsetWidth;
      const w = track.clientWidth;
      // Scroll a row only once focus nears its edge, and leave one tile of what comes next showing.
      const pitch = tile.offsetWidth + 20;
      if (right > track.scrollLeft + w - pitch * 0.5) track.scrollTo({ left: right - w + pitch * 0.5, behavior });
      else if (left < track.scrollLeft + pitch * 0.5) track.scrollTo({ left: Math.max(0, left - pitch * 0.5), behavior });
    }
  }, [tab, view.kind, rowAt, col, still]);
  const catRef = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => {
    const box = catRef.current;
    const tile = box?.querySelector<HTMLElement>(`[data-cat-index="${catAt}"]`);
    if (!box || !tile) return;
    // The focused row second from the top, so the row above shows whole (the Library's shelf does the same).
    const rowTop = (tile.offsetParent === box ? tile.offsetTop : 0) - HOME_PAD;
    box.scrollTo({ top: Math.max(0, rowTop - tile.offsetHeight - 26), behavior: still ? 'instant' : 'smooth' });
  }, [catAt, still, view.kind]);

  /* ---- drawing ---- */
  const tabs = ['Discover', activeJobs ? `Downloads · ${activeJobs}` : 'Downloads'];
  const activeTab = tab === 'discover' ? tabs[0] : tabs[1];

  const top = (
    <header className="encl-top">
      <button type="button" className="enc-btn enc-pill-btn gs-back" onClick={backToLibrary}>
        <Glyph action="back" kind="small-box" />
        Library
      </button>
      <nav aria-label="Get songs">
        <button type="button" className={cx('enc-btn enc-pill-btn', searching && 'is-on', !usable.length && 'is-disabled')} aria-label="Search online" disabled={!usable.length} onClick={openSearch}>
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
      <button type="button" className="enc-btn enc-pill-btn encl-settings" aria-label="Settings" onClick={openSettings}>
        <Icon name="gear" size={22} />
        Settings
        <Glyph action="menu" kind="small-box" />
      </button>
    </header>
  );

  // The shelf's name is the app's; the sources that filled it show as tags only when there are several.
  const rowHead = (s: StoreShelf) => (
    <div className="gs-row-head">
      <h3>{s.name}</h3>
      {s.why ? <span className="gs-row-why">{s.why}</span> : null}
      {multi && !s.why ? s.from.map((id) => <span key={id} className="gs-row-source">{sourceName(id)}</span>) : null}
      <span style={{ flex: 1 }} />
      {loading || !s.total ? null : <span className="gs-row-count">{s.total.toLocaleString('en')} songs</span>}
    </div>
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
                ? [activeJobs ? `${activeJobs} getting` : null, failedJobs ? `${failedJobs} failed` : null, `${atOnce} at once`].filter(Boolean).join(' · ')
                : ''}
            </span>
          </div>
        </div>
        {jobList.length ? (
          <div className="gs-jobs">
            {jobList.map((j, i) => {
              const r = byId.get(j.resultId);
              if (!r) return null;
              const on = i === jobFocus;
              return (
                <button
                  key={j.resultId}
                  type="button"
                  className={cx('enc-btn encl-result gs-job', on && 'is-on', `is-${j.state}`)}
                  style={{ '--song-of-row': cardColor(r.color) } as CSSProperties}
                  {...(on ? { 'data-focus': '' } : {})}
                  onClick={() => setJobAt(i)}
                >
                  {r.cover ? <img src={r.cover} alt="" /> : <span style={{ width: 60, height: 60 }} />}
                  <span className="encl-result-text">
                    <span className="encl-result-title">{r.title}</span>
                    <span className="encl-result-sub">
                      {r.artist} · {sourceName(r.sourceId)}
                    </span>
                  </span>
                  <span className="gs-job-state">
                    {j.state === 'running' ? (
                      <>
                        <span className="gs-job-step">
                          {j.step} <b>{Math.round((j.fraction ?? 0) * 100)}%</b>
                        </span>
                        <span className="gs-job-bar">
                          <i style={{ width: `${Math.max(3, (j.fraction ?? 0) * 100)}%` }} />
                        </span>
                      </>
                    ) : j.state === 'waiting' ? (
                      <span className="gs-job-step">Waiting for a free slot</span>
                    ) : j.state === 'failed' ? (
                      <span className="gs-job-step is-failed">
                        <Icon name="warning" size={18} />
                        {j.step}: {j.message}
                      </span>
                    ) : (
                      <span className="gs-job-step is-done">
                        <Icon name="check" size={18} strokeWidth={3} />
                        In library{j.warnings?.length ? ` · ${j.warnings.join(', ')}` : ''}
                      </span>
                    )}
                  </span>
                </button>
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
                  setQuery(e.target.value);
                  setSearchRow(0);
                }}
              />
            ) : (
              <span className="encl-query" aria-live="polite">
                <span>{query}</span>
                {searchZone === 'keys' ? <span className="encl-caret" aria-hidden="true" /> : null}
                {!query ? <span className="encl-placeholder">Song or artist</span> : null}
              </span>
            )}
            <span className="encl-res-count">{query.trim() ? `${results.length} from ${usable.map((s) => s.name).join(', ')}` : ''}</span>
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
                    setQuery((q) => (q + ch.toLowerCase()).slice(0, 24));
                    setSearchRow(0);
                  }}
                  onDelete={() => setQuery((q) => q.slice(0, -1))}
                  onDone={() => results.length && setSearchZone('results')}
                />
                <p className="encl-help">Searches every song source at once. Press Done to go to the results.</p>
              </div>
            )}
            <div className="encl-results" aria-label="Results">
              {results.map((r, row) => {
                const on = row === searchFocusRow;
                const p = primary(r);
                const ringed = on && (typing || searchZone === 'results');
                return (
                  <button
                    key={r.id}
                    type="button"
                    className={cx('enc-btn encl-result', on && 'is-on')}
                    {...(ringed ? { 'data-focus': '' } : {})}
                    style={{ '--song-of-row': cardColor(r.color) } as CSSProperties}
                    onClick={() => {
                      setSearchZone('results');
                      if (on) get(r);
                      else setSearchRow(row);
                    }}
                  >
                    {r.cover ? <img src={r.cover} alt="" /> : <span style={{ width: 60, height: 60 }} />}
                    <span className="encl-result-text">
                      <span className="encl-result-title">{r.title}</span>
                      <span className="encl-result-sub">{[r.artist, r.year, sourceName(r.sourceId)].filter(Boolean).join(' · ')}</span>
                    </span>
                    <span className="gs-result-state">
                      {p.kind === 'running' ? `${p.step} ${Math.round(p.fraction * 100)}%` : p.kind === 'get' ? (r.duet ? 'Duet' : '') : <StateBadge p={p} />}
                    </span>
                  </button>
                );
              })}
              {query.trim() && !results.length ? (
                <div className="encl-no-results">
                  Nothing on {usable.map((s) => s.name).join(' or ')} matches “{query}”. Try the artist's name, or fewer words.
                </div>
              ) : null}
              {!query.trim() ? <div className="encl-no-results">Type a title or an artist. Every song source is searched at once.</div> : null}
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
              {catShelf.total ? `${catShelf.why || multi ? ' · ' : ''}${catShelf.total.toLocaleString('en')} songs` : ''}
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
              <div key={r.id} data-cat-index={i}>
                <Tile r={r} p={primary(r)} on={i === catAt} focused={i === catAt} source={sourceOnTiles ? sourceName(r.sourceId) : undefined} onClick={() => (i === catAt ? get(r) : setCatAt(i))} onHover={() => setCatAt(i)} />
              </div>
            ))}
            {Array.from({ length: cols * 2 }, (_, i) => (
              <div key={`more-${i}`}>
                <Tile r={null} p={{ kind: 'get' }} on={false} focused={false} />
              </div>
            ))}
          </div>
        </div>
      </section>
    );
  } else if (blocked) {
    // No source can answer: none installed, or none ready. The screen doesn't say which; Settings › Plugins does.
    body = (
      <section className="encl-left gs-left gs-blocked" aria-label="Get songs">
        <div className="gs-blocked-box">
          <span className="gs-blocked-icon">
            <Icon name="download" size={40} />
          </span>
          <h2>No songs here yet</h2>
          <p>Songs come from the source plugins in Settings › Plugins.</p>
          <Button variant="primary" action="confirm" focused onClick={() => log('open Settings › Plugins')}>
            Open Settings
          </Button>
        </div>
      </section>
    );
  } else {
    body = (
      <section className="encl-left gs-left" aria-label="Discover">
        <div className="gs-home" ref={homeRef}>
          {rows.map((s, i) => (
            <div
              key={s.id}
              className={cx('gs-row', i === rowAt && 'is-current')}
              ref={(el) => {
                rowRefs.current[i] = el;
              }}
            >
              {rowHead(s)}
              {!loading && !s.results.length ? (
                <div className="gs-row-error">Nothing here right now. The sources are asked again when you come back.</div>
              ) : (
                <div className="gs-row-track">
                  {loading
                    ? Array.from({ length: cols + 1 }, (_, k) => <Tile key={k} r={null} p={{ kind: 'get' }} on={false} focused={false} />)
                    : s.results.map((r, k) => (
                        <Tile
                          key={r.id}
                          r={r}
                          p={primary(r)}
                          on={i === rowAt && k === col}
                          focused={i === rowAt && k === col}
                          source={sourceOnTiles ? sourceName(r.sourceId) : undefined}
                          onClick={() => (i === rowAt && k === col ? get(r) : (setRowAt(i), setCol(i, k)))}
                          onHover={() => {
                            setRowAt(i);
                            setCol(i, k);
                          }}
                        />
                      ))}
                  {!loading ? (
                    <SeeAllTile
                      shelf={s}
                      on={i === rowAt && col === s.results.length}
                      focused={i === rowAt && col === s.results.length}
                      onClick={() => {
                        setCatAt(0);
                        setView({ kind: 'category', shelfId: s.id });
                      }}
                      onHover={() => {
                        setRowAt(i);
                        setCol(i, s.results.length);
                      }}
                    />
                  ) : null}
                </div>
              )}
            </div>
          ))}
        </div>
      </section>
    );
  }

  const card = focused ? (
    <StoreCard
      r={focused}
      p={fp}
      sourceName={sourceName(focused.sourceId)}
      previewing={previewing}
      onPrimary={() => (tab === 'downloads' && fp.kind === 'sing' ? log('sing (opens Get Ready)', focused.id) : get(focused))}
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
        <button type="button" className="enc-btn encl-sing" onClick={() => setView({ kind: 'category', shelfId: rows[rowAt].id })}>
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
            {job ? <Hint action="secondary" label={job.state === 'running' || job.state === 'waiting' ? 'Cancel' : 'Remove'} /> : null}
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
            {focused ? <Hint action="confirm" label={fp.kind === 'running' || fp.kind === 'waiting' ? 'Getting' : PRIMARY_LABEL[fp.kind]} main /> : rows[rowAt] && view.kind === 'home' ? <Hint action="confirm" label="See all" main /> : null}
            {focused && (focused.versions ?? 1) > 1 ? <Hint action="secondary" label="Versions" /> : null}
            {!searching ? <Hint action="search" label="Search" /> : null}
          </>
        )}
      </div>
      <div>
        <Hint action={['prev', 'next']} label="Discover · Downloads" />
        <Hint action="back" label={tab === 'downloads' ? 'Discover' : view.kind === 'home' ? 'Library' : view.kind === 'search' ? 'Close search' : 'Discover'} />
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

      {versionsOf ? (
        <VersionsOverlay
          r={versionsOf}
          list={vList}
          at={versionAt}
          setAt={setVersionAt}
          onPick={(v) => {
            setVersionsOf(null);
            get(versionsOf, v.id);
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

function VersionsOverlay({
  r,
  list,
  at,
  setAt,
  onPick,
  onClose,
}: {
  r: StoreResult;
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

function VersionsInner({ r, list, at, setAt, onPick, onClose }: { r: StoreResult; list: StoreVersion[]; at: number; setAt: (i: number) => void; onPick: (v: StoreVersion) => void; onClose: () => void }) {
  useAction('move', (dir) => (dir === 'up' ? setAt(Math.max(0, at - 1)) : dir === 'down' ? setAt(Math.min(list.length - 1, at + 1)) : undefined), { scope: 'gs-versions' });
  useAction('confirm', () => list[at] && onPick(list[at]), { scope: 'gs-versions' });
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
          <button key={v.id} type="button" className={cx('enc-btn enck-row gs-version', i === at && 'is-focus')} {...(i === at ? { 'data-focus': '' } : {})} onClick={() => onPick(v)} onMouseEnter={() => setAt(i)}>
            <span className="enck-row-label">
              <span className="enck-row-title">
                {v.creator ? `Charted by ${v.creator}` : `Version ${i + 1}`}
                {i === 0 ? <span className="gs-best">Best</span> : null}
              </span>
              <span className="enck-row-sub">
                {[v.edition, v.goldenNotes ? 'Golden notes' : v.goldenNotes === false ? 'No golden notes' : null, v.views != null ? `${v.views.toLocaleString('en')} views` : null]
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
