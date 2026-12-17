import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { useShell } from '../../shell/ShellContext';
import { useSettings, type SettingsPatch } from '../../hooks/useSettings';
import { useUpdateStatus } from '../../hooks/useUpdateStatus';
import type { AboutInfo, Credits } from '../../ipc/bindings';
import { gameSound } from '../../audio/gameAudio';
import { createSource, type Source } from '../../lib/source';
import type { LibraryFolderInfo, MicColor, PluginInfo } from '../../ipc/bindings';
import {
  aboutCredits,
  aboutInfo,
  aboutLicences,
  micsListen,
  micsRelease,
  micSetColor,
  micSetGain,
  micRemove,
  deviceSetLatency,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  scanLibrary,
  listenLibraryScanProgress,
  pluginsList,
  pluginsRescan,
  pluginsInspectZip,
  pluginsInstall,
  pluginsSetEnabled,
  pluginsOptionsGet,
  pluginsOptionsSet,
  pluginsRemove,
  pluginsOpenFolder,
  listenPluginsChanged,
} from '../../services/api';
import { FilePickerScreen } from '../file-picker/FilePickerScreen';
import { parentOf } from '../file-picker/filePickerModel';
import { SettingsView } from './SettingsView';
import { useLatencyCalibration } from './useLatencyCalibration';
import { useInputChooserData } from './useInputChooserData';
import { useVocalSplitting } from './useVocalSplitting';
import type { SettingsStart } from './useSettingsFocus';

/*
 * Settings, the container: loads the data, listens to the app's events, saves settings, plays their
 * sounds, runs the mic and folder commands and renders SettingsView. It does not draw anything itself.
 */

type PickerCaller = 'library' | 'plugin';

