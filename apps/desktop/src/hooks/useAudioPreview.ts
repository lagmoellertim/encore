import { useEffect, useRef, useState } from 'react';
import { getMediaUrlSync, getRuntimeFlags } from '../services/api';

export interface AudioPreviewTrackInfo {
  audioPath?: string;
  vocalsPath?: string;
  previewAudioPath?: string;
  startMs?: number;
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
  const { enabled = true, debounceMs = 350, maxVolume = 0.35 } = options;
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const vocalsRef = useRef<HTMLAudioElement | null>(null);
  const fadeIntervalRef = useRef<number | null>(null);
  const debounceTimerRef = useRef<number | null>(null);
  const [isPlaying, setIsPlaying] = useState(false);
  const [isMuted, setIsMuted] = useState(false);

  useEffect(() => {
    getRuntimeFlags().then((flags) => {
      if (flags.muted) {
        setIsMuted(true);
      }
    });
  }, []);

  // Parse track parameters whether passed as string or object
  const trackInfo: AudioPreviewTrackInfo | null =
    typeof target === 'string'
      ? { audioPath: target }
      : target ?? null;

  const audioPath = trackInfo?.audioPath;
  const vocalsPath = trackInfo?.vocalsPath;
  const previewAudioPath = trackInfo?.previewAudioPath;
  const startMs = trackInfo?.startMs;

  // Initialize two persistent HTMLAudioElement instances
  useEffect(() => {
    if (!audioRef.current) {
      const a = new Audio();
      a.preload = 'none';
      audioRef.current = a;
    }
    if (!vocalsRef.current) {
      const v = new Audio();
      v.preload = 'none';
      vocalsRef.current = v;
    }

    return () => {
      if (audioRef.current) {
        audioRef.current.pause();
        audioRef.current.src = '';
        audioRef.current = null;
      }
      if (vocalsRef.current) {
        vocalsRef.current.pause();
        vocalsRef.current.src = '';
        vocalsRef.current = null;
      }
    };
  }, []);

  const stopCurrentAudio = () => {
    if (fadeIntervalRef.current) {
      clearInterval(fadeIntervalRef.current);
      fadeIntervalRef.current = null;
    }
    if (audioRef.current) {
      try {
        audioRef.current.pause();
        audioRef.current.src = '';
      } catch (_) {}
    }
    if (vocalsRef.current) {
      try {
        vocalsRef.current.pause();
        vocalsRef.current.src = '';
      } catch (_) {}
    }
    setIsPlaying(false);
  };

