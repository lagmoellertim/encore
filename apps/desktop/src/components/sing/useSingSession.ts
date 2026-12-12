import { useEffect, useRef, useState, useCallback, useMemo, type MutableRefObject } from 'react';
import type { SingSetup } from '../../shell/types';
import { useSettings } from '../../hooks/useSettings';
import { useShell } from '../../shell/ShellContext';
import {
  singSessionStart,
  singSessionSeek,
  singSessionSetKey,
  singSessionFinish,
  singSessionStop,
  singSessionRestart,
  startMediaPlayback,
  pauseMediaPlayback,
  resumeMediaPlayback,
  stopMediaPlayback,
  listenPlaybackTick,
  listenSingFrame,
  listenSingScore,
  listenSingLineEnd,
  listenMicsChanged,
  listenAudioOutputState,
  useMicListening,
} from '../../services/api';
import type { Rating } from '../../design-system/lib';
import { useSource, type Source } from '../../lib/source';
import { PlaybackClock } from './playbackClock';
import { createSingSource, type AutoPauseState, type SingerRatingState, type SingSource } from './singSource';

export type { AutoPauseState, SingerRatingState } from './singSource';
import type { ProcessedPitchFrame, Singer, SingSlotConfig, SingTimeline } from '../../types';

export interface SingSessionState {
  positionMs: number;
  durationMs: number;
  isPlaying: boolean;
  /** A seek is waiting for the live split: the song holds at the seek point. */
  waitingForSplit: boolean;
  finished: boolean;
  vocalVolume: number;
  scores: Record<number, { score: number; combo: number }>;
  ratings: Record<number, SingerRatingState>;
  /** Smooth song position for anything drawn every display frame. */
  clock: PlaybackClock;
  /** Latest pitch frame per mic. A ref, not state: frames arrive faster than React should render. */
  framesRef: MutableRefObject<Record<number, ProcessedPitchFrame>>;
  /** Every pitch frame per mic since the highway last drew; the highway empties it. */
  frameLogRef: MutableRefObject<Record<number, ProcessedPitchFrame[]>>;
  missingMics: Set<number>;
  isPaused: boolean;
  autoPauseState: AutoPauseState;
  countUntilMs: number | null;
  keyShift: number;
  timeline: SingTimeline | null;
  videoStreamUrl: string | null;
  /** The song has a video that is still being opened (no stream URL yet). */
  videoPending: boolean;
  /** The song plays over a separate vocal stem, so the guide vocal level can change. */
  guideVocal: boolean;
}

/** A setter with the shape of a useState setter that writes to a source. */
function sourceSetter<T>(target: Source<T>) {
  return (next: T | ((prev: T) => T)) => {
    target.set(typeof next === 'function' ? (next as (prev: T) => T)(target.get()) : next);
  };
}

