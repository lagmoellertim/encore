import type { ReactNode } from 'react';
import { ResultCard, ResultHero, ResultRow } from './ResultCard';
import type { ResultsModel } from './model';

/* The three layouts of the review bar. Duets use the ranked list in every layout, as doc-28 says. */

/** Ranked list: the leader row, then full rows, or two columns of small rows; one column per part in a duet. */
export function rankedList(m: ResultsModel): ReactNode {
  const narrow = m.parts > 1;
  const threeParts = m.parts === 3;
  if (m.parts === 1 && m.total === 1) {
    return <div className="rs-center">{m.ordered[0] ? <ResultHero e={m.ordered[0]} /> : null}</div>;
  }
  if (m.parts === 1) {
    const lead = m.ordered[0]?.scored ? m.ordered[0] : null;
    const others = lead ? m.ordered.slice(1) : m.ordered;
    const leader = lead ? <ResultRow e={lead} size="lead" narrow={false} threeParts={false} nobody={m.nobody} /> : null;
    if (others.length <= 3 || (!lead && others.length <= 4)) {
      return (
        <div className="rs-stack">
          {leader}
          {others.map((e) => (
            <ResultRow key={e.mic} e={e} size="full" narrow={false} threeParts={false} nobody={m.nobody} />
          ))}
        </div>
      );
    }
    const half = Math.ceil(others.length / 2);
    return (
      <div className="rs-stack">
        {leader}
        <div className="rs-grid">
          {[others.slice(0, half), others.slice(half)].map((column, c) => (
            <div key={c} className="rs-col">
              {column.map((e) => (
                <ResultRow key={e.mic} e={e} size="sm" narrow={false} threeParts={false} nobody={m.nobody} />
              ))}
            </div>
          ))}
        </div>
      </div>
    );
  }
  return (
    <div className={`rs-grid${threeParts ? ' narrow' : ''}`}>
      {m.byPart.map((list, p) => {
        const many = list.length > 4;
        return (
          <div key={p} className={`rs-col${many ? ' compact' : ''}`}>
            <div className="rs-plabel">{m.partLabels[p]}</div>
            {list.length ? (
              list.map((e, j) => (
                <ResultRow
                  key={e.mic}
                  e={e}
                  size={j === 0 && e.scored ? 'plead' : threeParts ? 'sm' : many ? 'compact' : 'full'}
                  narrow={narrow}
                  threeParts={threeParts}
                  nobody={m.nobody}
                />
              ))
            ) : (
              <div className="rs-nobody">Nobody sang this part</div>
            )}
          </div>
        );
      })}
    </div>
  );
}

/** Card row: one tall card per singer, side by side. */
export function cardRow(m: ResultsModel): ReactNode {
  if (m.parts > 1) return rankedList(m);
  const compact = m.total > 4;
  return (
    <div className="rs-cards">
      {m.ordered.map((e) => (
        <ResultCard key={e.mic} e={e} compact={compact} />
      ))}
    </div>
  );
}

/** Winner and list: the first place as a hero card, the others as small rows beside it. */
export function winnerAndList(m: ResultsModel): ReactNode {
  if (m.parts > 1) return rankedList(m);
  const [first, ...rest] = m.ordered;
  if (!first) return null;
  const compact = rest.length > 4;
  return (
    <div className="rs-winner">
      <ResultHero e={first} />
      <div className={`rs-col${compact ? ' compact' : ''}`}>
        {rest.map((e) => (
          <ResultRow key={e.mic} e={e} size={compact ? 'compact' : 'sm'} narrow={false} threeParts={false} nobody={m.nobody} />
        ))}
      </div>
    </div>
  );
}
