import { useState, useCallback, useMemo, useEffect } from 'react';
import { useAction } from '../../input';
import { stepMicColor, useInputDevice, type Hint, type IconName } from '../../design-system/encore';
import type { FullSettings, SettingsPatch } from '../viewTypes';
import type { LibraryFolderInfo, Mic, MicColor } from '../viewTypes';
import { formatFolderPath } from './sections/LibrarySection';
import type { SectionController } from './usePluginsSection';

export interface SectionDef {
  id: string;
  label: string;
  icon: IconName;
  help: string;
}

export const SECTIONS: SectionDef[] = [
  {
    id: 'mics',
    label: 'Mics',
    icon: 'mic',
    help: 'Your mics: add them, set their color and level, and calibrate their latency.',
  },
  {
    id: 'audio',
    label: 'Audio',
    icon: 'speaker',
    help: 'How loud the music, the guide vocal and the menu sounds are.',
  },
  {
    id: 'gameplay',
    label: 'Gameplay',
    icon: 'star',
    help: 'Lanes and the messages you see while singing.',
  },
  {
    id: 'display',
    label: 'Display',
    icon: 'display',
    help: 'Music videos, the window and motion.',
  },
  {
    id: 'library',
    label: 'Library',
    icon: 'folder',
    help: "The folders your songs come from. The app's default folder is ~/Music/AuraKaraoke.",
  },
  {
    id: 'plugins',
    label: 'Plugins',
    icon: 'plug',
    help: 'Programs that add to the app. Install them from a zip, then turn them on.',
  },
  {
    id: 'about',
    label: 'About',
    icon: 'info',
    help: "The app's version.",
  },
];

/** Plugins and About (doc-32 puts Plugins between Library and About). */
export const PLUGINS_SECTION = 5;
export const ABOUT_SECTION = 6;

export type FocusZone = 'nav' | 'rows';

export interface RowInfo {
  label: string;
  help: string;
  kind: 'slider' | 'picker' | 'segmented' | 'toggle' | 'action' | 'open' | 'folder' | 'chips';
}

// Session-level memory so navigating away and returning preserves focus
let sessionSelectedSection = 0;
let sessionZone: FocusZone = 'rows';
const sessionRowMemory: Record<number, number> = {
  0: 0,
  1: 0,
  2: 0,
  3: 0,
  4: 0,
  5: 0,
  6: 0,
};

/** Where the screen starts. Without it, the app resumes where the session left off. */
export interface SettingsStart {
  section: number;
  micNumber?: number | null;
  /** Opens this plugin's page (Plugins section). */
  pluginId?: string | null;
}

export interface UseSettingsFocusOptions {
  start?: SettingsStart;
  settings: FullSettings;
  /** Saves a settings change. The container plays the sounds that go with it. */
  onSave: (patch: Partial<SettingsPatch>) => Promise<void>;
  onBack: () => void;
  onNotify: (message: string, type?: 'warning') => void;
  onMicColor: (number: number, color: MicColor) => void;
  onMicGain: (number: number, gain: number) => void;
  onMicLatency: (deviceId: string, ms: number, calibrated: boolean) => void;
  isMouseMode: boolean;
  configuredMics: Mic[];
  libraryFolders: LibraryFolderInfo[];
  scanning: boolean;
  scanCount: number;
  onOpenAddMic: () => void;
  onOpenCalibrate: () => void;
  onOpenChooserForMic: () => void;
  onConfirmRemoveMic: () => void;
  onOpenAddFolder: () => void;
  onRescan: () => void;
  onPromptRemoveFolder: (folder: LibraryFolderInfo) => void;
  /** The Plugins section keeps its own rows, page and keys (usePluginsSection). */
  plugins?: SectionController;
}

