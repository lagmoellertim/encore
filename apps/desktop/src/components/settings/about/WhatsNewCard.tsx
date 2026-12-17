import { useState } from 'react';
import { Button, HintBar, Icon, Overlay, cx, type Hint } from '../../../design-system/encore';
import { useAction } from '../../../input';
import type { Release } from '../../viewTypes';
import { SCROLL_STEP, isNewer, longDate } from './aboutModel';
import { ReleaseNotes } from './ReleaseNotes';
import { useCardScroller } from './useCardScroller';
import './about.css';

/*
 * Settings › About › What's new, on a card over Settings (prototype: workbench whats-new, "Card over About").
 * - Browse: one version at a time, newest on the right. LB/RB (Q/E) or the Older and Newer buttons step through
 *   them, Up/Down scroll. Versions an update would bring are listed too, marked as not installed yet.
 * - Install: opened by Update to …, the notes of everything the update brings, with Not now and Install.
 * Left/Right move between the buttons; A presses the focused one; B or Esc closes.
 */

export interface WhatsNewCardProps {
  mode: 'browse' | 'install';
  /** The running version. */
  current: string;
  /** Every release up to the running one, newest first (the bundled changelog). */
  releases: Release[];
  /** What the update found brings, newest first. Empty without an update or its notes. */
  upcoming: Release[];
  /** The version the update installs (Install). */
  updateVersion?: string | null;
  /** The version Encore was just updated from at this launch, if it was. */
  updatedFrom?: string | null;
  /** Opened from the "Encore is updated" toast: the heading says what it was updated from. */
  fromUpdate?: boolean;
  /** The Install card's note on what happens after Install. */
  installNote?: string;
  onInstall?: () => void;
  onClose: () => void;
}

type Btn = 'older' | 'newer' | 'done' | 'later' | 'install';
const SCOPE = 'whats-new';

