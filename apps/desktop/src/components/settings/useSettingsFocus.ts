import { useState, useCallback, useMemo } from 'react';
import { useAction } from '../../input';
import { useShell } from '../../shell/ShellContext';
import type { Hint, IconName } from '../../design-system';
import type { FullSettings, Difficulty } from '../../hooks/useSettings';
import { gameSound } from '../../audio/gameAudio';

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
    help: 'Difficulty, lanes and the messages you see while singing.',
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
    id: 'about',
    label: 'About',
    icon: 'info',
    help: "The app's version.",
  },
];

export type FocusZone = 'nav' | 'rows';

export interface RowInfo {
  label: string;
  help: string;
  kind: 'slider' | 'picker' | 'segmented' | 'toggle' | 'action' | 'open';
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
};

export interface UseSettingsFocusOptions {
  settings: FullSettings;
  onSave: (patch: any) => Promise<void>;
  isMouseMode: boolean;
}

export function useSettingsFocus({ settings, onSave, isMouseMode }: UseSettingsFocusOptions) {
  const { openTab } = useShell();

  const [selectedSection, setSelectedSectionState] = useState<number>(() => sessionSelectedSection);
  const [zone, setZoneState] = useState<FocusZone>(() => sessionZone);
  const [rowMemory, setRowMemory] = useState<Record<number, number>>(() => ({ ...sessionRowMemory }));

  const setSelectedSection = useCallback((sec: number | ((prev: number) => number)) => {
    setSelectedSectionState((prev) => {
      const next = typeof sec === 'function' ? sec(prev) : sec;
      sessionSelectedSection = next;
      return next;
    });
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

  // Define rows per section
  const sectionRows = useMemo<Record<number, RowInfo[]>>(() => {
    return {
      0: [
        {
          label: 'Add a mic',
          help: 'Choose a free input, or sing into the mic to find it.',
          kind: 'open',
        },
      ],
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
          label: 'Difficulty',
          help: 'For every singer, until Get Ready lets each singer choose.',
          kind: 'segmented',
        },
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
      4: [
        {
          label: 'Add folder',
          help: 'Pick a folder with UltraStar songs. Its subfolders are included.',
          kind: 'action',
        },
      ],
      5: [], // About has no focusable rows
    };
  }, []);

  const currentRows = sectionRows[selectedSection] || [];
  const currentRowIndex = Math.min(rowMemory[selectedSection] ?? 0, Math.max(0, currentRows.length - 1));

  const changeValueInPlace = useCallback(
    (delta: number) => {
      const row = currentRows[currentRowIndex];
      if (!row) return;

      if (selectedSection === 1) {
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
            gameSound.playNavigate();
          }
        }
      } else if (selectedSection === 2) {
        // Gameplay
        if (currentRowIndex === 0) {
          // Difficulty
          const diffs: Difficulty[] = ['easy', 'normal', 'hard'];
          const curIdx = Math.max(0, diffs.indexOf(settings.default_difficulty));
          const nextIdx = Math.max(0, Math.min(diffs.length - 1, curIdx + delta));
          if (nextIdx !== curIdx) onSave({ default_difficulty: diffs[nextIdx] });
        } else if (currentRowIndex === 1) {
          // Lanes
          const curIdx = settings.lane_mode === 'mic' ? 1 : 0;
          const nextIdx = (curIdx + delta + 2) % 2;
          onSave({ lane_mode: nextIdx === 1 ? 'mic' : 'part' });
        }
      } else if (selectedSection === 3) {
        // Display
        if (currentRowIndex === 1) {
          // Window mode
          const curIdx = settings.window_mode === 'fullscreen' ? 1 : 0;
          const nextIdx = (curIdx + delta + 2) % 2;
          onSave({ window_mode: nextIdx === 1 ? 'fullscreen' : 'windowed' });
        }
      }
    },
    [selectedSection, currentRowIndex, currentRows, settings, onSave]
  );

  const confirmRow = useCallback(() => {
    const row = currentRows[currentRowIndex];
    if (!row) return;

    if (row.kind === 'toggle') {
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
  }, [selectedSection, currentRowIndex, currentRows, settings, onSave, changeValueInPlace]);

  // Actions
  useAction(
    'move',
    (dir) => {
      if (dir === 'up') {
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.max(0, prev - 1));
        } else if (zone === 'rows') {
          setRowForSection(selectedSection, Math.max(0, currentRowIndex - 1));
        }
      } else if (dir === 'down') {
        if (zone === 'nav') {
          setSelectedSection((prev) => Math.min(SECTIONS.length - 1, prev + 1));
        } else if (zone === 'rows') {
          setRowForSection(selectedSection, Math.min(currentRows.length - 1, currentRowIndex + 1));
        }
      } else if (dir === 'right') {
        if (zone === 'nav') {
          if (currentRows.length > 0) {
            setZone('rows');
          }
        } else if (zone === 'rows') {
          changeValueInPlace(1);
        }
      } else if (dir === 'left') {
        if (zone === 'rows') {
          const row = currentRows[currentRowIndex];
          if (row && (row.kind === 'slider' || row.kind === 'picker' || row.kind === 'segmented')) {
            changeValueInPlace(-1);
          } else {
            // Row has no left action (toggle, action, open) -> moves to sections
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
        confirmRow();
      }
    },
    { scope: 'settings' }
  );

  useAction(
    'back',
    () => {
      if (zone === 'rows') {
        setZone('nav');
      } else if (zone === 'nav') {
        openTab('library');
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
        }
      }
    }

    list.push({ actions: ['jumpPrev', 'jumpNext'], label: 'Section' });
    list.push({ action: 'menu', label: 'Mic check' });
    list.push({ action: 'back', label: zone === 'nav' ? 'Library' : 'Back' });
    return list;
  }, [zone, selectedSection, currentRowIndex, currentRows, settings]);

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
    hints,
    helpTitle,
    helpText,
  };
}
