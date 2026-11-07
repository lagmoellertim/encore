import { useSyncExternalStore } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { commands, events, unwrap, Settings, SettingsPatch, Difficulty, ConfirmButton, LaneMode } from '../ipc';

export type { Settings, SettingsPatch, Difficulty, ConfirmButton, LaneMode };

export type FullSettings = {
  default_latency_ms: number;
  default_difficulty: Difficulty;
  video_default: boolean;
  reduce_motion: boolean;
  confirm_button: ConfirmButton;
  ui_sfx_volume: number;
  ui_sfx_muted: boolean;
  line_ratings: boolean;
  count_in_beats: number;
  music_volume: number;
  guide_vocal_volume: number;
  lane_mode: LaneMode;
};

export const DEFAULT_SETTINGS: FullSettings = {
  default_latency_ms: 45,
  default_difficulty: 'normal',
  video_default: true,
  reduce_motion: false,
  confirm_button: 'auto',
  ui_sfx_volume: 0.8,
  ui_sfx_muted: false,
  line_ratings: true,
  count_in_beats: 4,
  music_volume: 1.0,
  guide_vocal_volume: 0.5,
  lane_mode: 'part',
};

let currentSettings: FullSettings = { ...DEFAULT_SETTINGS };
let hasInitialized = false;
let initPromise: Promise<FullSettings> | null = null;
const listeners = new Set<() => void>();

function notify() {
  for (const listener of listeners) {
    listener();
  }
}

function mergeSettings(raw: Partial<Settings> | Partial<SettingsPatch>): FullSettings {
  return {
    default_latency_ms: (raw.default_latency_ms !== null && raw.default_latency_ms !== undefined)
      ? raw.default_latency_ms
      : currentSettings.default_latency_ms,
    default_difficulty: (raw.default_difficulty !== null && raw.default_difficulty !== undefined)
      ? raw.default_difficulty
      : currentSettings.default_difficulty,
    video_default: (raw.video_default !== null && raw.video_default !== undefined)
      ? raw.video_default
      : currentSettings.video_default,
    reduce_motion: (raw.reduce_motion !== null && raw.reduce_motion !== undefined)
      ? raw.reduce_motion
      : currentSettings.reduce_motion,
    confirm_button: (raw.confirm_button !== null && raw.confirm_button !== undefined)
      ? raw.confirm_button
      : currentSettings.confirm_button,
    ui_sfx_volume: (raw.ui_sfx_volume !== null && raw.ui_sfx_volume !== undefined)
      ? raw.ui_sfx_volume
      : currentSettings.ui_sfx_volume,
    ui_sfx_muted: (raw.ui_sfx_muted !== null && raw.ui_sfx_muted !== undefined)
      ? raw.ui_sfx_muted
      : currentSettings.ui_sfx_muted,
    line_ratings: (raw.line_ratings !== null && raw.line_ratings !== undefined)
      ? raw.line_ratings
      : currentSettings.line_ratings,
    count_in_beats: (raw.count_in_beats !== null && raw.count_in_beats !== undefined)
      ? raw.count_in_beats
      : currentSettings.count_in_beats,
    music_volume: (raw.music_volume !== null && raw.music_volume !== undefined)
      ? raw.music_volume
      : currentSettings.music_volume,
    guide_vocal_volume: (raw.guide_vocal_volume !== null && raw.guide_vocal_volume !== undefined)
      ? raw.guide_vocal_volume
      : currentSettings.guide_vocal_volume,
    lane_mode: (raw.lane_mode !== null && raw.lane_mode !== undefined)
      ? raw.lane_mode
      : currentSettings.lane_mode,
  };
}

export async function initSettings(): Promise<FullSettings> {
  if (hasInitialized) return currentSettings;
  if (initPromise) return initPromise;

  initPromise = (async () => {
    if (isTauri()) {
      try {
        await events.settingsChanged.listen((e) => {
          currentSettings = mergeSettings(e.payload);
          notify();
        });

        const fetched = await unwrap(commands.settingsGet());
        currentSettings = mergeSettings(fetched);
        hasInitialized = true;
        notify();
      } catch (err) {
        console.warn('Failed to load settings from Tauri store:', err);
      }
    }
    hasInitialized = true;
    return currentSettings;
  })();

  return initPromise;
}

if (typeof window !== 'undefined') {
  initSettings().catch(() => {});
}

export function getSettings(): FullSettings {
  return currentSettings;
}

export async function updateSettings(patch: Partial<SettingsPatch>): Promise<FullSettings> {
  const formattedPatch: SettingsPatch = {
    default_latency_ms: patch.default_latency_ms !== undefined ? patch.default_latency_ms : null,
    default_difficulty: patch.default_difficulty !== undefined ? patch.default_difficulty : null,
    video_default: patch.video_default !== undefined ? patch.video_default : null,
    reduce_motion: patch.reduce_motion !== undefined ? patch.reduce_motion : null,
    confirm_button: patch.confirm_button !== undefined ? patch.confirm_button : null,
    ui_sfx_volume: patch.ui_sfx_volume !== undefined ? patch.ui_sfx_volume : null,
    ui_sfx_muted: patch.ui_sfx_muted !== undefined ? patch.ui_sfx_muted : null,
    line_ratings: patch.line_ratings !== undefined ? patch.line_ratings : null,
    count_in_beats: patch.count_in_beats !== undefined ? patch.count_in_beats : null,
    music_volume: patch.music_volume !== undefined ? patch.music_volume : null,
    guide_vocal_volume: patch.guide_vocal_volume !== undefined ? patch.guide_vocal_volume : null,
    lane_mode: patch.lane_mode !== undefined ? patch.lane_mode : null,
  };

  currentSettings = mergeSettings(patch);
  notify();

  if (isTauri()) {
    try {
      const updated = await unwrap(commands.settingsUpdate(formattedPatch));
      currentSettings = mergeSettings(updated);
      notify();
    } catch (err) {
      console.error('Failed to persist settings patch:', err);
      throw err;
    }
  }

  return currentSettings;
}

function subscribe(callback: () => void) {
  listeners.add(callback);
  return () => {
    listeners.delete(callback);
  };
}

function getSnapshot(): FullSettings {
  return currentSettings;
}

export function useSettings() {
  const settings = useSyncExternalStore(subscribe, getSnapshot);
  return {
    settings,
    updateSettings,
  };
}
