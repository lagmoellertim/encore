import React from 'react';
import { SettingRow, Segmented, Picker, Toggle } from '../../../design-system';
import type { FullSettings, Difficulty, LaneMode } from '../../../hooks/useSettings';

export interface GameplaySectionProps {
  settings: FullSettings;
  focusedRow: number;
  onFocusRow: (index: number) => void;
  onSave: (patch: {
    default_difficulty?: Difficulty;
    lane_mode?: LaneMode;
    line_ratings?: boolean;
  }) => Promise<void>;
}

const DIFFICULTY_OPTIONS = ['Easy', 'Normal', 'Hard'] as const;
const DIFFICULTY_VALUES: Difficulty[] = ['easy', 'normal', 'hard'];

const LANE_OPTIONS = ['Per part', 'Per mic'];

export function GameplaySection({
  settings,
  focusedRow,
  onFocusRow,
  onSave,
}: GameplaySectionProps) {
  const diffIndex = Math.max(0, DIFFICULTY_VALUES.indexOf(settings.default_difficulty));
  const laneIndex = settings.lane_mode === 'mic' ? 1 : 0;

  return (
    <>
      <SettingRow
        label="Difficulty"
        focused={focusedRow === 0}
        onFocus={() => onFocusRow(0)}
      >
        <Segmented
          options={DIFFICULTY_OPTIONS as unknown as string[]}
          value={diffIndex}
          tone="accent"
          focusedIndex={focusedRow === 0 ? diffIndex : undefined}
          onChange={(idx) => onSave({ default_difficulty: DIFFICULTY_VALUES[idx] })}
        />
      </SettingRow>

      <SettingRow
        label="Lanes"
        focused={focusedRow === 1}
        onFocus={() => onFocusRow(1)}
      >
        <Picker
          options={LANE_OPTIONS}
          value={laneIndex}
          focused={focusedRow === 1}
          onChange={(idx) => onSave({ lane_mode: idx === 1 ? 'mic' : 'part' })}
        />
      </SettingRow>

      <SettingRow
        label="Line rating messages"
        focused={focusedRow === 2}
        onFocus={() => onFocusRow(2)}
        onClick={() => onSave({ line_ratings: !settings.line_ratings })}
      >
        <Toggle
          label="Line rating messages"
          checked={settings.line_ratings}
          focused={focusedRow === 2}
          onChange={(checked) => onSave({ line_ratings: checked })}
        />
      </SettingRow>
    </>
  );
}
