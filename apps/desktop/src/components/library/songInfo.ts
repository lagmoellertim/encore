import type { BestScoreInfo, SongSummary } from '../viewTypes';

/*
 * What the Library's song card shows beyond SongSummary (Encore, 2026-11-14): the card colour, the length, a
 * difficulty (from karaoke_core::song_difficulty; 0 until the notes are loaded), the modes, the best score with its medal (from the song detail, only when
 * the song has been sung).
 */

export interface EncoreSongInfo {
  /** The card colour: the song's screen colour lifted bright, so dark ink reads on it. Grey covers stay grey. */
  color: string;
  length: string;
  difficulty: number;
  modes: string;
  best: string | null;
  medal: string;
}

import { cardColor, minutes } from '../../design-system/encore';

function medalOf(score: number): string {
  if (score >= 9000) return 'Platinum';
  if (score >= 8000) return 'Gold';
  if (score >= 7000) return 'Silver';
  return 'Bronze';
}

export function songInfo(song: SongSummary, best: BestScoreInfo | null | undefined, difficulty = 0): EncoreSongInfo {
  return {
    color: cardColor(song),
    length: minutes(song.duration_ms),
    difficulty,
    modes: song.is_duet ? 'Solo · Duet' : 'Solo',
    best: best ? Math.round(best.score).toLocaleString('en') : null,
    medal: best ? medalOf(best.score) : '',
  };
}

/** The first letter a song files under for A–Z, ignoring accents; '#' for anything else. */
export function letterOf(text: string): string {
  const c = text.normalize('NFD').replace(/\p{M}/gu, '').trim().charAt(0).toUpperCase();
  return /[A-Z]/.test(c) ? c : '#';
}

export const ALPHABET = '#ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
