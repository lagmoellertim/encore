import React from 'react';
import { SettingRow, Icon, Notice } from '../../../design-system';
import type { LibraryFolderInfo } from '../../../services/api';

export interface LibrarySectionProps {
  folders: LibraryFolderInfo[];
  focusedRow: number;
  onFocusRow: (index: number) => void;
  scanning: boolean;
  scanCount: number;
  onAddFolder: () => void;
  onRescan: () => void;
  onRemoveFolder: (folder: LibraryFolderInfo) => void;
}

export function formatFolderPath(rawPath: string): {
  parent: string;
  name: string;
  displayPath: string;
} {
  // Normalize home folder
  let p = rawPath.replace(/^\/(Users|home)\/[^/]+/, '~');
  p = p.replace(/^[a-zA-Z]:\\Users\\[^\\]+/, '~');

  const sep = p.includes('\\') ? '\\' : '/';
  const k = p.lastIndexOf(sep);
  if (k < 0) {
    return { parent: '', name: p, displayPath: p };
  }

  const origParent = p.slice(0, k + 1);
  const name = p.slice(k + 1);
  const displayPath = origParent + name;

  let parent = origParent;
  if (parent.length > 28) {
    const isAbs = parent.startsWith(sep);
    const parts = parent.split(sep).filter(Boolean);
    if (parts.length >= 2) {
      const head = (isAbs ? sep : '') + parts.slice(0, 2).join(sep);
      if (head.length < 24) {
        parent = `${head}${sep}…${sep}`;
      } else {
        parent = `${head.slice(0, 18)}…${sep}`;
      }
    } else {
      parent = `${parent.slice(0, 18)}…${sep}`;
    }
  }

  return { parent, name, displayPath };
}

export function LibrarySection({
  folders,
  focusedRow,
  onFocusRow,
  scanning,
  scanCount,
  onAddFolder,
  onRescan,
  onRemoveFolder,
}: LibrarySectionProps) {
  if (folders.length === 0) {
    return (
      <>
        <Notice tone="warn">No song folders yet. Add the folder your songs are in.</Notice>

        <SettingRow
          label="Add folder"
          action
          icon="plus"
          focused={focusedRow === 0}
          onFocus={() => onFocusRow(0)}
          onClick={onAddFolder}
        />

        <SettingRow
          label="Rescan library"
          action
          icon="rotate"
          dimmed={scanning}
          detail={scanning ? `Scanning… ${scanCount.toLocaleString('en')} songs` : undefined}
          focused={focusedRow === 1}
          onFocus={() => onFocusRow(1)}
          onClick={scanning ? undefined : onRescan}
        />
      </>
    );
  }

  return (
    <>
      <div
        className="ah-text-overline"
        style={{
          color: 'var(--ink-muted)',
          padding: '8px 0 4px',
        }}
      >
        Song folders
      </div>

      {folders.map((folder, idx) => {
        const { parent, name } = formatFolderPath(folder.path);
        const isFocused = focusedRow === idx;
        return (
          <SettingRow
            key={folder.path}
            focused={isFocused}
            onFocus={() => onFocusRow(idx)}
            lead={
              <span className="ah-setting-folder-tile">
                <Icon name="folder" size={28} />
              </span>
            }
            label={
              <span className="ah-setting-folder-path">
                {parent ? <span className="dim">{parent}</span> : null}
                {name}
              </span>
            }
            sub={`${folder.song_count.toLocaleString('en')} songs${
              folder.is_default ? ' · Default' : ''
            }`}
          >
            <button
              type="button"
              className="ah-setting-remove"
              aria-label={`Remove folder ${name}`}
              onClick={(e) => {
                e.stopPropagation();
                onRemoveFolder(folder);
              }}
            >
              <Icon name="close" size={24} />
            </button>
          </SettingRow>
        );
      })}

      <SettingRow
        label="Add folder"
        action
        icon="plus"
        focused={focusedRow === folders.length}
        onFocus={() => onFocusRow(folders.length)}
        onClick={onAddFolder}
      />

      <SettingRow
        label="Rescan library"
        action
        icon="rotate"
        dimmed={scanning}
        detail={scanning ? `Scanning… ${scanCount.toLocaleString('en')} songs` : undefined}
        focused={focusedRow === folders.length + 1}
        onFocus={() => onFocusRow(folders.length + 1)}
        onClick={scanning ? undefined : onRescan}
      />
    </>
  );
}
