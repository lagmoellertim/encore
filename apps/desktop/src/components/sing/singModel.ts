/**
 * The song data the Sing View reads, as local structural types. The View folder
 * imports nothing from ipc/ or types.ts, which re-exports ipc: the generated types are structurally
 * compatible, so the container passes its IPC data straight in.
 * Only the fields the View reads are listed.
 */

export type SingNoteType = 'Regular' | 'Golden' | 'Freestyle' | 'Rap' | 'RapGolden';

export interface SingNote {
  note_type: SingNoteType;
  pitch: number;
  lyric: string;
  start_ms: number;
  duration_ms: number;
  end_ms: number;
}

export interface SingLine {
  notes: SingNote[];
  start_ms: number;
  end_ms: number;
}

export interface SingPart {
  name: string;
  lines: SingLine[];
}

export interface SingSong {
  parts: SingPart[];
  total_duration_ms: number;
}

export interface SingSongSummary {
  title: string;
  artist: string;
  cover: string | null;
  duration_ms: number;
}

export interface SingTimelineGap {
  kind: 'intro' | 'break' | 'outro';
  start_ms: number;
  end_ms: number;
  landing_ms: number | null;
}

export interface SingTimelineModel {
  gaps: SingTimelineGap[];
}

export interface SingActiveNote {
  part_index: number;
  line_index: number;
  note_index: number;
  note_type: SingNoteType;
  start_ms: number;
  end_ms: number;
  duration_ms: number;
  pitch: number;
  lyric: string;
}

/** The stretch of a note one frame earned in the score, in song ms (mic-local time). */
export interface SingCredit {
  line_index: number;
  note_index: number;
  note_start_ms: number;
  from_ms: number;
  to_ms: number;
}

/** One pitch frame of one mic, as the highway and trail read it. */
export interface SingPitchFrame {
  mic_local_ms: number;
  song_ms: number;
  is_voicing: boolean;
  is_hit: boolean;
  active_note: SingActiveNote | null;
  projected_pitch: number;
  display_pitch: number;
  smoothed_pitch: number;
  octave_offset: number;
  raw_midi: number;
  filtered_midi: number;
  clarity: number;
  rms: number;
  glitch: unknown;
  /** What this frame earned on its note. The highway fills only these spans. */
  credit?: SingCredit | null;
}
