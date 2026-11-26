import { INITIAL_SHELL_STATE, shellReducer } from '../../apps/desktop/src/shell/stateMachine.ts';
import type { ShellAction, ShellState, SingSetup, ResultsData } from '../../apps/desktop/src/shell/types.ts';

/**
 * Unit check for the flow (workbench/flow): a full evening through the app's shell reducer gives the routes
 * the app gives. The flow dispatches these same actions from Library, so this checks the rules it relies on.
 *
 *   node tools/dev-harness/test-flow-evening.ts
 */

function check(name: string, ok: boolean, problems: string[]): void {
  if (!ok) problems.push(name);
}

const problems: string[] = [];
const summary = { id: 'song-0', title: 'Test song', artist: 'Tester' } as const;
const setup = { songId: 'song-0', summary, singers: [], song: undefined } as unknown as SingSetup;
const data = { resultId: 'r1', songId: 'song-0', results: { resultId: 'r1' }, summary } as unknown as ResultsData;

const run = (state: ShellState, action: ShellAction) => shellReducer(state, action);
const navigate = (transition: Extract<ShellAction, { type: 'NAVIGATE' }>['transition']): ShellAction => ({ type: 'NAVIGATE', transition });

// The app opens on the main menu; an evening starts on the Library, one step on.
const LIBRARY = run(INITIAL_SHELL_STATE, navigate({ type: 'SWITCH_TAB', tab: 'library' }));
check('the app opens on the main menu', INITIAL_SHELL_STATE.route.screen === 'main-menu', problems);

let state: ShellState = LIBRARY;
const routes: string[] = [state.route.screen];
const step = (action: ShellAction) => {
  state = run(state, action);
  routes.push(state.route.screen);
};

step(navigate({ type: 'OPEN_GET_READY', songId: 'song-0', summary, from: 'library' }));
step(navigate({ type: 'START_SINGING', setup }));
step(navigate({ type: 'FINISH_SINGING', data }));
step(navigate({ type: 'BACK_TO_LIBRARY' }));
check(
  'a full evening goes Library → Get Ready → Sing → Results → Library',
  routes.join(' > ') === 'library > get-ready > sing > results > library',
  problems
);

state = LIBRARY;
step({ type: 'PUSH_OVERLAY', overlay: 'search' });
step(navigate({ type: 'OPEN_GET_READY', songId: 'song-0', summary, from: 'search' }));
step({ type: 'BACK' });
check('Back from Get Ready opened from search returns to Library with search open', state.route.screen === 'library' && state.overlays[0] === 'search', problems);

state = INITIAL_SHELL_STATE;
step(navigate({ type: 'SWITCH_TAB', tab: 'settings' }));
step({ type: 'BACK' });
check('Back from Settings goes to the main menu', state.route.screen === 'main-menu', problems);
step(navigate({ type: 'SWITCH_TAB', tab: 'library' }));
step({ type: 'BACK' });
check('Back on Library goes to the main menu', state.route.screen === 'main-menu', problems);
step({ type: 'BACK' });
check('Back on the main menu does nothing', state.route.screen === 'main-menu' && state.overlays.length === 0, problems);

state = LIBRARY;
step(navigate({ type: 'START_SINGING', setup }));
check('START_SINGING from Library is refused', state.route.screen === 'library', problems);

if (problems.length > 0) {
  console.error(`Flow evening check failed:\n${problems.map((p) => `  - ${p}`).join('\n')}`);
  process.exit(1);
}
console.log('Flow evening check passed.');
