import * as fs from 'node:fs';
import * as path from 'node:path';
import { appController } from './app-controller.ts';
export type { AppStartOptions } from './types.ts';
import type {
  AppStartOptions,
  AppStartResult,
  AppStatusResult,
  InjectPitchOptions,
  LogsOptions,
  LogsResult,
  Part,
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

async function command<T = any>(cmd: string, args?: Record<string, unknown>, timeoutMs?: number): Promise<T> {
  await appController.running();
  return appController.command<T>(cmd, args, timeoutMs);
}

/** Everything on the screen, from back to front. */
export const parts = async (): Promise<Part[]> => (await command('parts')).parts;

export async function screenshot(save_to?: string): Promise<{ saved_to: string; size_bytes: number }> {
  const file = path.resolve(save_to ?? `target/dev-harness/screenshot_${Date.now()}.png`);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.rmSync(file, { force: true });
  await command('picture', { file });
  return { saved_to: file, size_bytes: fs.statSync(file).size };
}

/** Moves the mouse, so the app switches to mouse mode; what is under it reacts as it does for a person. */
export async function moveMouse(t: Target): Promise<{ ok: boolean; x: number; y: number }> {
  return { ok: true, ...(await command<{ x: number; y: number }>('move', { ...t })) };
}

export const hover = moveMouse;

export async function click(t: Target): Promise<{ ok: boolean; message: string }> {
  try {
    const { x, y } = await command('click', { ...t });
    return { ok: true, message: `Clicked (${Math.round(x)}, ${Math.round(y)})` };
  } catch (e: any) {
    return { ok: false, message: e.message };
  }
}

/** Waits until nothing moves any more, up to 1.5 s. Some screens never rest: the menu's covers drift. */
export async function settle(wait_ms = 300): Promise<{ ok: boolean }> {
  await sleep(wait_ms);
  for (let t = 0; t < 1500; t += 50) {
    if (!(await command('screen')).moving) break;
    await sleep(50);
  }
  return { ok: true };
}

/** Turns the mouse wheel over a point. Positive delta_y scrolls down. */
export async function wheel({ delta_y, ...over }: Target & { delta_y: number }): Promise<{ ok: boolean }> {
  await command('wheel', { ...over, down: delta_y });
  return { ok: true };
}

export async function resizeWindow(width: number, height: number) {
  return { ok: true, viewport: await command<ScreenInfo['viewport']>('resize', { width, height }) };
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

/** Presses keys one after another. "Control+f" holds keys together; other words, like "queen", are typed. */
export async function press({ keys, repeat = 1, delay_ms = 50 }: PressOptions) {
  for (let i = 0; i < Math.max(1, repeat); i++) {
    for (const key of keys) {
      await command('press', { key });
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
  return {
    current_screen: now.screen,
    overlays: now.overlays,
    dialog: now.dialog,
    toasts: now.toasts,
    focused_element: now.focused,
    visible_text: include_text ? now.text : undefined,
    viewport: now.size,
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
