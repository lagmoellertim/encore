import { SettingRow } from '../../../design-system/encore';
import type { IconName } from '../../../design-system/encore';
import type { UpdateAction, UpdateRowModel } from '../updateRow';

export interface AboutSectionProps {
  /** The app's version, read by the container from the Tauri app API. */
  version: string;
  /** The Updates row, from Rust's update status. Missing: no row (previews without one). */
  update?: UpdateRowModel | null;
  focusedRow?: number;
  onFocusRow?: (index: number) => void;
  /** A on the Updates row. */
  onUpdate?: () => void;
}

const ICONS: Record<Exclude<UpdateAction, null>, IconName> = {
  check: 'rotate',
  install: 'download',
  restart: 'rotate',
  'open-release': 'forward',
};

export function AboutSection({ version, update, focusedRow = -1, onFocusRow, onUpdate }: AboutSectionProps) {
  return (
    <>
      <SettingRow label="Version" detail={`Encore ${version}`} className="is-text" />
      {update &&
        (update.action ? (
          <SettingRow
            label={update.label}
            detail={update.detail || undefined}
            action
            icon={ICONS[update.action]}
            dimmed={update.busy}
            focused={focusedRow === 0}
            onFocus={() => onFocusRow?.(0)}
            onClick={update.busy ? undefined : onUpdate}
          />
        ) : (
          <SettingRow label={update.label} detail={update.detail} className="is-text" />
        ))}
    </>
  );
}