export function SettingsScreen({ start }: { start?: SettingsStart } = {}) {
  const { configuredMics, micLevels, openTab, addToast } = useShell();
  const { settings, updateSettings } = useSettings();

  // Mic levels arrive many times a second: the View reads them from a source
  const micLevelsSource = useMemo<Source<Record<number, number>>>(() => createSource(micLevels), []);
  useEffect(() => {
    micLevelsSource.set(micLevels);
  }, [micLevels, micLevelsSource]);

  const [libraryFolders, setLibraryFolders] = useState<LibraryFolderInfo[]>([]);
  const [scanning, setScanning] = useState(false);
  const [scanCount, setScanCount] = useState(0);
  const [appVersion, setAppVersion] = useState('0.1.0');
  const lastProgressRefreshRef = useRef<number>(0);

  const calibration = useLatencyCalibration(configuredMics, addToast);
  const updates = useUpdateStatus(
    useCallback((message: string, type: 'info' | 'error') => addToast(message, { type }), [addToast])
  );
  const chooser = useInputChooserData();

  // About's What's new and Credits: small, read once. The licences are read when Licences opens.
  const [about, setAbout] = useState<{ info: AboutInfo; credits: Credits } | undefined>(undefined);
  useEffect(() => {
    let live = true;
    Promise.all([aboutInfo(), aboutCredits()])
      .then(([info, credits]) => live && setAbout({ info, credits }))
      .catch((e) => console.warn("Failed to read About's notes and credits:", e));
    return () => {
      live = false;
    };
  }, []);

  const loadFolders = useCallback(async () => {
    try {
      const list = await getLibraryFolders();
      setLibraryFolders(list);
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  }, []);

  useEffect(() => {
    void loadFolders();
  }, [loadFolders]);

  useEffect(() => {
    if (isTauri()) {
      getVersion()
        .then((v) => setAppVersion(v))
        .catch(() => {});
    }
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listenLibraryScanProgress((event) => {
      setScanCount(event.found);
      const now = Date.now();
      if (now - lastProgressRefreshRef.current >= 1000) {
        lastProgressRefreshRef.current = now;
        void loadFolders();
      }
      if (event.done) {
        setScanning(false);
        void loadFolders();
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [loadFolders]);

  useEffect(() => {
    window.__setLibraryFolders = (folders: LibraryFolderInfo[]) => {
      setLibraryFolders(folders);
    };
    window.__setScanning = (isScanning: boolean, count: number = 0) => {
      setScanning(isScanning);
      setScanCount(count);
    };
    window.__setPlugins = (p: PluginInfo[]) => {
      setPlugins(p);
    };
  }, []);

  const onChange = useCallback(
    (patch: Partial<SettingsPatch>) => {
      return (async () => {
        try {
          await updateSettings(patch);
          // Moving the UI sounds slider plays the focus sound at the new volume, so only once
          // the engine has it: played earlier, it sounded at the old volume.
          if ('ui_sfx_volume' in patch) gameSound.playNavigate();
        } catch {
          addToast("Couldn't save that setting.", { type: 'error' });
        }
      })();
    },
    [updateSettings, addToast]
  );

  const listenAllMics = useCallback(() => {
    // Mics open only while the Mics section is on screen
    let leaseId: string | null = null;
    micsListen({ mics: 'all', mode: 'level' })
      .then((id) => {
        leaseId = id;
      })
      .catch(console.warn);
    return () => {
      if (leaseId) {
        micsRelease(leaseId).catch(console.warn);
      }
    };
  }, []);

  const onNotify = useCallback(
    (message: string, type?: 'warning') => {
      if (type) addToast(message, { type });
      else addToast(message);
    },
    [addToast]
  );

  // The file picker sheet (doc-39): open while picker is set; the caller's promise resolves from its onPick or onCancel.
  const [picker, setPicker] = useState<{ caller: PickerCaller; resolve: (path: string | null) => void } | null>(null);
  const openPicker = useCallback(
    (caller: PickerCaller) => new Promise<string | null>((resolve) => setPicker({ caller, resolve })),
    []
  );
  const closePicker = (path: string | null) => {
    if (!picker) return;
    if (path) {
      // Next time it starts in the folder this pick was in.
      const sep = path.includes('\\') && !path.startsWith('/') ? '\\' : '/';
      const dir = parentOf(path, sep) ?? path;
      void updateSettings({ picker_last: { [picker.caller]: dir } }).catch(console.warn);
    }
    picker.resolve(path);
    setPicker(null);
  };

  const onPickFolder = useCallback(() => openPicker('library'), [openPicker]);

  const onAddFolder = useCallback(
    async (path: string) => {
      try {
        await addLibraryFolder(path);
        await loadFolders();
        return true;
      } catch (err: unknown) {
        const msg = err instanceof Error ? err.message : String(err);
        if (msg.includes('already in your library') || msg.includes('is_duplicate')) {
          addToast('That folder is already in your library.');
        } else {
          addToast("Couldn't add that folder.", { type: 'error' });
        }
        return false;
      }
    },
    [loadFolders, addToast]
  );

  const onRemoveFolder = useCallback(
    async (path: string) => {
      try {
        await removeLibraryFolder(path);
        const updated = await getLibraryFolders();
        setLibraryFolders(updated);
        return updated.length;
      } catch (err) {
        console.error('Failed to remove folder:', err);
        addToast("Couldn't remove that folder.", { type: 'error' });
        return null;
      }
    },
    [addToast]
  );

  // Plugins: the list, kept current by plugins_changed (commands and process state changes)
  const [plugins, setPlugins] = useState<PluginInfo[]>([]);
  useEffect(() => {
    pluginsList().then(setPlugins).catch(console.warn);
    let unlisten: (() => void) | null = null;
    let gone = false;
    listenPluginsChanged((event) => setPlugins(event.plugins))
      .then((fn) => {
        if (gone) fn();
        else unlisten = fn;
      })
      .catch(console.warn);
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  const onPickPluginZip = useCallback(async () => {
    const path = await openPicker('plugin');
    if (!path) return null;
    try {
      return { path, zip: await pluginsInspectZip(path) };
    } catch (e) {
      return { error: errorText(e) || "This zip isn't a plugin" };
    }
  }, [openPicker]);

  const onInstallPlugin = useCallback(async (path: string) => {
    const info = await pluginsInstall(path);
    setPlugins(await pluginsList());
    return info;
  }, []);

  const onSetPluginEnabled = useCallback(async (id: string, on: boolean) => {
    await pluginsSetEnabled(id, on);
    setPlugins(await pluginsList());
  }, []);

  const onRemovePlugin = useCallback(async (id: string) => {
    await pluginsRemove(id);
    setPlugins(await pluginsList());
  }, []);

  const onRescanPlugins = useCallback(() => {
    pluginsRescan().then(setPlugins).catch(console.warn);
  }, []);

  const onRescan = useCallback(async () => {
    if (scanning) return;
    setScanning(true);
    setScanCount(0);
    try {
      await scanLibrary();
      await loadFolders();
    } catch (e) {
      console.warn('Rescan failed:', e);
    } finally {
      setScanning(false);
    }
  }, [scanning, loadFolders]);

  const vocalSplitting = useVocalSplitting({
    settings,
    onChange,
    onNotify,
  });

  return (
    <>
      <SettingsView
        settings={settings}
        vocalSplitting={vocalSplitting}
        mics={configuredMics}
        micLevels={micLevelsSource}
        folders={libraryFolders}
        scanning={scanning}
        scanCount={scanCount}
        appVersion={appVersion}
        updateStatus={updates.status}
        onUpdateAction={updates.run}
        about={about}
        onLoadLicences={aboutLicences}
        start={start}
        calibration={calibration.progress}
        inputLevels={chooser.levels}
        singers={{
          volume: settings.voice_volume,
          onChange: (vol) => {
            void onChange({ voice_volume: vol });
          },
        }}
        onBack={() => openTab('main-menu')}
        onNotify={onNotify}
        onChange={onChange}
        onMicColor={(number, color: MicColor) => {
          micSetColor(number, color).catch(console.warn);
        }}
        onMicGain={(number, gain) => {
          micSetGain(number, gain).catch(console.warn);
        }}
        onMicLatency={(deviceId, ms, calibrated) => {
          deviceSetLatency(deviceId, ms, calibrated).catch(console.warn);
        }}
        onMicRemove={async (number) => {
          try {
            await micRemove(number);
          } catch (e) {
            console.warn('Failed to remove mic:', e);
          }
        }}
        onListenMics={listenAllMics}
        onLoadInputDevices={chooser.loadDevices}
        onWatchInputDevices={chooser.watchDevices}
        onListenFreeInputs={chooser.listenFreeInputs}
        onFindVoice={chooser.findVoice}
        onAddMic={chooser.addMic}
        onChangeInput={chooser.changeInput}
        onCalibrateOpen={calibration.onOpen}
        onCalibrateStart={calibration.onStart}
        onCalibrateCancel={calibration.onCancel}
        onCalibrateSave={calibration.onSave}
        onPickFolder={onPickFolder}
        onAddFolder={onAddFolder}
        onRemoveFolder={onRemoveFolder}
        onRescan={() => {
          void onRescan();
        }}
        plugins={plugins}
        onPickPluginZip={onPickPluginZip}
        onInstallPlugin={onInstallPlugin}
        onSetPluginEnabled={onSetPluginEnabled}
        onLoadPluginOptions={pluginsOptionsGet}
        onSetPluginOptions={pluginsOptionsSet}
        onRemovePlugin={onRemovePlugin}
        onRescanPlugins={onRescanPlugins}
        onOpenPluginsFolder={() => {
          pluginsOpenFolder().catch(console.warn);
        }}
      />
      {picker?.caller === 'library' && (
        <FilePickerScreen
          title="Add a song folder"
          lead="Choose the folder your songs are in. Encore finds the songs in it and in the folders inside it."
          pick="folder"
          startIn="music"
          last={settings.picker_last.library}
          onPick={closePicker}
          onCancel={() => closePicker(null)}
        />
      )}
      {picker?.caller === 'plugin' && (
        <FilePickerScreen
          title="Install a plugin"
          lead="Choose the plugin's .zip file."
          pick="file"
          extensions={['zip']}
          chooseLabel="Install"
          emptyText="No plugin files in here. Plugins come as .zip files."
          startIn="downloads"
          last={settings.picker_last.plugin}
          onPick={closePicker}
          onCancel={() => closePicker(null)}
        />
      )}
    </>
  );
}
