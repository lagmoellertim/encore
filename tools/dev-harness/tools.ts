import * as fs from 'node:fs';
import * as path from 'node:path';
import { appController } from './app-controller.ts';
export type { AppStartOptions } from './types.ts';
import type {
  AppStartOptions,
  AppStartResult,
  AppStatusResult,
  Element,
  InjectPitchOptions,
  LogsOptions,
  LogsResult,
  PressOptions,
  PressPadOptions,
  ScreenInfo,
  Target,
} from './types.ts';

export { appController };

const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

export const appStart = (options: AppStartOptions = {}): Promise<AppStartResult> => appController.start(options);
export const appRestart = (options: AppStartOptions = {}): Promise<AppStartResult> => appController.restart(options);
export const appStop = async () => ({ exit_code: await appController.stop() });
export const appStatus = (): AppStatusResult => appController.status();
export const getLogs = (options: LogsOptions = {}): LogsResult => appController.getLogs(options);

async function inspect<T = any>(method: string, params: Record<string, unknown> = {}): Promise<T> {
  await appController.running();
  return appController.inspect<T>(method, params);
}

async function command<T = any>(cmd: string, args?: Record<string, unknown>, timeoutMs?: number): Promise<T> {
  await appController.running();
  return appController.command<T>(cmd, args, timeoutMs);
}

const input = (...events: Record<string, unknown>[]) => inspect('input', { events });

/** Everything on the screen, from back to front. */
export async function elements(): Promise<{ viewport: [number, number]; elements: Element[] }> {
  return (await inspect<{ tree: any }>('tree')).tree;
}

export async function screenshot(save_to?: string): Promise<{ saved_to: string; size_bytes: number }> {
  const file = path.resolve(save_to ?? `target/dev-harness/screenshot_${Date.now()}.png`);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.rmSync(file, { force: true });
  await inspect('snap', { path: file });
  return { saved_to: file, size_bytes: fs.statSync(file).size };
}

/** Whether `e` can be seen in the window. */
function seen(e: Element, [w, h]: [number, number]): boolean {
  if (!e.rect || (e.layerOpacity ?? 1) < 0.01) return false;
  const [x, y, ew, eh] = e.rect;
  return ew > 0 && eh > 0 && x < w && y < h && x + ew > 0 && y + eh > 0;
}

/** Finds the point: the middle of the element with that key, or of the frontmost one that shows the text. */
async function pointFor(t: Target): Promise<{ x: number; y: number; target?: string }> {
  if (!t.selector && !t.text) {
    if (t.x === undefined || t.y === undefined)
      throw new Error('Give a selector (the key of an element), a text, or x and y');
    return { x: t.x, y: t.y };
  }
  const { viewport, elements: all } = await elements();
  const shown = all.filter((e) => seen(e, viewport));
  const found = t.selector
    ? shown.find((e) => e.key === t.selector || e.testId === t.selector)
    : (shown.findLast((e) => e.text?.trim() === t.text) ?? shown.findLast((e) => e.text?.includes(t.text!)));
  if (!found?.rect)
    throw new Error(`Nothing on the screen ${t.selector ? 'has the key' : 'says'} "${t.selector ?? t.text}"`);
  const [x, y, w, h] = found.rect;
  return { x: Math.round(x + w / 2), y: Math.round(y + h / 2), target: found.key ?? found.path };
}

/** Moves the mouse, so the app switches to mouse mode; what is under it reacts as it does for a person. */
export async function moveMouse(t: Target): Promise<{ ok: boolean; x: number; y: number; target?: string }> {
  const p = await pointFor(t);
  // Two steps, like a real mouse: the first tells where it was
  await input({ t: 0, type: 'move', x: Math.max(0, p.x - 24), y: Math.max(0, p.y - 24) });
  await input({ t: 0, type: 'move', x: p.x, y: p.y });
  return { ok: true, ...p };
}

export const hover = moveMouse;

export async function click(t: Target): Promise<{ ok: boolean; message: string }> {
  try {
    const { x, y, target } = await moveMouse(t);
    await input({ t: 0, type: 'down', x, y });
    await input({ t: 0, type: 'up', x, y });
    return { ok: true, message: `Clicked (${x}, ${y})${target ? `, ${target}` : ''}` };
  } catch (e: any) {
    return { ok: false, message: e.message };
  }
}

/** Waits until nothing moves any more, up to 1.5 s. Some screens never rest: the menu's covers drift. */
export async function settle(wait_ms = 300): Promise<{ ok: boolean }> {
  await sleep(wait_ms);
  for (let t = 0; t < 1500; t += 50) {
    if (!(await elements().then((s: any) => s.animating))) break;
    await sleep(50);
  }
  return { ok: true };
}

/** Turns the mouse wheel over a point. Positive delta_y scrolls down. */
export async function wheel(t: Target & { delta_y: number }): Promise<{ ok: boolean }> {
  const { x, y } = await pointFor(t);
  await input({ t: 0, type: 'wheel', x, y, dx: 0, dy: -t.delta_y });
  return { ok: true };
}

