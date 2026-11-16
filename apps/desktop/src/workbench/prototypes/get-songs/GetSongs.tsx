import { useEffect, useMemo, useRef, useState } from 'react';
import { GetSongsView } from '../../../components/get-songs/GetSongsView';
import type { DownloadJob, StoreShelfData, StoreSong, StoreSource, StoreVersion as ViewStoreVersion } from '../../../components/viewTypes';
import { useFramePaused } from '../../paused';
import type { KnobValues } from '../../registry';
import type { GetSongsScenarioProps, StoreJob, StoreResult, StoreVersion } from './types';

/*
 * Get Songs Approved prototype wrapper (doc-33).
 * Feeds GetSongsView with mock data, simulated downloads queue, and logs screen actions.
 */

function log(name: string, detail?: unknown) {
  console.info(`[workbench get-songs] ${name}`, detail ?? '');
}

/** Per-tick progress of each step at Normal speed; the host's steps (Checking, Adding) are quick. */
const STEP_RATE: Record<string, number> = { Notes: 0.2, Audio: 0.035, Video: 0.025, Checking: 0.15, 'Adding to library': 0.3 };
const TICK_MS = 200;
const TOAST_MS = 4000;

function stepsOf(r: StoreResult | undefined): string[] {
  return ['Notes', 'Audio', ...(r?.hasVideo === false ? [] : ['Video']), 'Checking', 'Adding to library'];
}

