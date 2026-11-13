import type { ComponentType } from 'react';
import { registerPrototype, type IdeaProps } from '../../registry';
import { RESULT_SCENARIOS } from './scenarios';
import { RESULT_KNOBS } from './model';
import { ResultsScreen, type ResultsLayout } from './ResultsScreen';
import { rankedList, cardRow, winnerAndList } from './layouts';
import type { ResultsViewProps } from './props';
import './results.css';

/* Results (bd-p2.29.4): the HTML draft (references/results) ported to React, one idea per layout. */

function idea(layout: ResultsLayout): ComponentType<IdeaProps<ResultsViewProps>> {
  return function ResultsIdea({ knobs, ...view }: IdeaProps<ResultsViewProps>) {
    return <ResultsScreen props={view} knobs={knobs} layout={layout} />;
  };
}

registerPrototype<ResultsViewProps>({
  id: 'results',
  title: 'Results',
  flowOrder: 4,
  scenarios: RESULT_SCENARIOS,
  ideas: [
    { id: 'list', label: 'Ranked list', component: idea(rankedList), knobs: RESULT_KNOBS },
    { id: 'cards', label: 'Card row', component: idea(cardRow), knobs: RESULT_KNOBS },
    { id: 'winner', label: 'Winner and list', component: idea(winnerAndList), knobs: RESULT_KNOBS },
  ],
});
