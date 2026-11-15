import React from 'react';
import { SettingRow } from '../../../design-system/encore';

export interface AboutSectionProps {
  /** The app's version, read by the container from the Tauri app API. */
  version: string;
}

export function AboutSection({ version }: AboutSectionProps) {
  return (
    <>
      <SettingRow
        label="Version"
        detail={`AuraKaraoke ${version}`}
        className="is-text"
      />
    </>
  );
}
