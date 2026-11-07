import React from 'react';
import { SettingRow, Icon } from '../../../design-system';

export interface MicsSectionProps {
  focusedRow: number;
  onFocusRow: (index: number) => void;
}

export function MicsSection({ focusedRow, onFocusRow }: MicsSectionProps) {
  return (
    <>
      <SettingRow
        label="Add a mic"
        opens
        lead={
          <span
            className="w-14 h-14 rounded-full flex items-center justify-center flex-shrink-0"
            style={{ background: 'var(--line-strong)', color: 'var(--ink)' }}
          >
            <Icon name="plus" size={28} />
          </span>
        }
        focused={focusedRow === 0}
        onFocus={() => onFocusRow(0)}
      />
    </>
  );
}
