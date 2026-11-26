import { registerPrototype } from '../../registry';
import { MAIN_MENU_SCENARIOS, type MainMenuScenarioProps } from './scenarios';
import { MainMenuApproved } from './MainMenuApproved';

/*
 * Main menu (doc-38, 2026-11-21): the screen the app opens on, with Sing, Settings and Quit over a wall of the library's
 * covers. The Stage look was chosen from the explorations (Marquee, Split and the card layouts were deleted with their frames).
 */

registerPrototype<MainMenuScenarioProps>({
  id: 'main-menu',
  title: 'Main menu',
  flowOrder: 0,
  scenarios: MAIN_MENU_SCENARIOS,
  ideas: [],
  approved: MainMenuApproved,
});
