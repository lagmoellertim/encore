/**
 * The data shapes the Views draw from, written out so that no View imports ipc/ (check-view-purity).
 * Each is structurally the generated type of the same name in ipc/bindings.ts (FullSettings is the
 * app's settings shape from hooks/useSettings). Containers pass the generated values in, and their
 * types must stay assignable, so a change on the Rust side breaks the container's compile instead of drifting.
 */

export type AudioDeviceInfo = {
  id: string;
  name: string;
  display_name: string;
  default: boolean;
  max_channels: number;
};

export type BestScoreInfo = {
  score: number;
  singer_name: string | null;
  rating: string;
  played_at: number;
};

export type BpmChange = {
  beat: number;
  bpm: number;
};

export type ConfirmButton = 'auto' | 'bottom' | 'right';

export type DeviceCalibrationResult = {
  device_id: string;
  median_ms: number | null;
  clicks_heard: number;
  spread_ms: number | null;
  good: boolean;
  reason: string | null;
};

export type Difficulty = 'easy' | 'normal' | 'medium' | 'hard' | 'strict';

export type FreeInputTarget = {
  device_id: string;
  channel: number;
};

export type GetReadyPart = {
  part_index: number;
  name_from_file: string | null;
  voice_label: VoiceLabel | null;
};

export type GetReadySlot = {
  mic_number: number;
  part_index: number;
  singer: string | null;
  difficulty: Difficulty;
};

export type LaneMode = 'part' | 'mic';

export type LibraryFolderInfo = {
  path: string;
  song_count: number;
  is_default: boolean;
};

export type LibrarySection = {
  label: string;
  offset: number;
  count: number;
};

export type Line = {
  notes: Note[];
  start_beat: number;
  end_beat: number;
  start_ms: number;
  end_ms: number;
};

export type Mic = {
  number: number;
  device_id: string;
  device_name: string;
  channel: number;
  gain: number;
  color: MicColor;
  connected: boolean;
  status: MicStatus;
  latency_ms: number;
  calibrated: boolean;
};

export type MicColor =
  | 'red'
  | 'blue'
  | 'green'
  | 'yellow'
  | 'orange'
  | 'purple'
  | 'pink'
  | 'cyan'
  | 'white'
  | 'grey'
  | 'mint'
  | 'magenta'
  | 'light-red'
  | 'light-blue'
  | 'light-green'
  | 'light-yellow'
  | 'light-orange'
  | 'light-purple'
  | 'light-pink'
  | 'light-cyan'
  | 'light-white'
  | 'light-grey'
  | 'light-mint'
  | 'light-magenta'
  | 'dark-red'
  | 'dark-blue'
  | 'dark-green'
  | 'dark-yellow'
  | 'dark-orange'
  | 'dark-purple'
  | 'dark-pink'
  | 'dark-cyan'
  | 'dark-white'
  | 'dark-grey'
  | 'dark-mint'
  | 'dark-magenta';

export type MicStatus = 'connected' | 'missing' | 'needs_identifying';

export type Note = {
  note_type: NoteType;
  start_beat: number;
  duration_beats: number;
  pitch: number;
  lyric: string;
  start_ms: number;
  duration_ms: number;
  end_ms: number;
};

export type NoteType =
  /**  Regular note ':' */
  | 'Regular'
  /**  Golden note '*' - scores bonus points */
  | 'Golden'
  /**  Freestyle note 'F' - no pitch check, can sing anything */
  | 'Freestyle'
  /**  Rap note 'R' */
  | 'Rap'
  /**  Golden rap note 'G' */
  | 'RapGolden';

export type PadButton =
  | 'south'
  | 'bottom'
  | 'a'
  | 'east'
  | 'right_face'
  | 'b'
  | 'west'
  | 'left_face'
  | 'x'
  | 'north'
  | 'top_face'
  | 'y'
  | 'lb'
  | 'l1'
  | 'rb'
  | 'r1'
  | 'lt'
  | 'l2'
  | 'rt'
  | 'r2'
  | 'view'
  | 'select'
  | 'share'
  | 'options'
  | 'menu'
  | 'start'
  | 'up'
  | 'dpad_up'
  | 'down'
  | 'dpad_down'
  | 'left'
  | 'dpad_left'
  | 'right'
  | 'dpad_right'
  | 'r_stick_up'
  | 'r_stick_down';

