import { echoLikely } from './MicPageView';
import { useState, useCallback, useMemo, useEffect, useRef } from 'react';
import { useAction } from '../../input';
import {
  useInputDevice,
  useValueEdit,
  adjustHints,
  moveColorGrid,
  type Hint,
  type IconName,
} from '../../design-system/encore';
import type { FullSettings, SettingsPatch, LaneMode, WindowMode } from '../viewTypes';
import type { LibraryFolderInfo, Mic, MicColor } from '../viewTypes';
import { formatFolderPath } from './sections/LibrarySection';
import { MIC_COLORS } from '../../design-system/lib';
import type { SectionController } from './usePluginsSection';
import type { UpdateRowModel } from './updateRow';
import { ABOUT_ROWS, aboutRowIds, type AboutCard } from './about/aboutRows';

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
    help: "The folders your songs come from. The app's default folder is ~/Music/Encore.",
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
    help: "The app's version, what's new, and the people and software behind Encore.",
  },
];

/** Plugins and About (Plugins sits between Library and About). */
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
  /** Opens the Vocal splitting page (Audio section). */
  vocalSplitting?: boolean;
  /** Opens one of About's cards (About section): What's new from the "Encore is updated" toast. */
  aboutCard?: AboutCard;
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
  /** How loud the mics play through the speakers, and how to change it. */
  singers: SingersControl;
  /** Adds the Vocal splitting row to Audio when given. */
  hasVocalSplitting?: boolean;
  onOpenVocalSplitting?: () => void;
  /** About's Updates row; focusable when it has an action. */
  updateRow?: UpdateRowModel | null;
  /** A on the Updates row. */
  onUpdateAction?: () => void;
  /** A on What's new, Credits or Licences. */
  onOpenAbout?: (card: AboutCard) => void;
}

/** How loud the mics play through the speakers, 0 to 1 (0 is off), and how to change it. */
export interface SingersControl {
  volume: number;
  onChange: (volume: number) => void;
}

type AudioRow = 'music' | 'preview' | 'singers' | 'ui' | 'vocal-splitting';

