import type { GlobalOptions } from '../globalOptions';
import { buildGlobalParams } from '../globalOptions';
import type { WorldId } from './world';
import type { FlowScreenKey } from './types';

/** The flow's address: the world, the screen the flow is on, and the song when it is Get Ready. */
export interface FlowAddress {
  worldId: WorldId;
  screen: FlowScreenKey;
  songId?: string;
}

const WORLD_IDS: WorldId[] = ['default', 'big', 'solo', 'party', 'empty'];
const SCREENS: FlowScreenKey[] = ['library', 'search', 'settings', 'get-ready', 'sing', 'results'];

/** `?workbench=flow` is the flow. */
export function isFlowAddress(search: string): boolean {
  return new URLSearchParams(search).get('workbench') === 'flow';
}

/** Reads the flow's address. Unknown values fall back to the Default world on Library. */
export function parseFlowAddress(search: string): FlowAddress {
  const params = new URLSearchParams(search);
  const worldId = WORLD_IDS.find((w) => w === params.get('world')) ?? 'default';
  const screen = SCREENS.find((s) => s === params.get('screen')) ?? 'library';
  const songId = params.get('song') ?? undefined;
  return { worldId, screen, songId };
}

export function buildFlowAddress(address: FlowAddress, globals: GlobalOptions): string {
  const params = new URLSearchParams();
  params.set('workbench', 'flow');
  params.set('world', address.worldId);
  params.set('screen', address.screen);
  if (address.screen === 'get-ready' && address.songId) params.set('song', address.songId);
  return '?' + params.toString() + buildGlobalParams(globals);
}