export type PadDeviceInfo = {
  id: string;
  family: PadFamily;
  name: string;
};

export type PadFamily = 'xbox' | 'playstation' | 'nintendo' | 'steam' | 'generic';

export type StemsMode = 'off' | 'picked_and_new' | 'all';

export type StemsRunOn = 'best' | 'processor' | 'graphics_card' | 'ai_accelerator';

export type StemsSpeed = 'slow' | 'balanced' | 'fast';

export type SettingsPatch = {
  video_default: boolean | null;
  reduce_motion: boolean | null;
  confirm_button: ConfirmButton | null;
  ui_sfx_volume: number | null;
  line_ratings: boolean | null;
  music_volume: number | null;
  preview_volume: number | null;
  voice_volume: number | null;
  guide_vocal_volume: number | null;
  lane_mode: LaneMode | null;
  window_mode: WindowMode | null;
  stems_model: string | null;
  stems_mode: StemsMode | null;
  stems_live: boolean | null;
  stems_pause_on_battery: boolean | null;
  stems_run_on: StemsRunOn | null;
  stems_speed: StemsSpeed | null;
  picker_last: Record<string, string> | null;
};

export type SingSlotConfig = {
  mic_number: number;
  part_index: number;
  difficulty: Difficulty;
  singer: Singer;
};

export type Singer =
  { type: 'anonymous' } | { type: 'named'; name: string; profile_id: string | null; is_guest: boolean };

export type Song = {
  header: SongHeader;
  parts: SongPart[];
  total_duration_ms: number;
  min_pitch: number;
  max_pitch: number;
  is_duet: boolean;
  warnings: string[];
};

export type SongDetail = {
  song: SongRecord;
  best_score: BestScoreInfo | null;
  is_favorite: boolean;
  warnings: string[];
  play_count: number;
};

export type SongHeader = {
  version: string | null;
  title: string;
  artist: string;
  mp3: string;
  vocals: string | null;
  instrumental: string | null;
  bpm: number;
  gap: number;
  cover: string | null;
  background: string | null;
  video: string | null;
  videogap: number | null;
  genre: string | null;
  year: number | null;
  language: string | null;
  edition: string | null;
  creator: string | null;
  start: number | null;
  end: number | null;
  preview: number | null;
  medley_start_beat: number | null;
  medley_end_beat: number | null;
  relative: boolean;
  bpm_changes: BpmChange[];
  p1_name: string | null;
  p2_name: string | null;
  p3_name: string | null;
};

export type SongPart = {
  name: string;
  is_name_from_file?: boolean;
  lines: Line[];
};

export type SongRecord = {
  id: string;
  notes_fingerprint: string;
  meta_key: string;
  folder: string;
  txt_path: string;
  title: string;
  artist: string;
  year: number | null;
  genre: string | null;
  language: string | null;
  edition: string | null;
  duration_ms: number;
  parts: number;
  is_duet: boolean;
  has_video: boolean;
  has_golden: boolean;
  has_vocals_stem: boolean;
  preview_start_ms: number | null;
  cover_path: string | null;
  audio_path: string;
  video_path: string | null;
  txt_mtime: number;
  added_at: number;
  broken_reason: string | null;
  status: SongStatus;
  missing_since: number | null;
  duplicate_of: string | null;
  creator: string | null;
  p1_name: string | null;
  p2_name: string | null;
  screen_color: string | null;
  sort_title: string | null;
  sort_artist: string | null;
  stems_by?: string | null;
  stems_skipped?: boolean;
  stems_bytes?: number;
};

export type SongStatus = 'ok' | 'missing' | 'duplicate' | 'pending' | 'failed';

export type SongSummary = {
  id: string;
  path: string;
  title: string;
  artist: string;
  bpm: number;
  duration_ms: number;
  cover: string | null;
  video: string | null;
  mp3: string | null;
  vocals: string | null;
  preview_mp3: string | null;
  preview_start_ms: number | null;
  genre: string | null;
  year: number | null;
  language: string | null;
  edition: string | null;
  has_video: boolean;
  note_count: number;
  has_golden_notes: boolean;
  is_duet: boolean;
  p1_name: string | null;
  p2_name: string | null;
  is_favorite: boolean;
  broken_reason: string | null;
  screen_color: string | null;
  /** The download job of a song on its way or a failed download (doc-33 part 9). */
  download_job_id?: string | null;
  /** True while the song is on its way. */
  pending?: boolean;
  title_matches?: [number, number][];
  artist_matches?: [number, number][];
};

