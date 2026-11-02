/**
 * AuraKaraoke UI Sound Effects Engine
 * Dispatches UI sound events to the Rust audio engine sfx bus.
 * All sound generation and playback runs natively in Rust.
 */

import { playUiSound } from '../services/api';
import { getSettings, updateSettings } from '../hooks/useSettings';

class GameSoundEngine {
  public setMuted(muted: boolean) {
    updateSettings({ ui_sfx_muted: muted }).catch(() => {});
  }

  public getMuted(): boolean {
    return getSettings().ui_sfx_muted;
  }

  public setVolume(vol: number) {
    const clamped = Math.max(0, Math.min(1, vol));
    updateSettings({ ui_sfx_volume: clamped }).catch(() => {});
  }

  public getVolume(): number {
    return getSettings().ui_sfx_volume;
  }

  /**
   * Subtle tick for D-Pad / Arrow navigation
   */
  public playNavigate() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('navigate').catch(() => {});
  }

  /**
   * Crisp, punchy blip for Confirm / Select (A / Enter)
   */
  public playConfirm() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('confirm').catch(() => {});
  }

  /**
   * Deep soft thud for Cancel / Back (B / Escape)
   */
  public playCancel() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('cancel').catch(() => {});
  }

  /**
   * Smooth tonal whoosh for switching tabs / bumpers (LB / RB)
   */
  public playTabSwitch() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('tab').catch(() => {});
  }

  /**
   * Triumphant chime for launching the song / ready up
   */
  public playStartShow() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('start').catch(() => {});
  }

  /**
   * Quick pleasant click for toggle switches or steppers
   */
  public playToggle() {
    if (this.getMuted() || this.getVolume() <= 0) return;
    playUiSound('toggle').catch(() => {});
  }
}

export const gameSound = new GameSoundEngine();
