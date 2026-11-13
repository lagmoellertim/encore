import type { AudioDeviceInfo, LibraryFolderInfo, Mic } from '../../../ipc/bindings';
import { DEFAULT_SETTINGS, type FullSettings } from '../../../hooks/useSettings';
import type { SettingsStart } from '../../../components/settings/useSettingsFocus';
import type { CalibrationProgress } from '../../../components/settings/calibrationModel';
import type { Scenario } from '../../registry';
import { mics as micsFor, levelsFor } from '../../scenarios';

/* Mock props for the Settings View: what the container would pass, built from the IPC types. */

export interface SettingsScenarioProps {
  /** The scenario's id. The workbench remounts the View when it changes. */
  scenarioId: string;
  settings: FullSettings;
  mics: Mic[];
  /** Live level of each mic, by mic number. */
  levels: Record<number, number>;
  folders: LibraryFolderInfo[];
  devices: AudioDeviceInfo[];
  /** Live levels of the inputs, by interface id, then input number. */
  inputLevels: Record<string, Record<number, number>>;
  calibration: CalibrationProgress;
  start?: SettingsStart;
  overlay?: 'chooser' | 'calibrate' | null;
  appVersion: string;
}

/** Four interfaces: two USB Audio Devices with four inputs each, a 32-input mixer and a 4-input interface. */
export const DEVICES: AudioDeviceInfo[] = [
  { id: 'usb-audio-1', name: 'USB Audio Device (1)', display_name: 'USB Audio Device (1)', default: true, max_channels: 4 },
  { id: 'usb-audio-2', name: 'USB Audio Device (2)', display_name: 'USB Audio Device (2)', default: false, max_channels: 4 },
  { id: 'xusb', name: 'X-USB Mixer', display_name: 'X-USB Mixer', default: false, max_channels: 32 },
  { id: 'scarlett', name: 'Scarlett 4i4', display_name: 'Scarlett 4i4', default: false, max_channels: 4 },
];

const FOLDERS: LibraryFolderInfo[] = [
  { path: '/Users/you/Music/AuraKaraoke', song_count: 312, is_default: true },
  { path: '/Volumes/Party Drive/UltraStar Songs', song_count: 1240, is_default: false },
  { path: '/Users/you/Downloads/Karaoke Packs', song_count: 58, is_default: false },
];

const INPUT_LEVELS: Record<string, Record<number, number>> = {
  'usb-audio-1': { 1: 0.6, 2: 0.35 },
  'xusb': { 5: 0.5, 9: 0.2 },
};

const IDLE: CalibrationProgress = { step: 'prep', clickCount: 0, isPulsing: false, heardClicks: {}, results: {} };

const base = (mics: Mic[]) => ({
  settings: DEFAULT_SETTINGS,
  mics,
  levels: levelsFor(mics),
  folders: FOLDERS,
  devices: DEVICES,
  inputLevels: INPUT_LEVELS,
  calibration: IDLE,
  appVersion: '0.4.0',
});

const measuring = (): CalibrationProgress => ({
  step: 'measuring',
  clickCount: 4,
  isPulsing: true,
  heardClicks: {
    'usb-audio-1': [true, true, true, true],
    'usb-audio-2': [false, true, false, false],
  },
  results: {},
});

const results = (): CalibrationProgress => ({
  step: 'results',
  clickCount: 8,
  isPulsing: false,
  heardClicks: {
    'usb-audio-1': [true, true, true, true, true, true, true, true],
    'usb-audio-2': [false, true, false, false, true, false, false, true],
  },
  results: {
    'usb-audio-1': { device_id: 'usb-audio-1', median_ms: 42, clicks_heard: 8, spread_ms: 2.1, good: true, reason: null },
    'usb-audio-2': {
      device_id: 'usb-audio-2',
      median_ms: null,
      clicks_heard: 3,
      spread_ms: null,
      good: false,
      reason: "Didn't hear the clicks clearly. Move the mic closer to the speaker.",
    },
  },
});

const mics2 = micsFor(2);
const mics3 = micsFor(3);
const mics6 = micsFor(6);

function scenario(id: string, label: string, props: Omit<SettingsScenarioProps, 'scenarioId'>): Scenario<SettingsScenarioProps> {
  return { id, label, props: { ...props, scenarioId: id } };
}

/** Each section open, the mic page, the input chooser, Calibrate latency and the mic counts. */
export const SETTINGS_SCENARIOS: Scenario<SettingsScenarioProps>[] = [
  scenario('sec-mics', 'Mics section, 4 mics', { ...base(micsFor(4)), start: { section: 0 } }),
  scenario('sec-audio', 'Audio section', { ...base(mics2), start: { section: 1 } }),
  scenario('sec-gameplay', 'Gameplay section', { ...base(mics2), start: { section: 2 } }),
  scenario('sec-display', 'Display section', { ...base(mics2), start: { section: 3 } }),
  scenario('sec-library', 'Library section, 3 folders', { ...base(mics2), start: { section: 4 } }),
  scenario('sec-about', 'About section', { ...base(mics2), start: { section: 5 } }),
  scenario('mic-page', 'Mic page, Mic 1', { ...base(mics3), start: { section: 0, micNumber: 1 } }),
  scenario('chooser', 'Input chooser, 4 interfaces', { ...base(mics2), start: { section: 0 }, overlay: 'chooser' }),
  scenario('calibrate-start', 'Calibrate latency, start', { ...base(mics6), start: { section: 0 }, overlay: 'calibrate' }),
  scenario('calibrate-measuring', 'Calibrate latency, measuring', {
    ...base(mics6),
    calibration: measuring(),
    start: { section: 0 },
    overlay: 'calibrate',
  }),
  scenario('calibrate-result', 'Calibrate latency, result', {
    ...base(mics6),
    calibration: results(),
    start: { section: 0 },
    overlay: 'calibrate',
  }),
  scenario('mics-1', '1 mic', { ...base(micsFor(1)), start: { section: 0 } }),
  scenario('mics-8', '8 mics', { ...base(micsFor(8)), start: { section: 0 } }),
  scenario('no-audio-device', 'No audio device', {
    ...base([]),
    devices: [],
    inputLevels: {},
    start: { section: 0 },
    overlay: 'chooser',
  }),
];
