import { SettingRow } from '../../../design-system/encore';
import type { IconName } from '../../../design-system/encore';
import type { UpdateAction, UpdateRowModel } from '../updateRow';
import { ABOUT_ROWS, aboutRowIds, type AboutCard } from '../about/aboutRows';

export interface AboutSectionProps {
  /** The app's version, read by the container from the Tauri app API. */
  version: string;
  /** The Updates row, from Rust's update status. Missing: no row (previews without one). */
  update?: UpdateRowModel | null;
  focusedRow?: number;
  onFocusRow?: (index: number) => void;
  /** A on the Updates row. */
  onUpdate?: () => void;
  /** A on What's new, Credits or Licences. */
  onOpen?: (card: AboutCard) => void;
}

const ICONS: Record<Exclude<UpdateAction, null>, IconName> = {
  check: 'rotate',
  install: 'download',
  restart: 'rotate',
  'open-release': 'forward',
};

/*
 * Two groups split by space alone (workbench whats-new): the version, updates and What's new; then Credits and
 * Licences.
 */
export function AboutSection({ version, update, focusedRow = -1, onFocusRow, onUpdate, onOpen }: AboutSectionProps) {
  const ids = aboutRowIds(update);
  const card = (id: AboutCard) => {
    const i = ids.indexOf(id);
    return (
      <SettingRow
        label={ABOUT_ROWS[id].label}
        opens
        focused={focusedRow === i}
        onFocus={() => onFocusRow?.(i)}
        onClick={() => onOpen?.(id)}
      />
    );
  };
  return (
    <>
      <SettingRow label="Version" detail={version} className="is-text" />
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
      {card('whats-new')}
      <div className="enck-about-gap" aria-hidden />
      {card('credits')}
      {card('licences')}
    </>
  );
}