export function useSettingsFocus({
  start,
  settings,
  onSave,
  onBack,
  onNotify,
  onMicColor,
  onMicGain,
  onMicLatency,
  configuredMics,
  libraryFolders,
  scanning,
  onOpenAddMic,
  onOpenCalibrate,
  onOpenChooserForMic,
  onConfirmRemoveMic,
  onOpenAddFolder,
  onRescan,
  onPromptRemoveFolder,
  plugins,
  singers,
  hasVocalSplitting,
  onOpenVocalSplitting,
  updateRow,
  onUpdateAction,
  onOpenAbout,
}: UseSettingsFocusOptions) {
  const { device } = useInputDevice();
  const audioRows: AudioRow[] = [
    'music',
    'preview',
    'singers',
    'ui',
    ...(hasVocalSplitting ? (['vocal-splitting'] as const) : []),
  ];

  const [selectedSection, setSelectedSectionState] = useState<number>(() => start?.section ?? sessionSelectedSection);
  const [zone, setZoneState] = useState<FocusZone>(() => (start ? 'rows' : sessionZone));
  const [rowMemory, setRowMemory] = useState<Record<number, number>>(() =>
    start ? { ...sessionRowMemory, [start.section]: 0 } : { ...sessionRowMemory }
  );
  const [activeMicNumber, setActiveMicNumber] = useState<number | null>(() => start?.micNumber ?? null);
  const { adjusting, begin: beginEdit, finish, cancel } = useValueEdit<unknown>();
  // Where the adjusting started (section:row:zone:mic). Focus moving anywhere else ends it, keeping the value.
  const adjustAtRef = useRef<string | null>(null);
  const posRef = useRef('');
  const begin = useCallback(
    (id: string, value: unknown, at?: string) => {
      adjustAtRef.current = at ?? posRef.current;
      beginEdit(id, value);
    },
    [beginEdit]
  );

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
    let micRows: RowInfo[];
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
          help: 'How loud this mic is, for scoring and through the speakers. Raise it if this mic barely moves the meter when you sing.',
          kind: 'slider',
        },
        {
          label: 'Latency',
          help:
            (m && echoLikely(m)
              ? `At ${m.latency_ms} ms you'll hear yourself late through the speakers, like an echo. A wired mic or a faster output is quicker; turning Singers down helps too. `
              : '') +
            `Set by Calibrate latency. Change it only if your singing still shows up early or late. Shared by every mic on ${dName}.`,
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
      1: audioRows.map((id): RowInfo => {
        if (id === 'music') {
          return {
            label: 'Music volume',
            help: 'How loud the song plays. The guide vocal is set in the pause menu.',
            kind: 'slider',
          };
        }
        if (id === 'preview') {
          return {
            label: 'Choosing a song',
            help: 'How loud songs play while you choose one, in the Library and on Get Ready. Quieter than singing at first, so a song starts gently. At 100% as loud as while singing.',
            kind: 'slider',
          };
        }
        if (id === 'singers') {
          return {
            label: 'Singers',
            help: "How loud the mics are through the speakers while you sing. 0 turns them off. Each mic's Input level sets it apart from the others.",
            kind: 'slider',
          };
        }
        if (id === 'vocal-splitting') {
          return {
            label: 'Vocal splitting',
            help: 'Splits each song into the singer and the music, so every song gets a guide vocal you can turn down.',
            kind: 'open',
          };
        }
        return {
          label: 'UI sounds',
          help: 'Sounds when you move around and choose.',
          kind: 'slider',
        };
      }),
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
            // Shortened like the row ("/Volumes/SSD/…/UltraStarPlay"), so the help panel's title fits.
            const { parent, name } = formatFolderPath(f.path);
            const disp = parent + name;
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
      // Version is text; the Updates row is focusable when it has an action; the cards' rows open them.
      [ABOUT_SECTION]: aboutRowIds(updateRow).map((id) =>
        id === 'update'
          ? { label: updateRow!.label, help: updateRow!.help, kind: 'action' as const }
          : { label: ABOUT_ROWS[id].label, help: ABOUT_ROWS[id].help, kind: 'open' as const }
      ),
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    configuredMics,
    activeMicNumber,
    libraryFolders,
    device,
    plugins?.rows,
    !!singers,
    !!hasVocalSplitting,
    updateRow?.action,
    updateRow?.label,
    updateRow?.help,
  ]);

  const currentRows = sectionRows[selectedSection] || [];
  const onPlugins = selectedSection === PLUGINS_SECTION && !!plugins;
  const currentRowIndex = onPlugins
    ? plugins.row
    : Math.min(rowMemory[selectedSection] ?? 0, Math.max(0, currentRows.length - 1));

  const changeValueInPlace = useCallback(
    (delta: number) => {
      const row = currentRows[currentRowIndex];
      if (!row) return;

      if (selectedSection === 0 && activeMicNumber !== null) {
        const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
        if (!currentMic) return;

        // Color (row 1) moves in its grid instead: moveMicColor.
        if (currentRowIndex === 2) {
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
        const audioRow = audioRows[currentRowIndex];
        if (audioRow === 'music') {
          // Music volume
          const current = Math.round(settings.music_volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) void onSave({ music_volume: next / 100 });
        } else if (audioRow === 'preview') {
          const current = Math.round(settings.preview_volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) void onSave({ preview_volume: next / 100 });
        } else if (audioRow === 'singers' && singers) {
          const current = Math.round(singers.volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) singers.onChange(next / 100);
        } else if (audioRow === 'ui') {
          // UI sounds
          const current = Math.round(settings.ui_sfx_volume * 100);
          const next = Math.max(0, Math.min(100, current + delta * 10));
          if (next !== current) {
            void onSave({ ui_sfx_volume: next / 100 });
          }
        }
      } else if (selectedSection === 2) {
        // Gameplay
        if (currentRowIndex === 0) {
          // Lanes
          const curIdx = settings.lane_mode === 'mic' ? 1 : 0;
          const nextIdx = (curIdx + delta + 2) % 2;
          void onSave({ lane_mode: nextIdx === 1 ? 'mic' : 'part' });
        }
      } else if (selectedSection === 3) {
        // Display
        if (currentRowIndex === 1) {
          // Window mode: Left is Windowed, Right is Fullscreen, no wrap. Each change resizes the
          // window, so a held or repeated press must never flip it back and forth.
          const curIdx = settings.window_mode === 'fullscreen' ? 1 : 0;
          const nextIdx = Math.max(0, Math.min(1, curIdx + delta));
          if (nextIdx !== curIdx) void onSave({ window_mode: nextIdx === 1 ? 'fullscreen' : 'windowed' });
        }
      }
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [
      selectedSection,
      currentRowIndex,
      currentRows,
      settings,
      onSave,
      activeMicNumber,
      configuredMics,
      onMicColor,
      onMicGain,
      onMicLatency,
      singers,
    ]
  );

  // Determine if the currently focused row is a value row (has edit mode)
  const isCurrentRowValue = useMemo(() => {
    if (zone !== 'rows') return false;
    if (selectedSection === 0 && activeMicNumber !== null) {
      // On mic page: row 1 (Color), 2 (Input level), 3 (Latency)
      return currentRowIndex === 1 || currentRowIndex === 2 || currentRowIndex === 3;
    }
    if (selectedSection === 1) {
      // Audio: Music volume, Choosing a song, Singers (when offered) and UI sounds are sliders; Vocal splitting opens a page
      const audioRow = audioRows[currentRowIndex];
      return audioRow === 'music' || audioRow === 'preview' || audioRow === 'singers' || audioRow === 'ui';
    }
    if (selectedSection === 2) {
      // Gameplay: row 0 (Lanes)
      return currentRowIndex === 0;
    }
    if (selectedSection === 3) {
      // Display: row 1 (Window mode)
      return currentRowIndex === 1;
    }
    return false;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [zone, selectedSection, activeMicNumber, currentRowIndex, !!singers, !!hasVocalSplitting]);

  const beginEditCurrentRow = useCallback(() => {
    if (selectedSection === 0 && activeMicNumber !== null) {
      const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
      if (!currentMic) return;
      if (currentRowIndex === 1) {
        begin('color', currentMic.color);
      } else if (currentRowIndex === 2) {
        begin('gain', currentMic.gain);
      } else if (currentRowIndex === 3) {
        begin('latency', currentMic.latency_ms);
      }
    } else if (selectedSection === 1) {
      const audioRow = audioRows[currentRowIndex];
      if (audioRow === 'music') {
        begin('music_volume', settings.music_volume);
      } else if (audioRow === 'preview') {
        begin('preview_volume', settings.preview_volume);
      } else if (audioRow === 'singers' && singers) {
        begin('singers_volume', singers.volume);
      } else if (audioRow === 'ui') {
        begin('ui_sfx_volume', settings.ui_sfx_volume);
      }
    } else if (selectedSection === 2) {
      if (currentRowIndex === 0) {
        begin('lane_mode', settings.lane_mode);
      }
    } else if (selectedSection === 3) {
      if (currentRowIndex === 1) {
        begin('window_mode', settings.window_mode);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedSection, activeMicNumber, currentRowIndex, configuredMics, settings, begin, singers]);

  const beginEditRow = useCallback(
    (index: number) => {
      // The click moves focus to this row first; name it, so that move doesn't end the adjusting it starts. A second
      // click on the row being adjusted keeps the value it started from.
      const at = `${selectedSection}:${index}:rows:${activeMicNumber}`;
      if (adjusting && adjustAtRef.current === at) return;
      setZone('rows');
      setRowForSection(selectedSection, index);
      if (selectedSection === 0 && activeMicNumber !== null) {
        const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
        if (!currentMic) return;
        if (index === 1) {
          begin('color', currentMic.color, at);
        } else if (index === 2) {
          begin('gain', currentMic.gain, at);
        } else if (index === 3) {
          begin('latency', currentMic.latency_ms, at);
        }
      } else if (selectedSection === 1) {
        const audioRow = audioRows[index];
        if (audioRow === 'music') {
          begin('music_volume', settings.music_volume, at);
        } else if (audioRow === 'preview') {
          begin('preview_volume', settings.preview_volume, at);
        } else if (audioRow === 'singers') {
          begin('singers_volume', singers.volume, at);
        } else if (audioRow === 'ui') {
          begin('ui_sfx_volume', settings.ui_sfx_volume, at);
        }
      } else if (selectedSection === 2) {
        if (index === 0) {
          begin('lane_mode', settings.lane_mode, at);
        }
      } else if (selectedSection === 3) {
        if (index === 1) {
          begin('window_mode', settings.window_mode, at);
        }
      }
    },
    [selectedSection, activeMicNumber, configuredMics, settings, begin, singers, setZone, setRowForSection, adjusting]
  );

  const revertValue = useCallback(
    (id: string, was: unknown) => {
      if (id === 'music_volume') {
        void onSave({ music_volume: was as number });
      } else if (id === 'preview_volume') {
        void onSave({ preview_volume: was as number });
      } else if (id === 'ui_sfx_volume') {
        void onSave({ ui_sfx_volume: was as number });
      } else if (id === 'singers_volume') {
        singers.onChange(was as number);
      } else if (id === 'lane_mode') {
        void onSave({ lane_mode: was as LaneMode });
      } else if (id === 'window_mode') {
        void onSave({ window_mode: was as WindowMode });
      } else if (id === 'color') {
        if (activeMicNumber !== null) {
          onMicColor(activeMicNumber, was as MicColor);
        }
      } else if (id === 'gain') {
        if (activeMicNumber !== null) {
          onMicGain(activeMicNumber, was as number);
        }
      } else if (id === 'latency') {
        if (activeMicNumber !== null) {
          const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
          if (currentMic) {
            onMicLatency(currentMic.device_id, was as number, currentMic.calibrated);
          }
        }
      }
    },
    [onSave, activeMicNumber, configuredMics, onMicColor, onMicGain, onMicLatency, singers]
  );

  // Moving away from the row/section/zone ends adjusting and keeps the current value. A begin that moves focus to its
  // row first (the color chip's click) names that row, so the move it makes itself doesn't end it.
  const posKey = `${selectedSection}:${currentRowIndex}:${zone}:${activeMicNumber}`;
  posRef.current = posKey;
  useEffect(() => {
    if (adjustAtRef.current !== null && adjustAtRef.current !== posKey) {
      adjustAtRef.current = null;
      finish();
    }
  }, [posKey, finish]);

  // The same for a plugin's select: leaving the Plugins rows (Left to the sections, LT/RT) keeps its value.
  const pluginsAdjusting = !!plugins?.adjusting;
  const endPluginAdjust = plugins?.endAdjust;
  useEffect(() => {
    if (pluginsAdjusting && !(onPlugins && zone === 'rows')) endPluginAdjust?.();
  }, [pluginsAdjusting, onPlugins, zone, endPluginAdjust]);

  const confirmRow = useCallback(() => {
    const row = currentRows[currentRowIndex];
    if (!row) return;

    if (isCurrentRowValue) {
      beginEditCurrentRow();
      return;
    }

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
        } else if (currentRowIndex === 4) {
          onConfirmRemoveMic();
        }
      }
    } else if (selectedSection === 1) {
      if (audioRows[currentRowIndex] === 'vocal-splitting') {
        onOpenVocalSplitting?.();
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
    } else if (selectedSection === ABOUT_SECTION) {
      const id = aboutRowIds(updateRow)[currentRowIndex];
      if (id === 'update') {
        if (updateRow?.action && !updateRow.busy) onUpdateAction?.();
      } else if (id) onOpenAbout?.(id);
    } else if (row.kind === 'toggle') {
      if (selectedSection === 2 && currentRowIndex === 1) {
        void onSave({ line_ratings: !settings.line_ratings });
      } else if (selectedSection === 3 && currentRowIndex === 0) {
        void onSave({ video_default: !settings.video_default });
      } else if (selectedSection === 3 && currentRowIndex === 2) {
        void onSave({ reduce_motion: !settings.reduce_motion });
      }
    }
  }, [
    isCurrentRowValue,
    beginEditCurrentRow,
    selectedSection,
    activeMicNumber,
    configuredMics,
    libraryFolders,
    scanning,
    currentRowIndex,
    currentRows,
    settings,
    onSave,
    onOpenAddMic,
    onOpenCalibrate,
    onOpenChooserForMic,
    onConfirmRemoveMic,
    onOpenAddFolder,
    onRescan,
    setRowForSection,
    onNotify,
    onOpenVocalSplitting,
    updateRow,
    onUpdateAction,
    onOpenAbout,
    // eslint-disable-next-line react-hooks/exhaustive-deps
    !!singers,
    // eslint-disable-next-line react-hooks/exhaustive-deps
    !!hasVocalSplitting,
  ]);

  // The mic page's color grid (MicColorGrid): while it is open, all four arrows move its cursor, and the color
  // applies as it moves. Colors other mics use can't be picked.
  const moveMicColor = useCallback(
    (dir: 'up' | 'down' | 'left' | 'right') => {
      const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
      if (!currentMic) return;
      const taken = new Set(configuredMics.filter((m) => m.number !== currentMic.number).map((m) => m.color));
      const at = MIC_COLORS.indexOf(currentMic.color);
      const next = moveColorGrid(Math.max(0, at), dir, MIC_COLORS.length, (i) => taken.has(MIC_COLORS[i]));
      if (MIC_COLORS[next] !== currentMic.color) onMicColor(currentMic.number, MIC_COLORS[next]);
    },
    [configuredMics, activeMicNumber, onMicColor]
  );

  /** The mouse opened the grid from its chip: focus the Color row and start adjusting it. */
  const openMicColor = useCallback(() => {
    const currentMic = configuredMics.find((m) => m.number === activeMicNumber);
    if (!currentMic) return;
    setZone('rows');
    setRowForSection(0, 1);
    begin('color', currentMic.color, `0:1:rows:${activeMicNumber}`);
  }, [configuredMics, activeMicNumber, setZone, setRowForSection, begin]);

  // Actions
  useAction(
    'move',
    (dir) => {
      if (adjusting?.id === 'color') {
        moveMicColor(dir);
        return;
      }
      if (dir === 'up') {
        if (adjusting || (onPlugins && plugins.adjusting)) return;
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.max(0, prev - 1));
        } else if (zone === 'rows') {
          if (onPlugins) plugins.setRow(Math.max(0, currentRowIndex - 1));
          else setRowForSection(selectedSection, Math.max(0, currentRowIndex - 1));
        }
      } else if (dir === 'down') {
        if (adjusting || (onPlugins && plugins.adjusting)) return;
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.min(SECTIONS.length - 1, prev + 1));
        } else if (zone === 'rows') {
          if (onPlugins) plugins.setRow(Math.min(currentRows.length - 1, currentRowIndex + 1));
          else setRowForSection(selectedSection, Math.min(currentRows.length - 1, currentRowIndex + 1));
        }
      } else if (dir === 'right') {
        if (zone === 'nav') {
          if (currentRows.length > 0) {
            setZone('rows');
          }
        } else if (zone === 'rows') {
          if (onPlugins) plugins.move('right');
          else if (adjusting) changeValueInPlace(1);
        }
      } else if (dir === 'left') {
        if (zone === 'rows' && onPlugins) {
          if (plugins.move('left') === 'nav') setZone('nav');
        } else if (zone === 'rows') {
          if (adjusting) {
            changeValueInPlace(-1);
          } else {
            // Edit mode: Left goes to the section list from every row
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
        if (onPlugins) plugins.confirm();
        else if (adjusting) finish();
        else confirmRow();
      }
    },
    { scope: 'settings' }
  );

  useAction(
    'back',
    () => {
      if (adjusting) {
        const id = adjusting.id;
        const was = cancel();
        if (was !== undefined) {
          revertValue(id, was);
        }
        return;
      }
      if (zone === 'rows' && onPlugins) {
        if (!plugins.back()) setZone('nav');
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
    if (adjusting) {
      return adjustHints();
    }
    const list: Hint[] = [];
    if (zone === 'rows' && onPlugins) {
      if (plugins.adjusting) return plugins.hints;
      list.push(...plugins.hints);
      list.push({ actions: ['jumpPrev', 'jumpNext'], label: 'Section' });
      list.push({ action: 'back', label: plugins.backLabel });
      return list;
    }
    if (zone === 'nav') {
      list.push({ action: 'confirm', label: 'Open' });
    } else {
      const row = currentRows[currentRowIndex];
      if (row) {
        if (isCurrentRowValue) {
          list.push({ action: 'confirm', label: 'Adjust' });
        } else if (row.kind === 'toggle') {
          let isOn = false;
          if (selectedSection === 2 && currentRowIndex === 1) isOn = settings.line_ratings;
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
  }, [
    adjusting,
    zone,
    isCurrentRowValue,
    selectedSection,
    currentRowIndex,
    currentRows,
    settings,
    activeMicNumber,
    onPlugins,
    plugins,
  ]);

  const activeRow = currentRows[currentRowIndex];
  const sectionHelp =
    selectedSection === 1 && hasVocalSplitting
      ? 'How loud the music, the singers and the menu sounds are, and vocal splitting.'
      : SECTIONS[selectedSection].help;
  const helpTitle =
    zone === 'nav' || !activeRow
      ? SECTIONS[selectedSection].label
      : onPlugins && plugins?.helpTitle
        ? plugins.helpTitle
        : activeRow.label;
  const helpText =
    zone === 'nav' || !activeRow ? sectionHelp : onPlugins && plugins?.helpText ? plugins.helpText : activeRow.help;

  return {
    selectedSection,
    setSelectedSection,
    zone,
    setZone,
    currentRowIndex,
    setRowForSection,
    activeMicNumber,
    setActiveMicNumber,
    adjustingRow: zone === 'rows' && adjusting ? currentRowIndex : -1,
    beginEditRow,
    openMicColor,
    /** The grid closed by the mouse (a pick or a click outside): keep the color. */
    closeMicColor: finish,
    hints,
    helpTitle,
    helpText,
  };
}
