import type { GlobalOptions } from '../globalOptions';
import { buildGlobalParams } from '../globalOptions';
import type { FlowScreenKey } from './types';

/*
 * The flow's address: the screen the flow is on, and the song when it is Get Ready. The world comes from the
 * environment, which the global options carry (e.* in the address), so it is not part of the flow's own address.
 */

export interface FlowAddress {
  screen: FlowScreenKey;
  songId?: string;
}

const SCREENS: FlowScreenKey[] = ['main-menu', 'library', 'settings', 'get-ready', 'sing', 'results'];

/** `?workbench=flow` is the flow. */
export function isFlowAddress(search: string): boolean {
  return new URLSearchParams(search).get('workbench') === 'flow';
}

/** Reads the flow's address. Unknown values fall back to the main menu, where the app starts. */
export function parseFlowAddress(search: string): FlowAddress {
  const params = new URLSearchParams(search);
  const screen = SCREENS.find((s) => s === params.get('screen')) ?? 'main-menu';
  const songId = params.get('song') ?? undefined;
  return { screen, songId };
}

export function buildFlowAddress(address: FlowAddress, globals: GlobalOptions): string {
  const params = new URLSearchParams();
  params.set('workbench', 'flow');
  params.set('screen', address.screen);
  if (address.screen === 'get-ready' && address.songId) params.set('song', address.songId);
  return '?' + params.toString() + buildGlobalParams(globals);
}
