import React, { useEffect, useMemo, useState } from 'react';
import { SettingsView, type SettingsViewProps } from '../../../components/settings/SettingsView';
import { createSource, type Source } from '../../../lib/source';
import type { MicColor } from '../../../ipc/bindings';
import type { CalibrationProgress } from '../../../components/settings/calibrationModel';
import {
  addFolder,
  addMic,
  cancelCalibration,
  changeMicInput,
  findFreeInput,
  PICKED_FOLDER,
  patchSettings,
  removeFolder,
  removeMic,
  saveCalibration,
  setDeviceLatency,
  setMicColor,
  setMicGain,
  startCalibration,
  type SettingsState,
} from '../../mock/settings';
import { PLUGIN_MOCK, usePluginMock } from '../../mock/plugins';
import type { SettingsScenarioProps } from './scenarios';

/*
 * The Approved entry: the Settings View with mock callbacks. Each scenario keeps its own settings, mics,
 * folders and calibration in state, so a change shows at once. The logic is mock/settings.ts, shared with the
 * flow's Settings screen. Where the screen would stay on this screen the scenario is updated; everything else
 * is logged, so a press shows what the app would call.
 */

/** A toast the View asked for. */
export interface Note {
  id: number;
  message: string;
  type?: 'warning';
}
export type NotesView = (props: { notes: Note[] }) => React.ReactNode;

const log = (name: string, ...args: unknown[]) => console.log(`[settings workbench] ${name}`, ...args);

/** The scenario's mock state. Remounted per scenario, so each one starts from its own props.
 * `View` swaps the View the holder draws (the Encore idea draws the Encore Settings View with the same props). */
export function SettingsWorkbench({
  View = SettingsView,
  Notes,
  vocalSplitting,
  ...props
}: SettingsScenarioProps & {
  View?: typeof SettingsView;
  Notes?: NotesView;
  vocalSplitting?: SettingsViewProps['vocalSplitting'];
}) {
  const { scenarioId, ...data } = props;
  return <SettingsWorkbenchState key={scenarioId} {...data} View={View} Notes={Notes} vocalSplitting={vocalSplitting} />;
}

function SettingsWorkbenchState({
  View,
  Notes,
  vocalSplitting,
  settings: initialSettings,
  mics: initialMics,
  levels,
  folders: initialFolders,
  devices,
  inputLevels,
  calibration: initialCalibration,
  start,
  overlay,
  appVersion,
  pluginData,
}: Omit<SettingsScenarioProps, 'scenarioId'> & {
  View: typeof SettingsView;
  Notes?: NotesView;
  vocalSplitting?: SettingsViewProps['vocalSplitting'];
}) {
  const pluginProps = usePluginMock(pluginData ?? PLUGIN_MOCK);
  // What the app shows as toasts; only drawn when the idea brings its own toasts (Encore).
  const [notes, setNotes] = useState<Note[]>([]);
  const notify = (message: string, type?: 'warning') => {
    log('toast', type ?? 'info', message);
    const id = Date.now() + Math.random();
    setNotes((n) => [...n, { id, message, type }]);
    setTimeout(() => setNotes((n) => n.filter((x) => x.id !== id)), 4000);
  };
  const [state, setState] = useState<SettingsState>(() => ({
    settings: initialSettings,
    mics: initialMics,
    folders: initialFolders,
    calibration: initialCalibration,
  }));
  const { settings, mics, folders, calibration: calibrationState } = state;

  const micLevels = useMemo<Source<Record<number, number>>>(() => createSource(levels), []);
  const inputLevelsSource = useMemo(() => createSource(inputLevels), []);
  const calibration = useMemo<Source<CalibrationProgress>>(() => createSource(initialCalibration), []);

  useEffect(() => {
    micLevels.set(levels);
  }, [levels, micLevels]);

  useEffect(() => {
    calibration.set(calibrationState);
  }, [calibrationState, calibration]);

  return (
    <>
    <View
      settings={settings}
      mics={mics}
      micLevels={micLevels}
      folders={folders}
      scanning={false}
      scanCount={0}
      appVersion={appVersion}
      calibration={calibration}
      inputLevels={inputLevelsSource}
      start={start}
      overlay={overlay}
      singers={{
        volume: settings.voice_volume,
        onChange: (v) => {
          log('singers volume', v);
          setState((s) => patchSettings(s, { voice_volume: v }));
        },
      }}
      onBack={() => log('back to Library')}
      onNotify={notify}
      onChange={async (patch) => {
        log('settings change', patch);
        setState((s) => patchSettings(s, patch));
      }}
      onMicColor={(number, color: MicColor) => {
        log('mic color', number, color);
        setState((s) => setMicColor(s, number, color));
      }}
      onMicGain={(number, gain) => {
        log('mic gain', number, gain);
        setState((s) => setMicGain(s, number, gain));
      }}
      onMicLatency={(deviceId, ms, calibrated) => {
        log('latency', deviceId, ms, calibrated);
        setState((s) => setDeviceLatency(s, deviceId, ms, calibrated));
      }}
      onMicRemove={async (number) => {
        log('remove mic', number);
        setState((s) => removeMic(s, number));
      }}
      onListenMics={() => {
        log('listen to all mics');
        return () => log('stop listening to all mics');
      }}
      onLoadInputDevices={async () => {
        log('load input devices');
        return devices;
      }}
      onListenFreeInputs={(targets) => {
        log('listen to free inputs', targets);
        return () => log('stop listening to free inputs');
      }}
      onFindVoice={async () => {
        log('find by singing');
        const found = findFreeInput(mics, devices);
        if (found) await new Promise((r) => setTimeout(r, 1500));
        return found;
      }}
      onAddMic={async (deviceId, channel) => {
        log('add mic', deviceId, channel);
        const added = addMic(state, deviceId, channel, devices);
        setState(added.state);
        return added.number;
      }}
      onChangeInput={async (micNumber, deviceId, channel) => {
        log('change input', micNumber, deviceId, channel);
        setState((s) => changeMicInput(s, micNumber, deviceId, channel, devices));
      }}
      onCalibrateOpen={() => log('calibrate latency opened')}
      onCalibrateStart={(deviceIds) => {
        log('calibrate start', deviceIds);
        setState((s) => startCalibration(s, deviceIds));
      }}
      onCalibrateCancel={() => {
        log('calibrate cancel');
        setState((s) => cancelCalibration(s));
      }}
      onCalibrateSave={async () => {
        log('calibrate save');
        setState((s) => saveCalibration(s));
      }}
      onPickFolder={async () => {
        log('pick a folder');
        return PICKED_FOLDER;
      }}
      onAddFolder={async (path) => {
        log('add folder', path);
        setState((s) => addFolder(s, path));
        return true;
      }}
      onRemoveFolder={async (path) => {
        log('remove folder', path);
        const next = removeFolder(state, path);
        setState(next);
        return next.folders.length;
      }}
      onRescan={() => log('rescan library')}
      vocalSplitting={vocalSplitting}
      {...pluginProps}
    />
      {Notes ? <Notes notes={notes} /> : null}
    </>
  );
}
