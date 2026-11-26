import React from 'react';
import { Notice, PluginTile, SettingRow, StateChip } from '../../../design-system/encore';
import type { PluginInfo } from '../../viewTypes';
import { isOn } from '../usePluginsSection';

/* Settings › Plugins, the list: every installed plugin with its state, then Install plugin, Check again and
 * Open plugins folder. */

export function pluginRowSub(p: PluginInfo): string {
  const r = p.readiness;
  if (r && !r.ready && r.message) {
    return r.progress != null ? `${r.message} · ${Math.round(r.progress * 100)}%` : r.message;
  }
  return p.message || `Version ${p.version}`;
}

export interface PluginsSectionProps {
  plugins: PluginInfo[];
  focusedRow: number;
  onFocusRow: (index: number) => void;
  onOpenPlugin: (id: string) => void;
  onInstall: () => void;
  onRescan: () => void;
  onOpenFolder: () => void;
}

export function PluginsSection({
  plugins,
  focusedRow,
  onFocusRow,
  onOpenPlugin,
  onInstall,
  onRescan,
  onOpenFolder,
}: PluginsSectionProps) {
  const n = plugins.length;
  return (
    <>
      {n === 0 ? (
        <Notice tone="info">No plugins yet. Plugins add things to the app, like places to get songs.</Notice>
      ) : (
        <div className="enck-overline">Installed</div>
      )}
      {plugins.map((p, i) => (
        <SettingRow
          key={p.id}
          focused={focusedRow === i}
          onFocus={() => onFocusRow(i)}
          onClick={() => onOpenPlugin(p.id)}
          lead={<PluginTile name={p.name} icon={p.icon} quiet={!isOn(p)} />}
          label={p.name}
          sub={pluginRowSub(p)}
          detail={<StateChip state={p.state} />}
          opens
        />
      ))}
      {n ? <div className="enck-plugin-gap" /> : null}
      <SettingRow
        label="Install plugin"
        sub="Choose a zip with a keyboard and mouse"
        action
        icon="plus"
        focused={focusedRow === n}
        onFocus={() => onFocusRow(n)}
        onClick={onInstall}
      />
      <SettingRow
        label="Check again"
        action
        icon="rotate"
        focused={focusedRow === n + 1}
        onFocus={() => onFocusRow(n + 1)}
        onClick={onRescan}
      />
      <SettingRow
        label="Open plugins folder"
        action
        icon="folder"
        focused={focusedRow === n + 2}
        onFocus={() => onFocusRow(n + 2)}
        onClick={onOpenFolder}
      />
    </>
  );
}
