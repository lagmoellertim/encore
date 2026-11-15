import type { Scenario } from '../../registry';

/*
 * Mock data for the value-controls comparison: the same rows driven two ways (Direct and Edit mode). The rows are
 * Settings' own (a mic page, Audio, Gameplay, Display) and the pause menu's, so the comparison runs on real cases.
 */

export type RowKind = 'slider' | 'stepper' | 'picker' | 'toggle' | 'action';

export interface ValueRow {
  id: string;
  label: string;
  help: string;
  kind: RowKind;
  /** slider and stepper: the range and step; picker: the options. */
  min?: number;
  max?: number;
  step?: number;
  options?: string[];
  /** picker: wraps around (Lanes) or stops at the ends (Window mode). */
  wrap?: boolean;
  /** How a number shows: "%", "ms", "key". */
  unit?: '%' | 'ms' | 'key';
  /** The value the row starts with: a number (slider, stepper, picker index) or a boolean (toggle). */
  initial?: number | boolean;
}

export interface ValueSection {
  id: string;
  label: string;
  icon: 'mic' | 'speaker' | 'star' | 'display';
  help: string;
  rows: ValueRow[];
}

export interface ValueControlsScenarioProps {
  scenarioId: string;
  layout: 'settings' | 'pause';
  sections: ValueSection[];
}

const MIC: ValueSection = {
  id: 'mic',
  label: 'Mic 1',
  icon: 'mic',
  help: 'A mic page: an option list, a slider, a stepper and an action, one under the other.',
  rows: [
    { id: 'color', label: 'Color', help: 'Pick the color of the ring on this mic.', kind: 'picker', options: ['Red', 'Blue', 'Green', 'Yellow', 'Purple', 'Orange'], wrap: true, initial: 1 },
    { id: 'gain', label: 'Input level', help: 'Raise it if this mic barely moves the meter when you sing.', kind: 'slider', min: 10, max: 200, step: 10, unit: '%', initial: 100 },
    { id: 'latency', label: 'Latency', help: 'Set by Calibrate latency. Change it only if your singing still shows up early or late.', kind: 'stepper', min: 0, max: 300, step: 5, unit: 'ms', initial: 45 },
    { id: 'remove', label: 'Remove mic', help: 'The input becomes free again.', kind: 'action' },
  ],
};

const AUDIO: ValueSection = {
  id: 'audio',
  label: 'Audio',
  icon: 'speaker',
  help: 'How loud the music and the menu sounds are.',
  rows: [
    { id: 'music', label: 'Music volume', help: 'How loud the song plays.', kind: 'slider', min: 0, max: 100, step: 10, unit: '%', initial: 80 },
    { id: 'sfx', label: 'UI sounds', help: 'Sounds when you move around and choose.', kind: 'slider', min: 0, max: 100, step: 10, unit: '%', initial: 50 },
  ],
};

const GAMEPLAY: ValueSection = {
  id: 'gameplay',
  label: 'Gameplay',
  icon: 'star',
  help: 'Lanes and the messages you see while singing.',
  rows: [
    { id: 'lanes', label: 'Lanes', help: 'One lane per part of the song, or one per mic.', kind: 'picker', options: ['Per part', 'Per mic'], wrap: true, initial: 0 },
    { id: 'ratings', label: 'Line ratings', help: '"Great!" and the like after each line.', kind: 'toggle', initial: true },
  ],
};

const DISPLAY: ValueSection = {
  id: 'display',
  label: 'Display',
  icon: 'display',
  help: 'Music videos, the window and motion.',
  rows: [
    { id: 'video', label: 'Music videos', help: 'Play the video behind the lyrics when a song has one.', kind: 'toggle', initial: true },
    { id: 'window', label: 'Window', help: 'Stops at both ends, so a held key never flips it back and forth.', kind: 'picker', options: ['Windowed', 'Fullscreen'], wrap: false, initial: 1 },
    { id: 'motion', label: 'Reduce motion', help: 'Fewer animations.', kind: 'toggle', initial: false },
  ],
};

const PAUSE: ValueSection = {
  id: 'pause',
  label: 'Paused',
  icon: 'star',
  help: 'The pause menu, where Key and Guide vocal change mid-song.',
  rows: [
    { id: 'resume', label: 'Resume', help: '', kind: 'action' },
    { id: 'restart', label: 'Restart song', help: '', kind: 'action' },
    { id: 'key', label: 'Key', help: '', kind: 'stepper', min: -6, max: 6, step: 1, unit: 'key', initial: 0 },
    { id: 'vocal', label: 'Guide vocal', help: '', kind: 'slider', min: 0, max: 100, step: 10, unit: '%', initial: 50 },
    { id: 'end', label: 'End song', help: '', kind: 'action' },
    { id: 'quit', label: 'Quit to library', help: '', kind: 'action' },
  ],
};

export const VALUE_CONTROLS_SCENARIOS: Scenario<ValueControlsScenarioProps>[] = [
  { id: 'settings', label: 'Settings', props: { scenarioId: 'settings', layout: 'settings', sections: [MIC, AUDIO, GAMEPLAY, DISPLAY] } },
  { id: 'pause', label: 'Pause menu', props: { scenarioId: 'pause', layout: 'pause', sections: [PAUSE] } },
];
