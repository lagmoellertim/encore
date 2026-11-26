// Re-exported generated IPC / Backend types from Specta
export type {
  NoteType,
  Note,
  Line,
  SongPart,
  SongHeader,
  Song,
  SongRecord,
  SongStatus,
  SongSummary,
  Mic,
  MicColor,
  MicStatus,
  MicLevel,
  MicLevelsEvent,
  MicListenRequest,
  MicListenTarget,
  MicListenMode,
  FreeInputTarget,
  FirstVoiceResult,
  BestScoreInfo,
  SongDetail,
  ShelfInfo,
  LibraryQueryArgs,
  LibraryQueryResult,
  LibraryScanProgressEvent,
  LibrarySection,
  LibrarySectionArgs,
  LibraryPositionArgs,
  MicPitchEvent,
  MicsChangedEvent,
  AudioDeviceInfo,
  AudioOutputStateEvent,
  AudioOutputStatus,
  MediaSessionInfo,
  PlaybackState,
  SingFrameEvent,
  SingSlotConfig,
  SingScoreEvent,
  SingLineEndEvent,
  SingSessionResult,
  SingSlotResult,
  SingTimeline,
  TimelineGap,
  GapKind,
  LineRating,
  LaneMode,
  Singer,
  ScoreStats,
  RatingGrade,
  BestLineInfo,
  Difficulty,
  ProcessedPitchFrame,
  RuntimeFlags,
  UiSoundKind,
  AppError,
  PadButton,
  PadDeviceInfo,
  PadDevicesEvent,
  PadFamily,
  PadInputEvent,
  LibraryFolderInfo,
  WindowMode,
  DeviceCalibrationResult,
  LatencyCalibrationClickEvent,
  LatencyCalibrationClickPlayedEvent,
  LatencyCalibrationResultEvent,
  GetReadyPart,
  GetReadySetup,
  GetReadySlot,
  VoiceLabel,
} from './ipc';

export type { AudioEngineState, BusGains } from './ipc/debug_bindings';

export type SearchMatchField = 'title' | 'artist' | 'lyrics';

import type { PitchResult as RustPitchResult } from './ipc';

export type ChannelRoute = 'All' | 'Left' | 'Right';

export type PitchResult = RustPitchResult & {
  receivedAt?: number; // client-side timestamp in ms from performance.now()
};

// Frontend-only UI and Game state types
export interface MicConfig {
  id: string; // e.g. "mic-1"
  name: string; // e.g. "Cyan Wireless"
  deviceId: string; // Unique Device ID from AudioDeviceInfo.id
  deviceName: string; // Interface display name
  channel: number; // 0 = all/mixdown, 1..100+ = 1-indexed channel
  color: string; // Hex color code e.g. "#06B6D4"
  gain?: number; // Digital Gain Multiplier (e.g. 1.0 to 5.0, default 2.5)
}

export interface PlayerConfig {
  id: number | string;
  name: string;
  color?: string;
  assignedMicId?: string;
  micDevice?: string;
  channelRoute?: ChannelRoute;
}

export interface ActiveSinger {
  player: PlayerConfig;
  mic: MicConfig;
  trackNumber: number; // 1 for P1 / Solo, 2 for P2, etc.
}

export type PitchDifficulty = 'easy' | 'medium' | 'normal' | 'hard' | 'strict';

/** Display-only labels and UI badges for the difficulty selector. Tolerance logic lives strictly in Rust. */
export interface PitchDifficultyDisplayConfig {
  name: string;
  badge: string;
  toleranceText: string;
  description: string;
}

export type PitchDifficultyConfig = PitchDifficultyDisplayConfig;

export const PITCH_DIFFICULTY_DISPLAY_CONFIGS: Record<PitchDifficulty, PitchDifficultyDisplayConfig> = {
  easy: {
    name: 'Easy',
    badge: '±2 st',
    toleranceText: '±2 Semitones',
    description: 'Casual & forgiving. Hitting within ±2 semitones scores a hit. Ideal for parties and beginners.',
  },
  normal: {
    name: 'Normal',
    badge: '±1 st',
    toleranceText: '±1 Semitone',
    description: 'Standard balanced karaoke. Hitting within ±1 semitone scores a hit.',
  },
  medium: {
    name: 'Normal',
    badge: '±1 st',
    toleranceText: '±1 Semitone',
    description: 'Standard balanced karaoke. Hitting within ±1 semitone scores a hit.',
  },
  hard: {
    name: 'Hard',
    badge: 'Exact',
    toleranceText: 'Exact Note (0 st)',
    description: 'Strict pitch accuracy. Requires singing the exact note, with a brief vocal onset scoop window.',
  },
  strict: {
    name: 'Strict / Pro',
    badge: 'Pro',
    toleranceText: 'Exact (Zero Scoop)',
    description:
      'Vocal perfectionist mode. Requires exact note match from the very first millisecond with zero attack scoop leniency.',
  },
};

export const PITCH_DIFFICULTY_CONFIGS = PITCH_DIFFICULTY_DISPLAY_CONFIGS;

export interface MatchResults {
  resultId: string;
}
