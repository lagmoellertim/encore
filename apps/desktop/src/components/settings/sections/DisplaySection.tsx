import { SettingRow, Picker, Toggle } from '../../../design-system/encore';
import type { FullSettings, WindowMode } from '../../../hooks/useSettings';

export interface DisplaySectionProps {
  settings: FullSettings;
  focusedRow: number;
  adjustingRow?: number;
  onFocusRow: (index: number) => void;
  /** A click on a value row: focus it and start adjusting (doc-5 §5 rule 3). */
  onEditRow?: (index: number) => void;
  onSave: (patch: { video_default?: boolean; window_mode?: WindowMode; reduce_motion?: boolean }) => Promise<void>;
}

const WINDOW_MODE_OPTIONS = ['Windowed', 'Fullscreen'];

export function DisplaySection({
  settings,
  focusedRow,
  adjustingRow = -1,
  onFocusRow,
  onEditRow,
  onSave,
}: DisplaySectionProps) {
  const windowModeIndex = settings.window_mode === 'fullscreen' ? 1 : 0;

  return (
    <>
      <SettingRow
        label="Music videos"
        focused={focusedRow === 0}
        onFocus={() => onFocusRow(0)}
        onClick={() => {
          void onSave({ video_default: !settings.video_default });
        }}
      >
        <Toggle
          label="Music videos"
          checked={settings.video_default}
          focused={focusedRow === 0}
          onChange={(checked) => {
            void onSave({ video_default: checked });
          }}
        />
      </SettingRow>

      <SettingRow
        label="Window mode"
        focused={focusedRow === 1}
        adjusting={adjustingRow === 1}
        onFocus={() => onFocusRow(1)}
        onClick={() => onEditRow?.(1)}
      >
        <Picker
          options={WINDOW_MODE_OPTIONS}
          value={windowModeIndex}
          focused={focusedRow === 1}
          adjusting={adjustingRow === 1}
          onChange={(idx) => {
            void onSave({ window_mode: idx === 1 ? 'fullscreen' : 'windowed' });
          }}
        />
      </SettingRow>

      <SettingRow
        label="Reduce motion"
        focused={focusedRow === 2}
        onFocus={() => onFocusRow(2)}
        onClick={() => {
          void onSave({ reduce_motion: !settings.reduce_motion });
        }}
      >
        <Toggle
          label="Reduce motion"
          checked={settings.reduce_motion}
          focused={focusedRow === 2}
          onChange={(checked) => {
            void onSave({ reduce_motion: checked });
          }}
        />
      </SettingRow>
    </>
  );
}
