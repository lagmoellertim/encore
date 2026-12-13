import { Button, HintBar, Overlay, cx, type Hint } from '../../../design-system/encore';
import { useAction } from '../../../input';
import type { Credits } from '../../viewTypes';
import { SCROLL_STEP } from './aboutModel';
import { useCardScroller } from './useCardScroller';
import './about.css';

/*
 * Settings › About › Credits (prototype: workbench whats-new, "Credits"): who made Encore, everyone who sent a
 * change on GitHub (usernames, as of the release), the typefaces and thanks. A or B closes it.
 */

export interface CreditsCardProps {
  credits: Credits;
  onClose: () => void;
}

const SCOPE = 'credits';

export function CreditsCard({ credits, onClose }: CreditsCardProps) {
  const scroller = useCardScroller(credits);
  useAction(
    'move',
    (dir) => (dir === 'up' ? scroller.by(-SCROLL_STEP) : dir === 'down' ? scroller.by(SCROLL_STEP) : undefined),
    { scope: SCOPE }
  );
  useAction('confirm', onClose, { scope: SCOPE });

  const groups: { title: string; wrap?: boolean; people: { name: string; detail?: string }[] }[] = [
    { title: 'Made by', people: credits.made_by.map((name) => ({ name })) },
    ...(credits.contributors.length
      ? [
          {
            title: 'Contributors',
            wrap: true,
            people: credits.contributors.map((name) => ({ name })),
          },
        ]
      : []),
    { title: 'Typefaces', people: credits.typefaces.map((t) => ({ name: t.name, detail: `by ${t.by}` })) },
    { title: 'Thanks to', people: credits.thanks.map((t) => ({ name: t.name, detail: t.detail })) },
  ];

  const hints: Hint[] = [
    ...(scroller.overflows ? [{ action: 'move' as const, label: 'Scroll' }] : []),
    { action: 'confirm', label: 'Done' },
    { action: 'back', label: 'Close' },
  ];

  return (
    <Overlay title="Credits" scope={SCOPE} onClose={onClose} className="enck-about">
      <div className="abt-card is-credits" role="document">
        <header className="abt-card-head">
          <div>
            <h2 className="abt-version">Credits</h2>
          </div>
        </header>
        {scroller.view(
          <div className="abt-credits">
            {groups.map((g) => (
              <section key={g.title} className="abt-credit-group">
                <h3 className="abt-credit-title">{g.title}</h3>
                <div className={cx(g.wrap && 'abt-credit-wrap')}>
                  {g.people.map((person) => (
                    <p key={person.name} className="abt-credit-person">
                      <b>{person.name}</b>
                      {person.detail ? <span>{person.detail}</span> : null}
                    </p>
                  ))}
                </div>
              </section>
            ))}
          </div>
        )}
        <footer className="abt-card-foot">
          <span className="abt-foot-note" />
          <Button variant="primary" size="l" focused onClick={onClose}>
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
