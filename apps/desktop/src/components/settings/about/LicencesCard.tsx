import { useEffect, useRef, useState } from 'react';
import { Button, HintBar, Overlay, cx, type Hint } from '../../../design-system/encore';
import { useAction } from '../../../input';
import type { Licences } from '../../viewTypes';
import { SCROLL_STEP } from './aboutModel';
import { useCardScroller } from './useCardScroller';
import './about.css';

/*
 * Settings › About › Licences (prototype: workbench whats-new, "Licences"): the licences on the left with how many
 * components use each; the chosen one on the right with its components, their copyright lines and the full text.
 * Up/Down pick a licence (hover only moves the ring, a click picks); Right or A moves into the text to scroll it,
 * Left goes back; LT/RT (PgUp/PgDn) scroll a page. B or Esc closes.
 */

export interface LicencesCardProps {
  /** Null while it loads. */
  licences: Licences | null;
  onClose: () => void;
}

const SCOPE = 'licences';

export function LicencesCard({ licences, onClose }: LicencesCardProps) {
  const groups = licences?.groups ?? [];
  const [sel, setSel] = useState(0);
  const [ring, setRing] = useState(0);
  const [zone, setZone] = useState<'list' | 'text'>('list');
  const lic = groups[sel];
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    listRef.current?.children[ring]?.scrollIntoView({ block: 'nearest' });
  }, [ring]);
  const scroller = useCardScroller(`${sel}-${groups.length}`);
  const pick = (i: number) => {
    setRing(i);
    setSel(i);
  };

  useAction(
    'move',
    (dir) => {
      if (zone === 'text') {
        if (dir === 'up') scroller.by(-SCROLL_STEP);
        else if (dir === 'down') scroller.by(SCROLL_STEP);
        else if (dir === 'left') setZone('list');
        return;
      }
      if (dir === 'up') pick(Math.max(0, ring - 1));
      else if (dir === 'down') pick(Math.min(groups.length - 1, ring + 1));
      else if (dir === 'right' && scroller.overflows) setZone('text');
    },
    { scope: SCOPE }
  );
  useAction('jumpPrev', () => scroller.page(-1), { scope: SCOPE });
  useAction('jumpNext', () => scroller.page(1), { scope: SCOPE });
  useAction(
    'confirm',
    () => {
      if (zone !== 'list') return;
      if (ring !== sel) pick(ring);
      else if (scroller.overflows) setZone('text');
    },
    { scope: SCOPE }
  );

  const hints: Hint[] =
    zone === 'text'
      ? [
          { action: 'move', label: 'Scroll' },
          { action: 'back', label: 'Close' },
        ]
      : [
          { action: 'move', label: 'Move' },
          ...(ring !== sel
            ? [{ action: 'confirm' as const, label: 'Show' }]
            : scroller.overflows
              ? [{ action: 'confirm' as const, label: 'Read' }]
              : []),
          { action: 'back', label: 'Close' },
        ];

  const total = new Set(groups.flatMap((g) => g.components.map((c) => c.name))).size;

  return (
    <Overlay title="Licences" scope={SCOPE} onClose={onClose} className="enck-about">
      <div className="abt-card is-browse is-licences" role="document">
        <header className="abt-card-head">
          <div>
            <h2 className="abt-version">Licences</h2>
            <p className="abt-date">
              {licences
                ? `Encore ${licences.own_copyright.replace(/^Copyright \(c\) /, '© ')}, free software under the ${licences.own_licence} licence. It uses ${total} components under these licences.`
                : 'Loading…'}
            </p>
          </div>
        </header>
        <div className="abt-lic">
          <div ref={listRef} className="abt-lic-list" role="listbox" aria-label="Licences">
            {groups.map((g, i) => (
              <button
                key={g.id}
                type="button"
                role="option"
                aria-selected={i === sel}
                className={cx(
                  'enc-btn abt-lic-row',
                  i === sel && 'is-current',
                  zone === 'list' && i === ring && 'is-focus'
                )}
                {...(zone === 'list' && i === ring ? { 'data-focus': '' } : {})}
                onPointerEnter={() => setRing(i)}
                onClick={() => {
                  setZone('list');
                  pick(i);
                }}
              >
                <b>{g.name}</b>
                <span>{g.components.length}</span>
              </button>
            ))}
          </div>
          <div className={cx('abt-lic-detail', zone === 'text' && 'is-focus')}>
            {lic ? (
              <>
                <h3 className="abt-licence-name">
                  {lic.name}
                  <span>{lic.components.length === 1 ? '1 component' : `${lic.components.length} components`}</span>
                </h3>
                {scroller.view(
                  <div>
                    <ul className="abt-components">
                      {lic.components.map((c) => (
                        <li key={c.name}>
                          <b>{c.name}</b>
                          {c.version ? ` ${c.version}` : ''}
                          {c.copyright ? <span> · {c.copyright}</span> : null}
                        </li>
                      ))}
                    </ul>
                    {lic.texts.map((text, i) => (
                      <div key={i}>
                        {lic.texts.length > 1 ? (
                          <p className="abt-text-title">{lic.name.split(' or ')[i] ?? lic.name}</p>
                        ) : null}
                        <div className="abt-licence-text">{text.trim()}</div>
                      </div>
                    ))}
                  </div>
                )}
              </>
            ) : null}
          </div>
        </div>
        <footer className="abt-card-foot">
          <span className="abt-foot-note" />
          <Button variant="primary" size="l" onClick={onClose}>
            Done
          </Button>
        </footer>
      </div>
      <div className="abt-overlay-hints">
        <HintBar hints={hints} />
      </div>
    </Overlay>
  );
}
