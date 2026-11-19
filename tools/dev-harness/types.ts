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
  port: number;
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

export interface LogEntry {
  id: number;
  timestamp: string;
  level: 'trace' | 'debug' | 'info' | 'warn' | 'error';
  source: 'rust' | 'webview' | 'build' | 'harness';
  message: string;
}

export interface LogsOptions {
  since?: number;
  level?: 'trace' | 'debug' | 'info' | 'warn' | 'error';
  source?: 'rust' | 'webview' | 'build' | 'harness';
  grep?: string;
  limit?: number;
}

export interface LogsResult {
  lines: LogEntry[];
  next_cursor: number;
}

export interface ScreenInfo {
  title: string;
  current_screen?: string | null;
  current_overlay?: string | null;
  focused_element?: {
    tag: string;
    text: string;
    test_id?: string | null;
    id?: string | null;
    focus_id?: string | null;
    classes?: string | null;
  } | null;
  visible_text?: string;
  viewport: {
    width: number;
    height: number;
  };
}

export interface ClickOptions {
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
