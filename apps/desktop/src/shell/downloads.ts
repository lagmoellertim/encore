import { useCallback, useSyncExternalStore } from 'react';
import type { DownloadJob } from '../ipc/bindings';
import { downloadsList, listenDownloadsChanged } from '../services/api';

export {
  downloadsStart,
  downloadsCancel,
  downloadsRetry,
  downloadsRemove,
  downloadsClearFinished,
} from '../services/api';
export type { DownloadJob, DownloadState } from '../ipc/bindings';

/**
 * The app-wide downloads store (doc-33 part 9). The shell starts it once: downloadsList(), then every
 * downloads_changed event. A job keeps its object identity while nothing in it changes, so
 * useDownloadJob re-renders a component only when its own job changes.
 */
let jobs: DownloadJob[] = [];
let byId = new Map<string, DownloadJob>();
const listeners = new Set<() => void>();
const failedListeners = new Set<(job: DownloadJob) => void>();

function sameJob(a: DownloadJob, b: DownloadJob): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** Replace the job list. `announce` is false for the first list, so old failures don't toast again. */
export function setDownloadJobs(next: DownloadJob[], announce = true): void {
  const nextById = new Map<string, DownloadJob>();
  let changed = next.length !== jobs.length;
  const merged = next.map((job, i) => {
    const prev = byId.get(job.id);
    const kept = prev && sameJob(prev, job) ? prev : job;
    if (kept !== jobs[i]) changed = true;
    nextById.set(job.id, kept);
    if (announce && job.state === 'failed' && prev?.state !== 'failed') {
      for (const l of [...failedListeners]) l(kept);
    }
    return kept;
  });
  byId = nextById;
  if (!changed) return;
  jobs = merged;
  for (const l of [...listeners]) l();
}

export function getDownloadJobs(): DownloadJob[] {
  return jobs;
}

export function getDownloadJob(id: string): DownloadJob | undefined {
  return byId.get(id);
}

export function subscribeDownloads(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** Called when a job turns failed (not for jobs already failed when the store starts). */
export function onDownloadFailed(listener: (job: DownloadJob) => void): () => void {
  failedListeners.add(listener);
  return () => {
    failedListeners.delete(listener);
  };
}

let started: Promise<() => void> | null = null;

/** Start the store once; later calls return the same handle. */
export function startDownloadsStore(): Promise<() => void> {
  if (started) return started;
  started = (async () => {
    let gotEvent = false;
    const unlisten = await listenDownloadsChanged((e) => {
      gotEvent = true;
      setDownloadJobs(e.jobs);
    });
    try {
      const list = await downloadsList();
      if (!gotEvent) setDownloadJobs(list, false);
    } catch (e) {
      console.warn('downloadsList failed:', e);
    }
    return unlisten;
  })();
  return started;
}

/** Every job, in the order Rust lists them. */
export function useDownloads(): DownloadJob[] {
  return useSyncExternalStore(subscribeDownloads, getDownloadJobs, getDownloadJobs);
}

/** One job; the component re-renders only when this job changes. */
export function useDownloadJob(jobId: string | null | undefined): DownloadJob | undefined {
  const get = useCallback(() => (jobId ? byId.get(jobId) : undefined), [jobId]);
  return useSyncExternalStore(subscribeDownloads, get, get);
}
