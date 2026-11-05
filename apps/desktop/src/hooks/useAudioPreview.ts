import { useEffect, useRef, useState, useCallback } from 'react';
import { previewPlay, previewStop } from '../services/api';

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
  const { enabled = true, debounceMs = 600, isScrolling = false } = options;
  const debounceTimerRef = useRef<number | null>(null);
  const animRef = useRef<number | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [positionMs, setPositionMs] = useState(0);
  const [progress, setProgress] = useState(0);

  // Parse track parameters whether passed as string or object
  const trackInfo: AudioPreviewTrackInfo | null =
    typeof target === 'string'
      ? { audioPath: target }
      : target ?? null;

  const audioPath = trackInfo?.audioPath;
  const vocalsPath = trackInfo?.vocalsPath;
  const previewAudioPath = trackInfo?.previewAudioPath;
  const durationMs = trackInfo?.durationMs || 0;
  const brokenReason = trackInfo?.brokenReason;

  const defaultStartMs =
    trackInfo?.startMs ?? (durationMs > 0 ? durationMs * 0.3 : 0);
  const defaultProgress =
    durationMs > 0 ? Math.max(0, Math.min(1, defaultStartMs / durationMs)) : 0.3;

  const stop = useCallback(() => {
    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
    if (animRef.current) {
      cancelAnimationFrame(animRef.current);
      animRef.current = null;
    }
    previewStop().catch(() => {});
    setIsPlaying(false);
  }, []);

  useEffect(() => {
    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
    if (animRef.current) {
      cancelAnimationFrame(animRef.current);
      animRef.current = null;
    }

    if (
      !enabled ||
      isScrolling ||
      brokenReason ||
      (!previewAudioPath && !audioPath && !vocalsPath)
    ) {
      previewStop().catch(() => {});
      setIsPlaying(false);
      setPositionMs(defaultStartMs);
      setProgress(defaultProgress);
      return;
    }

    // Reset initial progress for the focused song while resting
    setPositionMs(defaultStartMs);
    setProgress(defaultProgress);

    debounceTimerRef.current = window.setTimeout(async () => {
      try {
        const targetAudio = previewAudioPath || audioPath;
        if (!targetAudio) {
          await previewStop();
          setIsPlaying(false);
          return;
        }

        const targetVocals = previewAudioPath ? undefined : vocalsPath;
        await previewPlay(targetAudio, targetVocals, defaultStartMs);
        setIsPlaying(true);

        const startTime = performance.now();
        const step = () => {
          const elapsed = performance.now() - startTime;
          const currentPos = defaultStartMs + elapsed;
          setPositionMs(currentPos);
          if (durationMs > 0) {
            const prog = Math.min(1, currentPos / durationMs);
            setProgress(prog);
            if (prog >= 1) {
              previewStop().catch(() => {});
              setIsPlaying(false);
              return;
            }
          }
          animRef.current = requestAnimationFrame(step);
        };
        animRef.current = requestAnimationFrame(step);
      } catch (err) {
        setIsPlaying(false);
      }
    }, debounceMs);

    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
        debounceTimerRef.current = null;
      }
      if (animRef.current) {
        cancelAnimationFrame(animRef.current);
        animRef.current = null;
      }
    };
  }, [
    enabled,
    debounceMs,
    isScrolling,
    previewAudioPath,
    audioPath,
    vocalsPath,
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

  return { isPlaying, positionMs, progress, stop };
}
