export type NoteType = 'Regular' | 'Golden' | 'Freestyle' | 'Rap' | 'RapGolden';

export type ChannelRoute = 'All' | 'LeftOnly' | 'RightOnly';

export interface Note {
  player: number;
  note_type: NoteType;
  start_beat: number;
  duration_beats: number;
  pitch: number;
  lyric: string;
  start_ms: number;
  duration_ms: number;
  end_ms: number;
}

export interface Line {
  player: number;
  notes: Note[];
  start_beat: number;
  end_beat: number;
  start_ms: number;
  end_ms: number;
}

export interface SongHeader {
  title: string;
  artist: string;
  mp3: string;
  vocals?: string;
  bpm: number;
  gap: number;
  cover?: string;
  background?: string;
  video?: string;
  videogap?: number;
  genre?: string;
  year?: number;
  language?: string;
  edition?: string;
  creator?: string;
  p1_name?: string;
  p2_name?: string;
}

export interface Song {
  header: SongHeader;
  lines: Line[];
  total_duration_ms: number;
  min_pitch: number;
  max_pitch: number;
  is_duet: boolean;
}

export interface SongSummary {
  id: string;
  path: string;
  title: string;
  artist: string;
  bpm: number;
  duration_ms: number;
  cover?: string;
  video?: string;
  mp3?: string;
  vocals?: string;
  preview_mp3?: string;
  preview_start_ms?: number;
  genre?: string;
  year?: number;
  language?: string;
  note_count: number;
  has_golden_notes: boolean;
  is_duet: boolean;
  p1_name?: string;
  p2_name?: string;
}

export interface PitchResult {
  frequency: number;
  clarity: number;
  rms: number;
  midi_note: number;
  semitone: number;
  cents_offset: number;
  note_name: string;
  receivedAt?: number; // timestamp in ms from performance.now()
}

export interface MicPitchEvent {
  mic_id: string;
  pitch: PitchResult;
}

export interface PlayerPitchEvent {
  player: number;
  pitch: PitchResult;
}

export interface AudioDeviceInfo {
  id: string;
  name: string;
  display_name: string;
  default: boolean;
  max_channels: number;
}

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

export interface PluginManifest {
  id: string;
  name: string;
  version: string;
  author?: string;
  description: string;
  entrypoint: string;
  capabilities: string[];
}

export interface SongSearchResult {
  id: string;
  title: string;
  artist: string;
  year?: number;
  language?: string;
  genre?: string;
  has_video: boolean;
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

export type PitchDifficulty = 'easy' | 'medium' | 'hard' | 'strict';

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

export interface MediaSessionInfo {
  video_stream_url?: string;
  duration_ms: number;
}

export interface PlaybackState {
  position_ms: number;
  duration_ms: number;
  is_playing: boolean;
  finished: boolean;
  vocal_volume: number;
  master_volume?: number;
}

export interface RuntimeFlags {
  headless: boolean;
  muted: boolean;
}

export interface EchoCancellerConfig {
  enabled: boolean;
  aggressiveness: number;
  manual_delay_ms?: number;
  dynamic_gate_coupling: number;
}

export interface EchoCalibrationResult {
  delay_ms: number;
  delay_samples: number;
  coupling_ratio: number;
  correlation_score: number;
  description: string;
}