export function useSingSession(setup: SingSetup) {
  const { settings } = useSettings();
  const { finishSinging, exitSinging } = useShell();

  const [isPlaying, setIsPlaying] = useState<boolean>(true);
  const [waitingForSplit, setWaitingForSplit] = useState<boolean>(false);
  const [finished, setFinished] = useState<boolean>(false);
  const [vocalVolume, setVocalVolume] = useState<number>(
    settings.guide_vocal_volume !== undefined ? settings.guide_vocal_volume : 0.5
  );
  const clockRef = useRef<PlaybackClock>(null as unknown as PlaybackClock);
  if (!clockRef.current) clockRef.current = new PlaybackClock();
  const clock = clockRef.current;
  // Position, duration, paused, pitch frames, scores and ratings live in the session's source, which
  // the Views read. The setters below keep the names the handlers use.
  const sourceRef = useRef<SingSource>(null as unknown as SingSource);
  if (!sourceRef.current) {
    sourceRef.current = createSingSource(clock, setup.song.total_duration_ms || setup.summary.duration_ms || 0);
  }
  const source = sourceRef.current;
  // Each mic's score through the song ([song ms, score] at each change), for the chart on Results.
  const progressRef = useRef<Record<number, Array<[number, number]>>>({});
  const positionMs = useSource(source.position);
  const durationMs = useSource(source.duration);
  const isPaused = useSource(source.paused);
  const setPositionMs = sourceSetter(source.position);
  const setDurationMs = sourceSetter(source.duration);
  const setIsPaused = sourceSetter(source.paused);
  const setScores = sourceSetter(source.scores);
  const setRatings = sourceSetter(source.ratings);
  const [missingMics, setMissingMics] = useState<Set<number>>(new Set());
  const [autoPauseState, setAutoPauseState] = useState<AutoPauseState>(null);
  const [countUntilMs, setCountUntilMs] = useState<number | null>(null);
  const [keyShift, setKeyShift] = useState<number>(setup.transposition || 0);
  const [timeline, setTimeline] = useState<SingTimeline | null>(null);
  const [videoStreamUrl, setVideoStreamUrl] = useState<string | null>(null);
  const [songHasVideo, setSongHasVideo] = useState(false);
  const [guideVocal, setGuideVocal] = useState<boolean>(false);

  // Settings are read once when the song starts. Saving one mid-song, such as the guide vocal
  // level from the pause menu, must not restart the session.
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const resumingRef = useRef<boolean>(false);

  const finishedRef = useRef<boolean>(false);
  const isPausedRef = useRef<boolean>(false);
  isPausedRef.current = isPaused;
  const positionMsRef = useRef<number>(0);
  const countUntilMsRef = useRef<number | null>(null);
  const keyShiftRef = useRef<number>(setup.transposition || 0);
  const missingMicsRef = useRef<Set<number>>(new Set());
  const initialMissingMicsRef = useRef<Set<number>>(new Set());
  const initialMicsCheckedRef = useRef<boolean>(false);

  const sessionMicNumbers = useMemo(() => {
    if (setup.slots) {
      return new Set(setup.slots.map((s) => s.mic_number));
    }
    return new Set(
      setup.singers.map((s, idx) => {
        const mic = s.mic as (typeof s.mic & { number?: number }) | undefined;
        const micNum =
          mic && typeof mic.number === 'number'
            ? mic.number
            : mic?.id?.match(/\d+/)
              ? parseInt(mic.id.match(/\d+/)![0], 10)
              : idx + 1;
        return micNum;
      })
    );
  }, [setup.singers, setup.slots]);

  const micListenRequest = useMemo(
    () => ({
      mics: Array.from(sessionMicNumbers),
      mode: 'pitch' as const,
      voice: true,
    }),
    [sessionMicNumbers]
  );
  useMicListening(micListenRequest);

  const handleFinish = useCallback(async () => {
    if (finishedRef.current) return;
    finishedRef.current = true;
    setFinished(true);

    try {
      await stopMediaPlayback();
    } catch {
      // Playback may already be stopped.
    }

    // Started without singers: nobody to score, so no Results; the song ends back in the library.
    if (setup.singers.length === 0) {
      try {
        await singSessionStop();
      } catch {
        // Session may already be stopped.
      }
      exitSinging();
      return;
    }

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
        progress: {
          durationMs: setup.song.total_duration_ms || setup.summary.duration_ms || 0,
          byMic: progressRef.current,
        },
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
        progress: {
          durationMs: setup.song.total_duration_ms || setup.summary.duration_ms || 0,
          byMic: progressRef.current,
        },
      });
    }
  }, [setup, finishSinging, exitSinging]);

  const handleExit = useCallback(async () => {
    try {
      await stopMediaPlayback();
    } catch {
      // Playback may already be stopped.
    }
    try {
      await singSessionStop();
    } catch {
      // Session may already be stopped.
    }
    exitSinging();
  }, [exitSinging]);

  const pause = useCallback(async () => {
    try {
      await pauseMediaPlayback();
      clock.sync(positionMsRef.current, false);
      setIsPaused(true);
      setIsPlaying(false);
    } catch (err) {
      console.warn('[useSingSession] pauseMediaPlayback failed:', err);
    }
  }, []);

  const seek = useCallback(async (posMs: number) => {
    try {
      countUntilMsRef.current = null;
      setCountUntilMs(null);
      await singSessionSeek(posMs);
      clock.sync(posMs, clock.isPlaying);
      setPositionMs(posMs);
      positionMsRef.current = posMs;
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
      keyShiftRef.current = newKey;
    } catch (err) {
      console.warn('[useSingSession] singSessionSetKey failed:', err);
    }
  }, []);

  const resume = useCallback(
    async (appliedKeyShift?: number) => {
      // Back, Esc and the menu button can all fire for one press; resume once.
      if (resumingRef.current) return;
      resumingRef.current = true;
      try {
        const currentMs = positionMsRef.current;
        const activeLines = setup.song.parts
          .flatMap((p) => p.lines)
          .filter((l) => currentMs >= l.start_ms && currentMs <= l.end_ms);
        const fromMs = activeLines.length > 0 ? Math.min(...activeLines.map((l) => l.start_ms)) : currentMs;

        const currentCountUntil = countUntilMsRef.current;
        const isCountInActive = currentCountUntil != null && currentMs < currentCountUntil;
        const toMs = isCountInActive ? currentCountUntil - 3000 : Math.max(0, fromMs - 3000);

        countUntilMsRef.current = toMs + 3000;
        setCountUntilMs(toMs + 3000);

        // Each step can fail on its own (a video that can't seek, a key change the session
        // rejects). None of them may keep the menu open: that leaves nothing to press.
        try {
          await singSessionSeek(toMs);
          clock.sync(toMs, false);
          setPositionMs(toMs);
          positionMsRef.current = toMs;
        } catch (err) {
          console.warn('[useSingSession] resume seek failed:', err);
        }

        if (appliedKeyShift !== undefined && appliedKeyShift !== keyShiftRef.current) {
          try {
            await singSessionSetKey(appliedKeyShift);
            setKeyShift(appliedKeyShift);
            keyShiftRef.current = appliedKeyShift;
          } catch (err) {
            console.warn('[useSingSession] resume key change failed:', err);
          }
        }

        try {
          await resumeMediaPlayback();
          clock.sync(positionMsRef.current, true);
        } catch (err) {
          console.warn('[useSingSession] resumeMediaPlayback failed:', err);
        }
        setIsPaused(false);
        setIsPlaying(true);
        setAutoPauseState(null);
      } finally {
        resumingRef.current = false;
      }
    },
    [setup.song.parts]
  );

  const restart = useCallback(async () => {
    // Rust takes the music back to the start, then resets the scores (in that order: see sing_session_restart).
    try {
      await singSessionRestart();
    } catch (err) {
      console.warn('[useSingSession] singSessionRestart failed:', err);
    }
    try {
      await resumeMediaPlayback();
      clock.sync(0, true);
    } catch (err) {
      console.warn('[useSingSession] restart seek/playback failed:', err);
    }
    setPositionMs(0);
    positionMsRef.current = 0;
    countUntilMsRef.current = null;
    setCountUntilMs(null);
    setScores({});
    setRatings({});
    source.frames.reset();
    setIsPaused(false);
    setIsPlaying(true);
    setAutoPauseState(null);
  }, []);

  // Initialize session and playback
  useEffect(() => {
    let active = true;
    finishedRef.current = false;
    const settings = settingsRef.current;

    const slots: SingSlotConfig[] = setup.slots
      ? setup.slots
      : setup.singers.map((s, idx) => {
          const mic = s.mic as (typeof s.mic & { number?: number }) | undefined;
          const micNum =
            mic && typeof mic.number === 'number'
              ? mic.number
              : mic?.id?.match(/\d+/)
                ? parseInt(mic.id.match(/\d+/)![0], 10)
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
            difficulty: 'normal',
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
    const legacySummary = setup.summary as typeof setup.summary & { audio_path?: string; videogap?: number };
    const legacySong = setup.song as typeof setup.song & { audio?: string; video?: string };
    const backingPath = setup.summary.mp3 || setup.song.header?.mp3 || legacySummary.audio_path || legacySong.audio;
    // The library's `vocals` field is the full mix, not a stem. Pass the song's own stem names;
    // Rust finds the files and decides whether the guide vocal can be changed.
    const vocalsPath = setup.song.header?.vocals ?? null;
    const instrumentalPath = setup.song.header?.instrumental ?? null;
    const videoEnabled = settings.video_default !== false;
    const rawVideoPath = setup.summary.video || setup.song.header?.video || legacySong.video;
    const videoPathOrUrl = videoEnabled ? rawVideoPath : null;
    setSongHasVideo(!!videoPathOrUrl);
    const videogapMs =
      setup.song.header?.videogap != null
        ? setup.song.header.videogap * 1000
        : legacySummary.videogap != null
          ? legacySummary.videogap * 1000
          : 0;
    const initialVocalVolume = settings.guide_vocal_volume !== undefined ? settings.guide_vocal_volume : 0.5;

    if (backingPath) {
      startMediaPlayback({
        backingPath,
        vocalsPath,
        instrumentalPath,
        videoPathOrUrl,
        videogapMs,
        initialVocalVolume,
        startMs: 0,
        pitchShiftSemitones: setup.transposition || 0,
      })
        .then((session) => {
          if (active) {
            setGuideVocal(session.guide_vocal);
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
    let unlistenOutput: (() => void) | undefined;

    void listenPlaybackTick((tick) => {
      if (!active) return;
      // While a seek waits for the live split the position holds: the clock must not run on without it.
      const waiting = tick.waiting_for_split === true;
      clock.sync(tick.position_ms, tick.is_playing && !waiting);
      setWaitingForSplit(waiting);
      // React state only for what changes slowly (time, overview, count-in, prompts): ten
      // renders a second, not one per tick. Smooth drawing reads the clock.
      setPositionMs(Math.floor(tick.position_ms / 100) * 100);
      positionMsRef.current = tick.position_ms;
      // Only playing audio ends the count-in. A tick sent while paused still carries the pause
      // point, which is past the count-in's end, and would cancel it before it shows.
      if (
        tick.is_playing &&
        !waiting &&
        countUntilMsRef.current != null &&
        tick.position_ms >= countUntilMsRef.current
      ) {
        countUntilMsRef.current = null;
        setCountUntilMs(null);
      }
      if (tick.duration_ms && tick.duration_ms > 0) {
        setDurationMs(tick.duration_ms);
      }
      setIsPlaying(tick.is_playing);
      setVocalVolume(tick.vocal_volume);

      if (tick.finished && !finishedRef.current) {
        void handleFinish();
      }
    }).then((un) => {
      unlistenTick = un;
    });

    void listenSingFrame((event) => {
      if (!active) return;
      source.frames.push(event.mic_number, { ...event.frame, credit: event.credit });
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

    void listenSingScore((event) => {
      if (!active) return;
      // A seek back or Restart song rewinds the line: what came after the new position goes.
      const line = (progressRef.current[event.mic_number] ??= []);
      const at = Math.max(0, Math.round(clockRef.current.now()));
      while (line.length && line[line.length - 1][0] > at) line.pop();
      if (line[line.length - 1]?.[1] !== event.score) line.push([at, event.score]);
      setScores((prev) => ({
        ...prev,
        [event.mic_number]: { score: event.score, combo: event.combo },
      }));
    }).then((un) => {
      unlistenScore = un;
    });

    void listenSingLineEnd((event) => {
      if (!active) return;
      const r = event.rating ? (event.rating.toLowerCase() as Rating) : null;
      // A Perfect line pops the singer's box (gold when its golden notes were all sung through).
      if (r === 'perfect' && !event.silent) source.perfect.set({ mic: event.mic_number, golden: event.golden });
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

    void listenMicsChanged((event) => {
      if (!active) return;
      const currentMissing = new Set<number>();
      for (const mic of event.mics) {
        if (mic.status === 'missing') {
          currentMissing.add(mic.number);
        }
      }

      if (!initialMicsCheckedRef.current) {
        initialMicsCheckedRef.current = true;
        for (const num of currentMissing) {
          if (sessionMicNumbers.has(num)) {
            initialMissingMicsRef.current.add(num);
          }
        }
        missingMicsRef.current = currentMissing;
        setMissingMics(currentMissing);
        return;
      }

      // Check if any mic in the session disconnected
      for (const num of sessionMicNumbers) {
        const isNowMissing = currentMissing.has(num);
        const wasMissing = missingMicsRef.current.has(num);

        if (isNowMissing && !wasMissing && !initialMissingMicsRef.current.has(num)) {
          const micDev = event.mics.find((m) => m.number === num);
          setAutoPauseState({
            type: 'mic',
            micNumber: num,
            micName: micDev?.device_name,
            micColor: micDev?.color,
            isBack: false,
          });
          void pause();
        }
      }

      // Check if an auto-paused mic reconnected
      setAutoPauseState((prev) => {
        if (prev && prev.type === 'mic') {
          const isStillMissing = currentMissing.has(prev.micNumber);
          if (!isStillMissing && !prev.isBack) {
            return { ...prev, isBack: true };
          }
        }
        return prev;
      });

      missingMicsRef.current = currentMissing;
      setMissingMics(currentMissing);
    }).then((un) => {
      unlistenMics = un;
    });

    void listenAudioOutputState((event) => {
      if (!active) return;
      if (event.state === 'lost') {
        setAutoPauseState({ type: 'output' });
        void pause();
      }
    }).then((un) => {
      unlistenOutput = un;
    });

    // Dev test helper
    if (typeof window !== 'undefined') {
      window.__singSimulateMicAutoPause = (micNumber: number, isBack = false) => {
        setAutoPauseState({ type: 'mic', micNumber, isBack });
        void pause();
      };
      // A Perfect line on this mic (golden: the gold pop with sparkles).
      window.__singSimulatePerfectLine = (micNumber: number, golden = false) => {
        source.perfect.set({ mic: micNumber, golden });
      };
      window.__singSimulateOutputAutoPause = () => {
        setAutoPauseState({ type: 'output' });
        void pause();
      };
    }

    return () => {
      active = false;
      unlistenTick?.();
      unlistenFrame?.();
      unlistenScore?.();
      unlistenLineEnd?.();
      unlistenMics?.();
      unlistenOutput?.();
      stopMediaPlayback().catch(() => {});
      singSessionStop().catch(() => {});
    };
  }, [setup, handleFinish, pause, sessionMicNumbers]);

  const clearAutoPause = useCallback(() => {
    setAutoPauseState(null);
  }, []);

  return {
    positionMs,
    durationMs,
    isPlaying,
    waitingForSplit,
    finished,
    vocalVolume,
    clock,
    source,
    missingMics,
    isPaused,
    autoPauseState,
    countUntilMs,
    keyShift,
    timeline,
    videoStreamUrl,
    videoPending: songHasVideo && !videoStreamUrl,
    guideVocal,
    pause,
    resume,
    restart,
    seek,
    setKey,
    clearAutoPause,
    finish: handleFinish,
    exit: handleExit,
  };
}
