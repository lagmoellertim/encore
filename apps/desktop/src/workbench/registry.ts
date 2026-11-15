import type { ComponentType } from 'react';
import type { Environment } from './globalOptions';

/** Marker string: scripts/check-release.ts fails the release build if it appears in the bundle. */
export const WORKBENCH_MARKER = 'ENCORE_WORKBENCH_DEV_ONLY';

export type KnobValue = number | string | boolean;
export type KnobValues = Record<string, KnobValue>;

interface KnobBase<K extends string, V extends KnobValue> {
  id: string;
  label: string;
  kind: K;
  default: V;
}

export interface NumberKnob extends KnobBase<'number', number> {
  min: number;
  max: number;
  step?: number;
}
export interface SelectKnob extends KnobBase<'select', string> {
  options: string[];
}
export type ToggleKnob = KnobBase<'toggle', boolean>;
export type TextKnob = KnobBase<'text', string>;
export type Knob = NumberKnob | SelectKnob | ToggleKnob | TextKnob;

/** A scenario is the data: its props must fit the View's props, or tsc fails. */
export interface Scenario<P> {
  id: string;
  label: string;
  props: P;
}

/** What an idea's component receives: the scenario's props plus the current knob values. */
export type IdeaProps<P> = P & { knobs: KnobValues };

/** An idea is the design: its own component and the knobs it offers. */
export interface Idea<P> {
  id: string;
  label: string;
  component: ComponentType<IdeaProps<P>>;
  knobs: Knob[];
}

export interface PrototypeDef<P> {
  id: string;
  title: string;
  /** Position in the flow: Library, Search, Get Ready, Sing, Results. */
  flowOrder: number;
  scenarios: Scenario<P>[];
  ideas: Idea<P>[];
  /** The screen's real View, once it has one. Listed as the idea "Approved". */
  approved?: ComponentType<P>;
  /**
   * How the environment changes the scenario's props (mics, songs, singer names). Return the same object when the
   * environment leaves them alone: a frame whose props changed shows the env tag on the canvas.
   */
  environment?: (props: P, env: Environment) => P;
}

export const APPROVED_IDEA_ID = 'approved';

const prototypes: PrototypeDef<any>[] = [];

export function registerPrototype<P>(def: PrototypeDef<P>): void {
  const at = prototypes.findIndex((p) => p.id === def.id);
  if (at >= 0) prototypes[at] = def;
  else prototypes.push(def);
}

export function getPrototypes(): PrototypeDef<any>[] {
  return [...prototypes].sort((a, b) => a.flowOrder - b.flowOrder);
}

export function defaultKnobs(knobs: Knob[]): KnobValues {
  const out: KnobValues = {};
  for (const k of knobs) out[k.id] = k.default;
  return out;
}