export function useSettingsFocus({
  start,
  settings,
  onSave,
  onBack,
  onNotify,
  onMicColor,
  onMicGain,
  onMicLatency,
  isMouseMode,
  configuredMics,
  libraryFolders,
  scanning,
  scanCount,
  onOpenAddMic,
  onOpenCalibrate,
  onOpenChooserForMic,
  onConfirmRemoveMic,
  onOpenAddFolder,
  onRescan,
  onPromptRemoveFolder,
  plugins,
}: UseSettingsFocusOptions) {
  const { device } = useInputDevice();

  const [selectedSection, setSelectedSectionState] = useState<number>(() => start?.section ?? sessionSelectedSection);
  const [zone, setZoneState] = useState<FocusZone>(() => (start ? 'rows' : sessionZone));
  const [rowMemory, setRowMemory] = useState<Record<number, number>>(() =>
    start ? { ...sessionRowMemory, [start.section]: 0 } : { ...sessionRowMemory }
  );
  const [activeMicNumber, setActiveMicNumber] = useState<number | null>(() => start?.micNumber ?? null);

  // If active mic is removed, return to mic list
  useEffect(() => {
    if (activeMicNumber !== null && !configuredMics.some((m) => m.number === activeMicNumber)) {
      setActiveMicNumber(null);
    }
  }, [configuredMics, activeMicNumber]);

  const setSelectedSection = useCallback((sec: number | ((prev: number) => number)) => {
    setSelectedSectionState((prev) => {
      const next = typeof sec === 'function' ? sec(prev) : sec;
      sessionSelectedSection = next;
      return next;
    });
    // Outside the updater: a deferred updater would clear a mic set in the same batch (the mic page)
    setActiveMicNumber(null);
  }, []);

  const setZone = useCallback((z: FocusZone | ((prev: FocusZone) => FocusZone)) => {
    setZoneState((prev) => {
      const next = typeof z === 'function' ? z(prev) : z;
      sessionZone = next;
      return next;
    });
  }, []);

  const setRowForSection = useCallback((sec: number, r: number) => {
    sessionRowMemory[sec] = r;
    setRowMemory((prev) => ({ ...prev, [sec]: r }));
  }, []);

  // If in library section and no folders exist, focus should be on Add folder (0)
  useEffect(() => {
    if (libraryFolders.length === 0 && rowMemory[4] !== 0) {
      setRowForSection(4, 0);
    }
  }, [libraryFolders.length, rowMemory, setRowForSection]);

  // Define rows per section dynamically
  const sectionRows = useMemo<Record<number, RowInfo[]>>(() => {
    let micRows: RowInfo[] = [];
    if (activeMicNumber !== null) {
      const m = configuredMics.find((x) => x.number === activeMicNumber);
      const dName = m?.device_name || 'Interface';
      micRows = [
        {
          label: 'Input',
          help: 'The interface and input this mic is plugged into.',
          kind: 'open',
        },
        {
          label: 'Color',
          help: 'Pick the color of the ring on this mic.',
          kind: 'picker',
        },
        {
          label: 'Input level',
          help: 'Raise it if this mic barely moves the meter when you sing.',
          kind: 'slider',
        },
        {
          label: 'Latency',
          help: `Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on ${dName}.`,
          kind: 'picker',
        },
        {
          label: 'Remove mic',
          help: 'The input becomes free again.',
          kind: 'action',
        },
      ];
    } else if (configuredMics.length === 0) {
      micRows = [
        {
          label: 'Add a mic',
          help: 'Choose a free input, or sing into the mic to find it.',
          kind: 'open',
        },
        {
          label: 'Calibrate latency',
          help: 'Measure how late every mic hears the music, so your singing lines up. Takes about 10 seconds.',
          kind: 'action',
        },
      ];
    } else {
      micRows = configuredMics.map((m) => ({
        label: `Mic ${m.number}`,
        help: `${m.device_name}, input ${m.channel}. Open it to change its color, level or latency.${
          m.status === 'needs_identifying' ? ' It needs identifying: open it and choose its input.' : ''
        }`,
        kind: 'open',
      }));
      micRows.push({
        label: 'Add a mic',
        help: 'Choose a free input, or sing into the mic to find it.',
        kind: 'open',
      });
      micRows.push({
        label: 'Calibrate latency',
        help: 'Measure how late every mic hears the music, so your singing lines up. Takes about 10 seconds.',
        kind: 'action',
      });
    }

    return {
      0: micRows,
      1: [
        {
          label: 'Music volume',
          help: 'How loud the song plays. The guide vocal is set in the pause menu.',
          kind: 'slider',
        },
        {
          label: 'UI sounds',
          help: 'Sounds when you move around and choose.',
          kind: 'slider',
        },
      ],
      2: [
        {
          label: 'Lanes',
          help: 'One lane per part of the song, or one per mic.',
          kind: 'picker',
        },
        {
          label: 'Line rating messages',
          help: 'Good, Great! and Perfect! after each line.',
          kind: 'toggle',
        },
      ],
      3: [
        {
          label: 'Music videos',
          help: "Play a song's video behind the lyrics when it has one.",
          kind: 'toggle',
        },
        {
          label: 'Window mode',
          help: 'Fullscreen covers the whole display, without borders.',
          kind: 'picker',
        },
        {
          label: 'Reduce motion',
          help: 'Fewer animations and no zooming focus.',
          kind: 'toggle',
        },
      ],
      4: (() => {
        const rows: RowInfo[] = [];
        if (libraryFolders.length === 0) {
          rows.push({
            label: 'Add folder',
            help: 'Pick a folder with UltraStar songs. Its subfolders are included.',
            kind: 'action',
          });
          rows.push({
            label: 'Rescan library',
            help: 'Look for songs added, changed or removed in your folders.',
            kind: 'action',
          });
        } else {
          libraryFolders.forEach((f) => {
            const disp = formatFolderPath(f.path).displayPath;
            rows.push({
              label: disp,
              help: `${f.song_count.toLocaleString('en')} songs. ${
                device === 'key' || device === 'mouse'
                  ? 'Press F to remove the folder.'
                  : 'Press X to remove the folder.'
              }`,
              kind: 'folder',
            });
          });
          rows.push({
            label: 'Add folder',
            help: 'Pick a folder with UltraStar songs. Its subfolders are included.',
            kind: 'action',
          });
          rows.push({
            label: 'Rescan library',
            help: 'Look for songs added, changed or removed in your folders.',
            kind: 'action',
          });
        }
        return rows;
      })(),
      [PLUGINS_SECTION]: plugins?.rows ?? [],
      [ABOUT_SECTION]: [], // About has no focusable rows
    };
  }, [configuredMics, activeMicNumber, libraryFolders, device, plugins?.rows]);

  const currentRows = sectionRows[selectedSection] || [];
  const onPlugins = selectedSection === PLUGINS_SECTION && !!plugins;
  const currentRowIndex = onPlugins
    ? plugins!.row
    : Math.min(rowMemory[selectedSection] ?? 0, Math.max(0, currentRows.length - 1));

  const changeValueInPlace = useCallback(
    (delta: number) => {
      const row = currentRows[currentRowIndex];
      if (!row) return;

      if (selectedSection === 0 && activeMicNumber !== null) {
        const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
        if (!currentMic) return;

        if (currentRowIndex === 1) {
          // Color
          const taken = configuredMics
            .filter((m) => m.number !== currentMic.number)
            .map((m) => m.color);
          const nextCol = stepMicColor(currentMic.color, delta, taken);
          if (nextCol !== currentMic.color) {
            onMicColor(currentMic.number, nextCol);
          }
        } else if (currentRowIndex === 2) {
          // Input level
          const currentGain = Math.round(currentMic.gain * 100);
          const nextGain = Math.max(10, Math.min(200, currentGain + delta * 10));
          if (nextGain !== currentGain) {
            onMicGain(currentMic.number, nextGain / 100);
          }
        } else if (currentRowIndex === 3) {
          // Latency
          const currentMs = currentMic.latency_ms;
          const nextMs = Math.max(0, Math.min(300, currentMs + delta * 5));
          if (nextMs !== currentMs) {
            onMicLatency(currentMic.device_id, nextMs, currentMic.calibrated);
          }
        }
      } else if (selectedSection === 1) {
        // Audio
        if (currentRowIndex === 0) {
          // Music volume
          const current = Math.round(settings.music_volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) onSave({ music_volume: next / 100 });
        } else if (currentRowIndex === 1) {
          // UI sounds
          const current = Math.round(settings.ui_sfx_volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) {
            onSave({ ui_sfx_volume: next / 100 });
          }
        }
      } else if (selectedSection === 2) {
        // Gameplay
        if (currentRowIndex === 0) {
          // Lanes
          const curIdx = settings.lane_mode === 'mic' ? 1 : 0;
          const nextIdx = (curIdx + delta + 2) % 2;
          onSave({ lane_mode: nextIdx === 1 ? 'mic' : 'part' });
        }
      } else if (selectedSection === 3) {
        // Display
        if (currentRowIndex === 1) {
          // Window mode: Left is Windowed, Right is Fullscreen, no wrap. Each change resizes the
          // window, so a held or repeated press must never flip it back and forth.
          const curIdx = settings.window_mode === 'fullscreen' ? 1 : 0;
          const nextIdx = Math.max(0, Math.min(1, curIdx + delta));
          if (nextIdx !== curIdx) onSave({ window_mode: nextIdx === 1 ? 'fullscreen' : 'windowed' });
        }
      }
    },
    [selectedSection, currentRowIndex, currentRows, settings, onSave, activeMicNumber, configuredMics, onMicColor, onMicGain, onMicLatency]
  );

  const confirmRow = useCallback(() => {
    const row = currentRows[currentRowIndex];
    if (!row) return;

    if (selectedSection === 0) {
      if (activeMicNumber === null) {
        if (configuredMics.length === 0) {
          if (currentRowIndex === 0) {
            onOpenAddMic();
          } else if (currentRowIndex === 1) {
            onOpenCalibrate();
          }
        } else {
          if (currentRowIndex < configuredMics.length) {
            // Open mic page
            setActiveMicNumber(configuredMics[currentRowIndex].number);
            setRowForSection(0, 0);
          } else if (currentRowIndex === configuredMics.length) {
            // Add a mic
            onOpenAddMic();
          } else if (currentRowIndex === configuredMics.length + 1) {
            // Calibrate latency
            const hasConnected = configuredMics.some((m) => m.status !== 'missing');
            if (!hasConnected) {
              onNotify('Add a mic first.', 'warning');
            } else {
              onOpenCalibrate();
            }
          }
        }
      } else {
        // On Mic page
        if (currentRowIndex === 0) {
          onOpenChooserForMic();
        } else if (currentRowIndex === 1) {
          changeValueInPlace(1);
        } else if (currentRowIndex === 2) {
          changeValueInPlace(1);
        } else if (currentRowIndex === 3) {
          changeValueInPlace(1);
        } else if (currentRowIndex === 4) {
          onConfirmRemoveMic();
        }
      }
    } else if (selectedSection === 4) {
      if (libraryFolders.length === 0) {
        if (currentRowIndex === 0) {
          onOpenAddFolder();
        } else if (currentRowIndex === 1) {
          if (!scanning) onRescan();
        }
      } else {
        if (currentRowIndex === libraryFolders.length) {
          onOpenAddFolder();
        } else if (currentRowIndex === libraryFolders.length + 1) {
          if (!scanning) onRescan();
        }
      }
    } else if (row.kind === 'toggle') {
      if (selectedSection === 2 && currentRowIndex === 2) {
        onSave({ line_ratings: !settings.line_ratings });
      } else if (selectedSection === 3 && currentRowIndex === 0) {
        onSave({ video_default: !settings.video_default });
      } else if (selectedSection === 3 && currentRowIndex === 2) {
        onSave({ reduce_motion: !settings.reduce_motion });
      }
    } else if (row.kind === 'picker' || row.kind === 'segmented') {
      changeValueInPlace(1);
    }
  }, [
    selectedSection,
    activeMicNumber,
    configuredMics,
    libraryFolders,
    scanning,
    currentRowIndex,
    currentRows,
    settings,
    onSave,
    changeValueInPlace,
    onOpenAddMic,
    onOpenCalibrate,
    onOpenChooserForMic,
    onConfirmRemoveMic,
    onOpenAddFolder,
    onRescan,
    setRowForSection,
    onNotify,
    onMicColor,
    onMicGain,
    onMicLatency,
  ]);

  // Actions
  useAction(
    'move',
    (dir) => {
      if (dir === 'up') {
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.max(0, prev - 1));
        } else if (zone === 'rows') {
          if (onPlugins) plugins!.setRow(Math.max(0, currentRowIndex - 1));
          else setRowForSection(selectedSection, Math.max(0, currentRowIndex - 1));
        }
      } else if (dir === 'down') {
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.min(SECTIONS.length - 1, prev + 1));
        } else if (zone === 'rows') {
          if (onPlugins) plugins!.setRow(Math.min(currentRows.length - 1, currentRowIndex + 1));
          else setRowForSection(selectedSection, Math.min(currentRows.length - 1, currentRowIndex + 1));
        }
      } else if (dir === 'right') {
        if (zone === 'nav') {
          if (currentRows.length > 0) {
            setZone('rows');
          }
        } else if (zone === 'rows') {
          if (onPlugins) plugins!.move('right');
          else changeValueInPlace(1);
        }
      } else if (dir === 'left') {
        if (zone === 'rows' && onPlugins) {
          if (plugins!.move('left') === 'nav') setZone('nav');
        } else if (zone === 'rows') {
          const row = currentRows[currentRowIndex];
          if (row && (row.kind === 'slider' || row.kind === 'picker' || row.kind === 'segmented')) {
            changeValueInPlace(-1);
          } else {
            // Row has no left action (toggle, action, open) -> moves to sections
            if (activeMicNumber !== null) {
              setActiveMicNumber(null);
            }
            setZone('nav');
          }
        }
      }
    },
    { scope: 'settings' }
  );

  useAction(
    'confirm',
    () => {
      if (zone === 'nav') {
        if (currentRows.length > 0) {
          setZone('rows');
        }
      } else if (zone === 'rows') {
        if (onPlugins) plugins!.confirm();
        else confirmRow();
      }
    },
    { scope: 'settings' }
  );

  useAction(
    'back',
    () => {
      if (zone === 'rows' && onPlugins) {
        if (!plugins!.back()) setZone('nav');
      } else if (selectedSection === 0 && activeMicNumber !== null) {
        const micNum = activeMicNumber;
        setActiveMicNumber(null);
        const idx = configuredMics.findIndex((m) => m.number === micNum);
        setRowForSection(0, idx >= 0 ? idx : 0);
      } else if (zone === 'rows') {
        setZone('nav');
      } else if (zone === 'nav') {
        onBack();
      }
    },
    { scope: 'settings' }
  );

  useAction(
    'secondary',
    () => {
      if (selectedSection === 4 && zone === 'rows') {
        if (currentRowIndex < libraryFolders.length) {
          onPromptRemoveFolder(libraryFolders[currentRowIndex]);
        }
      }
    },
    { scope: 'settings' }
  );

  // LT / RT and PgUp / PgDn switch sections from anywhere
  const switchSection = useCallback(
    (delta: number) => {
      const nextSec = Math.max(0, Math.min(SECTIONS.length - 1, selectedSection + delta));
      if (nextSec === selectedSection) return;
      setSelectedSection(nextSec);
      const nextRows = sectionRows[nextSec] || [];
      if (nextRows.length > 0) {
        setZone('rows');
      } else {
        setZone('nav');
      }
    },
    [selectedSection, sectionRows, setSelectedSection, setZone]
  );

  useAction('jumpPrev', () => switchSection(-1), { scope: 'settings' });
  useAction('jumpNext', () => switchSection(1), { scope: 'settings' });

  // Hint bar configuration
  const hints = useMemo<Hint[]>(() => {
    const list: Hint[] = [];
    if (zone === 'rows' && onPlugins) {
      list.push(...plugins!.hints);
      list.push({ actions: ['jumpPrev', 'jumpNext'], label: 'Section' });
      list.push({ action: 'back', label: plugins!.backLabel });
      return list;
    }
    if (zone === 'nav') {
      list.push({ action: 'confirm', label: 'Open' });
    } else {
      const row = currentRows[currentRowIndex];
      if (row) {
        if (row.kind === 'slider' || row.kind === 'picker' || row.kind === 'segmented') {
          list.push({ action: 'move', label: 'Change' });
        } else if (row.kind === 'toggle') {
          let isOn = false;
          if (selectedSection === 2 && currentRowIndex === 2) isOn = settings.line_ratings;
          else if (selectedSection === 3 && currentRowIndex === 0) isOn = settings.video_default;
          else if (selectedSection === 3 && currentRowIndex === 2) isOn = settings.reduce_motion;
          list.push({ action: 'confirm', label: isOn ? 'Turn off' : 'Turn on' });
        } else if (row.kind === 'action') {
          list.push({ action: 'confirm', label: row.label });
        } else if (row.kind === 'open') {
          list.push({ action: 'confirm', label: 'Open' });
        } else if (row.kind === 'folder') {
          list.push({ action: 'secondary', label: 'Remove' });
        }
      }
    }

    list.push({ actions: ['jumpPrev', 'jumpNext'], label: 'Section' });
    list.push({
      action: 'back',
      label: zone === 'nav' ? 'Library' : activeMicNumber !== null ? 'Mics' : 'Back',
    });
    return list;
  }, [zone, selectedSection, currentRowIndex, currentRows, settings, activeMicNumber, onPlugins, plugins]);

  const activeRow = currentRows[currentRowIndex];
  const helpTitle = zone === 'nav' || !activeRow ? SECTIONS[selectedSection].label : activeRow.label;
  const helpText = zone === 'nav' || !activeRow ? SECTIONS[selectedSection].help : activeRow.help;

  return {
    selectedSection,
    setSelectedSection,
    zone,
    setZone,
    currentRowIndex,
    setRowForSection,
    activeMicNumber,
    setActiveMicNumber,
    hints,
    helpTitle,
    helpText,
  };
}
