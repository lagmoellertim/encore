import { registerPrototype } from '../../registry';
import { RESULT_SCENARIOS } from './scenarios';
import { micsWith } from '../../environment';
import { mics as micsOf } from '../../scenarios';
import { rankSlots } from './props';
import type { ResultsViewProps } from './props';
import { ResultsView } from '../../../components/results/ResultsView';
import { useFramePaused } from '../../paused';

/*
 * Results (Encore, 2026-11-15): the Results View, fed by the Results scenarios. Canvas frames hold the arrival still.
 */

function ResultsApproved(view: ResultsViewProps) {
  const still = useFramePaused();
  return <ResultsView props={view} still={still} />;
}

registerPrototype<ResultsViewProps>({
  id: 'results',
  title: 'Results',
  flowOrder: 4,
  scenarios: RESULT_SCENARIOS,
  ideas: [],
  approved: ResultsApproved,
  environment: (props, env) => {
    const own = micsOf(props.slots.length);
    const list = micsWith(own, env);
    if (list === own || props.slots.length === 0) return props;
    // One slot per mic: a new mic takes the scores of the slot in its place, and the parts are kept in turn.
    const parts = Math.max(1, props.song.part_names.length);
    const slots = list.map((m, i) => ({
      ...props.slots[i % props.slots.length],
      mic_number: m.number,
      color: m.color,
      part_index: i % parts,
    }));
    return { ...props, slots: rankSlots(slots) };
  },
});
