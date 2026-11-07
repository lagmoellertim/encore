import React from 'react';
import { SettingRow } from '../../../design-system';

export interface LibrarySectionProps {
  focusedRow: number;
  onFocusRow: (index: number) => void;
}

export function LibrarySection({ focusedRow, onFocusRow }: LibrarySectionProps) {
  return (
    <>
      <SettingRow
        label="Add folder"
        action
        icon="plus"
        focused={focusedRow === 0}
        onFocus={() => onFocusRow(0)}
      />
    </>
  );
}
