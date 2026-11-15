import type { BestScoreInfo, SongSummary } from '../viewTypes';

/*
 * What the Library's song card shows beyond SongSummary (Encore, 2026-11-14): the card colour, the length, a
 * difficulty from how dense the notes are, the modes, the best score with its medal (from the song detail, only when
 * the song has been sung), and the decorative preview lane.
 */

export interface EncoreSongInfo {
  /** The card colour: the song's screen colour lifted bright, so dark ink reads on it. Grey covers stay grey. */
  color: string;
  length: string;
  difficulty: number;
  modes: string;
  best: string | null;
  medal: string;
  /** Short note bars of the chorus preview, in % across and px down a 52 px lane. */
  lane: { left: number; top: number; width: number; past: boolean }[];
}

function hash(id: string): number {
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return h;
}

import { cardColor, minutes } from '../../design-system/encore';

/** The board's lane: bars from left to right, the ones before the 36% playhead fully drawn. */
function laneOf(seed: number) {
  const bars: EncoreSongInfo['lane'] = [];
  let x = 3;
  let n = seed * 97 + 13;
  while (x < 92) {
    n = (n * 9301 + 49297) % 233280;
    const r = n / 233280;
    const w = 4 + Math.round(r * 7);
    const t = 8 + Math.round((((n * 7) % 233280) / 233280) * 32);
    bars.push({ left: x, top: t, width: w, past: x + w < 36 });
    x += w + 1.5 + r * 2.5;
  }
  return bars;
}

function medalOf(score: number): string {
  if (score >= 9000) return 'Platinum';
  if (score >= 8000) return 'Gold';
  if (score >= 7000) return 'Silver';
  return 'Bronze';
}

export function songInfo(song: SongSummary, best: BestScoreInfo | null | undefined): EncoreSongInfo {
  const h = hash(song.id);
  const perMinute = song.note_count / Math.max(1, song.duration_ms / 60000);
  return {
    color: cardColor(song),
    length: minutes(song.duration_ms),
    difficulty: Math.max(1, Math.min(5, Math.round(perMinute / 22))),
    modes: song.is_duet ? 'Solo · Duet' : 'Solo',
    best: best ? Math.round(best.score).toLocaleString('en') : null,
    medal: best ? medalOf(best.score) : '',
    lane: laneOf((h % 997) + 1),
  };
}

/** The first letter a song files under for A–Z, ignoring accents; '#' for anything else. */
export function letterOf(text: string): string {
  const c = text.normalize('NFD').replace(/\p{M}/gu, '').trim().charAt(0).toUpperCase();
  return /[A-Z]/.test(c) ? c : '#';
}

export const ALPHABET = '#ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');
