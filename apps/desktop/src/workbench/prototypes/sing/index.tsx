import { registerPrototype, type IdeaProps } from '../../registry';
import { SING_SCENARIOS, type SingWorkbenchProps } from './scenarios';
import { SingApproved } from './SingApproved';

/*
 * Sing (bd-p2.30.7): the SingView as the Approved entry, playing a scripted song. The position idea draws the
 * same View at a position chosen with a knob, for scrubbing through a scenario.
 */

/** Keyed by scenario, so a new scenario starts from its own song and position. */
function SingScenario(props: SingWorkbenchProps) {
  return <SingApproved key={props.scenarioKey} {...props} />;
}

function PositionIdea({ knobs, ...props }: IdeaProps<SingWorkbenchProps>) {
  return <SingScenario {...props} positionMs={Number(knobs.seconds) * 1000} />;
}

registerPrototype<SingWorkbenchProps>({
  id: 'sing',
  title: 'Sing',
  flowOrder: 3,
  scenarios: SING_SCENARIOS,
  ideas: [
    {
      id: 'position',
      label: 'Position',
      component: PositionIdea,
      knobs: [{ id: 'seconds', label: 'Position (s)', kind: 'number', min: 0, max: 70, step: 1, default: 25 }],
    },
  ],
  approved: SingScenario,
});
