import type { Scenario } from '../../registry';
import { coverAt } from '../../scenarios/covers';

/* Mock data for the main menu: the library's size and the covers its background is made of. */

export interface MainMenuScenarioProps {
  scenarioId: string;
  songCount: number;
  /** Cover images of the library's songs, which the Stage look fills its background with. Empty: no covers yet. */
  covers: string[];
  appVersion: string;
}

export const MAIN_MENU_SCENARIOS: Scenario<MainMenuScenarioProps>[] = [
  {
    id: 'ready',
    label: '40 songs',
    props: {
      scenarioId: 'ready',
      songCount: 40,
      covers: Array.from({ length: 40 }, (_, i) => coverAt(i)),
      appVersion: '0.4.0',
    },
  },
  {
    id: 'few-covers',
    label: '3 songs',
    props: { scenarioId: 'few-covers', songCount: 3, covers: [0, 7, 13].map((i) => coverAt(i)), appVersion: '0.4.0' },
  },
  {
    id: 'first-run',
    label: 'First launch, nothing set up',
    props: { scenarioId: 'first-run', songCount: 0, covers: [], appVersion: '0.4.0' },
  },
];
