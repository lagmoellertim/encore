import { registerPrototype, type IdeaProps } from '../../registry';
import { VS_SCENARIOS, type VsScenarioProps } from './scenarios';
import { VocalSplittingPage } from './VocalSplittingPage';

/*
 * Vocal splitting (exploration, 2026-11-17): Settings › Audio › Vocal splitting, from the stem splitting plan after
 * the spike bd-p3.13 (findings: doc-36). The model list with download, Cancel, speed test and the recommendation;
 * Live and Background splitting as the person's choice, with hints and warnings but no lock.
 * Get Ready's side (the guide vocal row while a song is being split) is the idea "Vocal splitting" in get-ready.
 */

const Page = (p: IdeaProps<VsScenarioProps>) => <VocalSplittingPage {...p} />;

registerPrototype<VsScenarioProps>({
  id: 'vocal-splitting',
  title: 'Vocal splitting',
  flowOrder: 9,
  scenarios: VS_SCENARIOS,
  ideas: [{ id: 'settings-page', label: 'Settings page', component: Page, knobs: [] }],
});
