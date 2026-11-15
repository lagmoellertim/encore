import { registerPrototype, type IdeaProps } from '../../registry';
import { VALUE_CONTROLS_SCENARIOS, type ValueControlsScenarioProps } from './scenarios';
import { ValueControls } from './ValueControls';

/*
 * Value controls (exploration, 2026-11-15): Left/Right on sliders, steppers and option pickers, tried as Direct
 * (Left/Right always change the value) and Edit mode (A to adjust, the arrows otherwise always move). Not a screen:
 * the winner changes the focus rules (doc-5 §5 rule 3) and the screens that own value rows.
 */

const Direct = (p: IdeaProps<ValueControlsScenarioProps>) => <ValueControls {...p} mode="direct" />;
const EditMode = (p: IdeaProps<ValueControlsScenarioProps>) => <ValueControls {...p} mode="edit" />;

registerPrototype<ValueControlsScenarioProps>({
  id: 'value-controls',
  title: 'Value controls',
  flowOrder: 7,
  scenarios: VALUE_CONTROLS_SCENARIOS,
  ideas: [
    {
      id: 'direct',
      label: 'Direct',
      component: Direct,
      knobs: [{ id: 'leftToSections', label: 'Left on other rows', kind: 'select', options: ['Does nothing', 'From button and toggle rows'], default: 'Does nothing' }],
    },
    {
      id: 'edit-mode',
      label: 'Edit mode',
      component: EditMode,
      knobs: [{ id: 'backWhileAdjusting', label: 'B while adjusting', kind: 'select', options: ['Puts the old value back', 'Keeps the change'], default: 'Puts the old value back' }],
    },
  ],
});
