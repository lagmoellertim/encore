import React from 'react';
import { SettingRow, Slider } from '../../../design-system/encore';
import type { FullSettings } from '../../../hooks/useSettings';

export interface AudioSectionProps {
  settings: FullSettings;
  focusedRow: number;
  adjustingRow?: number;
  onFocusRow: (index: number) => void;
  onSave: (patch: { music_volume?: number; ui_sfx_volume?: number }) => Promise<void>;
}

export function AudioSection({
  settings,
  focusedRow,
  adjustingRow = -1,
  onFocusRow,
  onSave,
}: AudioSectionProps) {
  const musicVal = Math.round(settings.music_volume * 100);
  const uiVal = Math.round(settings.ui_sfx_volume * 100);

  const handleMusicChange = (val: number) => {
    onSave({ music_volume: val / 100 });
  };

  const handleUiChange = (val: number) => {
    onSave({ ui_sfx_volume: val / 100 });
  };

  return (
    <>
      <SettingRow
        label="Music volume"
        focused={focusedRow === 0}
        adjusting={adjustingRow === 0}
        onFocus={() => onFocusRow(0)}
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
        label="UI sounds"
        focused={focusedRow === 1}
        adjusting={adjustingRow === 1}
        onFocus={() => onFocusRow(1)}
      >
        <Slider
          value={uiVal}
          min={0}
          max={100}
          step={10}
          label="UI sounds"
          focused={focusedRow === 1}
          adjusting={adjustingRow === 1}
          format={(v) => (v === 0 ? 'Off' : `${v}%`)}
          onChange={handleUiChange}
        />
      </SettingRow>
    </>
  );
}
