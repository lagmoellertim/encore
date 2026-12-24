/** Simulated room heard by the fake mics (debug builds). The song reaches each fake mic through it. */
export interface SimRoomOptions {
  coupling_db?: number;
  delay_ms?: number;
  tail_ms?: number;
  drift_ppm?: number;
  ir?: string;
}

export interface AppStartOptions {
  headless?: boolean;
  muted?: boolean;
  library_dir?: string;
  library_size?: number;
  data_dir?: string;
  fake_mics?: string[];
  room?: SimRoomOptions;
  fake_plugins?: boolean;
  fake_sources?: boolean;
  rebuild?: boolean;
  /** Another Encore than this checkout's debug build, such as an installed one: the program and its arguments. */
  program?: string[];
  /** How long Encore may take to start. */
  start_ms?: number;
}

export interface AppStartResult {
  pid: number;
  build_summary: string;
  startup_time_ms: number;
}

export interface AppStatusResult {
  running: boolean;
  pid?: number;
  uptime_seconds?: number;
  options?: AppStartOptions;
  last_exit_code?: number | null;
  last_logs?: string[];
}

export type LogLevel = 'trace' | 'debug' | 'info' | 'warn' | 'error';

export interface LogEntry {
  id: number;
  timestamp: string;
  level: LogLevel;
  source: 'rust' | 'build' | 'harness';
  message: string;
}

export interface LogsOptions {
  since?: number;
  level?: LogLevel;
  source?: string;
  grep?: string;
  limit?: number;
}

export interface LogsResult {
  lines: LogEntry[];
  next_cursor: number;
}

/** Something on the screen. Rects are left, top, width and height. */
export interface Part {
  path: string;
  key: string | null;
  /** What it tells tests, such as `focus-ring:…`. */
  id: string | null;
  text: string | null;
  rect: [number, number, number, number];
  /** The part of it that can be seen. */
  visible: [number, number, number, number];
}

export interface ScreenInfo {
  current_screen: string;
  overlays: string[];
  dialog: boolean;
  toasts: string[];
  /** What the focus ring is around: the name of the element that has one, and what it says. */
  focused_element: { key: string | null; text: string; rect: Part['rect'] } | null;
  visible_text?: string;
  viewport: { width: number; height: number };
}

/** Where on the screen: the key of an element, the text it shows, or a point. */
export interface Target {
  selector?: string;
  text?: string;
  x?: number;
  y?: number;
}

export interface PressOptions {
  keys: string[];
  repeat?: number;
  delay_ms?: number;
}

export interface PressPadOptions {
  button: string;
  hold_ms?: number;
  repeat?: number;
  delay_ms?: number;
}

export interface InjectPitchOptions {
  mic?: number;
  mic_id?: string;
  midi: number;
  clarity?: number;
  rms?: number;
  duration_ms?: number;
  interval_ms?: number;
}
