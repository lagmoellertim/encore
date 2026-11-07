import { useEffect, useRef, useState, useCallback } from 'react';
import type { SingSetup } from '../../shell/types';
import { useSettings } from '../../hooks/useSettings';
import { useShell } from '../../shell/ShellContext';
import {
  singSessionStart,
  singSessionSeek,
  singSessionSetKey,
  singSessionFinish,
  singSessionStop,
  startMediaPlayback,
  pauseMediaPlayback,
  resumeMediaPlayback,
  stopMediaPlayback,
  listenPlaybackTick,
  listenSingFrame,
  listenSingScore,
  listenSingLineEnd,
  listenMicsChanged,
} from '../../services/api';
import type { Rating } from '../../design-system/lib';
import type {
  Difficulty,
  ProcessedPitchFrame,
  Singer,
  SingSlotConfig,
  SingTimeline,
} from '../../types';

export interface SingerRatingState {
  rating: Rating | null;
  untilMs: number;
  id: number;
  silent?: boolean;
}

export interface SingSessionState {
  positionMs: number;
  durationMs: number;
  isPlaying: boolean;
  finished: boolean;
  vocalVolume: number;
  scores: Record<number, { score: number; combo: number }>;
  ratings: Record<number, SingerRatingState>;
  frames: Record<number, ProcessedPitchFrame>;
  missingMics: Set<number>;
  isPaused: boolean;
  keyShift: number;
  timeline: SingTimeline | null;
  videoStreamUrl: string | null;
}

