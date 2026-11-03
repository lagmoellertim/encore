import * as path from 'node:path';
import * as fs from 'node:fs';
import { appController } from './app-controller.ts';
import type {
  AppStartOptions,
  AppStartResult,
  AppStatusResult,
  LogsOptions,
  LogsResult,
  ScreenInfo,
  ClickOptions,
  PressOptions,
  PressPadOptions,
  InjectPitchOptions,
} from './types.ts';

export async function appStart(options: AppStartOptions = {}): Promise<AppStartResult> {
  return await appController.start(options);
}

export async function appRestart(options: AppStartOptions = {}): Promise<AppStartResult> {
  return await appController.restart(options);
}

export async function appStop(): Promise<{ exit_code: number | null }> {
  const code = await appController.stop();
  return { exit_code: code };
}

export { appController };

export async function navigate(url: string): Promise<void> {
  const browser = await appController.getBrowser();
  await browser.url(url);
}

export function appStatus(): AppStatusResult {
  return appController.status();
}

export function getLogs(options: LogsOptions = {}): LogsResult {
  return appController.getLogs(options);
}

export async function screenshot(save_to?: string): Promise<{ saved_to: string; size_bytes: number }> {
  const browser = await appController.getBrowser();
  const base64 = await browser.takeScreenshot();
  const buffer = Buffer.from(base64, 'base64');

  let destPath = save_to;
  if (!destPath) {
    const harnessDir = path.resolve('target/dev-harness');
    fs.mkdirSync(harnessDir, { recursive: true });
    destPath = path.join(harnessDir, `screenshot_${Date.now()}.png`);
  } else {
    fs.mkdirSync(path.dirname(destPath), { recursive: true });
  }

  fs.writeFileSync(destPath, buffer);
  return {
    saved_to: destPath,
    size_bytes: buffer.length,
  };
}

/** Polls `check` until it returns a truthy value; use instead of sleeping a fixed time. */
export async function waitFor<T>(what: string, check: () => Promise<T>, timeoutMs = 10000, intervalMs = 100): Promise<T> {
  const start = Date.now();
  for (;;) {
    const result = await check();
    if (result) return result;
    if (Date.now() - start > timeoutMs) throw new Error(`Timed out after ${timeoutMs}ms waiting for ${what}`);
    await new Promise((r) => setTimeout(r, intervalMs));
  }
}

export async function press(options: PressOptions): Promise<{ ok: boolean; keys: string[] }> {
  const browser = await appController.getBrowser();
  const repeat = Math.max(1, options.repeat || 1);
  const delay = options.delay_ms ?? 50;

  for (let i = 0; i < repeat; i++) {
    await browser.keys(options.keys);
    if (delay > 0) {
      await new Promise((r) => setTimeout(r, delay));
    }
  }

  return { ok: true, keys: options.keys };
}

export async function pressPad(options: PressPadOptions): Promise<{ ok: boolean; button: string }> {
  const browser = await appController.getBrowser();
  const repeat = Math.max(1, options.repeat || 1);
  const delay = options.delay_ms ?? 50;

  for (let i = 0; i < repeat; i++) {
    await browser.execute(async (btn, hold) => {
      const internals = (window as any).__TAURI_INTERNALS__;
      if (!internals) throw new Error('__TAURI_INTERNALS__ not found');
      await internals.invoke('debug_pad', { button: btn, holdMs: hold ?? 50 });
    }, options.button, options.hold_ms);

    if (delay > 0) {
      await new Promise((r) => setTimeout(r, delay));
    }
  }

  return { ok: true, button: options.button };
}

export async function click(options: ClickOptions): Promise<{ ok: boolean; message: string }> {
  const browser = await appController.getBrowser();
  if (options.selector) {
    const el = await browser.$(options.selector);
    if (!(await el.isExisting())) {
      return { ok: false, message: `Element matching selector "${options.selector}" not found` };
    }
    await el.click();
    return { ok: true, message: `Clicked selector "${options.selector}"` };
  }

  if (options.text) {
    const el = await browser.$(`*=${options.text}`);
    if (!(await el.isExisting())) {
      return { ok: false, message: `Element containing text "${options.text}" not found` };
    }
    await el.click();
    return { ok: true, message: `Clicked element with text "${options.text}"` };
  }

  if (options.x !== undefined && options.y !== undefined) {
    await browser.execute((x, y) => {
      const el = document.elementFromPoint(x, y);
      if (el) {
        (el as HTMLElement).click();
      }
    }, options.x, options.y);
    return { ok: true, message: `Clicked coordinates (${options.x}, ${options.y})` };
  }

  return { ok: false, message: 'Must specify selector, text, or coordinates (x, y)' };
}