  useEffect(() => {
    if (debounceTimerRef.current) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }

    stopCurrentAudio();

    if (!enabled || isMuted || (!previewAudioPath && !audioPath && !vocalsPath)) {
      return;
    }

    debounceTimerRef.current = window.setTimeout(async () => {
      try {
        // Preference 1: If dedicated full audio (original mix with vocals) exists, play it single-stream
        if (previewAudioPath) {
          const fullUrl = getMediaUrlSync(previewAudioPath);
          if (fullUrl && audioRef.current) {
            const audio = audioRef.current;
            audio.volume = 0;
            audio.src = fullUrl;

            const onMetadata = () => {
              const targetTime =
                startMs !== undefined && startMs > 0
                  ? startMs / 1000
                  : audio.duration > 40
                  ? 20
                  : 0;
              if (targetTime < audio.duration) {
                audio.currentTime = targetTime;
              }
              audio.removeEventListener('loadedmetadata', onMetadata);
            };
            audio.addEventListener('loadedmetadata', onMetadata);

            await audio.play();
            setIsPlaying(true);

            // Smooth volume fade-in
            let currentVol = 0;
            const targetVol = maxVolume;
            const step = targetVol / 12;
            fadeIntervalRef.current = window.setInterval(() => {
              if (!audioRef.current) {
                if (fadeIntervalRef.current) clearInterval(fadeIntervalRef.current);
                return;
              }
              currentVol = Math.min(targetVol, currentVol + step);
              audioRef.current.volume = currentVol;
              if (currentVol >= targetVol) {
                if (fadeIntervalRef.current) {
                  clearInterval(fadeIntervalRef.current);
                  fadeIntervalRef.current = null;
                }
              }
            }, 35);
            return;
          }
        }

        // Preference 2: If separated stems exist (instrumental + vocals), play BOTH simultaneously in sync
        const backingUrl = audioPath ? getMediaUrlSync(audioPath) : null;
        const vocalsUrl = vocalsPath ? getMediaUrlSync(vocalsPath) : null;

        if (backingUrl && vocalsUrl && audioRef.current && vocalsRef.current) {
          const backing = audioRef.current;
          const vocals = vocalsRef.current;

          backing.volume = 0;
          vocals.volume = 0;

          backing.src = backingUrl;
          vocals.src = vocalsUrl;

          const onBackingMetadata = () => {
            const targetTime =
              startMs !== undefined && startMs > 0
                ? startMs / 1000
                : backing.duration > 40
                ? 20
                : 0;
            if (targetTime < backing.duration) {
              backing.currentTime = targetTime;
              vocals.currentTime = targetTime;
            }
            backing.removeEventListener('loadedmetadata', onBackingMetadata);
          };
          backing.addEventListener('loadedmetadata', onBackingMetadata);

          await Promise.all([backing.play(), vocals.play()]);
          setIsPlaying(true);

          // Simultaneous volume fade-in
          let currentBackingVol = 0;
          let currentVocalVol = 0;
          const targetBackingVol = maxVolume;
          const targetVocalVol = Math.min(1.0, maxVolume * 1.35); // Slightly prominent vocals for preview
          const stepBacking = targetBackingVol / 12;
          const stepVocal = targetVocalVol / 12;

          fadeIntervalRef.current = window.setInterval(() => {
            if (!audioRef.current || !vocalsRef.current) {
              if (fadeIntervalRef.current) clearInterval(fadeIntervalRef.current);
              return;
            }
            currentBackingVol = Math.min(targetBackingVol, currentBackingVol + stepBacking);
            currentVocalVol = Math.min(targetVocalVol, currentVocalVol + stepVocal);

            audioRef.current.volume = currentBackingVol;
            vocalsRef.current.volume = currentVocalVol;

            if (currentBackingVol >= targetBackingVol && currentVocalVol >= targetVocalVol) {
              if (fadeIntervalRef.current) {
                clearInterval(fadeIntervalRef.current);
                fadeIntervalRef.current = null;
              }
            }
          }, 35);
          return;
        }

        // Preference 3: Standard single track fallback (vocals or mp3)
        const singleUrl = backingUrl || vocalsUrl;
        if (singleUrl && audioRef.current) {
          const audio = audioRef.current;
          audio.volume = 0;
          audio.src = singleUrl;

          const onMetadata = () => {
            const targetTime =
              startMs !== undefined && startMs > 0
                ? startMs / 1000
                : audio.duration > 40
                ? 20
                : 0;
            if (targetTime < audio.duration) {
              audio.currentTime = targetTime;
            }
            audio.removeEventListener('loadedmetadata', onMetadata);
          };
          audio.addEventListener('loadedmetadata', onMetadata);

          await audio.play();
          setIsPlaying(true);

          let currentVol = 0;
          const targetVol = maxVolume;
          const step = targetVol / 12;
          fadeIntervalRef.current = window.setInterval(() => {
            if (!audioRef.current) {
              if (fadeIntervalRef.current) clearInterval(fadeIntervalRef.current);
              return;
            }
            currentVol = Math.min(targetVol, currentVol + step);
            audioRef.current.volume = currentVol;
            if (currentVol >= targetVol) {
              if (fadeIntervalRef.current) {
                clearInterval(fadeIntervalRef.current);
                fadeIntervalRef.current = null;
              }
            }
          }, 35);
        }
      } catch (err) {
        setIsPlaying(false);
      }
    }, debounceMs);

    return () => {
      if (debounceTimerRef.current) {
        clearTimeout(debounceTimerRef.current);
      }
      stopCurrentAudio();
    };
  }, [audioPath, vocalsPath, previewAudioPath, startMs, enabled, debounceMs, maxVolume]);

  return { isPlaying, stopPreview: stopCurrentAudio };
}
