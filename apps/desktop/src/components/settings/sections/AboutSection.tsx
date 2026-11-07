import React, { useState, useEffect } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { SettingRow } from '../../../design-system';

export function AboutSection() {
  const [version, setVersion] = useState('0.1.0');

  useEffect(() => {
    if (isTauri()) {
      getVersion()
        .then((v) => setVersion(v))
        .catch(() => {});
    }
  }, []);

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