export function useSingSession(setup: SingSetup) {
  const { settings } = useSettings();
  const { finishSinging, exitSinging } = useShell();

  const [positionMs, setPositionMs] = useState<number>(0);
  const [durationMs, setDurationMs] = useState<number>(
    setup.song.total_duration_ms || setup.summary.duration_ms || 0
  );
  const [isPlaying, setIsPlaying] = useState<boolean>(true);
  const [finished, setFinished] = useState<boolean>(false);
  const [vocalVolume, setVocalVolume] = useState<number>(
    settings.guide_vocal_volume !== undefined ? settings.guide_vocal_volume : 0.5
  );
  const [scores, setScores] = useState<Record<number, { score: number; combo: number }>>({});
  const [ratings, setRatings] = useState<Record<number, SingerRatingState>>({});
  const [frames, setFrames] = useState<Record<number, ProcessedPitchFrame>>({});
  const [missingMics, setMissingMics] = useState<Set<number>>(new Set());
  const [isPaused, setIsPaused] = useState<boolean>(false);
  const [keyShift, setKeyShift] = useState<number>(setup.transposition || 0);
  const [timeline, setTimeline] = useState<SingTimeline | null>(null);
  const [videoStreamUrl, setVideoStreamUrl] = useState<string | null>(null);

  const finishedRef = useRef<boolean>(false);
  const isPausedRef = useRef<boolean>(false);
  isPausedRef.current = isPaused;

  const handleFinish = useCallback(async () => {
    if (finishedRef.current) return;
    finishedRef.current = true;
    setFinished(true);

    try {
      await stopMediaPlayback();
    } catch {}

    try {
      const resultId = await singSessionFinish();
      finishSinging({
        resultId,
        songId: setup.songId,
        results: { resultId },
        summary: setup.summary,
        song: setup.song,
        singers: setup.singers,
        transposition: setup.transposition,
      });
    } catch (err) {
      console.error('[useSingSession] singSessionFinish failed:', err);
      const fallbackId = `result-${Date.now()}`;
      finishSinging({
        resultId: fallbackId,
        songId: setup.songId,
        results: { resultId: fallbackId },
        summary: setup.summary,
        song: setup.song,
        singers: setup.singers,
        transposition: setup.transposition,
      });
    }
  }, [setup, finishSinging]);

  const handleExit = useCallback(async () => {
    try {
      await stopMediaPlayback();
    } catch {}
    try {
      await singSessionStop();
    } catch {}
    exitSinging();
  }, [exitSinging]);

  const pause = useCallback(async () => {
    try {
      await pauseMediaPlayback();
      setIsPaused(true);
      setIsPlaying(false);
    } catch (err) {
      console.warn('[useSingSession] pauseMediaPlayback failed:', err);
    }
  }, []);

  const resume = useCallback(async () => {
    try {
      await resumeMediaPlayback();
      setIsPaused(false);
      setIsPlaying(true);
    } catch (err) {
      console.warn('[useSingSession] resumeMediaPlayback failed:', err);
    }
  }, []);

  const seek = useCallback(async (posMs: number) => {
    try {
      await singSessionSeek(posMs);
      setPositionMs(posMs);
      setRatings((prev) => {
        const next: Record<number, SingerRatingState> = {};
        for (const [k, v] of Object.entries(prev)) {
          next[Number(k)] = { ...v, rating: null, silent: false };
        }
        return next;
      });
    } catch (err) {
      console.warn('[useSingSession] singSessionSeek failed:', err);
    }
  }, []);

  const setKey = useCallback(async (newKey: number) => {
    try {
      await singSessionSetKey(newKey);
      setKeyShift(newKey);
    } catch (err) {
      console.warn('[useSingSession] singSessionSetKey failed:', err);
    }
  }, []);

  // Initialize session and playback
  useEffect(() => {
    let active = true;
    finishedRef.current = false;

    const diff: Difficulty =
      settings.default_difficulty === 'strict' || settings.default_difficulty === 'hard'
        ? 'hard'
        : settings.default_difficulty === 'easy'
        ? 'easy'
        : 'normal';

    const slots: SingSlotConfig[] = setup.singers.map((s, idx) => {
      const micNum =
        s.mic && typeof (s.mic as any).number === 'number'
          ? (s.mic as any).number
          : s.mic?.id?.match(/\d+/)
          ? parseInt(s.mic.id.match(/\d+/)![0], 10)
          : idx + 1;

      const singer: Singer = s.player
        ? {
            type: 'named',
            name: s.player.name || `Player ${idx + 1}`,
            profile_id: s.player.id != null ? String(s.player.id) : null,
            is_guest: false,
          }
        : { type: 'anonymous' };

      return {
        mic_number: micNum,
        part_index: s.trackNumber > 0 ? s.trackNumber - 1 : idx,
        difficulty: diff,
        singer,
      };
    });

    // Start session in Rust
    singSessionStart(setup.summary.id, setup.song, setup.transposition || 0, slots)
      .then((tl) => {
        if (active) {
          setTimeline(tl);
        }
      })
      .catch((err) => {
        console.warn('[useSingSession] singSessionStart failed:', err);
      });

    // Start Media Playback
    const backingPath =
      setup.summary.mp3 ||
      setup.song.header?.mp3 ||
      (setup.summary as any).audio_path ||
      (setup.song as any).audio;
    const vocalsPath =
      setup.summary.vocals || setup.song.header?.vocals || (setup.song as any).vocals;
    const videoEnabled = settings.video_default !== false;
    const rawVideoPath =
      setup.summary.video || setup.song.header?.video || (setup.song as any).video;
    const videoPathOrUrl = videoEnabled ? rawVideoPath : null;
    const videogapMs =
      setup.song.header?.videogap != null
        ? setup.song.header.videogap * 1000
        : (setup.summary as any).videogap != null
        ? (setup.summary as any).videogap * 1000
        : 0;
    const initialVocalVolume =
      settings.guide_vocal_volume !== undefined ? settings.guide_vocal_volume : 0.5;

    if (backingPath) {
      startMediaPlayback({
        backingPath,
        vocalsPath,
        videoPathOrUrl,
        videogapMs,
        initialVocalVolume,
        startMs: 0,
        pitchShiftSemitones: setup.transposition || 0,
      })
        .then((session) => {
          if (active) {
            if (session.video_stream_url) {
              setVideoStreamUrl(session.video_stream_url);
            }
            if (session.duration_ms && session.duration_ms > 0) {
              setDurationMs(session.duration_ms);
            }
          }
        })
        .catch((err) => {
          console.warn('[useSingSession] startMediaPlayback failed:', err);
        });
    }

    // Subscriptions
    let unlistenTick: (() => void) | undefined;
    let unlistenFrame: (() => void) | undefined;
    let unlistenScore: (() => void) | undefined;
    let unlistenLineEnd: (() => void) | undefined;
    let unlistenMics: (() => void) | undefined;

    listenPlaybackTick((tick) => {
      if (!active) return;
      setPositionMs(tick.position_ms);
      if (tick.duration_ms && tick.duration_ms > 0) {
        setDurationMs(tick.duration_ms);
      }
      setIsPlaying(tick.is_playing);
      setVocalVolume(tick.vocal_volume);

      if (tick.finished && !finishedRef.current) {
        handleFinish();
      }
    }).then((un) => {
      unlistenTick = un;
    });

    listenSingFrame((event) => {
      if (!active) return;
      setFrames((prev) => ({
        ...prev,
        [event.mic_number]: event.frame,
      }));
      if (event.frame.is_voicing) {
        setRatings((prev) => {
          const cur = prev[event.mic_number];
          if (cur?.silent) {
            return {
              ...prev,
              [event.mic_number]: {
                ...cur,
                silent: false,
              },
            };
          }
          return prev;
        });
      }
    }).then((un) => {
      unlistenFrame = un;
    });

    listenSingScore((event) => {
      if (!active) return;
      setScores((prev) => ({
        ...prev,
        [event.mic_number]: { score: event.score, combo: event.combo },
      }));
    }).then((un) => {
      unlistenScore = un;
    });

    listenSingLineEnd((event) => {
      if (!active) return;
      const r = event.rating ? (event.rating.toLowerCase() as Rating) : null;
      const id = Date.now();
      setRatings((prev) => ({
        ...prev,
        [event.mic_number]: {
          rating: r,
          untilMs: performance.now() + 1600,
          id,
          silent: event.silent,
        },
      }));
      if (r) {
        setTimeout(() => {
          if (!active) return;
          setRatings((prev) => {
            const cur = prev[event.mic_number];
            if (cur && cur.id === id) {
              return {
                ...prev,
                [event.mic_number]: {
                  ...cur,
                  rating: null,
                },
              };
            }
            return prev;
          });
        }, 1600);
      }
    }).then((un) => {
      unlistenLineEnd = un;
    });

    listenMicsChanged((event) => {
      if (!active) return;
      const missing = new Set<number>();
      for (const mic of event.mics) {
        if (mic.status === 'missing') {
          missing.add(mic.number);
        }
      }
      setMissingMics(missing);
    }).then((un) => {
      unlistenMics = un;
    });

    return () => {
      active = false;
      unlistenTick?.();
      unlistenFrame?.();
      unlistenScore?.();
      unlistenLineEnd?.();
      unlistenMics?.();
      stopMediaPlayback().catch(() => {});
      singSessionStop().catch(() => {});
    };
  }, [setup, settings.default_difficulty, settings.guide_vocal_volume, handleFinish]);

  return {
    positionMs,
    durationMs,
    isPlaying,
    finished,
    vocalVolume,
    scores,
    ratings,
    frames,
    missingMics,
    isPaused,
    keyShift,
    timeline,
    videoStreamUrl,
    pause,
    resume,
    seek,
    setKey,
    finish: handleFinish,
    exit: handleExit,
  };
}
