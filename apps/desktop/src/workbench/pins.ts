import { coerce, type FrameSpec } from './address';
import { APPROVED_IDEA_ID, defaultKnobs, type KnobValues, type PrototypeDef } from './registry';

/** A saved frame: a scenario, an idea and its knob values, with an optional label. */
export interface Pin extends FrameSpec {
  id: string;
  label: string;
}

/** The pinned frames of each screen, in row order: one file per screen in pins/<screen>.json. */
export type PinsFile = Record<string, Pin[]>;

/** Served by the dev-only middleware in vite.config.ts, which reads and writes pins/<screen>.json. */
const PINS_URL = '/__workbench/pins';

export async function loadPins(): Promise<PinsFile> {
  const res = await fetch(PINS_URL, { cache: 'no-store' });
  if (!res.ok) throw new Error(`Loading pins failed: ${res.status}`);
  return (await res.json()) as PinsFile;
}

export async function savePins(pins: PinsFile): Promise<void> {
  const res = await fetch(PINS_URL, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(pins),
  });
  if (!res.ok) throw new Error(`Saving pins failed: ${res.status}`);
}

export function newPinId(): string {
  return `p${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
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
const TITLE_W = 300;
const ROW_GAP = 160;
const APART_GAP = 240;
/** The screen that sits in a row apart from the flow. */
const APART_ID = 'settings';

export interface CanvasItem {
  key: string;
  screen: string;
  /** Undefined for the one frame a screen without pins shows. */
  pin?: Pin;
  /** Top-left of the label line. The frame itself starts LABEL_H lower. */
  x: number;
  y: number;
  index: number;
  count: number;
}

export interface CanvasRow {
  screen: string;
  title: string;
  x: number;
  y: number;
  items: CanvasItem[];
}

export interface CanvasLayout {
  rows: CanvasRow[];
  items: CanvasItem[];
  width: number;
  height: number;
  /** The size of every frame in this layout (the window option). */
  frame: { width: number; height: number };
}

export function layoutCanvas(
  protos: PrototypeDef<any>[],
  pins: PinsFile,
  frame: { width: number; height: number }
): CanvasLayout {
  const { width: FRAME_W, height: FRAME_H } = frame;
  const rows: CanvasRow[] = [];
  const items: CanvasItem[] = [];
  let y = MARGIN;
  let previous: PrototypeDef<any> | undefined;
  let width = MARGIN * 2;
  for (const proto of protos) {
    if (previous && (proto.id === APART_ID) !== (previous.id === APART_ID)) y += APART_GAP;
    const list: (Pin | undefined)[] = pins[proto.id]?.length ? pins[proto.id] : [undefined];
    const rowItems = list.map(
      (pin, index): CanvasItem => ({
        key: `${proto.id}/${pin?.id ?? 'default'}`,
        screen: proto.id,
        pin,
        x: MARGIN + TITLE_W + FRAME_GAP + index * (FRAME_W + FRAME_GAP),
        y,
        index,
        count: list.length,
      })
    );
    rows.push({ screen: proto.id, title: proto.title, x: MARGIN, y, items: rowItems });
    items.push(...rowItems);
    width = Math.max(width, MARGIN + TITLE_W + FRAME_GAP + list.length * (FRAME_W + FRAME_GAP) + MARGIN);
    y += LABEL_H + FRAME_H + ROW_GAP;
    previous = proto;
  }
  return { rows, items, width, height: Math.max(y - ROW_GAP + MARGIN, MARGIN * 2), frame: { width: FRAME_W, height: FRAME_H } };
}

/* Pure edits of the pins. Each returns a new file. */

function withScreen(pins: PinsFile, screen: string, list: Pin[]): PinsFile {
  return { ...pins, [screen]: list };
}

export function addPin(pins: PinsFile, screen: string, pin: Pin): PinsFile {
  return withScreen(pins, screen, [...(pins[screen] ?? []), pin]);
}

export function renamePin(pins: PinsFile, screen: string, id: string, label: string): PinsFile {
  const list = pins[screen] ?? [];
  if (!list.some((p) => p.id === id)) return pins;
  return withScreen(pins, screen, list.map((p) => (p.id === id ? { ...p, label } : p)));
}

/** Inserts a copy right after the original. */
export function duplicatePin(pins: PinsFile, screen: string, id: string, newId: string): PinsFile {
  const list = pins[screen] ?? [];
  const at = list.findIndex((p) => p.id === id);
  if (at < 0) return pins;
  const original = list[at];
  const copy: Pin = { ...original, id: newId, knobs: { ...original.knobs } };
  return withScreen(pins, screen, [...list.slice(0, at + 1), copy, ...list.slice(at + 1)]);
}

export function removePin(pins: PinsFile, screen: string, id: string): PinsFile {
  const list = pins[screen] ?? [];
  if (!list.some((p) => p.id === id)) return pins;
  return withScreen(pins, screen, list.filter((p) => p.id !== id));
}

/** Moves a pin so that it sits at index `to` in the list afterwards. */
export function movePin(pins: PinsFile, screen: string, id: string, to: number): PinsFile {
  const list = [...(pins[screen] ?? [])];
  const from = list.findIndex((p) => p.id === id);
  if (from < 0 || from === to) return pins;
  const [pin] = list.splice(from, 1);
  list.splice(Math.min(Math.max(to, 0), list.length), 0, pin);
  return withScreen(pins, screen, list);
}
