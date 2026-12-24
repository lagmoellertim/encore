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

/** A part of the screen, as Rune's inspector lists it. `rect` is x, y, width, height. */
export interface Element {
  path: string;
  role: string;
  rect: [number, number, number, number] | null;
  key?: string;
  testId?: string;
  text?: string;
  layerOpacity?: number;
  inert?: boolean;
}

export interface ScreenInfo {
  current_screen: string;
  overlays: string[];
  dialog: boolean;
  toasts: string[];
  /** What the focus ring is around: the name of the element that has one, and what it says. */
  focused_element: { key: string | null; text: string; rect: Element['rect'] } | null;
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
