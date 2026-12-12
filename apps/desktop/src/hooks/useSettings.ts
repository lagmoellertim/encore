import { useSyncExternalStore } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import {
  commands,
  events,
  unwrap,
  Settings,
  SettingsPatch,
  Difficulty,
  ConfirmButton,
  LaneMode,
  WindowMode,
  StemsMode,
  StemsRunOn,
  StemsSpeed,
} from '../ipc';

export type {
  Settings,
  SettingsPatch,
  Difficulty,
  ConfirmButton,
  LaneMode,
  WindowMode,
  StemsMode,
  StemsRunOn,
  StemsSpeed,
};

export type FullSettings = {
  video_default: boolean;
  reduce_motion: boolean;
  confirm_button: ConfirmButton;
  ui_sfx_volume: number;
  line_ratings: boolean;
  music_volume: number;
  /** How loud songs play while choosing one (Library and Get Ready previews). */
  preview_volume: number;
  voice_volume: number;
  guide_vocal_volume: number;
  lane_mode: LaneMode;
  window_mode: WindowMode;
  stems_model: string | null;
  stems_mode: StemsMode;
  stems_live: boolean;
  stems_pause_on_battery: boolean;
  stems_run_on: StemsRunOn;
  stems_speed: StemsSpeed;
  picker_last: Record<string, string>;
};

export const DEFAULT_SETTINGS: FullSettings = {
  video_default: true,
  reduce_motion: false,
  confirm_button: 'auto',
  ui_sfx_volume: 0.8,
  line_ratings: true,
  music_volume: 1.0,
  preview_volume: 0.6,
  voice_volume: 0.5,
  guide_vocal_volume: 0.5,
  lane_mode: 'part',
  window_mode: 'windowed',
  stems_model: null,
  stems_mode: 'picked_and_new',
  stems_live: false,
  stems_pause_on_battery: true,
  stems_run_on: 'best',
  stems_speed: 'balanced',
  picker_last: {},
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

function mergeSettings(raw: Partial<Settings> | Partial<SettingsPatch>, allowNullModel = false): FullSettings {
  return {
    video_default:
      raw.video_default !== null && raw.video_default !== undefined ? raw.video_default : currentSettings.video_default,
    reduce_motion:
      raw.reduce_motion !== null && raw.reduce_motion !== undefined ? raw.reduce_motion : currentSettings.reduce_motion,
    confirm_button:
      raw.confirm_button !== null && raw.confirm_button !== undefined
        ? raw.confirm_button
        : currentSettings.confirm_button,
    ui_sfx_volume:
      raw.ui_sfx_volume !== null && raw.ui_sfx_volume !== undefined ? raw.ui_sfx_volume : currentSettings.ui_sfx_volume,
    line_ratings:
      raw.line_ratings !== null && raw.line_ratings !== undefined ? raw.line_ratings : currentSettings.line_ratings,
    music_volume:
      raw.music_volume !== null && raw.music_volume !== undefined ? raw.music_volume : currentSettings.music_volume,
    preview_volume:
      raw.preview_volume !== null && raw.preview_volume !== undefined
        ? raw.preview_volume
        : currentSettings.preview_volume,
    voice_volume:
      raw.voice_volume !== null && raw.voice_volume !== undefined ? raw.voice_volume : currentSettings.voice_volume,
    guide_vocal_volume:
      raw.guide_vocal_volume !== null && raw.guide_vocal_volume !== undefined
        ? raw.guide_vocal_volume
        : currentSettings.guide_vocal_volume,
    lane_mode: raw.lane_mode !== null && raw.lane_mode !== undefined ? raw.lane_mode : currentSettings.lane_mode,
    window_mode:
      raw.window_mode !== null && raw.window_mode !== undefined ? raw.window_mode : currentSettings.window_mode,
    stems_model: allowNullModel
      ? raw.stems_model !== undefined
        ? raw.stems_model
        : currentSettings.stems_model
      : raw.stems_model !== null && raw.stems_model !== undefined
        ? raw.stems_model
        : currentSettings.stems_model,
    stems_mode: raw.stems_mode !== null && raw.stems_mode !== undefined ? raw.stems_mode : currentSettings.stems_mode,
    stems_live: raw.stems_live !== null && raw.stems_live !== undefined ? raw.stems_live : currentSettings.stems_live,
    stems_pause_on_battery:
      raw.stems_pause_on_battery !== null && raw.stems_pause_on_battery !== undefined
        ? raw.stems_pause_on_battery
        : currentSettings.stems_pause_on_battery,
    stems_run_on:
      raw.stems_run_on !== null && raw.stems_run_on !== undefined ? raw.stems_run_on : currentSettings.stems_run_on,
    stems_speed:
      raw.stems_speed !== null && raw.stems_speed !== undefined ? raw.stems_speed : currentSettings.stems_speed,
    // A patch carries only the keys it changes; a full settings value carries them all.
    picker_last: allowNullModel
      ? (raw.picker_last ?? currentSettings.picker_last)
      : { ...currentSettings.picker_last, ...(raw.picker_last ?? {}) },
  };
}

export async function initSettings(): Promise<FullSettings> {
  if (hasInitialized) return currentSettings;
  if (initPromise) return initPromise;

  initPromise = (async () => {
    if (isTauri()) {
      try {
        await events.settingsChanged.listen((e) => {
          currentSettings = mergeSettings(e.payload, true);
          notify();
        });

        const fetched = await unwrap(commands.settingsGet());
        currentSettings = mergeSettings(fetched, true);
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
    video_default: patch.video_default !== undefined ? patch.video_default : null,
    reduce_motion: patch.reduce_motion !== undefined ? patch.reduce_motion : null,
    confirm_button: patch.confirm_button !== undefined ? patch.confirm_button : null,
    ui_sfx_volume: patch.ui_sfx_volume !== undefined ? patch.ui_sfx_volume : null,
    line_ratings: patch.line_ratings !== undefined ? patch.line_ratings : null,
    music_volume: patch.music_volume !== undefined ? patch.music_volume : null,
    preview_volume: patch.preview_volume !== undefined ? patch.preview_volume : null,
    voice_volume: patch.voice_volume !== undefined ? patch.voice_volume : null,
    guide_vocal_volume: patch.guide_vocal_volume !== undefined ? patch.guide_vocal_volume : null,
    lane_mode: patch.lane_mode !== undefined ? patch.lane_mode : null,
    window_mode: patch.window_mode !== undefined ? patch.window_mode : null,
    stems_model: patch.stems_model !== undefined ? patch.stems_model : null,
    stems_mode: patch.stems_mode !== undefined ? patch.stems_mode : null,
    stems_live: patch.stems_live !== undefined ? patch.stems_live : null,
    stems_pause_on_battery: patch.stems_pause_on_battery !== undefined ? patch.stems_pause_on_battery : null,
    stems_run_on: patch.stems_run_on !== undefined ? patch.stems_run_on : null,
    stems_speed: patch.stems_speed !== undefined ? patch.stems_speed : null,
    picker_last: patch.picker_last !== undefined ? patch.picker_last : null,
  };

  currentSettings = mergeSettings(patch);
  notify();

  if (isTauri()) {
    try {
      const updated = await unwrap(commands.settingsUpdate(formattedPatch));
      currentSettings = mergeSettings(updated, true);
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
