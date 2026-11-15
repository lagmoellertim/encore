import { registerPrototype, type IdeaProps } from '../../registry';
import { MIC_COLOR_SCENARIOS, type MicColorScenarioProps } from './scenarios';
import { MicColorPage } from './MicColorPage';

/*
 * Mic color (exploration, 2026-11-15): picking a mic's color on its Settings page. Today's ‹ › arrows against a
 * strip of all colors and a small grid that opens on A. All follow the edit mode (decision bd-dvh).
 */

const Arrows = (p: IdeaProps<MicColorScenarioProps>) => <MicColorPage {...p} look="arrows" />;
const Row = (p: IdeaProps<MicColorScenarioProps>) => <MicColorPage {...p} look="row" />;
const Grid = (p: IdeaProps<MicColorScenarioProps>) => <MicColorPage {...p} look="grid" />;

registerPrototype<MicColorScenarioProps>({
  id: 'mic-color',
  title: 'Mic color',
  flowOrder: 8,
  scenarios: MIC_COLOR_SCENARIOS,
  ideas: [
    { id: 'arrows', label: 'Arrows (today)', component: Arrows, knobs: [] },
    {
      id: 'swatch-row',
      label: 'Swatch row',
      component: Row,
      knobs: [{ id: 'names', label: 'Color name', kind: 'select', options: ['Always', 'Focused one only'], default: 'Always' }],
    },
    { id: 'swatch-grid', label: 'Swatch grid', component: Grid, knobs: [] },
  ],
});
