import { useState, useRef, useEffect, useCallback } from 'react';
import {
  previewPlay,
  previewStop,
  previewSetKey,
  previewSetVocalVolume,
} from '../../services/api';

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
 * - Stops on song duration end or when stop() is explicitly called.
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
  const endTimerRef = useRef<number | null>(null);
  const playStartedAtRef = useRef<number>(0);

  const stop = useCallback(() => {
    if (endTimerRef.current) {
      clearTimeout(endTimerRef.current);
      endTimerRef.current = null;
    }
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
      const defaultStartMs =
        previewStartMs ?? (durationMs && durationMs > 0 ? durationMs * 0.3 : 0);
      await previewPlay(
        audioPath,
        vocalsPath,
        instrumentalPath,
        defaultStartMs,
        currentKey,
        guideVocalVolume
      );
      setIsPlaying(true);
      playStartedAtRef.current = performance.now();

      if (endTimerRef.current) {
        clearTimeout(endTimerRef.current);
        endTimerRef.current = null;
      }
      if (durationMs && durationMs > defaultStartMs) {
        const remainingMs = durationMs - defaultStartMs;
        endTimerRef.current = window.setTimeout(() => {
          stop();
        }, remainingMs);
      }
    } catch (err) {
      console.warn('Failed to start preview:', err);
      setIsPlaying(false);
      previewStop().catch(() => {});
      onError?.(err);
    }
  }, [
    audioPath,
    vocalsPath,
    instrumentalPath,
    previewStartMs,
    durationMs,
    brokenReason,
    currentKey,
    guideVocalVolume,
    onError,
    stop,
  ]);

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
      if (endTimerRef.current) {
        clearTimeout(endTimerRef.current);
        endTimerRef.current = null;
      }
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
