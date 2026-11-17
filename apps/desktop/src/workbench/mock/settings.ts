import type { AudioDeviceInfo, LibraryFolderInfo, Mic, MicColor } from '../../ipc/bindings';
import { DEFAULT_SETTINGS, type FullSettings, type SettingsPatch } from '../../hooks/useSettings';
import type { CalibrationProgress } from '../../components/settings/calibrationModel';
import { INITIAL_CALIBRATION } from '../../components/settings/calibrationModel';
import { CORE_MIC_COLORS } from '../scenarios';

/*
 * Settings' logic as pure functions over a plain state (bd-p2.31.7). The workbench's Settings prototype and the
 * flow's Settings screen both use these, so a change means the same thing in both. Nothing here touches IPC,
 * Tauri or React; a caller keeps the returned state wherever it lives (a useState, or the flow's world).
 */

/** What the flow's world keeps for Settings. The mics live in the world's own `mics`, as the other screens read them. */
export interface SettingsMemory {
  settings: FullSettings;
  folders: LibraryFolderInfo[];
  calibration: CalibrationProgress;
}

/** Everything Settings edits: the memory and the mics. */
export interface SettingsState extends SettingsMemory {
  mics: Mic[];
}

/** Four interfaces: two USB Audio Devices with four inputs each, a 32-input mixer and a 4-input interface. */
export const DEVICES: AudioDeviceInfo[] = [
  { id: 'usb-audio-1', name: 'USB Audio Device (1)', display_name: 'USB Audio Device (1)', default: true, max_channels: 4 },
  { id: 'usb-audio-2', name: 'USB Audio Device (2)', display_name: 'USB Audio Device (2)', default: false, max_channels: 4 },
  { id: 'xusb', name: 'X-USB Mixer', display_name: 'X-USB Mixer', default: false, max_channels: 32 },
  { id: 'scarlett', name: 'Scarlett 4i4', display_name: 'Scarlett 4i4', default: false, max_channels: 4 },
];

export const FOLDERS: LibraryFolderInfo[] = [
  { path: '/Users/you/Music/Encore', song_count: 312, is_default: true },
  { path: '/Volumes/Party Drive/UltraStar Songs', song_count: 1240, is_default: false },
  { path: '/Users/you/Downloads/Karaoke Packs', song_count: 58, is_default: false },
];

/** Live levels of the inputs, by interface id, then input number. */
export const INPUT_LEVELS: Record<string, Record<number, number>> = {
  'usb-audio-1': { 1: 0.6, 2: 0.35 },
  xusb: { 5: 0.5, 9: 0.2 },
};

/** The folder the Add folder picker returns in the mock. */
export const PICKED_FOLDER = '/Users/you/Music/Karaoke Extra';

/** How many clicks one scripted calibration plays before it has its results. */
export const CALIBRATION_CLICKS = 8;

export function initialSettingsMemory(): SettingsMemory {
  return { settings: { ...DEFAULT_SETTINGS, voice_volume: 0.5 }, folders: FOLDERS, calibration: INITIAL_CALIBRATION };
}

/** The name of an interface, or its id when it is not in the list. */
export function deviceName(devices: AudioDeviceInfo[], deviceId: string): string {
  return devices.find((d) => d.id === deviceId)?.display_name ?? deviceId;
}

/** Settings' view of a world-like object: the mics and the memory together. */
export function settingsStateOf(world: { mics: Mic[]; settings: SettingsMemory }): SettingsState {
  return { mics: world.mics, settings: world.settings.settings, folders: world.settings.folders, calibration: world.settings.calibration };
}

/** Writes an edited state back into a world-like object. The mics go to `mics`, the rest to `settings`. */
export function withSettingsState<W extends { mics: Mic[]; settings: SettingsMemory }>(world: W, state: SettingsState): W {
  return {
    ...world,
    mics: state.mics,
    settings: { settings: state.settings, folders: state.folders, calibration: state.calibration },
  };
}

/* Settings: the preferences. */

export function patchSettings(state: SettingsState, patch: Partial<SettingsPatch>): SettingsState {
  return { ...state, settings: { ...state.settings, ...(patch as Partial<FullSettings>) } };
}

/* Mics: colour, gain, latency, input, removal. */

function mapMic(state: SettingsState, number: number, change: (mic: Mic) => Mic): SettingsState {
  return { ...state, mics: state.mics.map((m) => (m.number === number ? change(m) : m)) };
}

export function setMicColor(state: SettingsState, number: number, color: MicColor): SettingsState {
  return mapMic(state, number, (m) => ({ ...m, color }));
}

export function setMicGain(state: SettingsState, number: number, gain: number): SettingsState {
  return mapMic(state, number, (m) => ({ ...m, gain }));
}

