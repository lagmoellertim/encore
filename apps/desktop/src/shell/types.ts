import type { Song, SongSummary, MatchResults, ActiveSinger, SingSlotConfig } from '../types';
import type { MicColor, SingSessionResult } from '../ipc/bindings';

export type TabRoute = 'main-menu' | 'library' | 'settings' | 'get-songs' | 'events';

export type OverlayId = 'search' | 'players' | 'confirm';

export interface SingSetup {
  songId: string;
  song: Song;
  summary: SongSummary;
  singers: ActiveSinger[];
  transposition?: number;
  isMultiplayer?: boolean;
  slots?: SingSlotConfig[];
}

/** How each mic's score climbed through the song, for the Results chart. Kept only for the song just sung. */
export interface ScoreProgress {
  durationMs: number;
  /** Per mic: [song ms, score] at each change, in song order. */
  byMic: Record<number, Array<[number, number]>>;
}

export interface ResultsData {
  resultId: string;
  songId: string;
  results: MatchResults;
  summary: SongSummary;
  song?: Song;
  singers?: ActiveSinger[];
  transposition?: number;
  progress?: ScoreProgress;
  /** The hidden debug end screen: a made-up round, shown instead of a saved one (and its mics' colours). */
  debug?: { session: SingSessionResult; colors: Record<number, MicColor> };
}

export interface ToastItem {
  id: string;
  message: string;
  type?: 'info' | 'success' | 'warning' | 'error';
  durationMs?: number;
  onClick?: () => void;
}

export type ScreenRoute =
  | { screen: 'main-menu' }
  | { screen: 'library'; shelf?: string }
  | { screen: 'settings'; section?: string | number }
  | { screen: 'get-songs'; tab?: 'discover' | 'downloads' }
  /** Events: the running one and the past ones; `eventId` opens that event's summary. */
  | { screen: 'events'; eventId?: string }
  | { screen: 'get-ready'; songId: string; summary?: SongSummary; song?: Song; from?: 'library' | 'search' }
  | { screen: 'sing'; setup: SingSetup }
  | { screen: 'results'; resultId: string; data: ResultsData };

export type ScreenName = ScreenRoute['screen'];

export interface ShellState {
  route: ScreenRoute;
  overlays: OverlayId[];
  toasts: ToastItem[];
}

// Type-safe valid transitions from each screen state
export type ValidTransition<From extends ScreenName> = From extends 'main-menu'
  ? { type: 'SWITCH_TAB'; tab: 'library' | 'settings' | 'events'; eventId?: string }
  : From extends 'library'
    ? | {
          type: 'SWITCH_TAB';
          tab: 'main-menu' | 'settings' | 'get-songs' | 'events';
          tabOption?: 'discover' | 'downloads';
          eventId?: string;
          section?: string | number;
          shelf?: string;
        }
      | { type: 'OPEN_GET_READY'; songId: string; summary?: SongSummary; song?: Song; from?: 'library' | 'search' }
    : From extends 'settings'
      ? | { type: 'SWITCH_TAB'; tab: 'main-menu' | 'library' | 'get-songs'; tabOption?: 'discover' | 'downloads' }
        | { type: 'BACK_TO_LIBRARY' }
      : From extends 'get-songs'
        ? | { type: 'SWITCH_TAB'; tab: TabRoute; tabOption?: 'discover' | 'downloads'; section?: string | number }
          | { type: 'OPEN_GET_READY'; songId: string; summary?: SongSummary; song?: Song; from?: 'library' | 'search' }
          | { type: 'BACK_TO_LIBRARY' }
        : From extends 'get-ready'
          ? | { type: 'START_SINGING'; setup: SingSetup }
            | {
                type: 'OPEN_GET_READY';
                songId: string;
                summary?: SongSummary;
                song?: Song;
                from?: 'library' | 'search';
              }
            | { type: 'SWITCH_TAB'; tab: TabRoute }
            | { type: 'BACK_TO_LIBRARY' }
          : From extends 'sing'
            ? { type: 'FINISH_SINGING'; data: ResultsData } | { type: 'EXIT_SINGING' }
            : From extends 'results'
              ? { type: 'SING_AGAIN'; setup?: SingSetup } | { type: 'BACK_TO_LIBRARY' }
              : From extends 'events'
                ? { type: 'SWITCH_TAB'; tab: 'main-menu' | 'library' | 'events'; eventId?: string }
                : never;

export type AnyTransition =
  | {
      type: 'SWITCH_TAB';
      tab: TabRoute;
      tabOption?: 'discover' | 'downloads';
      section?: string | number;
      shelf?: string;
      eventId?: string;
    }
  | { type: 'OPEN_GET_READY'; songId: string; summary?: SongSummary; song?: Song; from?: 'library' | 'search' }
  | { type: 'START_SINGING'; setup: SingSetup }
  | { type: 'FINISH_SINGING'; data: ResultsData }
  | { type: 'EXIT_SINGING' }
  | { type: 'SING_AGAIN'; setup?: SingSetup }
  | { type: 'BACK_TO_LIBRARY' }
  /** The hidden debug end screen (Ctrl+Shift+E): Results for a made-up round, from anywhere but Sing. */
  | { type: 'SHOW_DEBUG_RESULTS'; data: ResultsData };

export type ShellAction =
  | { type: 'NAVIGATE'; transition: AnyTransition }
  | { type: 'BACK' }
  | { type: 'PUSH_OVERLAY'; overlay: OverlayId }
  | { type: 'POP_OVERLAY' }
  | { type: 'CLOSE_ALL_OVERLAYS' }
  | { type: 'ADD_TOAST'; toast: ToastItem }
  | { type: 'REMOVE_TOAST'; id: string };
