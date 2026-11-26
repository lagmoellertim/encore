import { useEffect, useLayoutEffect, useState } from 'react';
import { SettingsView } from '../../../components/settings/SettingsView';
import { INITIAL_CALIBRATION, type CalibrationProgress } from '../../../components/settings/calibrationModel';
import { createSource } from '../../../lib/source';
import type { MicColor } from '../../../ipc/bindings';
import { useMockLevel } from '../../scenarios';
import {
  addFolder,
  addMic,
  cancelCalibration,
  changeMicInput,
  DEVICES,
  findFreeInput,
  INPUT_LEVELS,
  PICKED_FOLDER,
  patchSettings,
  removeFolder,
  removeMic,
  saveCalibration,
  setDeviceLatency,
  setMicColor,
  setMicGain,
  settingsStateOf,
  startCalibration,
  tickCalibration,
  withSettingsState,
  type SettingsState,
} from '../../mock/settings';
import { usePluginMock } from '../../mock/plugins';
import type { FlowNav, FlowScreen } from '../types';
import type { World } from '../world';

/*
 * Settings in the flow (bd-p2.31.7): the real SettingsView over the world. Its logic is mock/settings.ts, shared with the
 * workbench's Settings prototype. Changes are kept in the world, so the other screens of the flow show them: a mic's colour
 * on Get Ready and Sing, Reduce motion, the Lanes setting and the confirm button. Back returns to the main menu.
 */

/** How often a scripted calibration plays its next click, in real milliseconds. */
const CLICK_MS = 400;
/** How long Find by singing takes in the mock, as in the prototype. */
const FIND_VOICE_MS = 1500;

function FlowSettings({ world, nav }: { world: World; nav: FlowNav }) {
  // Meters: scripted and still, as on Get Ready, so the frames stay the same on every shot.
  const levelsNow = useMockLevel(world.mics, true);
  const [micLevels] = useState(() => createSource<Record<number, number>>(levelsNow));
  const [inputLevels] = useState(() => createSource(INPUT_LEVELS));
  const [calibration] = useState(() => createSource<CalibrationProgress>(world.settings.calibration));
  useLayoutEffect(() => {
    micLevels.set(levelsNow);
  }, [levelsNow, micLevels]);
  useLayoutEffect(() => {
    calibration.set(world.settings.calibration);
  }, [world.settings.calibration, calibration]);

  // A scripted measurement plays its clicks while it runs, then gives its results.
  const measuring = world.settings.calibration.step === 'measuring';
  useEffect(() => {
    if (!measuring) return;
    const id = setInterval(() => {
      nav.updateWorld((w) => withSettingsState(w, tickCalibration(settingsStateOf(w))));
    }, CLICK_MS);
    return () => clearInterval(id);
  }, [measuring, nav]);

  // Each callback works on the state of the last render. The View calls them one at a time, from a click.
  const current: SettingsState = settingsStateOf(world);
  // Plugins aren't part of the world: the mock host keeps them for as long as Settings is open.
  const pluginProps = usePluginMock();
  const commit = (next: SettingsState) => nav.updateWorld((w) => withSettingsState(w, next));

  return (
    <SettingsView
      settings={world.settings.settings}
      mics={world.mics}
      micLevels={micLevels}
      folders={world.settings.folders}
      scanning={false}
      scanCount={0}
      appVersion="0.4.0"
      calibration={calibration}
      inputLevels={inputLevels}
      singers={{
        volume: world.settings.settings.voice_volume,
        onChange: (vol) => commit(patchSettings(current, { voice_volume: vol })),
      }}
      onBack={() => nav.go({ type: 'SWITCH_TAB', tab: 'main-menu' })}
      // The flow has no toast surface yet, so a notice is logged as the other flow screens log theirs.
      onNotify={(message) => console.info('[flow settings]', message)}
      onChange={async (patch) => commit(patchSettings(current, patch))}
      onMicColor={(number, color: MicColor) => commit(setMicColor(current, number, color))}
      onMicGain={(number, gain) => commit(setMicGain(current, number, gain))}
      onMicLatency={(deviceId, ms, calibrated) => commit(setDeviceLatency(current, deviceId, ms, calibrated))}
      onMicRemove={async (number) => commit(removeMic(current, number))}
      // The flow has no live inputs, so listening does nothing and stops at once.
      onListenMics={() => () => {}}
      onLoadInputDevices={async () => DEVICES}
      onListenFreeInputs={() => () => {}}
      onFindVoice={async () => {
        const found = findFreeInput(current.mics, DEVICES);
        if (found) await new Promise((r) => setTimeout(r, FIND_VOICE_MS));
        return found;
      }}
      onAddMic={async (deviceId, channel) => {
        const added = addMic(current, deviceId, channel, DEVICES);
        commit(added.state);
        return added.number;
      }}
      onChangeInput={async (micNumber, deviceId, channel) => commit(changeMicInput(current, micNumber, deviceId, channel, DEVICES))}
      onCalibrateOpen={() => commit({ ...current, calibration: INITIAL_CALIBRATION })}
      onCalibrateStart={(deviceIds) => commit(startCalibration(current, deviceIds))}
      onCalibrateCancel={() => commit(cancelCalibration(current))}
      onCalibrateSave={async () => commit(saveCalibration(current))}
      onPickFolder={async () => PICKED_FOLDER}
      onAddFolder={async (path) => {
        commit(addFolder(current, path));
        return true;
      }}
      onRemoveFolder={async (path) => {
        const next = removeFolder(current, path);
        commit(next);
        return next.folders.length;
      }}
      onRescan={() => console.info('[flow settings] rescan library')}
      {...pluginProps}
    />
  );
}

export const screen: FlowScreen = {
  route: 'settings',
  render: (world, nav, shell) => {
    if (shell.route.screen !== 'settings') return null;
    return <FlowSettings world={world} nav={nav} />;
  },
};