/** Sets the latency of every mic on a device. */
export function setDeviceLatency(state: SettingsState, deviceId: string, ms: number, calibrated: boolean): SettingsState {
  return { ...state, mics: state.mics.map((m) => (m.device_id === deviceId ? { ...m, latency_ms: ms, calibrated } : m)) };
}

export function removeMic(state: SettingsState, number: number): SettingsState {
  return { ...state, mics: state.mics.filter((m) => m.number !== number) };
}

/** The first input no mic uses, as the Find by singing step would pick it. Null when every input is taken. */
export function findFreeInput(mics: Mic[], devices: AudioDeviceInfo[]): { device_id: string; channel: number } | null {
  const used = new Set(mics.map((m) => `${m.device_id}:${m.channel}`));
  for (const d of devices) {
    for (let c = 1; c <= Math.max(1, d.max_channels); c++) {
      if (!used.has(`${d.id}:${c}`)) return { device_id: d.id, channel: c };
    }
  }
  return null;
}

/** Adds a mic on an input. Its number is the next one, its colour the first core colour no mic has. */
export function addMic(
  state: SettingsState,
  deviceId: string,
  channel: number,
  devices: AudioDeviceInfo[]
): { state: SettingsState; number: number } {
  const number = state.mics.reduce((max, m) => Math.max(max, m.number), 0) + 1;
  const taken = new Set(state.mics.map((m) => m.color));
  const color = CORE_MIC_COLORS.find((c) => !taken.has(c)) ?? CORE_MIC_COLORS[0];
  const mic: Mic = {
    number,
    device_id: deviceId,
    device_name: deviceName(devices, deviceId),
    channel,
    gain: 0.5,
    color,
    connected: true,
    status: 'connected',
    latency_ms: 45,
    calibrated: false,
  } as Mic;
  return { state: { ...state, mics: [...state.mics, mic] }, number };
}

export function changeMicInput(
  state: SettingsState,
  number: number,
  deviceId: string,
  channel: number,
  devices: AudioDeviceInfo[]
): SettingsState {
  return mapMic(state, number, (m) => ({ ...m, device_id: deviceId, device_name: deviceName(devices, deviceId), channel }));
}

/* Calibrate latency: a scripted run. Each click advances it; the last click gives the results. */

/** Starts a measurement on the given interfaces. */
export function startCalibration(state: SettingsState, deviceIds: string[]): SettingsState {
  const heardClicks: Record<string, boolean[]> = {};
  for (const id of deviceIds) heardClicks[id] = [];
  return { ...state, calibration: { step: 'measuring', clickCount: 0, isPulsing: false, heardClicks, results: {} } };
}

export function cancelCalibration(state: SettingsState): SettingsState {
  return { ...state, calibration: { ...state.calibration, step: 'prep' } };
}

/**
 * Plays the next click of a scripted measurement. The first interface hears every click; the others hear the clicks
 * in a fixed pattern, so one of them can come out as not good. After the last click the results are set.
 */
export function tickCalibration(state: SettingsState): SettingsState {
  const cal = state.calibration;
  if (cal.step !== 'measuring') return state;
  const index = cal.clickCount;
  const heardClicks: Record<string, boolean[]> = {};
  Object.keys(cal.heardClicks).forEach((id, devIndex) => {
    const heard = devIndex === 0 || (index + devIndex) % 3 !== 0;
    heardClicks[id] = [...(cal.heardClicks[id] ?? []), heard];
  });
  const clickCount = index + 1;
  if (clickCount < CALIBRATION_CLICKS) {
    return { ...state, calibration: { ...cal, clickCount, isPulsing: true, heardClicks } };
  }
  const results: CalibrationProgress['results'] = {};
  Object.entries(heardClicks).forEach(([id, clicks], devIndex) => {
    const heard = clicks.filter(Boolean).length;
    const good = heard >= 6;
    results[id] = {
      device_id: id,
      median_ms: good ? 38 + devIndex * 4 : null,
      clicks_heard: heard,
      spread_ms: good ? 2 : null,
      good,
      reason: good ? null : "Didn't hear the clicks clearly. Move the mic closer to the speaker.",
    } as CalibrationProgress['results'][string];
  });
  return { ...state, calibration: { step: 'results', clickCount, isPulsing: false, heardClicks, results } };
}

/** Saves the good results to their mics' latency, as Save does. */
export function saveCalibration(state: SettingsState): SettingsState {
  const good = Object.values(state.calibration.results).filter((r) => r.good && r.median_ms != null);
  let next = state;
  for (const res of good) {
    next = setDeviceLatency(next, res.device_id, res.median_ms ?? 0, true);
  }
  return next;
}

/* Library folders. */

export function addFolder(state: SettingsState, path: string): SettingsState {
  return { ...state, folders: [...state.folders, { path, song_count: 0, is_default: false }] };
}

export function removeFolder(state: SettingsState, path: string): SettingsState {
  return { ...state, folders: state.folders.filter((f) => f.path !== path) };
}
