import type { AppError } from '../../ipc/bindings';

/*
 * The three moments every screen has to draw before its data arrives or when it has none:
 * loading, empty and error. Screens take one of these as a prop, so each prototype shows the same states.
 */

export type Moment =
  | { kind: 'loading'; label: string }
  | { kind: 'empty'; title: string; body?: string }
  | { kind: 'error'; error: AppError };

export function loadingMoment(label = 'Loading songs'): Moment {
  return { kind: 'loading', label };
}

export function emptyMoment(title = 'No songs here yet', body?: string): Moment {
  return { kind: 'empty', title, body };
}

export function errorMoment(error: AppError = { code: 'library_unreadable', message: 'The library folder could not be read.' }): Moment {
  return { kind: 'error', error };
}

/** One of each, in the order a screen goes through them. */
export const MOMENTS: Moment[] = [
  loadingMoment(),
  emptyMoment('No songs match', 'Try a shorter search or clear the filter.'),
  errorMoment(),
];
