import { useSyncExternalStore } from 'react';

/**
 * A source is live data that changes many times a second (mic levels, a playback clock, pitch frames).
 * A View reads it through useSource and re-renders only when the source is set. The container builds
 * it from IPC events. Views never import IPC themselves.
 */
export interface Source<T> {
  get(): T;
  set(next: T): void;
  subscribe(listener: () => void): () => void;
}

export function createSource<T>(initial: T): Source<T> {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set(next) {
      if (Object.is(next, value)) return;
      value = next;
      for (const listener of [...listeners]) listener();
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}

/** The source's current value; the component re-renders when the source is set to a new value. */
export function useSource<T>(source: Source<T>): T {
  return useSyncExternalStore(
    (onStoreChange) => source.subscribe(onStoreChange),
    () => source.get(),
    () => source.get()
  );
}
