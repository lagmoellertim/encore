import { registerPrototype, type IdeaProps } from '../../registry';
import { SING_SCENARIOS, SING_VIDEOS, type SingWorkbenchProps } from './scenarios';
import { SingApproved } from './SingApproved';
import { micsWith } from '../../environment';
import { mics as micsOf, party } from '../../scenarios';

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

/** The same View with a chosen song video: a frame shape, or none for the blurred cover. */
function VideoIdea({ knobs, ...props }: IdeaProps<SingWorkbenchProps>) {
  const shape = String(knobs.video) as keyof typeof SING_VIDEOS | 'none';
  return <SingScenario {...props} videoUrl={shape === 'none' ? null : SING_VIDEOS[shape]} />;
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
    {
      id: 'video',
      label: 'Song video',
      component: VideoIdea,
      knobs: [{ id: 'video', label: 'Video', kind: 'select', options: ['wide', '4x3', '1x1', 'none'], default: 'wide' }],
    },
  ],
  approved: SingScenario,
  environment: (props, env) => {
    const own = micsOf(props.singers.length);
    const list = micsWith(own, env);
    if (list === own) return props;
    // One singer per mic, named as the party's roster names them, in the scenario's parts.
    const names = party(list.length).slots;
    const parts = Math.max(1, props.parts.length);
    return {
      ...props,
      singers: list.map((m, i) => ({
        micNumber: m.number,
        partIndex: i % parts,
        name: names[i]?.singer ?? `Guest ${m.number}`,
        color: m.color,
      })),
    };
  },
});
