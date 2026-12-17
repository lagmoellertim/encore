import { useState, useRef, useEffect, useCallback } from 'react';
import { previewPlay, previewPosition, previewStop, previewSetKey, previewSetVocalVolume } from '../../services/api';

// How often the engine is asked whether the preview still plays, so it starts again once the song has ended.
const LOOP_CHECK_MS = 250;

export interface UseGetReadyPreviewOptions {
  audioPath?: string | null;
  /** The song's own `#VOCALS` and `#INSTRUMENTAL` names; Rust finds the files and plays the stems
   * when both exist, so the guide vocal level is heard. */
  vocalsPath?: string | null;
  instrumentalPath?: string | null;
  previewStartMs?: number | null;
  durationMs?: number | null;
  brokenReason?: string | null;
  currentKey: number;
  guideVocalVolume: number; // 0.0 - 1.0
  onError?: (error: unknown) => void;
}

export interface UseGetReadyPreviewReturn {
  isPlaying: boolean;
  play: () => Promise<void>;
  stop: () => void;
  toggle: () => void;
}

/**
 * Manages audio preview playback for the Get Ready screen Sound card.
 * - Starts from preview section (preview_start_ms, else 30% in) at current key with vocal mix.
 * - Changes key and vocal volume live without restarting playback.
 * - Plays the song to the end of its audio, then starts again from the song's very start, until stop() is called.
 * - Emits toast callback onError if playback cannot be started.
 */
export function useGetReadyPreview({
  audioPath,
  vocalsPath,
  instrumentalPath,
  previewStartMs,
  durationMs,
  brokenReason,
  currentKey,
  guideVocalVolume,
  onError,
}: UseGetReadyPreviewOptions): UseGetReadyPreviewReturn {
  const [isPlaying, setIsPlaying] = useState(false);
  const loopTimerRef = useRef<number | null>(null);
  // The key and guide vocal level now, so a loop starts again with what the singer last chose.
  const keyRef = useRef(currentKey);
  keyRef.current = currentKey;
  const vocalVolumeRef = useRef(guideVocalVolume);
  vocalVolumeRef.current = guideVocalVolume;

  const clearLoopTimer = () => {
    if (loopTimerRef.current) {
      clearInterval(loopTimerRef.current);
      loopTimerRef.current = null;
    }
  };

  const stop = useCallback(() => {
    clearLoopTimer();
    previewStop().catch(() => {});
    setIsPlaying(false);
  }, []);

  const play = useCallback(async () => {
    if (!audioPath || brokenReason) {
      setIsPlaying(false);
      onError?.(new Error("Couldn't play a preview"));
      return;
    }

    try {
      const defaultStartMs = previewStartMs ?? (durationMs && durationMs > 0 ? durationMs * 0.3 : 0);
      const start = (fromMs: number) =>
        previewPlay(audioPath, vocalsPath, instrumentalPath, fromMs, keyRef.current, vocalVolumeRef.current);
      await start(defaultStartMs);
      setIsPlaying(true);

      // Once the engine has reported the preview and then lets it go, its audio has ended: start it again
      // from the song's very start.
      clearLoopTimer();
      let heard = false;
      let restarting = false;
      const timer = window.setInterval(() => {
        if (restarting) return;
        void previewPosition()
          .catch(() => null)
          .then((pos) => {
            if (loopTimerRef.current !== timer) return;
            if (pos !== null) {
              heard = true;
              return;
            }
            if (!heard) return;
            heard = false;
            restarting = true;
            start(0)
              .catch((err) => {
                console.warn('Failed to loop preview:', err);
                if (loopTimerRef.current === timer) stop();
              })
              .finally(() => {
                restarting = false;
              });
          });
      }, LOOP_CHECK_MS);
      loopTimerRef.current = timer;
    } catch (err) {
      console.warn('Failed to start preview:', err);
      setIsPlaying(false);
      previewStop().catch(() => {});
      onError?.(err);
    }
  }, [audioPath, vocalsPath, instrumentalPath, previewStartMs, durationMs, brokenReason, onError, stop]);

  const toggle = useCallback(() => {
    if (isPlaying) {
      stop();
    } else {
      play().catch(console.warn);
    }
  }, [isPlaying, stop, play]);

  // Retune live if key changes while preview is playing
  const prevKeyRef = useRef(currentKey);
  useEffect(() => {
    if (isPlaying && prevKeyRef.current !== currentKey) {
      previewSetKey(currentKey).catch(console.warn);
    }
    prevKeyRef.current = currentKey;
  }, [currentKey, isPlaying]);

  // Adjust vocal volume live if volume setting changes while preview is playing
  const prevVolRef = useRef(guideVocalVolume);
  useEffect(() => {
    if (isPlaying && prevVolRef.current !== guideVocalVolume) {
      previewSetVocalVolume(guideVocalVolume).catch(console.warn);
    }
    prevVolRef.current = guideVocalVolume;
  }, [guideVocalVolume, isPlaying]);

  // Stop if audio track changes while playing
  const currentTrack = `${audioPath}|${vocalsPath}|${instrumentalPath}`;
  const prevTrackRef = useRef(currentTrack);
  useEffect(() => {
    if (prevTrackRef.current !== currentTrack) {
      prevTrackRef.current = currentTrack;
      if (isPlaying) {
        stop();
      }
    }
  }, [currentTrack, isPlaying, stop]);

  // Cleanup on unmount
  useEffect(() => {
    return () => {
      clearLoopTimer();
      previewStop().catch(() => {});
    };
  }, []);

  return {
    isPlaying,
    play,
    stop,
    toggle,
  };
}
