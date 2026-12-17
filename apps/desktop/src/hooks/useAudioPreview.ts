import { useEffect, useRef, useState, useCallback } from 'react';
import { previewPlay, previewPosition, previewStop } from '../services/api';

// Each update renders the whole screen, and a progress bar over minutes needs no more than this.
const PROGRESS_INTERVAL_MS = 250;

export interface AudioPreviewTrackInfo {
  audioPath?: string | null;
  vocalsPath?: string | null;
  previewAudioPath?: string | null;
  startMs?: number | null;
  durationMs?: number | null;
  brokenReason?: string | null;
}

export interface AudioPreviewOptions {
  enabled?: boolean;
  debounceMs?: number;
  maxVolume?: number;
  isScrolling?: boolean;
}

export interface UseAudioPreviewReturn {
  isPlaying: boolean;
  positionMs: number;
  progress: number;
  stop: () => void;
}

export function useAudioPreview(
  target?: string | AudioPreviewTrackInfo | null,
  options: AudioPreviewOptions = {}
): UseAudioPreviewReturn {
  const { enabled = true, debounceMs = 150, isScrolling = false } = options;
  const startTimerRef = useRef<number | null>(null);
  const progressTimerRef = useRef<number | null>(null);
  // Whether a start was still waiting when focus moved again. The effect's cleanup has already
  // cleared the timer by then, so the timer can't tell.
  const startPendingRef = useRef(false);
  const runRef = useRef(0);
  // What the engine is playing, so moving away and back or scrolling doesn't restart a song.
  const playingKeyRef = useRef<string | null>(null);
  const playStartedAtRef = useRef(0);
  // Where in the song the engine was last started: the preview start, or 0 once the preview loops.
  const playedFromMsRef = useRef(0);
  // Whether the engine has reported the playing preview yet; once it stops reporting it, the audio has ended.
  const heardRef = useRef(false);
  const [isPlaying, setIsPlaying] = useState(false);
  const [positionMs, setPositionMs] = useState(0);
  const [progress, setProgress] = useState(0);

  // Parse track parameters whether passed as string or object
  const trackInfo: AudioPreviewTrackInfo | null = typeof target === 'string' ? { audioPath: target } : (target ?? null);

  const durationMs = trackInfo?.durationMs || 0;
  const brokenReason = trackInfo?.brokenReason;
  const targetAudio = trackInfo?.previewAudioPath || trackInfo?.audioPath;
  const targetVocals = trackInfo?.previewAudioPath ? undefined : trackInfo?.vocalsPath;

  const defaultStartMs = trackInfo?.startMs ?? (durationMs > 0 ? durationMs * 0.3 : 0);
  const defaultProgress = durationMs > 0 ? Math.max(0, Math.min(1, defaultStartMs / durationMs)) : 0.3;
  const trackKey = targetAudio ? `${targetAudio}|${targetVocals ?? ''}|${defaultStartMs}` : null;

  const cancelPending = useCallback(() => {
    runRef.current += 1;
    if (startTimerRef.current) {
      clearTimeout(startTimerRef.current);
      startTimerRef.current = null;
    }
    if (progressTimerRef.current) {
      clearInterval(progressTimerRef.current);
      progressTimerRef.current = null;
    }
  }, []);

  const stop = useCallback(() => {
    cancelPending();
    startPendingRef.current = false;
    playingKeyRef.current = null;
    previewStop().catch(() => {});
    setIsPlaying(false);
  }, [cancelPending]);

  useEffect(() => {
    const wasWaitingToStart = startPendingRef.current;
    startPendingRef.current = false;
    cancelPending();
    const run = runRef.current;

    // The engine's heard position, so what follows the preview (the Library's lane) stays with the audio. Outside
    // the app, or if the engine has none, the time since the preview started stands in.
    const showPosition = () => {
      const estimate = playedFromMsRef.current + performance.now() - playStartedAtRef.current;
      void previewPosition()
        .catch(() => null)
        .then((heard) => {
          if (runRef.current !== run) return;
          if (heard !== null) heardRef.current = true;
          // The engine had the preview and has let it go: the audio played to its end. Start it again from
          // the song's very start, for as long as the song keeps focus.
          else if (heardRef.current && playingKeyRef.current === trackKey) {
            loop();
            return;
          }
          applyPosition(heard ?? estimate);
        });
    };
    const applyPosition = (currentPos: number) => {
      setPositionMs(currentPos);
      // The duration is the end of the last note; the audio plays on past it and the bar stays full.
      if (durationMs > 0) setProgress(Math.min(1, currentPos / durationMs));
    };
    const loop = () => {
      if (!targetAudio) return;
      heardRef.current = false;
      void previewPlay(targetAudio, targetVocals, null, 0)
        .then(() => {
          if (runRef.current !== run) return;
          playedFromMsRef.current = 0;
          playStartedAtRef.current = performance.now();
        })
        .catch(() => {
          if (runRef.current === run) stop();
        });
    };
    const showPlaying = () => {
      setIsPlaying(true);
      showPosition();
      if (playingKeyRef.current) {
        progressTimerRef.current = window.setInterval(showPosition, PROGRESS_INTERVAL_MS);
      }
    };

    if (!enabled || brokenReason || !targetAudio) {
      stop();
      setPositionMs(defaultStartMs);
      setProgress(defaultProgress);
      return;
    }

    if (playingKeyRef.current === trackKey) {
      showPlaying();
      return cancelPending;
    }

    // One step crossfades, so the old song carries on until this one starts. If focus keeps moving,
    // nothing starts until it rests, and the old song mustn't play on over songs it doesn't belong to.
    if (playingKeyRef.current && (wasWaitingToStart || isScrolling)) {
      playingKeyRef.current = null;
      previewStop().catch(() => {});
    }
    setIsPlaying(false);
    setPositionMs(defaultStartMs);
    setProgress(defaultProgress);

    if (isScrolling) return cancelPending;

    startPendingRef.current = true;
    startTimerRef.current = window.setTimeout(() => {
      void (async () => {
        startPendingRef.current = false;
        playingKeyRef.current = trackKey;
        heardRef.current = false;
        try {
          await previewPlay(targetAudio, targetVocals, null, defaultStartMs);
          // The audio starts once the engine has opened and sought the file, which is when this resolves.
          playedFromMsRef.current = defaultStartMs;
          playStartedAtRef.current = performance.now();
          // Focus moved on while this was starting.
          if (runRef.current === run) showPlaying();
        } catch {
          if (playingKeyRef.current === trackKey) playingKeyRef.current = null;
          if (runRef.current === run) setIsPlaying(false);
        }
      })();
    }, debounceMs);

    return cancelPending;
  }, [
    cancelPending,
    stop,
    enabled,
    debounceMs,
    isScrolling,
    trackKey,
    targetAudio,
    targetVocals,
    defaultStartMs,
    defaultProgress,
    durationMs,
    brokenReason,
  ]);

  // Clean up playback on complete unmount
  useEffect(() => {
    return () => {
      previewStop().catch(() => {});
    };
  }, []);

  // Checked here too, so a row that just got focus never shows as playing for a frame.
  return { isPlaying: isPlaying && playingKeyRef.current === trackKey, positionMs, progress, stop };
}
