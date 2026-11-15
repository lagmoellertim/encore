import type { Scenario } from '../../registry';
import type { MicColor } from '../../../design-system/lib';

/* Mock data for the mic color comparison: the mic page of one mic, with the colors other mics already use. */

export interface MicColorScenarioProps {
  scenarioId: string;
  /** The mic whose page is open. */
  mic: number;
  /** Every configured mic and its color; the others' colors are taken. */
  mics: { number: number; color: MicColor }[];
}

export const MIC_COLOR_SCENARIOS: Scenario<MicColorScenarioProps>[] = [
  {
    id: 'four-mics',
    label: '4 mics',
    props: {
      scenarioId: 'four-mics',
      mic: 2,
      mics: [
        { number: 1, color: 'red' },
        { number: 2, color: 'grey' },
        { number: 3, color: 'green' },
        { number: 4, color: 'yellow' },
      ],
    },
  },
  {
    id: 'eight-mics',
    label: '8 mics',
    props: {
      scenarioId: 'eight-mics',
      mic: 5,
      mics: [
        { number: 1, color: 'red' },
        { number: 2, color: 'blue' },
        { number: 3, color: 'green' },
        { number: 4, color: 'yellow' },
        { number: 5, color: 'grey' },
        { number: 6, color: 'purple' },
        { number: 7, color: 'pink' },
        { number: 8, color: 'cyan' },
      ],
    },
  },
];
