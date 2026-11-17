import { registerPrototype } from '../../registry';
import { VS_SCENARIOS, type VsScenarioProps } from './scenarios';
import { VocalSplittingPage } from './VocalSplittingPage';

/*
 * Vocal splitting (doc-37, approved): Settings › Audio › Vocal splitting View wrapped with a mock
 * simulation of model downloads, speed tests and settings state.
 * Get Ready's side (the guide vocal row while a song is being split) lives in get-ready.
 */

registerPrototype<VsScenarioProps>({
  id: 'vocal-splitting',
  title: 'Vocal splitting',
  flowOrder: 9,
  scenarios: VS_SCENARIOS,
  ideas: [],
  approved: VocalSplittingPage,
});
