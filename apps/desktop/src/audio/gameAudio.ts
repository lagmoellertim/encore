/**
 * AuraKaraoke UI Sound Effects Engine
 * Dispatches UI sound events to the Rust audio engine sfx bus.
 * All sound generation and playback runs natively in Rust.
 */

import { playUiSound, setUiSoundConfig } from '../services/api';

class GameSoundEngine {
  private isMuted: boolean = false;
  private volume: number = 0.4;

  constructor() {
    try {
      const savedMuted = localStorage.getItem('aura_ui_sfx_muted');
      if (savedMuted !== null) {
        this.isMuted = savedMuted === 'true';
      }
      const savedVol = localStorage.getItem('aura_ui_sfx_volume');
      if (savedVol !== null) {
        this.volume = parseFloat(savedVol);
      }
    } catch (_) {}

    setUiSoundConfig(this.volume, this.isMuted).catch(() => {});
  }

  public setMuted(muted: boolean) {
    this.isMuted = muted;
    try {
      localStorage.setItem('aura_ui_sfx_muted', String(muted));
    } catch (_) {}
    setUiSoundConfig(this.volume, this.isMuted).catch(() => {});
  }

  public getMuted(): boolean {
    return this.isMuted;
  }

  public setVolume(vol: number) {
    this.volume = Math.max(0, Math.min(1, vol));
    try {
      localStorage.setItem('aura_ui_sfx_volume', String(this.volume));
    } catch (_) {}
    setUiSoundConfig(this.volume, this.isMuted).catch(() => {});
  }

  public getVolume(): number {
    return this.volume;
  }

  /**
   * Subtle tick for D-Pad / Arrow navigation
   */
  public playNavigate() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('navigate').catch(() => {});
  }

  /**
   * Crisp, punchy blip for Confirm / Select (A / Enter)
   */
  public playConfirm() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('confirm').catch(() => {});
  }

  /**
   * Deep soft thud for Cancel / Back (B / Escape)
   */
  public playCancel() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('cancel').catch(() => {});
  }

  /**
   * Smooth tonal whoosh for switching tabs / bumpers (LB / RB)
   */
  public playTabSwitch() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('tab').catch(() => {});
  }

  /**
   * Triumphant chime for launching the song / ready up
   */
  public playStartShow() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('start').catch(() => {});
  }

  /**
   * Quick pleasant click for toggle switches or steppers
   */
  public playToggle() {
    if (this.isMuted || this.volume <= 0) return;
    playUiSound('toggle').catch(() => {});
  }
}

export const gameSound = new GameSoundEngine();
