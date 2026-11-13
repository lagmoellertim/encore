import type { FlowScreen, FlowScreenKey } from '../types';

/*
 * The flow's screens: each file in this folder exports `screen`, and the loader below picks them up, so a screen
 * subtask adds a file and edits no shared one. A route with no file shows an "isn't connected yet" card.
 */
const modules = import.meta.glob<{ screen: FlowScreen }>('./*.tsx', { eager: true });

export const FLOW_SCREENS: Partial<Record<FlowScreenKey, FlowScreen>> = {};
for (const module of Object.values(modules)) {
  FLOW_SCREENS[module.screen.route] = module.screen;
}
