import { buildGlobalParams, type GlobalOptions } from './globalOptions';
import {
  APPROVED_IDEA_ID,
  defaultKnobs,
  getPrototypes,
  type Knob,
  type KnobValue,
  type KnobValues,
  type PrototypeDef,
} from './registry';

/** One configuration of a screen: a scenario, an idea and that idea's knob values. */
export interface FrameSpec {
  scenario: string;
  idea: string;
  knobs: KnobValues;
}

/** One workbench configuration in focus mode: exactly what the address holds. */
export interface WorkbenchState extends FrameSpec {
  screen: string;
}

/** Pan and zoom of the canvas: the canvas point (x, y) sits at the top-left of the viewport, scaled by z. */
export interface CanvasView {
  x: number;
  y: number;
  z: number;
}

const KNOB_PREFIX = 'k.';

export function ideaKnobs(proto: PrototypeDef<any>, ideaId: string): Knob[] {
  return proto.ideas.find((i: { id: string }) => i.id === ideaId)?.knobs ?? [];
}

export function ideaIds(proto: PrototypeDef<any>): string[] {
  const ids = proto.ideas.map((i: { id: string }) => i.id);
  if (proto.approved) ids.push(APPROVED_IDEA_ID);
  return ids;
}

/** A knob's value from its address text (or its default), clamped to what the knob allows. */
export function coerce(knob: Knob, raw: string | undefined): KnobValue {
  if (raw === undefined) return knob.default;
  switch (knob.kind) {
    case 'number': {
      const n = Number(raw);
      if (!Number.isFinite(n)) return knob.default;
      return Math.min(knob.max, Math.max(knob.min, n));
    }
    case 'select':
      return knob.options.includes(raw) ? raw : knob.default;
    case 'toggle':
      return raw === 'true' || raw === '1';
    case 'text':
      return raw;
  }
}

/** Reads the address and fills in anything missing or unknown with the first choice or the default. */
export function parseAddress(search: string): WorkbenchState | null {
  const protos = getPrototypes();
  if (protos.length === 0) return null;
  const params = new URLSearchParams(search);
  const proto = protos.find((p) => p.id === params.get('workbench')) ?? protos[0];
  const scenario =
    proto.scenarios.find((s: { id: string }) => s.id === params.get('scenario'))?.id ??
    proto.scenarios[0]?.id ??
    '';
  const ids = ideaIds(proto);
  const requested = params.get('idea');
  const idea = requested && ids.includes(requested) ? requested : ids[0] ?? '';
  const knobs: KnobValues = {};
  for (const knob of ideaKnobs(proto, idea)) {
    knobs[knob.id] = coerce(knob, params.get(KNOB_PREFIX + knob.id) ?? undefined);
  }
  return { screen: proto.id, scenario, idea, knobs };
}

export function buildAddress(state: WorkbenchState, globals: GlobalOptions): string {
  const params = new URLSearchParams();
  params.set('workbench', state.screen);
  params.set('scenario', state.scenario);
  params.set('idea', state.idea);
  for (const [id, value] of Object.entries(state.knobs)) params.set(KNOB_PREFIX + id, String(value));
  return '?' + params.toString() + buildGlobalParams(globals);
}

/**
 * Whether the address shows the overview (the canvas): `/`, `?workbench` with no screen, or any address
 * without a screen. A `pin=` address always opens its frame, so it is not the overview.
 */
export function isCanvasAddress(search: string): boolean {
  const params = new URLSearchParams(search);
  if (params.get('pin')) return false;
  return !params.get('workbench');
}

/** `pin=<id>` opens a pinned frame in focus mode. Its configuration is read from the screen's pins file once it loads. */
export function parsePinParam(search: string): string | null {
  return new URLSearchParams(search).get('pin') || null;
}

/** `chrome=0` shows the frame alone, with no top bar and no panel, for captures. */
export function isChromeless(search: string): boolean {
  return new URLSearchParams(search).get('chrome') === '0';
}

export function parseCanvasView(search: string): CanvasView | null {
  const raw = new URLSearchParams(search).get('view');
  if (!raw) return null;
  const [x, y, z] = raw.split(',').map(Number);
  if (![x, y, z].every((n) => Number.isFinite(n)) || !(z > 0)) return null;
  return { x, y, z };
}

export function buildCanvasAddress(view: CanvasView | null, globals: GlobalOptions): string {
  const round = (n: number, digits: number) => Math.round(n * 10 ** digits) / 10 ** digits;
  const head = view ? `?workbench&view=${round(view.x, 1)},${round(view.y, 1)},${round(view.z, 4)}` : '?workbench';
  return head + buildGlobalParams(globals);
}

/** The state after the player picks another screen: its first scenario and idea, default knobs. */
export function withScreen(screen: string): WorkbenchState {
  return parseAddress(`?workbench=${encodeURIComponent(screen)}`)!;
}

/** The state after the player picks another idea: that idea's default knobs. */
export function withIdea(state: WorkbenchState, idea: string): WorkbenchState {
  const proto = getPrototypes().find((p) => p.id === state.screen)!;
  return { ...state, idea, knobs: defaultKnobs(ideaKnobs(proto, idea)) };
}