export async function readScreen(include_text = true): Promise<ScreenInfo> {
  const browser = await appController.getBrowser();
  return (await browser.execute((includeText) => {
    const title = document.title;
    const screenEl = document.querySelector('[data-screen]');
    const currentScreen = screenEl ? screenEl.getAttribute('data-screen') : null;
    const overlayEl = document.querySelector('[data-overlay]');
    const currentOverlay = overlayEl ? overlayEl.getAttribute('data-overlay') : (screenEl ? screenEl.getAttribute('data-overlay') : null);

    let focusedElement: any = null;
    const customFocused = document.querySelector('[data-focused="true"]') as HTMLElement | null;
    const active = customFocused || (document.activeElement && document.activeElement !== document.body ? document.activeElement : null);
    if (active) {
      focusedElement = {
        tag: active.tagName.toLowerCase(),
        text: (active.textContent || '').trim().slice(0, 100),
        test_id: active.getAttribute('data-testid'),
        id: active.id || null,
        focus_id: active.getAttribute('data-focus-id') || null,
        classes: active.className || null,
      };
    }

    const visibleText = includeText ? (document.body.innerText || '').trim() : undefined;

    return {
      title,
      current_screen: currentScreen,
      current_overlay: currentOverlay,
      focused_element: focusedElement,
      visible_text: visibleText,
      viewport: {
        width: window.innerWidth,
        height: window.innerHeight,
      },
    };
  }, include_text)) as ScreenInfo;
}

export async function evalJs(codeOrOptions: string | { code: string }): Promise<any> {
  const code = typeof codeOrOptions === 'string' ? codeOrOptions : codeOrOptions.code;
  const browser = await appController.getBrowser();
  const res = (await browser.execute(async (userCode) => {
    try {
      const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
      const fn = new AsyncFunction(`return (async () => { ${userCode} })()`);
      return { ok: true, value: await fn() };
    } catch (err: any) {
      return {
        ok: false,
        error: err?.message || String(err),
        stack: err?.stack,
      };
    }
  }, code)) as { ok: boolean; value?: any; error?: string; stack?: string };

  if (res.ok) {
    return res.value;
  }
  const err = new Error(res.error || 'Evaluation failed');
  if (res.stack) err.stack = res.stack;
  throw err;
}

export async function appState(): Promise<any> {
  const browser = await appController.getBrowser();
  return await browser.execute(async () => {
    try {
      const internals = (window as any).__TAURI_INTERNALS__;
      if (internals && internals.invoke) {
        try {
          return await internals.invoke('debug_state');
        } catch {
          const pb = await internals.invoke('get_media_playback_state').catch(() => null);
          const devices = await internals.invoke('get_audio_devices').catch(() => []);
          const songs = await internals.invoke('scan_library').catch(() => []);
          return {
            playback: pb,
            audio_devices_count: devices?.length || 0,
            library_song_count: songs?.length || 0,
          };
        }
      }
      return { error: 'Tauri internals not available' };
    } catch (e: any) {
      return { error: e.message };
    }
  });
}

export async function library(query?: string, limit?: number): Promise<any[]> {
  const browser = await appController.getBrowser();
  return (await browser.execute(async (q, lim) => {
    const internals = (window as any).__TAURI_INTERNALS__;
    if (!internals) return [];
    try {
      const res = await internals.invoke('library_query', {
        args: {
          shelf: 'all',
          sort: 'title',
          text: q || null,
          offset: 0,
          limit: lim && lim > 0 ? lim : 1000,
        },
      });
      return res?.songs || [];
    } catch {
      return [];
    }
  }, query, limit)) as any[];
}

export async function audioDevices(): Promise<any[]> {
  const browser = await appController.getBrowser();
  return (await browser.execute(async () => {
    const internals = (window as any).__TAURI_INTERNALS__;
    if (!internals) return [];
    try {
      return await internals.invoke('input_devices_list');
    } catch {
      return await internals.invoke('get_audio_devices');
    }
  })) as any[];
}

export async function injectPitch(options: InjectPitchOptions): Promise<{ packets_sent: number }> {
  const browser = await appController.getBrowser();
  return (await browser.execute(async (opts) => {
    const internals = (window as any).__TAURI_INTERNALS__;
    if (!internals) return { packets_sent: 0 };
    const duration = opts.duration_ms || 0;
    const interval = opts.interval_ms || 10;
    const count = duration > 0 ? Math.max(1, Math.floor(duration / interval)) : 1;
    let micNum = opts.mic;
    if (micNum === undefined && opts.mic_id) {
      const match = String(opts.mic_id).match(/\d+/);
      micNum = match ? parseInt(match[0], 10) : 1;
    }
    if (micNum === undefined) micNum = 1;

    for (let i = 0; i < count; i++) {
      try {
        await internals.invoke('debug_inject_pitch', {
          mic: micNum,
          midi: opts.midi,
          clarity: opts.clarity ?? 0.9,
          rms: opts.rms ?? 0.1,
        });
      } catch {
        // debug_inject_pitch will be fully wired in 0.5
      }
      if (count > 1 && interval > 0) {
        await new Promise((r) => setTimeout(r, interval));
      }
    }
    return { packets_sent: count };
  }, options)) as { packets_sent: number };
}

export async function recordVoiceSample(seconds = 5): Promise<{ wav_path: string; trace_path?: string }> {
  const browser = await appController.getBrowser();
  return (await browser.execute(async (secs) => {
    const internals = (window as any).__TAURI_INTERNALS__;
    if (!internals) throw new Error('Tauri internals not available');
    const wavPath = await internals.invoke('record_voice_debug_sample', { durationSeconds: secs });
    return { wav_path: wavPath };
  }, seconds)) as { wav_path: string; trace_path?: string };
}