export async function resizeWindow(width: number, height: number) {
  const r = await inspect('window.resize', { width, height });
  return { ok: true, viewport: { width: r.width as number, height: r.height as number } };
}

/** Polls `check` until it returns a truthy value; use instead of sleeping a fixed time. */
export async function waitFor<T>(
  what: string,
  check: () => Promise<T>,
  timeoutMs = 10000,
  intervalMs = 100
): Promise<T> {
  const start = Date.now();
  for (;;) {
    const result = await check();
    if (result) return result;
    if (Date.now() - start > timeoutMs) throw new Error(`Timed out after ${timeoutMs}ms waiting for ${what}`);
    await sleep(intervalMs);
  }
}

const HELD: Record<string, string> = { Shift: 'shift', Control: 'ctrl', Alt: 'alt', Meta: 'logo' };
const NAMED =
  /^(Arrow(Up|Down|Left|Right)|Enter|Escape|Tab|Backspace|Delete|Home|End|Insert|Page(Up|Down)|Space|F\d+)$/;

/** Presses keys one after another. "Control+f" holds keys together; other words, like "queen", are typed. */
export async function press({ keys, repeat = 1, delay_ms = 50 }: PressOptions) {
  for (let i = 0; i < Math.max(1, repeat); i++) {
    for (const key of keys) {
      const parts = key.length > 1 && key.includes('+') ? key.split('+') : [key];
      const name = parts.pop()!;
      const held = Object.fromEntries(parts.map((p) => [HELD[p] ?? p.toLowerCase(), true]));
      if (name.length > 1 && !NAMED.test(name)) await input({ t: 0, type: 'type', text: name });
      else await input({ t: 0, type: 'key', name, ...held });
      if (delay_ms > 0) await sleep(delay_ms);
    }
  }
  return { ok: true, keys };
}

export async function pressPad({ button, hold_ms, repeat = 1, delay_ms = 50 }: PressPadOptions) {
  for (let i = 0; i < Math.max(1, repeat); i++) {
    await command('pad', { button, hold_ms });
    if (delay_ms > 0) await sleep(delay_ms);
  }
  return { ok: true, button };
}

export async function readScreen(include_text = true): Promise<ScreenInfo> {
  const now = await command('screen');
  const { viewport, elements: all } = await elements();
  const shown = all.filter((e) => seen(e, viewport));
  const says = (inside: Element[]) =>
    inside
      .map((e) => e.text?.trim())
      .filter(Boolean)
      .join('\n');
  const ring = shown.find((e) => e.testId?.startsWith('focus-ring:'));
  // The ring may be around a part of the thing, such as a song's cover: take the nearest that has a name
  const named = ring && all.filter((e) => e.key && (ring.path === e.path || ring.path.startsWith(`${e.path}/`))).at(-1);
  const inside = named && shown.filter((e) => e.path === named.path || e.path.startsWith(`${named.path}/`));
  return {
    current_screen: now.screen,
    overlays: now.overlays,
    dialog: now.dialog,
    toasts: now.toasts,
    focused_element: ring ? { key: named?.key ?? null, text: says(inside ?? []), rect: ring.rect } : null,
    visible_text: include_text ? says(shown) : undefined,
    viewport: { width: viewport[0], height: viewport[1] },
  };
}

/** Only the earlier app had a web page to run code in. */
export function evalJs(_code: string | { code: string }): Promise<never> {
  return Promise.reject(new Error('Encore has no web page any more. Use read_screen, app_state or library.'));
}

export const appState = (): Promise<any> => command('state');
export const library = (query?: string, limit?: number): Promise<any[]> => command('library', { query, limit });
export const audioDevices = (): Promise<any[]> => command('devices');

export async function injectPitch(o: InjectPitchOptions): Promise<{ packets_sent: number }> {
  const every = o.interval_ms || 10;
  const count = o.duration_ms ? Math.max(1, Math.floor(o.duration_ms / every)) : 1;
  const mic = o.mic ?? Number(o.mic_id?.match(/\d+/)?.[0] ?? 1);
  for (let i = 0; i < count; i++) {
    await command('pitch', { mic, midi: o.midi, clarity: o.clarity, rms: o.rms });
    if (count > 1) await sleep(every);
  }
  return { packets_sent: count };
}

export const recordVoiceSample = async (seconds = 5): Promise<{ wav_path: string }> => ({
  wav_path: await command('record_voice', { seconds }),
});

export const recordOutputSample = async (seconds = 5): Promise<{ wav_path: string }> => ({
  wav_path: await command('record_output', { seconds }, seconds * 1000 + 30_000),
});

export async function simulateOutputLoss(lost: boolean): Promise<{ lost: boolean }> {
  await command('output_loss', { lost });
  return { lost };
}