export type VoiceLabel = 'higher' | 'lower' | 'highest' | 'middle' | 'lowest';

export type WindowMode = 'windowed' | 'fullscreen';

export type EventRecord = {
  id: string;
  name: string;
  /** Unix seconds. */
  started_at: number;
  /** Unix seconds; null while the event runs. */
  ended_at: number | null;
  rounds: number;
  /** Different named singers. */
  singers: number;
};

export type EventScore = {
  mic_number: number;
  part: number;
  /** null: sung without a name; counts nowhere in the event. */
  singer_name: string | null;
  profile_id: string | null;
  difficulty: string;
  score: number;
  notes_hit: number;
  notes_total: number;
  golden_hit: number;
  golden_total: number;
  max_combo: number;
  accuracy: number;
  rating: string;
  best_line_text: string | null;
  best_line_ratio: number | null;
};

export type EventRound = {
  id: string;
  song_id: string;
  title: string;
  artist: string;
  cover_path: string | null;
  is_duet: boolean;
  duration_ms: number;
  key_shift: number;
  /** Unix seconds. */
  played_at: number;
  scores: EventScore[];
};

export type EventDetail = {
  event: EventRecord;
  rounds: EventRound[];
};

export type FullSettings = {
  video_default: boolean;
  reduce_motion: boolean;
  confirm_button: ConfirmButton;
  ui_sfx_volume: number;
  line_ratings: boolean;
  music_volume: number;
  preview_volume: number;
  voice_volume: number;
  guide_vocal_volume: number;
  lane_mode: LaneMode;
  window_mode: WindowMode;
  stems_model: string | null;
  stems_mode: StemsMode;
  stems_live: boolean;
  stems_pause_on_battery: boolean;
  stems_run_on: StemsRunOn;
  stems_speed: StemsSpeed;
  picker_last: Record<string, string>;
};

// Results
export type ScoreStats = {
  score: number;
  combo: number;
  max_combo: number;
  regular_hits: number;
  regular_total: number;
  golden_hits: number;
  golden_total: number;
  notes_hit: number;
  notes_total: number;
  accuracy: number;
  rating: RatingGrade;
};
export type BestLineInfo = {
  line_index: number;
  text: string;
  hit_ratio: number;
};
export type RatingGrade = 'ToneDeaf' | 'Amateur' | 'Wannabe' | 'Hopeful' | 'RisingStar' | 'LeadSinger' | 'Superstar';

// App updates (Settings › About): structurally the generated types in ipc/bindings.ts.

export type InstallKind =
  { kind: 'development' } | { kind: 'managed'; manager: string } | { kind: 'self_update' } | { kind: 'notify_only' };

export type UpdateState =
  | { state: 'idle' }
  | { state: 'checking' }
  | { state: 'up_to_date' }
  | { state: 'available'; version: string }
  | { state: 'downloading'; version: string; percent: number | null }
  | { state: 'ready_to_restart'; version: string }
  | { state: 'failed'; message: string; version: string | null };

export type UpdateStatus = {
  install: InstallKind;
  current_version: string;
  state: UpdateState;
  /** What the update found brings, newest first. */
  notes: Release[];
};

// Settings › About: What's new, Licences and Credits. Structurally the generated types in ipc/bindings.ts.

export type ChangeKind = 'breaking' | 'new' | 'improved' | 'fixed';

export type ChangeGroup = {
  kind: ChangeKind;
  items: string[];
};

export type Release = {
  version: string;
  date: string | null;
  groups: ChangeGroup[];
};

export type AboutInfo = {
  version: string;
  updated_from: string | null;
  releases: Release[];
};

export type LicenceComponent = {
  name: string;
  version?: string | null;
  copyright?: string | null;
};

export type LicenceGroup = {
  id: string;
  name: string;
  components: LicenceComponent[];
  texts: string[];
};

export type Licences = {
  own_licence: string;
  own_copyright: string;
  groups: LicenceGroup[];
};

export type Credits = {
  made_by: string[];
  contributors: string[];
  typefaces: { name: string; by: string }[];
  thanks: { name: string; detail: string }[];
};