function toStoreSong(
  r: StoreResult,
  sourceNameMap: (id: string) => string,
  versionsMap: Record<string, StoreVersion[]>,
  inLib: boolean
): StoreSong {
  const vList: ViewStoreVersion[] = (versionsMap[r.id] ?? [
    {
      id: `${r.id}-v1`,
      creator: r.creator,
      edition: r.edition,
      goldenNotes: r.goldenNotes,
      rating: r.rating,
      views: r.views,
    },
  ]).map((v) => ({
    resultId: v.id,
    creator: v.creator,
    edition: v.edition,
    goldenNotes: v.goldenNotes,
    rating: v.rating,
    views: v.views,
  }));

  return {
    key: r.id,
    sourceId: r.sourceId,
    sourceName: sourceNameMap(r.sourceId),
    title: r.title,
    artist: r.artist,
    cover: r.cover ?? null,
    color: r.color,
    genre: r.genre ?? undefined,
    year: r.year ?? undefined,
    edition: r.edition ?? undefined,
    goldenNotes: r.goldenNotes ?? undefined,
    languages: r.languages ?? undefined,
    creator: r.creator ?? undefined,
    rating: r.rating ?? undefined,
    views: r.views ?? undefined,
    duet: r.duet ?? undefined,
    durationMs: r.durationMs ?? undefined,
    hasVideo: r.hasVideo ?? undefined,
    hasPreview: !!r.preview,
    versions: vList,
    inLibrary: inLib || r.inLibrary ? r.id : null,
  };
}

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
  knobs = {},
  samplePlaying,
  onBackToLibrary,
  onOpenSettings,
}: GetSongsScenarioProps & {
  knobs?: KnobValues;
  onBackToLibrary?: () => void;
  onOpenSettings?: () => void;
}) {
  const backToLibrary = () => (onBackToLibrary ? onBackToLibrary() : log('back to Library'));
  const openSettings = () => (onOpenSettings ? onOpenSettings() : log('open Settings'));
  const paused = useFramePaused();
  const cols = Number(knobs.cols ?? 7);
  const speed = String(knobs.speed ?? 'Normal');
  const atOnce = Number(knobs.atOnce ?? 3);

  const usable = useMemo(() => sources.filter((s) => s.readiness.ready), [sources]);
  const usableIds = useMemo(() => new Set(usable.map((s) => s.id)), [usable]);
  const sourceName = (id: string) => sources.find((s) => s.id === id)?.name ?? id;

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
          return {
            ...j,
            state: 'done' as const,
            step: 'Added',
            fraction: undefined,
            warnings: r && (r.hasVideo === false || (r.hasVideo == null && r.title.length % 3 === 0)) ? ['Added without video'] : undefined,
          };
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

  /* ---- search ---- */
  const [query, setQuery] = useState(start.view === 'search' ? start.query : '');
  const searchResults = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return catalog
      .filter((r) => usableIds.has(r.sourceId))
      .filter((r) => r.title.toLowerCase().includes(q) || r.artist.toLowerCase().includes(q))
      .slice(0, 30)
      .map((r) => toStoreSong(r, sourceName, versions, added.has(r.id)));
  }, [catalog, query, usableIds, versions, added]);

  const hideOwned = !!knobs.hideOwned;

  const mappedShelves: StoreShelfData[] = useMemo(() => {
    return shelves.map((s) => {
      const from = s.from.filter((id) => usableIds.has(id));
      let results = s.results.filter((r) => usableIds.has(r.sourceId) && !(hideOwned && r.inLibrary));
      if (start.view === 'category' && start.shelfId === s.id) {
        const seen = new Set(results.map((r) => r.id));
        const more = catalog.filter((r) => from.includes(r.sourceId) && !seen.has(r.id) && !(hideOwned && r.inLibrary));
        results = [...results, ...(s.query.artists ? [] : more)].slice(0, 40);
      }
      return {
        id: s.id,
        name: s.name,
        why: s.why,
        from,
        sort: s.query.sort,
        songs: results.map((r) => toStoreSong(r, sourceName, versions, added.has(r.id))),
        total: s.total,
        more: false,
        loading: !!loading,
      } as any;
    });
  }, [shelves, usableIds, hideOwned, start, catalog, versions, added, loading]);

  const mappedSources: StoreSource[] = useMemo(() => {
    return sources.map((s) => ({
      id: s.id,
      name: s.name,
      readiness: s.readiness,
      sorts: s.sorts,
    })) as any;
  }, [sources]);

  const mappedJobs: DownloadJob[] = useMemo(() => {
    return jobs.map((j) => {
      const r = byId.get(j.resultId);
      const song = r ? toStoreSong(r, sourceName, versions, added.has(r.id)) : ({ key: j.resultId, title: j.resultId } as any);
      return {
        id: j.resultId,
        resultId: j.resultId,
        song,
        state: j.state,
        step: j.step,
        fraction: j.fraction,
        message: j.message,
        warnings: j.warnings ?? [],
        songId: j.state === 'done' ? j.resultId : undefined,
      };
    });
  }, [jobs, byId, versions, added]);

  const previewPlaying = (knobs as any).samplePlaying === true || samplePlaying === true;

  return (
    <GetSongsView
      sources={mappedSources}
      shelves={mappedShelves}
      searchResults={searchResults}
      jobs={mappedJobs}
      previewPlaying={previewPlaying}
      reduceMotion={paused}
      still={paused}
      cols={cols}
      start={start}
      openVersions={startVersions}
      loading={loading}
      toasts={toasts}
      onGet={(song: StoreSong, versionId?: string) => {
        const pKind = song.inLibrary || added.has(song.key) ? 'sing' : 'get';
        if (pKind === 'sing' && !versionId) {
          log('sing (opens Get Ready)', song.key);
          return;
        }
        log('get', { result: song.key, version: versionId ?? 'best' });
        setAdded((a) => {
          if (!a.has(song.key)) return a;
          const n = new Set(a);
          n.delete(song.key);
          return n;
        });
        setJobs((prev) => [...prev.filter((x) => x.resultId !== song.key), { resultId: song.key, state: 'waiting', step: 'Waiting' }]);
      }}
      onCancel={(id: string) => {
        log('cancel', id);
        setJobs((prev) => prev.filter((j) => j.resultId !== id));
      }}
      onRetry={(id: string) => {
        log('retry', id);
        setJobs((prev) => prev.map((j) => (j.resultId === id ? { ...j, state: 'waiting' as const, step: 'Waiting' } : j)));
      }}
      onRemove={(id: string) => {
        log('remove', id);
        setJobs((prev) => prev.filter((j) => j.resultId !== id));
      }}
      onClearFinished={() => {
        log('clear finished');
        setJobs((prev) => prev.filter((j) => j.state !== 'done'));
      }}
      onSing={(songId: string) => log('sing (opens Get Ready)', songId)}
      onBack={backToLibrary}
      onOpenSettings={openSettings}
      onSearch={setQuery}
    />
  );
}