export function WhatsNewCard({
  mode,
  current,
  releases,
  upcoming,
  updateVersion,
  updatedFrom,
  fromUpdate = false,
  installNote = 'Encore restarts when it is done.',
  onInstall,
  onClose,
}: WhatsNewCardProps) {
  const install = mode === 'install' && !!updateVersion;
  const pending = upcoming.filter((r) => isNewer(r.version, current));
  // Newest first: the versions an update would bring, then the installed ones.
  const list = [...pending, ...releases.filter((r) => !pending.some((u) => u.version === r.version))];
  const currentAt = Math.max(
    0,
    list.findIndex((r) => r.version === current)
  );
  const [at, setAt] = useState(currentAt);
  const [fb, setFb] = useState<Btn>(install ? 'install' : 'done');
  const notInstalled = (r: Release) => isNewer(r.version, current);
  const release: Release | undefined = install ? undefined : list[at];
  const scroller = useCardScroller(install ? 'install' : release?.version);

  const older = !install && at < list.length - 1;
  const newer = !install && at > 0;
  const step = (d: number) => setAt((i) => Math.max(0, Math.min(list.length - 1, i + d)));

  const buttons: Btn[] = install ? ['later', 'install'] : ['older', 'newer', 'done'];
  const usable = buttons.filter((b) => (b === 'older' ? older : b === 'newer' ? newer : true));
  const focused: Btn = usable.includes(fb) ? fb : install ? 'install' : 'done';
  const press = (b: Btn) => {
    if (b === 'older') step(1);
    else if (b === 'newer') step(-1);
    else if (b === 'install') onInstall?.();
    else onClose();
  };

  useAction(
    'move',
    (dir) => {
      if (dir === 'up') return scroller.by(-SCROLL_STEP);
      if (dir === 'down') return scroller.by(SCROLL_STEP);
      const i = usable.indexOf(focused) + (dir === 'left' ? -1 : 1);
      if (i >= 0 && i < usable.length) setFb(usable[i]);
    },
    { scope: SCOPE }
  );
  useAction('prev', () => step(1), { scope: SCOPE, enabled: !install });
  useAction('next', () => step(-1), { scope: SCOPE, enabled: !install });
  useAction('jumpPrev', () => scroller.page(-1), { scope: SCOPE });
  useAction('jumpNext', () => scroller.page(1), { scope: SCOPE });
  useAction('confirm', () => press(focused), { scope: SCOPE });

  const hints: Hint[] = [
    ...(install ? [] : [{ actions: ['prev', 'next'] as Hint['actions'], label: 'Older · Newer' }]),
    { action: 'move', label: scroller.overflows ? 'Move · Scroll' : 'Move' },
    { action: 'confirm', label: 'Select' },
    { action: 'back', label: 'Close' },
  ];

  const sinceUpdate = !!updatedFrom && !!release && isNewer(release.version, updatedFrom) && !notInstalled(release);
  const overline = install
    ? 'Ready to install'
    : fromUpdate && sinceUpdate
      ? `Updated from ${updatedFrom}`
      : release && notInstalled(release)
        ? 'Not installed yet'
        : "What's new";
  const brings = pending.filter((r) => r.version !== updateVersion).map((r) => r.version);

  return (
    <Overlay title={install ? 'Install update' : "What's new"} scope={SCOPE} onClose={onClose} className="enck-about">
      <div className={cx('abt-card', install ? 'is-install' : 'is-browse')} role="document">
        <header className="abt-card-head">
          <div>
            <div className="enck-overline abt-card-overline">{overline}</div>
            <h2 className="abt-version">Encore {install ? updateVersion : (release?.version ?? current)}</h2>
            <p className="abt-date">
              {install
                ? brings.length
                  ? `You have ${current}. This also brings ${[...brings].reverse().join(' and ')}.`
                  : `You have ${current}`
                : release && notInstalled(release)
                  ? `You have ${current}`
                  : longDate(release?.date ?? null)}
            </p>
          </div>
          {!install ? (
            <div className="abt-pager" aria-label="Versions">
              <button
                type="button"
                className={cx('enc-btn abt-pager-btn', !older && 'is-off', focused === 'older' && 'is-focus')}
                {...(focused === 'older' ? { 'data-focus': '' } : {})}
                onMouseEnter={() => older && setFb('older')}
                onClick={() => step(1)}
                disabled={!older}
              >
                <Icon name="back" size={22} />
                <span>Older</span>
              </button>
              <span className="abt-pager-dots" aria-label={`${list.length - at} of ${list.length}`}>
                {[...list].reverse().map((r, i) => (
                  <i
                    key={r.version}
                    className={cx(list.length - 1 - i === at && 'is-on', notInstalled(r) && 'is-new')}
                  />
                ))}
              </span>
              <button
                type="button"
                className={cx('enc-btn abt-pager-btn', !newer && 'is-off', focused === 'newer' && 'is-focus')}
                {...(focused === 'newer' ? { 'data-focus': '' } : {})}
                onMouseEnter={() => newer && setFb('newer')}
                onClick={() => step(-1)}
                disabled={!newer}
              >
                <span>Newer</span>
                <Icon name="forward" size={22} />
              </button>
            </div>
          ) : null}
        </header>
        {scroller.view(
          install ? (
            pending.length > 1 ? (
              <div className="abt-stack">
                {pending.map((r) => (
                  <div key={r.version} className="abt-stack-release">
                    <div className="abt-stack-title">
                      Encore {r.version} <span>{r.version === updateVersion ? 'The new version' : ''}</span>
                    </div>
                    <ReleaseNotes release={r} />
                  </div>
                ))}
              </div>
            ) : pending.length === 1 ? (
              <ReleaseNotes release={pending[0]} />
            ) : (
              <p className="abt-empty">This version came without notes.</p>
            )
          ) : release ? (
            <ReleaseNotes release={release} />
          ) : (
            <p className="abt-empty">No notes for this version.</p>
          )
        )}
        <footer className="abt-card-foot">
          <span className="abt-foot-note">{install ? installNote : null}</span>
          {install ? (
            <>
              <Button
                variant="secondary"
                size="l"
                focused={focused === 'later'}
                onMouseEnter={() => setFb('later')}
                onClick={onClose}
              >
                Not now
              </Button>
              <Button
                variant="primary"
                size="l"
                focused={focused === 'install'}
                onMouseEnter={() => setFb('install')}
                onClick={onInstall}
              >
                Install {updateVersion}
              </Button>
            </>
          ) : (
            <Button
              variant="primary"
              size="l"
              focused={focused === 'done'}
              onMouseEnter={() => setFb('done')}
              onClick={onClose}
            >
              Done
            </Button>
          )}
        </footer>
      </div>
      <div className="abt-overlay-hints">
        <HintBar hints={hints} />
      </div>
    </Overlay>
  );
}
