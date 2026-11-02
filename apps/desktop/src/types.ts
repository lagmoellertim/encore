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
  MicStatus,
  MicLevel,
  MicLevelsEvent,
  MicListenRequest,
  MicListenTarget,
  MicListenMode,
  BestScoreInfo,
  SongDetail,
  ShelfInfo,
  SearchMatchField,
  LibraryQueryArgs,
  LibraryQueryResult,
  LibraryScanProgressEvent,
  MicPitchEvent,
  MicsChangedEvent,
  AudioDeviceInfo,
  MediaSessionInfo,
  PlaybackState,
  RuntimeFlags,
  UiSoundKind,
  AppError,
  PadButton,
  PadDeviceInfo,
  PadDevicesEvent,
  PadFamily,
  PadInputEvent,
} from './ipc';

export type { AudioEngineState, BusGains } from './ipc/debug_bindings';

import type { PitchResult as RustPitchResult } from './ipc';

export type ChannelRoute = 'All' | 'Left' | 'Right';

export type PlayerPitchEvent = {
  player: number;
  pitch: PitchResult;
};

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

export interface ScoreStats {
  score: number;
  combo: number;
  maxCombo: number;
  notesHit: number;
  totalNotes: number;
  goldenHit: number;
  totalGolden: number;
  accuracy: number;
  rating: string;
}

export type PitchDifficulty = 'easy' | 'medium' | 'normal' | 'hard' | 'strict';

export interface PitchDifficultyConfig {
  tolerance: number; // steady-state semitone tolerance (e.g. 0, 1, 2)
  allowOnsetScoop: boolean; // whether initial 160ms attack scoop bonus is allowed
  name: string;
  badge: string;
  toleranceText: string;
  description: string;
}

export const PITCH_DIFFICULTY_CONFIGS: Record<PitchDifficulty, PitchDifficultyConfig> = {
  easy: {
    tolerance: 2,
    allowOnsetScoop: true,
    name: 'Easy',
    badge: '±2 st',
    toleranceText: '±2 Semitones',
    description: 'Casual & forgiving. Hitting within ±2 semitones scores a hit. Ideal for parties and beginners.',
  },
  normal: {
    tolerance: 1,
    allowOnsetScoop: true,
    name: 'Normal',
    badge: '±1 st',
    toleranceText: '±1 Semitone',
    description: 'Standard balanced karaoke. Hitting within ±1 semitone scores a hit.',
  },
  medium: {
    tolerance: 1,
    allowOnsetScoop: true,
    name: 'Normal',
    badge: '±1 st',
    toleranceText: '±1 Semitone',
    description: 'Standard balanced karaoke. Hitting within ±1 semitone scores a hit.',
  },
  hard: {
    tolerance: 0,
    allowOnsetScoop: true,
    name: 'Hard',
    badge: 'Exact',
    toleranceText: 'Exact Note (0 st)',
    description: 'Strict pitch accuracy. Requires singing the exact note, with a brief vocal onset scoop window.',
  },
  strict: {
    tolerance: 0,
    allowOnsetScoop: false,
    name: 'Strict / Pro',
    badge: 'Pro',
    toleranceText: 'Exact (Zero Scoop)',
    description: 'Vocal perfectionist mode. Requires exact note match from the very first millisecond with zero attack scoop leniency.',
  },
};

export interface PlayerMatchResult {
  player: PlayerConfig;
  mic: MicConfig;
  stats: ScoreStats;
  trackNumber: number;
}

export interface MatchResults {
  isMultiplayer: boolean;
  singers?: PlayerMatchResult[];
  p1: ScoreStats;
  p2?: ScoreStats;
  p1Config: PlayerConfig;
  p2Config?: PlayerConfig;
  difficulty?: PitchDifficulty;
}
