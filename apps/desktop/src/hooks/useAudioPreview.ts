import { useEffect, useRef, useState } from 'react';
import { previewPlay, previewStop } from '../services/api';

export interface AudioPreviewTrackInfo {
  audioPath?: string | null;
  vocalsPath?: string | null;
  previewAudioPath?: string | null;
  startMs?: number | null;
}

interface AudioPreviewOptions {
  enabled?: boolean;
  debounceMs?: number;
  maxVolume?: number;
}

export function useAudioPreview(
  target?: string | AudioPreviewTrackInfo | null,
  options: AudioPreviewOptions = {}
) {
  const { enabled = true, debounceMs = 350 } = options;
  const debounceTimerRef = useRef<number | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);

  // Parse track parameters whether passed as string or object
  const trackInfo: AudioPreviewTrackInfo | null =
    typeof target === 'string'
      ? { audioPath: target }
      : target ?? null;

  const audioPath = trackInfo?.audioPath;
  const vocalsPath = trackInfo?.vocalsPath;
  const previewAudioPath = trackInfo?.previewAudioPath;
  const startMs = trackInfo?.startMs;

  useEffect(() => {
    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }

    if (!enabled || (!previewAudioPath && !audioPath && !vocalsPath)) {
      previewStop().catch(() => {});
      setIsPlaying(false);
      return;
    }

    debounceTimerRef.current = window.setTimeout(async () => {
      try {
        const targetAudio = previewAudioPath || audioPath;
        if (!targetAudio) {
          await previewStop();
          setIsPlaying(false);
          return;
        }

        const targetVocals = previewAudioPath ? undefined : vocalsPath;
        await previewPlay(targetAudio, targetVocals, startMs);
        setIsPlaying(true);
      } catch (err) {
        setIsPlaying(false);
      }
    }, debounceMs);

    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
        debounceTimerRef.current = null;
      }
      previewStop().catch(() => {});
      setIsPlaying(false);
    };
  }, [enabled, debounceMs, previewAudioPath, audioPath, vocalsPath, startMs]);

  return { isPlaying };
}
