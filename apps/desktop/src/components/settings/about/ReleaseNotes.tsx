import { Icon, cx, type IconName } from '../../../design-system/encore';
import type { ChangeGroup, ChangeKind, Release } from '../../viewTypes';

/*
 * One release's notes, as What's new and the Install card show them.
 */

const KIND: Record<ChangeKind, { label: string; icon: IconName }> = {
  breaking: { label: 'Good to know', icon: 'warning' },
  new: { label: 'New', icon: 'star' },
  improved: { label: 'Improved', icon: 'sliders' },
  fixed: { label: 'Fixed', icon: 'check' },
};
/** The headed groups, in order. Breaking changes aren't a group: they are a note above them. */
const ORDER: ChangeKind[] = ['new', 'improved', 'fixed'];

/** One release's notes: the breaking changes as a note on top, then New, Improved and Fixed. */
export function ReleaseNotes({ release }: { release: Release }) {
  const groups = ORDER.map((k) => release.groups.find((g) => g.kind === k)).filter(Boolean) as ChangeGroup[];
  const breaking = release.groups.find((g) => g.kind === 'breaking')?.items ?? [];
  if (!groups.length && !breaking.length) {
    return <p className="abt-empty">Smaller changes and fixes.</p>;
  }
  return (
    <div className="abt-groups">
      {breaking.length ? (
        <div className="abt-breaking" role="note">
          <Icon name="warning" size={24} />
          <div>
            {breaking.map((b) => (
              <p key={b}>{b}</p>
            ))}
          </div>
        </div>
      ) : null}
      {groups.map((g) => (
        <section key={g.kind} className={cx('abt-group', `is-${g.kind}`)}>
          <h3 className="abt-group-title">
            <Icon name={KIND[g.kind].icon} size={24} />
            {KIND[g.kind].label}
          </h3>
          <ul className="abt-items">
            {g.items.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}
