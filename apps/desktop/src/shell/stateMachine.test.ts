import assert from 'node:assert';
import { INITIAL_SHELL_STATE, shellReducer } from './stateMachine.ts';
import type { OverlayId, ShellAction, ShellState, TabRoute } from './types.ts';

const tab = (to: TabRoute): ShellAction => ({ type: 'NAVIGATE', transition: { type: 'SWITCH_TAB', tab: to } });
const run = (state: ShellState, ...actions: ShellAction[]) => actions.reduce(shellReducer, state);

// The app opens on the main menu.
assert.deepStrictEqual(INITIAL_SHELL_STATE.route, { screen: 'main-menu' });

// Library and Settings open from it.
assert.strictEqual(run(INITIAL_SHELL_STATE, tab('library')).route.screen, 'library');
assert.strictEqual(run(INITIAL_SHELL_STATE, tab('settings')).route.screen, 'settings');

// Back on the main menu does nothing: it is the root.
assert.strictEqual(run(INITIAL_SHELL_STATE, { type: 'BACK' }), INITIAL_SHELL_STATE);

// Back on Library and on Settings goes to the main menu.
assert.strictEqual(run(INITIAL_SHELL_STATE, tab('library'), { type: 'BACK' }).route.screen, 'main-menu');
assert.strictEqual(run(INITIAL_SHELL_STATE, tab('settings'), { type: 'BACK' }).route.screen, 'main-menu');

// Back on Get songs still goes to the Library.
assert.strictEqual(
  run(INITIAL_SHELL_STATE, tab('library'), tab('get-songs'), { type: 'BACK' }).route.screen,
  'library'
);

// Back pops an open overlay before it leaves the Library.
const searching = run(INITIAL_SHELL_STATE, tab('library'), { type: 'PUSH_OVERLAY', overlay: 'search' });
const closed = run(searching, { type: 'BACK' });
assert.strictEqual(closed.route.screen, 'library');
assert.deepStrictEqual(closed.overlays, []);
assert.strictEqual(run(closed, { type: 'BACK' }).route.screen, 'main-menu');

// The Library opens on a named shelf, so a toast can open the Downloads shelf.
const toShelf = run(INITIAL_SHELL_STATE, {
  type: 'NAVIGATE',
  transition: { type: 'SWITCH_TAB', tab: 'library', shelf: 'downloads' },
});
assert.deepStrictEqual(toShelf.route, { screen: 'library', shelf: 'downloads' });
assert.deepStrictEqual(run(INITIAL_SHELL_STATE, tab('library')).route, { screen: 'library' });

// There is no downloads overlay any more.
const overlayIds: OverlayId[] = ['search', 'players', 'confirm'];
// @ts-expect-error 'downloads' is not an overlay id
const noDownloads: OverlayId = 'downloads';
void overlayIds;
void noDownloads;
