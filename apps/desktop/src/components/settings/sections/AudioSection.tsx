import { SettingRow, Slider } from '../../../design-system/encore';
import type { FullSettings } from '../../../hooks/useSettings';
import type { SingersControl } from '../useSettingsFocus';

export interface AudioSectionProps {
  settings: FullSettings;
  /** How loud the mics play through the speakers. */
  singers: SingersControl;
  /** Adds the Vocal splitting row after UI sounds when given. */
  vocalSplittingSubtitle?: string;
  onOpenVocalSplitting?: () => void;
  focusedRow: number;
  adjustingRow?: number;
  onFocusRow: (index: number) => void;
  onEditRow?: (index: number) => void;
  onSave: (patch: { music_volume?: number; preview_volume?: number; ui_sfx_volume?: number }) => Promise<void>;
}

export function AudioSection({
  settings,
  singers,
  vocalSplittingSubtitle,
  onOpenVocalSplitting,
  focusedRow,
  adjustingRow = -1,
  onFocusRow,
  onEditRow,
  onSave,
}: AudioSectionProps) {
  const musicVal = Math.round(settings.music_volume * 100);
  const uiVal = Math.round(settings.ui_sfx_volume * 100);
  const previewVal = Math.round(settings.preview_volume * 100);
  const previewRow = 1;
  const singersRow = 2;
  const uiRow = 3;
  const vocalSplittingRow = vocalSplittingSubtitle !== undefined ? uiRow + 1 : -1;

  const handleMusicChange = (val: number) => {
    void onSave({ music_volume: val / 100 });
  };

  const handleUiChange = (val: number) => {
    void onSave({ ui_sfx_volume: val / 100 });
  };

  return (
    <>
      <SettingRow
        label="Music volume"
        focused={focusedRow === 0}
        adjusting={adjustingRow === 0}
        onFocus={() => onFocusRow(0)}
        onClick={() => onEditRow?.(0)}
      >
        <Slider
          value={musicVal}
          min={0}
          max={100}
          step={10}
          label="Music volume"
          focused={focusedRow === 0}
          adjusting={adjustingRow === 0}
          format={(v) => `${v}%`}
          onChange={handleMusicChange}
        />
      </SettingRow>

      <SettingRow
        label="Choosing a song"
        focused={focusedRow === previewRow}
        adjusting={adjustingRow === previewRow}
        onFocus={() => onFocusRow(previewRow)}
        onClick={() => onEditRow?.(previewRow)}
      >
        <Slider
          value={previewVal}
          min={0}
          max={100}
          step={10}
          label="Choosing a song"
          focused={focusedRow === previewRow}
          adjusting={adjustingRow === previewRow}
          format={(v) => (v === 0 ? 'Off' : `${v}%`)}
          onChange={(v) => void onSave({ preview_volume: v / 100 })}
        />
      </SettingRow>

      <SettingRow
        label="Singers"
        focused={focusedRow === singersRow}
        adjusting={adjustingRow === singersRow}
        onFocus={() => onFocusRow(singersRow)}
        onClick={() => onEditRow?.(singersRow)}
      >
        <Slider
          value={Math.round(singers.volume * 100)}
          min={0}
          max={100}
          step={10}
          label="Singers"
          focused={focusedRow === singersRow}
          adjusting={adjustingRow === singersRow}
          format={(v) => (v === 0 ? 'Off' : `${v}%`)}
          onChange={(v) => singers.onChange(v / 100)}
        />
      </SettingRow>

      <SettingRow
        label="UI sounds"
        focused={focusedRow === uiRow}
        adjusting={adjustingRow === uiRow}
        onFocus={() => onFocusRow(uiRow)}
        onClick={() => onEditRow?.(uiRow)}
      >
        <Slider
          value={uiVal}
          min={0}
          max={100}
          step={10}
          label="UI sounds"
          focused={focusedRow === uiRow}
          adjusting={adjustingRow === uiRow}
          format={(v) => (v === 0 ? 'Off' : `${v}%`)}
          onChange={handleUiChange}
        />
      </SettingRow>

      {vocalSplittingSubtitle !== undefined ? (
        <SettingRow
          label="Vocal splitting"
          sub={vocalSplittingSubtitle}
          opens
          focused={focusedRow === vocalSplittingRow}
          onFocus={() => onFocusRow(vocalSplittingRow)}
          onClick={onOpenVocalSplitting}
        />
      ) : null}
    </>
  );
}
