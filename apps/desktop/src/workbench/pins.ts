import { coerce, type FrameSpec } from './address';
import { APPROVED_IDEA_ID, defaultKnobs, type KnobValues, type PrototypeDef } from './registry';

/** A saved frame: a scenario, an idea and its knob values, with an optional label. */
export interface Pin extends FrameSpec {
  id: string;
  label: string;
}

/** The pinned frames of each screen, in row order: one file per screen in pins/<screen>.json. */
export type PinsFile = Record<string, Pin[]>;

/** Served by the dev-only middleware in vite.config.ts, which reads pins/<screen>.json. Pins are edited by hand (or by an agent), never in the workbench. */
const PINS_URL = '/__workbench/pins';

export async function loadPins(): Promise<PinsFile> {
  const res = await fetch(PINS_URL, { cache: 'no-store' });
  if (!res.ok) throw new Error(`Loading pins failed: ${res.status}`);
  return (await res.json()) as PinsFile;
}

/** What a screen with no pins shows: its first idea and first scenario, with default knobs. */
export function defaultSpec(proto: PrototypeDef<any>): FrameSpec {
  const idea = proto.ideas[0];
  return {
    scenario: proto.scenarios[0]?.id ?? '',
    idea: idea?.id ?? APPROVED_IDEA_ID,
    knobs: defaultKnobs(idea?.knobs ?? []),
  };
}

export function specOf(pin: Pin): FrameSpec {
  return { scenario: pin.scenario, idea: pin.idea, knobs: pin.knobs };
}

export interface ResolvedFrame extends FrameSpec {
  /** Labels for the frame's line above it. */
  scenarioLabel: string;
  ideaLabel: string;
  /** Knobs that differ from their default, as "Label value". */
  changed: string[];
  /** Something in the pin no longer exists. Shown as a warning on the frame. */
  warnings: string[];
  /** The idea is gone, so there is nothing to draw. */
  missing: boolean;
}

/**
 * Checks a frame's saved values against the prototype. Whatever is gone is replaced by the
 * screen's default, so the spec returned is always one the workbench can draw or open.
 */
export function resolveFrame(proto: PrototypeDef<any>, spec: FrameSpec): ResolvedFrame {
  const warnings: string[] = [];
  const scenarioDef = proto.scenarios.find((s) => s.id === spec.scenario);
  if (!scenarioDef) warnings.push(`scenario "${spec.scenario}" no longer exists`);

  const ideaDef = proto.ideas.find((i) => i.id === spec.idea);
  const approved = spec.idea === APPROVED_IDEA_ID && !!proto.approved;
  const missing = !ideaDef && !approved;
  if (missing) warnings.push(`idea "${spec.idea}" no longer exists`);

  const fallback = defaultSpec(proto);
  const scenario = scenarioDef ? spec.scenario : fallback.scenario;
  const idea = missing ? fallback.idea : spec.idea;
  const knobDefs = proto.ideas.find((i) => i.id === idea)?.knobs ?? [];
  const source: KnobValues = missing ? fallback.knobs : spec.knobs;
  if (!missing) {
    for (const id of Object.keys(spec.knobs)) {
      if (!knobDefs.some((k) => k.id === id)) warnings.push(`knob "${id}" no longer exists`);
    }
  }

  const knobs: KnobValues = {};
  for (const knob of knobDefs) {
    const raw = source[knob.id];
    knobs[knob.id] = coerce(knob, raw === undefined ? undefined : String(raw));
  }

  return {
    scenario,
    idea,
    knobs,
    scenarioLabel: scenarioDef?.label ?? scenario,
    ideaLabel: ideaDef?.label ?? (approved ? 'Approved' : idea),
    changed: knobDefs.filter((k) => knobs[k.id] !== k.default).map((k) => `${k.label} ${knobs[k.id]}`),
    warnings,
    missing,
  };
}

/* Canvas layout, in canvas units: a frame is the window's size at zoom 1 (1920 by 1080 for 16:9). */

/** Height of the label line above each frame. */
export const LABEL_H = 72;
export const FRAME_GAP = 56;
const MARGIN = 96;
const ROW_GAP = 160;
const APART_GAP = 240;
/** The screen that sits in a row apart from the flow. */
const APART_ID = 'settings';

/** One frame on a page of the board: a screen's configuration at a place on the canvas. */
export interface CanvasItem {
  key: string;
  screen: string;
  spec: FrameSpec;
  /** The frame's name, shown bold above it. Renamed in the workbench. */
  name: string;
  /** The pin whose captured image stands in for the live screen, while the spec is still that pin's. */
  stillId?: string;
  /** Top-left of the label line. The frame itself starts LABEL_H lower. */
  x: number;
  y: number;
}

export interface CanvasLayout {
  items: CanvasItem[];
  /** The box around every frame, with a margin: what Fit shows. */
  bounds: { x: number; y: number; width: number; height: number };
  /** The size of every frame in this layout (the window option). */
  frame: { width: number; height: number };
}

/** The item a pin stands for, placed at (x, y). Its key is new each time, so a pin can be on a page twice. */
export function itemFromPin(proto: PrototypeDef<any>, pin: Pin | undefined, x: number, y: number, key: string): CanvasItem {
  return {
    key,
    screen: proto.id,
    spec: pin ? specOf(pin) : defaultSpec(proto),
    name: pin?.label || proto.title,
    stillId: pin?.id,
    x,
    y,
  };
}

/** The first page: one row per screen with its pins side by side, as the overview always laid them out. */
export function seedItems(protos: PrototypeDef<any>[], pins: PinsFile, frame: { width: number; height: number }): CanvasItem[] {
  const items: CanvasItem[] = [];
  let y = MARGIN;
  let previous: PrototypeDef<any> | undefined;
  for (const proto of protos) {
    if (previous && (proto.id === APART_ID) !== (previous.id === APART_ID)) y += APART_GAP;
    const list: (Pin | undefined)[] = pins[proto.id]?.length ? pins[proto.id] : [undefined];
    list.forEach((pin, index) => {
      items.push(itemFromPin(proto, pin, MARGIN + index * (frame.width + FRAME_GAP), y, `${proto.id}/${pin?.id ?? 'default'}`));
    });
    y += LABEL_H + frame.height + ROW_GAP;
    previous = proto;
  }
  return items;
}

export function layoutOf(items: CanvasItem[], frame: { width: number; height: number }): CanvasLayout {
  if (items.length === 0) {
    return { items, bounds: { x: 0, y: 0, width: frame.width, height: LABEL_H + frame.height }, frame };
  }
  const x0 = Math.min(...items.map((i) => i.x));
  const y0 = Math.min(...items.map((i) => i.y));
  const x1 = Math.max(...items.map((i) => i.x + frame.width));
  const y1 = Math.max(...items.map((i) => i.y + LABEL_H + frame.height));
  return {
    items,
    bounds: { x: x0 - MARGIN, y: y0 - MARGIN, width: x1 - x0 + MARGIN * 2, height: y1 - y0 + MARGIN * 2 },
    frame,
  };
}