// Plugins: structurally the generated types in ipc/bindings.ts.

export type PluginValue = null | boolean | number | string | PluginValue[] | { [key in string]: PluginValue };

export type ChoiceSpec = {
  value: string;
  label: string;
};

export type OptionType = 'checkbox' | 'text' | 'password' | 'select' | 'multiselect';

export type OptionSpec = {
  key: string;
  type: OptionType;
  label: string;
  help?: string | null;
  required?: boolean;
  default?: PluginValue | null;
  choices?: ChoiceSpec[] | null;
  placeholder?: string | null;
};

export type OptionsError = {
  key?: string | null;
  message: string;
};

export type PluginStatus = 'off' | 'ready' | 'running' | 'unavailable' | 'error';

export type PluginReadiness = {
  ready: boolean;
  message?: string | null;
  progress?: number | null;
  action?: string | null;
};

export type PluginInfo = {
  id: string;
  name: string;
  version: string;
  description?: string | null;
  homepage?: string | null;
  icon?: string | null;
  state: PluginStatus;
  message?: string | null;
  /** The host decides: false when unavailable or two plugins share the id. */
  can_turn_on: boolean;
  readiness?: PluginReadiness | null;
  target?: string | null;
  options: OptionSpec[];
};

export type InspectZipResult = {
  id: string;
  name: string;
  version: string;
  description: string | null;
  homepage: string | null;
  icon: string | null;
  options: OptionSpec[];
};

// Get Songs
export type StoreSort = 'newest' | 'views' | 'rating';

export type StoreSource = {
  id: string;
  name: string;
  sorts: StoreSort[];
  readiness?: { ready: boolean; message?: string; progress?: number; action?: 'options' | 'retry' };
};

export type StoreVersion = {
  resultId: string;
  creator?: string;
  edition?: string;
  goldenNotes?: boolean;
  rating?: number;
  views?: number;
};

export type StoreSong = {
  key: string;
  sourceId: string;
  sourceName: string;
  title: string;
  artist: string;
  cover: string | null;
  color: string;
  genre?: string;
  year?: number;
  edition?: string;
  goldenNotes?: boolean;
  languages?: string[];
  creator?: string;
  rating?: number;
  views?: number;
  duet?: boolean;
  durationMs?: number;
  hasVideo?: boolean;
  hasPreview: boolean;
  versions: StoreVersion[];
  inLibrary: string | null;
};

export type StoreFilters = { decade?: number; language?: string; genre?: string };

export type StoreShelfData = {
  sort: StoreSort;
  songs: StoreSong[];
  total?: number;
  more: boolean;
  loading: boolean;
  id?: string;
  name?: string;
  why?: string;
  from?: string[];
};

export type DownloadJobState = 'waiting' | 'running' | 'done' | 'failed';

export type DownloadJob = {
  id: string;
  song: StoreSong;
  resultId: string;
  state: DownloadJobState;
  step: string;
  fraction?: number;
  message?: string;
  warnings: string[];
  songId?: string;
};

export type StoreStart =
  | { view: 'discover' }
  | { view: 'category'; shelfId: string }
  | { view: 'search'; query: string }
  | { view: 'downloads' };

export interface GetSongsViewProps {
  sources: StoreSource[];
  shelves: StoreShelfData[];
  searchResults?: StoreSong[] | null;
  jobs: DownloadJob[];
  previewPlaying?: boolean;
  reduceMotion?: boolean;
  still?: boolean;
  cols?: number;
  start?: StoreStart;
  openVersions?: string | null;
  loading?: boolean;
  toasts?: { id: number | string; message: string }[];
  onLoadMore?: (sort: StoreSort) => void;
  onSearch?: (query: string, filters?: StoreFilters) => void;
  loadFilteredPage?: (
    filters: StoreFilters,
    cursor?: string
  ) => Promise<{ songs: StoreSong[]; nextCursor?: string | null }>;
  onLoadMoreResults?: () => void;
  onFocusSong?: (song: StoreSong | null) => void;
  onGet: (song: StoreSong, resultId?: string) => void;
  onCancel: (id: string) => void;
  onRetry: (id: string) => void;
  onRemove: (id: string) => void;
  onClearFinished: () => void;
  onSing: (songId: string) => void;
  onBack: () => void;
  onOpenSettings: () => void;
}
