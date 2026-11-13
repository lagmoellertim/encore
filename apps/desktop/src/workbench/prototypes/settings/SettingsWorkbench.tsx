import React, { useEffect, useMemo, useState } from 'react';
import { SettingsView } from '../../../components/settings/SettingsView';
import { createSource, type Source } from '../../../lib/source';
import type { FullSettings } from '../../../hooks/useSettings';
import type { LibraryFolderInfo, Mic, MicColor } from '../../../ipc/bindings';
import type { CalibrationProgress } from '../../../components/settings/calibrationModel';
import { CORE_MIC_COLORS } from '../../scenarios';
import type { SettingsScenarioProps } from './scenarios';

/*
 * The Approved entry: the Settings View with mock callbacks. Each scenario keeps its own settings, mics,
 * folders and calibration in state, so a change shows at once. Where the screen would stay on this screen
 * the scenario is updated; everything else is logged, so a press shows what the app would call.
 */

const log = (name: string, ...args: unknown[]) => console.log(`[settings workbench] ${name}`, ...args);

/** The scenario's mock state. Remounted per scenario, so each one starts from its own props. */
export function SettingsWorkbench(props: SettingsScenarioProps) {
  const { scenarioId, ...data } = props;
  return <SettingsWorkbenchState key={scenarioId} {...data} />;
}

function SettingsWorkbenchState({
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
}: Omit<SettingsScenarioProps, 'scenarioId'>) {
  const [settings, setSettings] = useState<FullSettings>(initialSettings);
  const [mics, setMics] = useState<Mic[]>(initialMics);
  const [folders, setFolders] = useState<LibraryFolderInfo[]>(initialFolders);

  const micLevels = useMemo<Source<Record<number, number>>>(() => createSource(levels), []);
  const inputLevelsSource = useMemo(() => createSource(inputLevels), []);
  const calibration = useMemo<Source<CalibrationProgress>>(() => createSource(initialCalibration), []);

  useEffect(() => {
    micLevels.set(levels);
  }, [levels, micLevels]);

  const deviceName = (deviceId: string) => devices.find((d) => d.id === deviceId)?.display_name ?? deviceId;

  return (
    <SettingsView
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
      onBack={() => log('back to Library')}
      onNotify={(message, type) => log('toast', type ?? 'info', message)}
      onChange={async (patch) => {
        log('settings change', patch);
        setSettings((s) => ({ ...s, ...(patch as Partial<FullSettings>) }));
      }}
      onMicColor={(number, color: MicColor) => {
        log('mic color', number, color);
        setMics((list) => list.map((m) => (m.number === number ? { ...m, color } : m)));
      }}
      onMicGain={(number, gain) => {
        log('mic gain', number, gain);
        setMics((list) => list.map((m) => (m.number === number ? { ...m, gain } : m)));
      }}
      onMicLatency={(deviceId, ms, calibrated) => {
        log('latency', deviceId, ms, calibrated);
        setMics((list) =>
          list.map((m) => (m.device_id === deviceId ? { ...m, latency_ms: ms, calibrated } : m))
        );
      }}
      onMicRemove={async (number) => {
        log('remove mic', number);
        setMics((list) => list.filter((m) => m.number !== number));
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
        const used = new Set(mics.map((m) => `${m.device_id}:${m.channel}`));
        for (const d of devices) {
          for (let c = 1; c <= Math.max(1, d.max_channels); c++) {
            if (!used.has(`${d.id}:${c}`)) {
              await new Promise((r) => setTimeout(r, 1500));
              return { device_id: d.id, channel: c };
            }
          }
        }
        return null;
      }}
      onAddMic={async (deviceId, channel) => {
        log('add mic', deviceId, channel);
        const number = mics.reduce((max, m) => Math.max(max, m.number), 0) + 1;
        const taken = new Set(mics.map((m) => m.color));
        const color = CORE_MIC_COLORS.find((c) => !taken.has(c)) ?? CORE_MIC_COLORS[0];
        setMics((list) => [
          ...list,
          {
            number,
            device_id: deviceId,
            device_name: deviceName(deviceId),
            channel,
            gain: 0.5,
            color,
            connected: true,
            status: 'connected',
            latency_ms: 45,
            calibrated: false,
          },
        ]);
        return number;
      }}
      onChangeInput={async (micNumber, deviceId, channel) => {
        log('change input', micNumber, deviceId, channel);
        setMics((list) =>
          list.map((m) =>
            m.number === micNumber
              ? { ...m, device_id: deviceId, device_name: deviceName(deviceId), channel }
              : m
          )
        );
      }}
      onCalibrateOpen={() => log('calibrate latency opened')}
      onCalibrateStart={(deviceIds) => {
        log('calibrate start', deviceIds);
        calibration.set({
          step: 'measuring',
          clickCount: 0,
          isPulsing: false,
          heardClicks: Object.fromEntries(deviceIds.map((id) => [id, []])),
          results: {},
        });
      }}
      onCalibrateCancel={() => {
        log('calibrate cancel');
        calibration.set({ ...calibration.get(), step: 'prep' });
      }}
      onCalibrateSave={async () => {
        const good = Object.values(calibration.get().results).filter((r) => r.good && r.median_ms != null);
        log('calibrate save', good);
        setMics((list) =>
          list.map((m) => {
            const res = good.find((r) => r.device_id === m.device_id);
            return res ? { ...m, latency_ms: res.median_ms ?? m.latency_ms, calibrated: true } : m;
          })
        );
      }}
      onPickFolder={async () => {
        log('pick a folder');
        return '/Users/you/Music/Karaoke Extra';
      }}
      onAddFolder={async (path) => {
        log('add folder', path);
        setFolders((list) => [...list, { path, song_count: 0, is_default: false }]);
        return true;
      }}
      onRemoveFolder={async (path) => {
        log('remove folder', path);
        const next = folders.filter((f) => f.path !== path);
        setFolders(next);
        return next.length;
      }}
      onRescan={() => log('rescan library')}
    />
  );
}
