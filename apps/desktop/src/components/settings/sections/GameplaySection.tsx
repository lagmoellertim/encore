import { SettingRow, Picker, Toggle } from '../../../design-system/encore';
import type { FullSettings, LaneMode } from '../../../hooks/useSettings';

export interface GameplaySectionProps {
  settings: FullSettings;
  focusedRow: number;
  adjustingRow?: number;
  onFocusRow: (index: number) => void;
  /** A click on a value row: focus it and start adjusting (doc-5 §5 rule 3). */
  onEditRow?: (index: number) => void;
  onSave: (patch: { lane_mode?: LaneMode; line_ratings?: boolean }) => Promise<void>;
}

const LANE_OPTIONS = ['Per part', 'Per mic'];

export function GameplaySection({
  settings,
  focusedRow,
  adjustingRow = -1,
  onFocusRow,
  onEditRow,
  onSave,
}: GameplaySectionProps) {
  const laneIndex = settings.lane_mode === 'mic' ? 1 : 0;

  return (
    <>
      <SettingRow
        label="Lanes"
        focused={focusedRow === 0}
        adjusting={adjustingRow === 0}
        onFocus={() => onFocusRow(0)}
        onClick={() => onEditRow?.(0)}
      >
        <Picker
          options={LANE_OPTIONS}
          value={laneIndex}
          focused={focusedRow === 0}
          adjusting={adjustingRow === 0}
          onChange={(idx) => {
            void onSave({ lane_mode: idx === 1 ? 'mic' : 'part' });
          }}
        />
      </SettingRow>

      <SettingRow
        label="Line rating messages"
        focused={focusedRow === 1}
        onFocus={() => onFocusRow(1)}
        onClick={() => {
          void onSave({ line_ratings: !settings.line_ratings });
        }}
      >
        <Toggle
          label="Line rating messages"
          checked={settings.line_ratings}
          focused={focusedRow === 1}
          onChange={(checked) => {
            void onSave({ line_ratings: checked });
          }}
        />
      </SettingRow>
    </>
  );
}
