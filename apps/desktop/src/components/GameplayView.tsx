import React, { useEffect, useRef, useState, useMemo, useCallback } from 'react';
import { Play, Pause, LogOut, Flame, Crown, Mic, Volume2, Rows, Columns, Activity, Bug, Copy, Check, X, RefreshCw, Gauge } from 'lucide-react';
import { Song, SongSummary, PitchResult, ScoreStats, PlayerConfig, MatchResults, ActiveSinger, PlayerMatchResult, PitchDifficulty, PITCH_DIFFICULTY_CONFIGS } from '../types';
import {
  getMediaUrl,
  startMediaPlayback,
  pauseMediaPlayback,
  resumeMediaPlayback,
  seekMediaPlayback,
  stopMediaPlayback,
  setMediaVocalVolume,
  setMediaMicVolume,
  getMicPlaybackVolume,
  listenPlaybackTick,
  recordVoiceDebugSample,
  savePitchDebugTrace,
} from '../services/api';
import { VideoCanvas } from './VideoCanvas';
import { PlaybackProgressBar } from './PlaybackProgressBar';
import { useGameInput } from '../hooks/useGameInput';

interface GameplayViewProps {
  song: Song;
  summary: SongSummary;
  singers?: ActiveSinger[];
  micPitchRefs?: React.MutableRefObject<Record<string, PitchResult | null>>;
  pitchP1Ref?: React.MutableRefObject<PitchResult | null>;
  pitchP2Ref?: React.MutableRefObject<PitchResult | null>;
  latestPitchP1?: PitchResult | null;
  latestPitchP2?: PitchResult | null;
  isMultiplayer?: boolean;
  p1Config?: PlayerConfig;
  p2Config?: PlayerConfig;
  onFinishMatch: (results: MatchResults) => void;
  onExit: () => void;
  transposition?: number;
  octaveTolerance?: boolean;
  pitchDifficulty?: PitchDifficulty;
  onUpdatePitchDifficulty?: (difficulty: PitchDifficulty) => void;
}

interface Particle {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  maxLife: number;
  color: string;
}

interface PitchHistoryPoint {
  ms: number;
  pitch: number;
  isHit: boolean;
  clarity: number;
}

interface HittingSingerInfo {
  singerIndex: number;
  color: string;
  playerName: string;
  orbX: number;
  orbY: number;
}

interface NoteHitInterval {
  startMs: number;
  endMs: number;
  color: string;
  singerIndex: number;
}

export interface PitchGlitchEvent {
  id: string;
  timeStr: string;
  songMs: number;
  delta: number;
  rawMidi: number;
  prevRawMidi: number;
  targetPitch: number;
  displayPitch: number;
  activeNotePitch: number | null;
  cause: string;
  clarity: number;
  rms: number;
}

export interface LiveTelemetryData {
  rawMidi: number;
  hz: number;
  noteName: string;
  cents: number;
  octaveOffset: number;
  targetPitch: number;
  displayPitch: number;
  activeNotePitch: number | null;
  clarity: number;
  rms: number;
  isVoicing: boolean;
  isHit: boolean;
  difficulty?: PitchDifficulty;
  tolerance?: number;
}

const NOTE_NAMES = ['C', 'C#', 'D', 'D#', 'E', 'F', 'F#', 'G', 'G#', 'A', 'A#', 'B'];
function midiToNoteName(midi: number): string {
  if (isNaN(midi) || !isFinite(midi)) return '-';
  const rounded = Math.round(midi);
  const note = NOTE_NAMES[((rounded % 12) + 12) % 12];
  const octave = Math.floor(rounded / 12) - 1;
  return `${note}${octave}`;
}
function midiToFrequency(midi: number): number {
  if (isNaN(midi) || !isFinite(midi)) return 0;
  return 440 * Math.pow(2, (midi - 69) / 12);
}

function wrapSemitones(diff: number): number {
  const mod = ((diff % 12) + 12) % 12;
  return mod >= 6 ? mod - 12 : mod;
}

const DEFAULT_SINGER1: ActiveSinger = {
  player: { id: 1, name: 'Player 1' },
  mic: { id: 'mic-1', name: 'Microphone 1', color: '#06B6D4', deviceId: '', deviceName: '', channel: 1 },
  trackNumber: 1,
};

const DEFAULT_SINGER2: ActiveSinger = {
  player: { id: 2, name: 'Player 2' },
  mic: { id: 'mic-2', name: 'Microphone 2', color: '#EC4899', deviceId: '', deviceName: '', channel: 2 },
  trackNumber: 2,
};

export const GameplayView: React.FC<GameplayViewProps> = React.memo(({
  song: rawSong,
  summary,
  singers,
  micPitchRefs,
  pitchP1Ref,
  pitchP2Ref,
  latestPitchP1,
  latestPitchP2,
  isMultiplayer = false,
  p1Config,
  p2Config,
  onFinishMatch,
  onExit,
  transposition = 0,
  octaveTolerance = true,
  pitchDifficulty = 'medium',
  onUpdatePitchDifficulty,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  // Synchronously shift note pitches and bounds when key transposition is active
  const song = useMemo(() => {
    if (!transposition) return rawSong;
    return {
      ...rawSong,
      lines: rawSong.lines.map((line) => ({
        ...line,
        notes: line.notes.map((note) => ({
          ...note,
          pitch: note.pitch + transposition,
        })),
      })),
      min_pitch: rawSong.min_pitch + transposition,
      max_pitch: rawSong.max_pitch + transposition,
    };
  }, [rawSong, transposition]);

  const normalizedSingers = useMemo<ActiveSinger[]>(() => {
    if (singers && singers.length > 0) return singers;
    if (p1Config) {
      const res: ActiveSinger[] = [{
        player: p1Config,
        mic: { id: 'mic-1', name: 'Microphone 1', color: p1Config.color || '#06B6D4', deviceId: '', deviceName: '', channel: 1 },
        trackNumber: 1,
      }];
      if (isMultiplayer && p2Config) {
        res.push({
          player: p2Config,
          mic: { id: 'mic-2', name: 'Microphone 2', color: p2Config.color || '#EC4899', deviceId: '', deviceName: '', channel: 2 },
          trackNumber: 2,
        });
      }
      return res;
    }
    return [DEFAULT_SINGER1];
  }, [singers, p1Config, p2Config, isMultiplayer]);

  const singer1 = normalizedSingers[0] || DEFAULT_SINGER1;
  const singer2 = normalizedSingers[1];
  const isMulti = normalizedSingers.length > 1;

  const p1Color = singer1.mic.color || '#06B6D4';
  const p2Color = singer2?.mic?.color || '#EC4899';
  const p1Name = singer1.player.name || 'Player 1';
  const p2Name = singer2?.player?.name || 'Player 2';

  const track1Singers = useMemo(() => normalizedSingers.filter((s) => s.trackNumber === 1), [normalizedSingers]);
  const track2Singers = useMemo(() => normalizedSingers.filter((s) => s.trackNumber === 2), [normalizedSingers]);
  const track1Label = track1Singers.length > 0 ? track1Singers.map((s) => s.player.name).join(' & ') : (summary.p1_name || song.header.p1_name || 'Part 1');
  const track2Label = track2Singers.length > 0 ? track2Singers.map((s) => s.player.name).join(' & ') : (summary.p2_name || song.header.p2_name || 'Part 2');

  // Resolved media & stream URLs
  const [rustVideoStreamUrl, setRustVideoStreamUrl] = useState<string | null>(null);
  const [bgCoverSrc, setBgCoverSrc] = useState<string | null>(null);
  const [hasVocalsTrack, setHasVocalsTrack] = useState(false);
  const [vocalVolume, setVocalVolume] = useState<number>(0.5);
  const [micVolume, setMicVolume] = useState<number>(() => {
    const saved = localStorage.getItem('aura_mic_playback_volume');
    return saved !== null ? Number(saved) : 0.8;
  });
  const [playbackLoaded, setPlaybackLoaded] = useState(false);

  // Normalize videogap to milliseconds
  const rawVideogap = song.header.videogap || 0;
  const initialVideogapMs = Math.abs(rawVideogap) < 50 ? rawVideogap * 1000 : rawVideogap;
  const videogapMsRef = useRef(initialVideogapMs);
  videogapMsRef.current = initialVideogapMs;

  // Master song & audio track duration (full audio length, NOT just up to the last note)
  const initialDuration = summary.duration_ms || song.total_duration_ms || 180000;
  const [masterDurationMs, setMasterDurationMs] = useState(initialDuration);
  const masterDurationMsRef = useRef(initialDuration);
  masterDurationMsRef.current = masterDurationMs;

  // High-precision master clock references
  const lastTickMsRef = useRef(0);
  const lastTickTimestampRef = useRef(performance.now());

  // Game state
  const [isPlaying, setIsPlaying] = useState(true);
  const isPlayingRef = useRef(true);
  isPlayingRef.current = isPlaying;
  const [currentMs, setCurrentMs] = useState(0);
  const currentMsRef = useRef(0);
  const [liveOffsetMs, setLiveOffsetMs] = useState(0);
  const [syncToast, setSyncToast] = useState<string | null>(null);
  const liveOffsetRef = useRef(0);
  liveOffsetRef.current = liveOffsetMs;
  const lastUiUpdateRef = useRef(0);

  interface LiveSingerStats {
    s: number;
    c: number;
    maxC: number;
    hit: number;
    tot: number;
    gHit: number;
    gTot: number;
  }

  // Live singer scoring states (Arbitrary Singers Support)
  const [singerStatsList, setSingerStatsList] = useState<LiveSingerStats[]>(() =>
    normalizedSingers.map(() => ({ s: 0, c: 0, maxC: 0, hit: 0, tot: 0, gHit: 0, gTot: 0 }))
  );
  const currentStatsRef = useRef<LiveSingerStats[]>(
    normalizedSingers.map(() => ({ s: 0, c: 0, maxC: 0, hit: 0, tot: 0, gHit: 0, gTot: 0 }))
  );

  const scoreP1 = Math.min(Math.round(singerStatsList[0]?.s || 0), 10000);
  const comboP1 = singerStatsList[0]?.c || 0;
  const scoreP2 = Math.min(Math.round(singerStatsList[1]?.s || 0), 10000);
  const comboP2 = singerStatsList[1]?.c || 0;
  const scoreDiff = scoreP1 - scoreP2;

  const fallbackPitchP1Ref = useRef<PitchResult | null>(null);
  fallbackPitchP1Ref.current = latestPitchP1 ?? null;
  const activePitchP1Ref = pitchP1Ref || fallbackPitchP1Ref;

  const fallbackPitchP2Ref = useRef<PitchResult | null>(null);
  fallbackPitchP2Ref.current = latestPitchP2 ?? null;
  const activePitchP2Ref = pitchP2Ref || fallbackPitchP2Ref;
  const hasFinishedRef = useRef(false);

  const [multiplayerLayout, setMultiplayerLayout] = useState<'split' | 'unified'>(() => {
    const saved = localStorage.getItem('aurakaraoke_highway_layout');
    if (saved === 'unified' || saved === 'split') return saved;
    return 'split';
  });

  const toggleMultiplayerLayout = useCallback(() => {
    setMultiplayerLayout((prev) => {
      const next = prev === 'split' ? 'unified' : 'split';
      localStorage.setItem('aurakaraoke_highway_layout', next);
      return next;
    });
  }, []);

  const particlesRef = useRef<Particle[]>([]);
  const pitchHistoryRef = useRef<Map<string, PitchHistoryPoint[]>>(new Map());
  const currentHittingSingersRef = useRef<Map<string, HittingSingerInfo[]>>(new Map());
  const noteHitsRef = useRef<Map<string, NoteHitInterval[]>>(new Map());
  const smoothedPitchRef = useRef<Map<string, number>>(new Map());
  const magneticAttractionRef = useRef<Map<string, number>>(new Map());
  const octaveOffsetRef = useRef<Map<string, number>>(new Map());
  const octaveVotesRef = useRef<Map<string, Map<number, number>>>(new Map());
  const octaveCandidateRef = useRef<Map<string, { offset: number; count: number }>>(new Map());
  const markerAlphaRef = useRef<Map<string, number>>(new Map());
  const rollingPitchesRef = useRef<Map<string, number[]>>(new Map());
  const isVoicingMapRef = useRef<Map<string, boolean>>(new Map());
  const prevVoicingMapRef = useRef<Map<string, boolean>>(new Map());
  const activeNoteOffsetRef = useRef<Map<string, { noteStartMs: number; offset: number }>>(new Map());
  const lastLockedOffsetRef = useRef<Map<string, number>>(new Map());
  const lastProcessedPitchTimeRef = useRef<Map<string, number>>(new Map());
  const prevActiveNoteStartRef = useRef<Map<string, number>>(new Map());
  const comboMissRef = useRef<Map<string, number>>(new Map());

  const debugRecordingActiveRef = useRef<boolean>(false);
  const debugTraceRef = useRef<any[]>([]);
  const [debugRecordingSecondsLeft, setDebugRecordingSecondsLeft] = useState<number | null>(null);
  const [debugSavedMessage, setDebugSavedMessage] = useState<string | null>(null);

  // Live In-Game Flight Recorder & Telemetry State
  const [showDebugHud, setShowDebugHud] = useState<boolean>(false);
  const [glitchEvents, setGlitchEvents] = useState<PitchGlitchEvent[]>([]);
  const [recentGlitchToast, setRecentGlitchToast] = useState<string | null>(null);
  const [liveTelemetry, setLiveTelemetry] = useState<LiveTelemetryData | null>(null);
  const [copiedGlitchReport, setCopiedGlitchReport] = useState<boolean>(false);
  const telemetryCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const telemetryPointsRef = useRef<{ t: number; raw: number; display: number; note: number | null; isVoicing: boolean }[]>([]);
  const lastRawMidiRef = useRef<Map<string, number>>(new Map());
  const prevDisplayPitchRef = useRef<Map<string, number>>(new Map());
  const lastGlitchDetectedTimeRef = useRef<number>(0);

  // Audio Input Latency Calibration (Compensates for mic ADC + CPAL buffer delay so notes & singing align with 0ms error)
  const [micLatencyMs, setMicLatencyMs] = useState<number>(() => {
    const saved = localStorage.getItem('aurakaraoke_mic_latency');
    return saved ? parseInt(saved, 10) : 45;
  });
  const micLatencyMsRef = useRef<number>(micLatencyMs);
  micLatencyMsRef.current = micLatencyMs;

  const handleUpdateLatency = useCallback((val: number) => {
    const clamped = Math.max(0, Math.min(250, val));
    setMicLatencyMs(clamped);
    micLatencyMsRef.current = clamped;
    localStorage.setItem('aurakaraoke_mic_latency', String(clamped));
  }, []);

  // Pitch Difficulty / Accuracy Mode
  const [activeDifficulty, setActiveDifficulty] = useState<PitchDifficulty>(() => {
    return pitchDifficulty || (localStorage.getItem('aura_pitch_difficulty') as PitchDifficulty) || 'medium';
  });
  const activeDifficultyRef = useRef<PitchDifficulty>(activeDifficulty);
  activeDifficultyRef.current = activeDifficulty;

  useEffect(() => {
    if (pitchDifficulty) {
      setActiveDifficulty(pitchDifficulty);
      activeDifficultyRef.current = pitchDifficulty;
    }
  }, [pitchDifficulty]);

  const handleSetDifficulty = useCallback((diff: PitchDifficulty) => {
    setActiveDifficulty(diff);
    activeDifficultyRef.current = diff;
    localStorage.setItem('aura_pitch_difficulty', diff);
    onUpdatePitchDifficulty?.(diff);
  }, [onUpdatePitchDifficulty]);

  const cycleDifficulty = useCallback(() => {
    const list: PitchDifficulty[] = ['easy', 'medium', 'hard', 'strict'];
    const idx = list.indexOf(activeDifficultyRef.current);
    const next = list[(idx + 1) % list.length];
    handleSetDifficulty(next);
  }, [handleSetDifficulty]);

  const recordGlitch = useCallback((glitch: Omit<PitchGlitchEvent, 'id' | 'timeStr'>) => {
    const now = performance.now();
    const minutes = Math.floor(glitch.songMs / 60000);
    const seconds = Math.floor((glitch.songMs % 60000) / 1000);
    const msPart = Math.floor((glitch.songMs % 1000) / 100);
    const timeStr = `${minutes}:${seconds.toString().padStart(2, '0')}.${msPart}`;
    const newEvent: PitchGlitchEvent = {
      ...glitch,
      id: `${Date.now()}_${Math.random()}`,
      timeStr,
    };

    setGlitchEvents((prev) => [newEvent, ...prev].slice(0, 20));

    if (now - lastGlitchDetectedTimeRef.current > 1500) {
      lastGlitchDetectedTimeRef.current = now;
      setRecentGlitchToast(`Twitch at ${timeStr}: Δ ${glitch.delta} st (${glitch.cause})`);
      setTimeout(() => setRecentGlitchToast((cur) => (cur?.includes(timeStr) ? null : cur)), 3500);
    }
    console.warn('[PITCH TWITCH DETECTED]', newEvent);
  }, []);

  const handleStartDebugRecording = useCallback(async () => {
    if (debugRecordingActiveRef.current) return;
    debugRecordingActiveRef.current = true;
    debugTraceRef.current = [];
    setDebugSavedMessage(null);
    setDebugRecordingSecondsLeft(5.0);

    try {
      await recordVoiceDebugSample(5.0);
    } catch (err) {
      console.error('Failed to start voice debug recording:', err);
    }

    const startTime = performance.now();
    const timer = setInterval(async () => {
      const elapsed = (performance.now() - startTime) / 1000;
      const remaining = Math.max(0, 5.0 - elapsed);
      setDebugRecordingSecondsLeft(remaining);

      if (remaining <= 0) {
        clearInterval(timer);
        debugRecordingActiveRef.current = false;
        setDebugRecordingSecondsLeft(null);

        try {
          const traceJson = JSON.stringify(debugTraceRef.current, null, 2);
          await savePitchDebugTrace(traceJson);
          setDebugSavedMessage('Saved debug_singing.wav and debug_pitch_trace.json!');
          setTimeout(() => setDebugSavedMessage(null), 6000);
        } catch (e) {
          console.error('Failed to save pitch trace:', e);
        }
      }
    }, 100);
  }, []);

  // Live Telemetry Oscilloscope Canvas Rendering
  useEffect(() => {
    if (!showDebugHud) return;
    let animId: number;

    const renderOscilloscope = () => {
      const canvas = telemetryCanvasRef.current;
      if (!canvas) {
        animId = requestAnimationFrame(renderOscilloscope);
        return;
      }
      const ctx = canvas.getContext('2d');
      if (!ctx) return;

      const w = canvas.width;
      const h = canvas.height;
      ctx.clearRect(0, 0, w, h);

      // Dark background
      ctx.fillStyle = '#070B19';
      ctx.fillRect(0, 0, w, h);

      // Subtle pitch grid lines
      ctx.strokeStyle = 'rgba(255, 255, 255, 0.08)';
      ctx.lineWidth = 1;
      for (let y = 15; y < h; y += 22) {
        ctx.beginPath();
        ctx.moveTo(0, y);
        ctx.lineTo(w, y);
        ctx.stroke();
      }

      const points = telemetryPointsRef.current;
      if (points.length < 2) {
        animId = requestAnimationFrame(renderOscilloscope);
        return;
      }

      let minP = Infinity;
      let maxP = -Infinity;
      for (const p of points) {
        if (p.note !== null) {
          minP = Math.min(minP, p.note);
          maxP = Math.max(maxP, p.note);
        }
        if (p.isVoicing) {
          minP = Math.min(minP, p.display);
          maxP = Math.max(maxP, p.display);
        }
      }
      if (!isFinite(minP) || !isFinite(maxP) || minP === maxP) {
        minP = 10;
        maxP = 24;
      }
      minP -= 2;
      maxP += 2;
      const rangeP = Math.max(maxP - minP, 1);
      const toY = (p: number) => h - 8 - ((p - minP) / rangeP) * (h - 16);

      // 1. Draw Target Note Track (Amber)
      ctx.beginPath();
      let hasNote = false;
      for (let i = 0; i < points.length; i++) {
        const pt = points[i];
        const x = (i / (points.length - 1)) * w;
        if (pt.note !== null) {
          const y = toY(pt.note);
          if (!hasNote) {
            ctx.moveTo(x, y);
            hasNote = true;
          } else {
            ctx.lineTo(x, y);
          }
        } else {
          hasNote = false;
        }
      }
      ctx.strokeStyle = '#F59E0B';
      ctx.lineWidth = 3;
      ctx.stroke();

      // 2. Draw Display Pitch Needle Path (Cyan Glowing)
      ctx.beginPath();
      let hasLine = false;
      for (let i = 0; i < points.length; i++) {
        const pt = points[i];
        const x = (i / (points.length - 1)) * w;
        if (pt.isVoicing) {
          const y = toY(pt.display);
          if (!hasLine) {
            ctx.moveTo(x, y);
            hasLine = true;
          } else {
            ctx.lineTo(x, y);
          }
        } else {
          hasLine = false;
        }
      }
      ctx.strokeStyle = '#06B6D4';
      ctx.lineWidth = 2.5;
      ctx.shadowColor = '#06B6D4';
      ctx.shadowBlur = 6;
      ctx.stroke();
      ctx.shadowBlur = 0;

      animId = requestAnimationFrame(renderOscilloscope);
    };

    animId = requestAnimationFrame(renderOscilloscope);
    return () => cancelAnimationFrame(animId);
  }, [showDebugHud]);

  // Canvas size auto-fit with native Retina / HiDPI support
  useEffect(() => {
    const updateSize = () => {
      const canvas = canvasRef.current;
      if (!canvas || !canvas.parentElement) return;
      const rect = canvas.parentElement.getBoundingClientRect();
      const dpr = window.devicePixelRatio || 1;
      if (rect.width > 0 && rect.height > 0) {
        const targetW = Math.round(rect.width * dpr);
        const targetH = Math.round(rect.height * dpr);
        if (canvas.width !== targetW || canvas.height !== targetH) {
          canvas.width = targetW;
          canvas.height = targetH;
        }
      }
    };

    updateSize();
    window.addEventListener('resize', updateSize);
    const canvas = canvasRef.current;
    let observer: ResizeObserver | null = null;
    if (canvas?.parentElement) {
      observer = new ResizeObserver(updateSize);
      observer.observe(canvas.parentElement);
    }
    return () => {
      window.removeEventListener('resize', updateSize);
      observer?.disconnect();
    };
  }, []);

  // Initialize Rust Master Media Playback (Audio + Video stream)
  useEffect(() => {
    let active = true;

    if (summary.cover) {
      getMediaUrl(summary.cover).then((url) => {
        if (active && url) setBgCoverSrc(url);
      });
    }

    const rawVocals = summary.vocals || song.header.vocals;
    const rawBacking = summary.mp3 || song.header.mp3;
    const hasDistinctVocals = Boolean(rawVocals && rawVocals !== rawBacking);
    setHasVocalsTrack(hasDistinctVocals);

    const backingPath = summary.mp3 || song.header.mp3 || '';
    const vocalsPath = hasDistinctVocals ? rawVocals : undefined;
    const songFolder = summary.path ? summary.path.substring(0, summary.path.lastIndexOf('/')) : '';
    const rawVideo = summary.video || song.header.video;
    const videoPathOrUrl = rawVideo
      ? (rawVideo.startsWith('/') || rawVideo.includes('://') || !songFolder ? rawVideo : `${songFolder}/${rawVideo}`)
      : undefined;
    const videogapMs = videogapMsRef.current;

    console.log('[GameplayView] Initializing media playback:', {
      backingPath,
      vocalsPath,
      videoPathOrUrl,
      videogapMs,
    });

    if (backingPath) {
      startMediaPlayback({
        backingPath,
        vocalsPath,
        videoPathOrUrl,
        videogapMs,
        initialVocalVolume: vocalVolume,
        startMs: 0,
        initialMicVolume: micVolume,
        pitchShiftSemitones: transposition,
      })
        .then((session) => {
          if (active) {
            console.log('[GameplayView] media session initialized:', session);
            if (session.video_stream_url) {
              console.log('[GameplayView] setting rustVideoStreamUrl:', session.video_stream_url);
              setRustVideoStreamUrl(session.video_stream_url);
            }
            if (session.duration_ms && session.duration_ms > 0) {
              setMasterDurationMs(session.duration_ms);
              masterDurationMsRef.current = session.duration_ms;
            }
            setPlaybackLoaded(true);
            lastTickMsRef.current = 0;
            lastTickTimestampRef.current = performance.now();
          }
        })
        .catch((e) => {
          console.warn('[GameplayView] Failed to start Rust media playback:', e);
          setPlaybackLoaded(true);
        });
    } else {
      setPlaybackLoaded(true);
    }

    let unlistenTicks: (() => void) | undefined;
    listenPlaybackTick((state) => {
      if (!isPlayingRef.current) return;
      lastTickMsRef.current = state.position_ms;
      lastTickTimestampRef.current = performance.now();
      if (state.duration_ms && state.duration_ms > 0 && Math.abs(state.duration_ms - masterDurationMsRef.current) > 1000) {
        setMasterDurationMs(state.duration_ms);
        masterDurationMsRef.current = state.duration_ms;
      }
      if (state.finished) {
        finishMatchRef.current();
      }
    }).then((unlisten) => {
      unlistenTicks = unlisten;
    });

    return () => {
      active = false;
      if (unlistenTicks) unlistenTicks();
      stopMediaPlayback().catch(() => {});
    };
  }, [summary, song]);

  // Handle Play / Pause for Rust media
  useEffect(() => {
    if (isPlaying) {
      lastTickTimestampRef.current = performance.now();
      lastTickMsRef.current = currentMsRef.current + liveOffsetRef.current;
      resumeMediaPlayback().catch(() => {});
    } else {
      lastTickMsRef.current = currentMsRef.current;
      setCurrentMs(currentMsRef.current);
      pauseMediaPlayback().catch(() => {});
    }
  }, [isPlaying]);

  const handleVocalVolumeChange = (vol: number) => {
    setVocalVolume(vol);
    setMediaVocalVolume(vol).catch(() => {});
  };

  const handleMicVolumeChange = (vol: number) => {
    const clamped = Math.max(0, Math.min(1.5, Math.round(vol * 20) / 20));
    setMicVolume(clamped);
    try {
      localStorage.setItem('aura_mic_playback_volume', String(clamped));
    } catch (_) {}
    setMediaMicVolume(clamped).catch(() => {});
  };

  // Interactive Seeking / Skipping
  const handleSeek = useCallback((targetMs: number) => {
    const totalDur = masterDurationMsRef.current;
    const clamped = Math.max(0, Math.min(totalDur, targetMs));
    seekMediaPlayback(clamped).catch((e) => {
      console.warn('Failed to seek media playback:', e);
    });
    lastTickMsRef.current = clamped;
    lastTickTimestampRef.current = performance.now();
    currentMsRef.current = clamped;
    lastUiUpdateRef.current = 0;
    setCurrentMs(clamped);

    // Prune hit intervals ahead of the seek point
    noteHitsRef.current.forEach((intervals, key) => {
      const filtered = intervals
        .filter((inv) => inv.startMs <= clamped)
        .map((inv) => (inv.endMs > clamped ? { ...inv, endMs: clamped } : inv));
      noteHitsRef.current.set(key, filtered);
    });
    smoothedPitchRef.current.clear();
    magneticAttractionRef.current.clear();
    prevDisplayPitchRef.current.clear();
    rollingPitchesRef.current.clear();
    lastRawMidiRef.current.clear();
    activeNoteOffsetRef.current.clear();
    lastLockedOffsetRef.current.clear();
    lastProcessedPitchTimeRef.current.clear();
    prevActiveNoteStartRef.current.clear();
    comboMissRef.current.clear();
  }, []);

  const handleRestart = useCallback(() => {
    hasFinishedRef.current = false;
    pitchHistoryRef.current.clear();
    currentHittingSingersRef.current.clear();
    noteHitsRef.current.clear();
    smoothedPitchRef.current.clear();
    magneticAttractionRef.current.clear();
    octaveOffsetRef.current.clear();
    octaveVotesRef.current.clear();
    octaveCandidateRef.current.clear();
    activeNoteOffsetRef.current.clear();
    lastLockedOffsetRef.current.clear();
    lastProcessedPitchTimeRef.current.clear();
    prevActiveNoteStartRef.current.clear();
    comboMissRef.current.clear();
    markerAlphaRef.current.clear();
    rollingPitchesRef.current.clear();
    isVoicingMapRef.current.clear();
    prevVoicingMapRef.current.clear();
    lastRawMidiRef.current.clear();
    prevDisplayPitchRef.current.clear();
    currentStatsRef.current = normalizedSingers.map(() => ({
      s: 0, c: 0, maxC: 0, hit: 0, tot: 0, gHit: 0, gTot: 0,
    }));
    seekMediaPlayback(0).catch(() => {});
    resumeMediaPlayback().catch(() => {});
    lastTickMsRef.current = 0;
    lastTickTimestampRef.current = performance.now();
    setCurrentMs(0);
    setSingerStatsList(normalizedSingers.map(() => ({
      s: 0, c: 0, maxC: 0, hit: 0, tot: 0, gHit: 0, gTot: 0,
    })));
    setIsPlaying(true);
  }, [normalizedSingers]);

  // Live Sync Nudge Hotkeys: '[' (-100ms) and ']' (+100ms), and Arrow Keys for Seeking
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;
      if (e.key === 'r' || e.key === 'R') {
        handleRestart();
      } else if (e.key === 'v' || e.key === 'V') {
        if (normalizedSingers.length >= 2) {
          toggleMultiplayerLayout();
        }
      } else if (e.key === '[' || e.key === '{') {
        setLiveOffsetMs((prev) => {
          const next = prev - 100;
          setSyncToast(`Sync: ${next >= 0 ? '+' : ''}${next}ms`);
          return next;
        });
      } else if (e.key === ']' || e.key === '}') {
        setLiveOffsetMs((prev) => {
          const next = prev + 100;
          setSyncToast(`Sync: ${next >= 0 ? '+' : ''}${next}ms`);
          return next;
        });
      } else if (e.key === 'ArrowLeft') {
        const target = Math.max(0, currentMsRef.current - 5000);
        handleSeek(target);
        setSyncToast('-5s');
      } else if (e.key === 'ArrowRight') {
        const target = Math.min(masterDurationMsRef.current, currentMsRef.current + 5000);
        handleSeek(target);
        setSyncToast('+5s');
      } else if (e.key === 'F9') {
        e.preventDefault();
        handleStartDebugRecording();
      } else if (e.key === 'd' || e.key === 'D') {
        e.preventDefault();
        setShowDebugHud((prev) => !prev);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleSeek, handleStartDebugRecording]);

  // Clear sync toast after 1.8 seconds
  useEffect(() => {
    if (syncToast) {
      const timer = setTimeout(() => setSyncToast(null), 1800);
      return () => clearTimeout(timer);
    }
  }, [syncToast]);

  // Robust pitch range calculation: NEVER arbitrarily clamp to 30 or 100!
  const { minPitch, maxPitch } = useMemo(() => {
    let min = Infinity;
    let max = -Infinity;

    song.lines.forEach((l) =>
      l.notes.forEach((n) => {
        if (n.pitch < min) min = n.pitch;
        if (n.pitch > max) max = n.pitch;
      })
    );

    if (!isFinite(min) || !isFinite(max) || min === max) {
      min = song.min_pitch !== 0 ? song.min_pitch : 0;
      max = song.max_pitch !== 0 ? song.max_pitch : 12;
      if (min === max) {
        min = 0;
        max = 12;
      }
    }

    // Add 2 semitones margin above and below
    return { minPitch: min - 2, maxPitch: max + 2 };
  }, [song]);

  const songNoteMedian = useMemo(() => {
    const allPitches: number[] = [];
    song.lines.forEach((l) =>
      l.notes.forEach((n) => {
        allPitches.push(n.pitch);
      })
    );
    if (allPitches.length === 0) return 12;
    allPitches.sort((a, b) => a - b);
    return allPitches[Math.floor(allPitches.length / 2)];
  }, [song]);

  // Scoring weights
  const { totalRegularBeatsP1, totalGoldenBeatsP1, totalRegularBeatsP2, totalGoldenBeatsP2 } = useMemo(() => {
    let reg1 = 0, gold1 = 0, reg2 = 0, gold2 = 0;

    song.lines.forEach((l) => {
      const isForP1 = !song.is_duet || l.player === 1;
      const isForP2 = !song.is_duet || l.player === 2;

      l.notes.forEach((n) => {
        const isGolden = n.note_type === 'Golden' || n.note_type === 'RapGolden';
        const isFreestyle = n.note_type === 'Freestyle';

        if (isForP1) {
          if (isGolden) gold1 += n.duration_beats;
          else if (!isFreestyle) reg1 += n.duration_beats;
        }

        if (isForP2) {
          if (isGolden) gold2 += n.duration_beats;
          else if (!isFreestyle) reg2 += n.duration_beats;
        }
      });
    });

    return {
      totalRegularBeatsP1: Math.max(reg1, 1),
      totalGoldenBeatsP1: Math.max(gold1, 1),
      totalRegularBeatsP2: Math.max(reg2, 1),
      totalGoldenBeatsP2: Math.max(gold2, 1),
    };
  }, [song]);

  const pitchToYInLane = (
    pitch: number,
    laneTopY: number,
    laneH: number,
    minP: number,
    maxP: number
  ) => {
    const isAtScreenTop = laneTopY === 0;
    const isSplit = multiplayerLayout === 'split' && normalizedSingers.length >= 2;

    // Generous top safespace: NO bubbles near the top HUD!
    const topSafe = isAtScreenTop
      ? (isSplit ? 75 : 115)
      : (isSplit ? 28 : 42);

    const botSafe = isSplit ? 26 : 42;

    const availableHeight = Math.max(laneH - topSafe - botSafe, 50);
    const range = Math.max(maxP - minP, 1);
    // Clamp normalized to [-0.05, 1.05] so the pointer can NEVER jump to the top HUD or off-screen
    const normalized = Math.max(-0.05, Math.min(1.05, (pitch - minP) / range));
    return laneTopY + laneH - botSafe - normalized * availableHeight;
  };

  const pitchToY = (pitch: number, height: number, minP: number, maxP: number) => {
    return pitchToYInLane(pitch, 0, height, minP, maxP);
  };

  const calculateRating = (score: number) => {
    if (score < 2000) return 'Tone Deaf';
    if (score < 4000) return 'Amateur';
    if (score < 6000) return 'Wannabe';
    if (score < 7500) return 'Hopeful';
    if (score < 8500) return 'Rising Star';
    if (score < 9200) return 'Lead Singer';
    return 'Superstar';
  };

  const finishMatch = useCallback(() => {
    if (hasFinishedRef.current) return;
    hasFinishedRef.current = true;

    stopMediaPlayback().catch(() => {});

    const statsArray = currentStatsRef.current;
    const playerResults: PlayerMatchResult[] = normalizedSingers.map((singer, idx) => {
      const st = statsArray[idx] || { s: 0, c: 0, maxC: 0, hit: 0, tot: 0, gHit: 0, gTot: 0 };
      const finalScore = Math.min(Math.round(st.s), 10000);
      const acc = st.tot > 0 ? (st.hit / st.tot) * 100 : 0;
      const scoreStats: ScoreStats = {
        score: finalScore,
        combo: st.c,
        maxCombo: st.maxC,
        notesHit: st.hit,
        totalNotes: st.tot,
        goldenHit: st.gHit,
        totalGolden: st.gTot,
        accuracy: Math.round(acc * 10) / 10,
        rating: calculateRating(finalScore),
      };
      return {
        player: singer.player,
        mic: singer.mic,
        trackNumber: singer.trackNumber,
        stats: scoreStats,
      };
    });

    onFinishMatch({
      isMultiplayer: normalizedSingers.length > 1,
      singers: playerResults,
      p1: playerResults[0]?.stats || {
        score: 0, combo: 0, maxCombo: 0, notesHit: 0, totalNotes: 0, goldenHit: 0, totalGolden: 0, accuracy: 0, rating: 'Tone Deaf',
      },
      p2: playerResults[1]?.stats,
      p1Config: normalizedSingers[0]?.player || { id: 1, name: 'Player 1' },
      p2Config: normalizedSingers[1]?.player,
      difficulty: activeDifficultyRef.current,
    });
  }, [normalizedSingers, onFinishMatch]);

  const finishMatchRef = useRef(finishMatch);
  finishMatchRef.current = finishMatch;

  // Main Game Animation Frame Loop
  useEffect(() => {
    let animationFrameId: number;
    let lastTimestamp = performance.now();
    let localMs = currentMsRef.current;

    const loop = (timestamp: number) => {
      const delta = timestamp - lastTimestamp;
      lastTimestamp = timestamp;

      if (!playbackLoaded) {
        renderCanvas(currentMsRef.current);
        animationFrameId = requestAnimationFrame(loop);
        return;
      }

      if (isPlaying) {
        const elapsed = Math.max(0, performance.now() - lastTickTimestampRef.current);
        localMs = lastTickMsRef.current + elapsed - liveOffsetRef.current;
        currentMsRef.current = localMs;

        // Clear active hitting singers for this frame
        currentHittingSingersRef.current.clear();

        // Process pitch tracking & scoring for each singer
        const stats = currentStatsRef.current;
        const canvas = canvasRef.current;
        const dpr = window.devicePixelRatio || 1;
        const cssWidth = canvas ? canvas.width / dpr : 0;
        const cssHeight = canvas ? canvas.height / dpr : 0;
        const cursorX = cssWidth * 0.25;

        let p1ActiveNote: (typeof song.lines)[0]['notes'][0] | null = null;
        let p1IsHit = false;

        const micLocalMs = localMs - micLatencyMsRef.current;

        for (let i = 0; i < normalizedSingers.length; i++) {
          const singer = normalizedSingers[i];
          const st = stats[i];
          if (!st) continue;

          // Find active note for this singer at micLocalMs (compensates for audio input ADC/buffer latency)
          let activeNote: (typeof song.lines)[0]['notes'][0] | null = null;
          for (const line of song.lines) {
            if (micLocalMs >= line.start_ms - 150 && micLocalMs <= line.end_ms + 150) {
              if (song.is_duet && singer.trackNumber > 0 && line.player && line.player !== singer.trackNumber) {
                continue;
              }
              for (let nIdx = 0; nIdx < line.notes.length; nIdx++) {
                const note = line.notes[nIdx];
                const noteDur = note.end_ms - note.start_ms;
                const isShort = noteDur <= 220;
                let leadTol = 0;
                let tailTol = 0;
                if (isShort) {
                  const prevNote = nIdx > 0 ? line.notes[nIdx - 1] : null;
                  const nextNote = nIdx < line.notes.length - 1 ? line.notes[nIdx + 1] : null;
                  leadTol = prevNote ? Math.min(50, Math.max(0, (note.start_ms - prevNote.end_ms) / 2)) : 50;
                  tailTol = nextNote ? Math.min(50, Math.max(0, (nextNote.start_ms - note.end_ms) / 2)) : 50;
                }
                if (micLocalMs >= note.start_ms - leadTol && micLocalMs < note.end_ms + tailTol) {
                  activeNote = note;
                  break;
                }
              }
              if (activeNote) break;
            }
          }

          // Pitch input for this singer
          const pitch =
            (micPitchRefs?.current && micPitchRefs.current[singer.mic.id]) ||
            (i === 0 ? activePitchP1Ref.current : i === 1 ? activePitchP2Ref.current : null);

          const singerKey = singer.mic.id || `singer-${i}`;
          // Voicing Hysteresis with Energy Gate:
          // During active notes, allow sensitive detection (rms >= 0.006) for quiet singing and falsetto.
          // In note gaps (activeNote === null), require higher energy (rms >= 0.012) to reject trailing breath exhalations and room hiss.
          const wasVoicing = isVoicingMapRef.current.get(singerKey) ?? false;
          const isFresh = Boolean(pitch && pitch.receivedAt && (performance.now() - pitch.receivedAt < 120));
          const minRms = activeNote ? (wasVoicing ? 0.006 : 0.009) : (wasVoicing ? 0.012 : 0.016);
          const minClarity = activeNote ? (wasVoicing ? 0.40 : 0.50) : (wasVoicing ? 0.48 : 0.58);
          const isLoudEnough = Boolean(pitch && (pitch.rms || 0) >= minRms);
          const isVoicing = Boolean(isFresh && pitch && isLoudEnough && (pitch.clarity || 0) >= minClarity);
          prevVoicingMapRef.current.set(singerKey, wasVoicing);
          isVoicingMapRef.current.set(singerKey, isVoicing);

          let isHit = false;

          if (activeNote) {
            const isGolden = activeNote.note_type === 'Golden' || activeNote.note_type === 'RapGolden';
            const isFreestyle = activeNote.note_type === 'Freestyle';
            const msIntoNote = micLocalMs - activeNote.start_ms;
            // Let's Sing onset window: human vocal cords take 60-140ms to stabilize pitch on a new syllable
            const isNoteOnset = msIntoNote >= 0 && msIntoNote <= 160;

            if (isGolden) st.gTot++;
            else if (!isFreestyle) st.tot++;

            let match = false;
            // Only score if the singer is ACTIVELY vocalizing fresh audio!
            if (isVoicing && pitch) {
              if (isFreestyle) {
                match = true;
              } else {
                const diff = pitch.semitone - activeNote.pitch;
                let absDiff: number;
                if (octaveTolerance) {
                  absDiff = Math.abs(wrapSemitones(diff));
                } else {
                  absDiff = Math.abs(diff);
                }

                const diffConfig = PITCH_DIFFICULTY_CONFIGS[activeDifficultyRef.current] || PITCH_DIFFICULTY_CONFIGS.medium;
                const allowedTol = isNoteOnset && diffConfig.allowOnsetScoop
                  ? diffConfig.tolerance + 1
                  : diffConfig.tolerance;

                match = absDiff <= allowedTol;
              }
            }

            if (match) {
              isHit = true;
              comboMissRef.current.set(singerKey, 0);
              st.c++;
              if (st.c > st.maxC) st.maxC = st.c;

              const totalReg = (singer.trackNumber === 2 ? totalRegularBeatsP2 : totalRegularBeatsP1) || 100;
              const totalGold = (singer.trackNumber === 2 ? totalGoldenBeatsP2 : totalGoldenBeatsP1) || 20;

              if (isGolden) {
                st.gHit++;
                st.s += (1000 / totalGold) * (delta / 125);
              } else {
                st.hit++;
                st.s += (9000 / totalReg) * (delta / 125);
              }

              const isSplit = multiplayerLayout === 'split' && normalizedSingers.length >= 2;
              const singerLaneH = isSplit && cssHeight ? cssHeight / 2 : cssHeight || 0;
              const singerTopY = isSplit && cssHeight ? (i === 0 ? 0 : cssHeight / 2) : 0;

              if (canvas) {
                const pitchY = pitchToYInLane(activeNote.pitch, singerTopY, singerLaneH, minPitch, maxPitch);
                particlesRef.current.push({
                  x: cursorX,
                  y: pitchY,
                  vx: (Math.random() - 0.5) * 5,
                  vy: (Math.random() - 0.5) * 5,
                  life: 1.0,
                  maxLife: 20 + Math.random() * 15,
                  color: isGolden ? '#F59E0B' : singer.mic.color || '#06B6D4',
                });
              }

              // Register hitting singer for multi-singer feedback on note capsules and lasers
              const noteKey = `${activeNote.start_ms}_${activeNote.pitch}`;
              const orbY = canvas
                ? pitchToYInLane(
                    octaveTolerance
                      ? activeNote.pitch
                      : pitch
                      ? pitch.semitone
                      : activeNote.pitch,
                    singerTopY,
                    singerLaneH,
                    minPitch,
                    maxPitch
                  )
                : 0;
              const orbX = isSplit
                ? cursorX
                : cursorX +
                  (normalizedSingers.length > 1
                    ? (i - (normalizedSingers.length - 1) / 2) * 12
                    : 0);

              const hitList = currentHittingSingersRef.current.get(noteKey) || [];
              hitList.push({
                singerIndex: i,
                color: singer.mic.color || '#06B6D4',
                playerName: singer.player.name || `P${i + 1}`,
                orbX,
                orbY,
              });
              currentHittingSingersRef.current.set(noteKey, hitList);

              // Persistent segmented hit interval recording (Let's Sing style precision fill with onset attack snapping)
              const intervals = noteHitsRef.current.get(noteKey) || [];
              const singerCol = isGolden ? '#F59E0B' : singer.mic.color || '#06B6D4';
              const lastInv = intervals[intervals.length - 1];
              const noteDur = activeNote.end_ms - activeNote.start_ms;
              const isShort = noteDur <= 220;
              const onsetSnapStart = isNoteOnset ? activeNote.start_ms : Math.max(activeNote.start_ms, micLocalMs);
              const currentHitEnd = Math.max(localMs, activeNote.start_ms);

              if (lastInv && lastInv.singerIndex === i && localMs - lastInv.endMs <= 95) {
                lastInv.endMs = Math.max(lastInv.endMs, currentHitEnd);
              } else {
                intervals.push({
                  startMs: onsetSnapStart,
                  endMs: currentHitEnd,
                  color: singerCol,
                  singerIndex: i,
                });
                noteHitsRef.current.set(noteKey, intervals);
              }

              // Console-Grade Short-Note Snap-Completion Rule (Let's Sing / SingStar Rule):
              // If a short note (<= 220ms) is hit for >= 40% of its duration or at least 35ms,
              // snap 100% capsule fill and emit celebration particles!
              if (isShort) {
                let cumHitMs = 0;
                for (const inv of intervals) {
                  if (inv.singerIndex === i) {
                    cumHitMs += Math.max(0, inv.endMs - inv.startMs);
                  }
                }
                if (cumHitMs >= noteDur * 0.40 || cumHitMs >= 35) {
                  const wasAlreadyCompleted = Boolean(
                    lastInv && lastInv.endMs >= activeNote.end_ms && lastInv.startMs <= activeNote.start_ms
                  );
                  intervals.length = 0;
                  intervals.push({
                    startMs: activeNote.start_ms,
                    endMs: Math.max(localMs, activeNote.end_ms),
                    color: singerCol,
                    singerIndex: i,
                  });
                  noteHitsRef.current.set(noteKey, intervals);

                  if (canvas && !wasAlreadyCompleted) {
                    const pitchY = pitchToYInLane(activeNote.pitch, singerTopY, singerLaneH, minPitch, maxPitch);
                    for (let p = 0; p < 8; p++) {
                      particlesRef.current.push({
                        x: cursorX + (Math.random() - 0.5) * 20,
                        y: pitchY + (Math.random() - 0.5) * 10,
                        vx: (Math.random() - 0.5) * 6,
                        vy: (Math.random() - 0.5) * 6,
                        life: 1.0,
                        maxLife: 20 + Math.random() * 15,
                        color: isGolden ? '#FCD34D' : '#67E8F9',
                      });
                    }
                  }
                }
              }
            } else {
              // Combo grace: only reset combo after 4 consecutive missed frames (~60ms off-pitch)
              const missCount = (comboMissRef.current.get(singerKey) || 0) + 1;
              comboMissRef.current.set(singerKey, missCount);
              if (missCount >= 4) {
                st.c = 0;
              }
            }
          }

          if (i === 0) {
            p1ActiveNote = activeNote;
            p1IsHit = isHit;
          }

          // Record pitch history sample for trail visualization (only during active fresh vocalization)
          if (isVoicing && pitch) {
            let histPitch = pitch.semitone;
            if (octaveTolerance && activeNote) {
              const diff = histPitch - activeNote.pitch;
              const oct = Math.round(diff / 12);
              histPitch = histPitch - oct * 12;
            }
            const singerKey = singer.mic.id || `singer-${i}`;
            let hist = pitchHistoryRef.current.get(singerKey);
            if (!hist) {
              hist = [];
              pitchHistoryRef.current.set(singerKey, hist);
            }
            hist.push({
              ms: localMs,
              pitch: histPitch,
              isHit,
              clarity: pitch.clarity,
            });

            // Keep only points from past 4.5 seconds
            const cutoff = localMs - 4500;
            while (hist.length > 0 && hist[0].ms < cutoff) {
              hist.shift();
            }
          }
        }

        // Throttle React DOM UI updates to ~15 FPS (every 66ms) so React 18 never starves or lags
        const now = performance.now();
        if (now - lastUiUpdateRef.current >= 66) {
          lastUiUpdateRef.current = now;
          setCurrentMs(localMs);
          setSingerStatsList(stats.map((s) => ({ ...s })));

          if (normalizedSingers[0]) {
            const p = (micPitchRefs?.current && micPitchRefs.current[normalizedSingers[0].mic.id]) || activePitchP1Ref.current;
            const sKey = normalizedSingers[0].mic.id || 'singer-0';
            const curDisp = prevDisplayPitchRef.current.get(sKey) ?? 0;
            const curOffset = octaveOffsetRef.current.get(sKey) ?? 0;
            const curVoicing = isVoicingMapRef.current.get(sKey) ?? false;
            const rawM = (p && typeof p.midi_note === 'number' && !isNaN(p.midi_note)) ? p.midi_note : (p ? p.semitone : 0);
            const freq = p?.frequency || midiToFrequency(rawM);
            const activeNoteP = p1ActiveNote ? p1ActiveNote.pitch : null;
            setLiveTelemetry({
              rawMidi: Number(rawM.toFixed(2)),
              hz: Number(freq.toFixed(1)),
              noteName: midiToNoteName(rawM),
              cents: p?.cents_offset ? Math.round(p.cents_offset) : 0,
              octaveOffset: curOffset,
              targetPitch: Number((rawM - curOffset).toFixed(2)),
              displayPitch: Number(curDisp.toFixed(2)),
              activeNotePitch: activeNoteP,
              clarity: Number((p?.clarity || 0).toFixed(2)),
              rms: Number((p?.rms || 0).toFixed(4)),
              isVoicing: curVoicing,
              isHit: Boolean(p1IsHit),
              difficulty: activeDifficultyRef.current,
              tolerance: PITCH_DIFFICULTY_CONFIGS[activeDifficultyRef.current]?.tolerance ?? 1,
            });
          }
        }

        // Check completion:
        // Wait until the audio file has actually finished playing (reported by CPAL), or localMs reaches the full audio duration.
        // Never cut off early at the last vocal note, allowing players to hear the full outro.
        const audioTotal = masterDurationMsRef.current;
        const isAudioCompleted = audioTotal > 0 && localMs >= audioTotal;

        if (isAudioCompleted) {
          finishMatchRef.current();
          return;
        }
      } else {
        localMs = currentMsRef.current;
      }

      renderCanvas(localMs);
      animationFrameId = requestAnimationFrame(loop);
    };

    animationFrameId = requestAnimationFrame(loop);

    return () => {
      cancelAnimationFrame(animationFrameId);
    };
  }, [
    isPlaying,
    song,
    isMultiplayer,
    playbackLoaded,
    minPitch,
    maxPitch,
    totalRegularBeatsP1,
    totalGoldenBeatsP1,
    totalRegularBeatsP2,
    totalGoldenBeatsP2,
  ]);

  const renderCanvas = (ms: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    const dpr = window.devicePixelRatio || 1;
    const width = canvas.width / dpr;
    const height = canvas.height / dpr;

    // Reset transform & clear transparently
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    // Apply Retina / HiDPI scaling so text & paths rasterize at full native display resolution
    ctx.scale(dpr, dpr);

    const isSplit = multiplayerLayout === 'split' && normalizedSingers.length >= 2;
    const playheadX = width * 0.25;
    const pixelsPerMs = 0.28;

    const renderHighwayLane = (params: {
      laneTopY: number;
      laneH: number;
      playerIndex: number | null;
      singersInLane: ActiveSinger[];
      laneBadge?: string;
      laneColor?: string;
    }) => {
      const { laneTopY, laneH, playerIndex, singersInLane, laneBadge, laneColor } = params;

      ctx.save();
      ctx.beginPath();
      ctx.rect(0, laneTopY, width, laneH);
      ctx.clip();

      // Calculate lane sizes with generous top safe space (no bubbles near the top!)
      const isAtScreenTop = laneTopY === 0;
      const topSafeMargin = isAtScreenTop ? (isSplit ? 75 : 115) : (isSplit ? 28 : 42);
      const botSafeMargin = isSplit ? 26 : 42;
      const availableH = Math.max(laneH - topSafeMargin - botSafeMargin, 50);
      const laneCount = maxPitch - minPitch + 1;
      const laneHeight = availableH / Math.max(laneCount, 1);
      const bubbleHeight = isSplit ? Math.max(22, Math.min(laneHeight * 1.15, 30)) : Math.max(30, Math.min(laneHeight * 1.15, 42));

      // Playhead Needle with Geometric Caliper Caps (Top ▼ and Bottom ▲)
      const capW = isSplit ? 14 : 18;
      const capH = isSplit ? 10 : 14;
      const topCapY = laneTopY + topSafeMargin - capH;
      const botCapY = laneTopY + laneH - botSafeMargin + capH;

      ctx.save();
      // Crisp White Vertical Needle Line
      ctx.beginPath();
      ctx.moveTo(playheadX, topCapY + capH);
      ctx.lineTo(playheadX, botCapY - capH);
      ctx.strokeStyle = '#FFFFFF';
      ctx.lineWidth = 2.5;
      ctx.shadowColor = 'rgba(255, 255, 255, 0.6)';
      ctx.shadowBlur = 4;
      ctx.stroke();

      // Top Caliper: Inverted Triangle pointing down
      ctx.beginPath();
      ctx.moveTo(playheadX - capW / 2, topCapY);
      ctx.lineTo(playheadX + capW / 2, topCapY);
      ctx.lineTo(playheadX, topCapY + capH);
      ctx.closePath();
      ctx.fillStyle = '#FFFFFF';
      ctx.shadowColor = 'rgba(255, 255, 255, 0.6)';
      ctx.shadowBlur = 6;
      ctx.fill();

      // Bottom Caliper: Upright Triangle pointing up
      ctx.beginPath();
      ctx.moveTo(playheadX - capW / 2, botCapY);
      ctx.lineTo(playheadX + capW / 2, botCapY);
      ctx.lineTo(playheadX, botCapY - capH);
      ctx.closePath();
      ctx.fillStyle = '#FFFFFF';
      ctx.shadowColor = 'rgba(255, 255, 255, 0.6)';
      ctx.shadowBlur = 6;
      ctx.fill();
      ctx.restore();

      // Find active note for this lane (aligned to mic audio latency)
      let currentActiveNote: (typeof song.lines)[0]['notes'][0] | null = null;
      const micMs = ms - micLatencyMsRef.current;
      for (const line of song.lines) {
        if (playerIndex !== null && song.is_duet && line.player !== undefined && line.player !== (playerIndex + 1)) {
          continue;
        }
        // Skip lines that have already passed by more than 200ms
        if (line.end_ms < micMs - 200) continue;
        // Skip lines that are far in the future (> 8000ms ahead)
        if (line.start_ms > micMs + 8000) break;

        for (let nIdx = 0; nIdx < line.notes.length; nIdx++) {
          const note = line.notes[nIdx];
          const noteDur = note.end_ms - note.start_ms;
          const isShort = noteDur <= 220;
          const prevNote = nIdx > 0 ? line.notes[nIdx - 1] : null;
          const nextNote = nIdx < line.notes.length - 1 ? line.notes[nIdx + 1] : null;
          const maxLead = prevNote ? Math.min(50, Math.max(0, (note.start_ms - prevNote.end_ms) / 2)) : 50;
          const maxTail = nextNote ? Math.min(50, Math.max(0, (nextNote.start_ms - note.end_ms) / 2)) : 50;
          const leadTol = isShort ? maxLead : Math.min(40, maxLead);
          const tailTol = isShort ? maxTail : Math.min(40, maxTail);

          if (micMs >= note.start_ms - leadTol && micMs < note.end_ms + tailTol) {
            currentActiveNote = note;
            break;
          }
        }
        if (currentActiveNote) break;
      }

      // 1. Draw Target Tone Height Bubbles (Notes)
      for (const line of song.lines) {
        if (line.end_ms < ms - 2000 || line.start_ms > ms + 6000) continue;
        if (playerIndex !== null && song.is_duet && line.player !== undefined && line.player !== (playerIndex + 1)) {
          continue;
        }

        const isP1 = line.player === 1;

        for (const note of line.notes) {
          const rawLyric = note.lyric.trim();
          const isSpecialSyllable = rawLyric === '~' || rawLyric === '=';
          const displayLyric = isSpecialSyllable ? '' : rawLyric.startsWith('~') || rawLyric.startsWith('=') ? rawLyric.slice(1) : rawLyric;

          // Calculate note width to accommodate duration and text inside
          ctx.font = isSplit ? '800 13px Plus Jakarta Sans, sans-serif' : '800 16px Plus Jakarta Sans, sans-serif';
          const textWidth = displayLyric ? ctx.measureText(displayLyric).width : 0;
          const noteWidth = Math.max(note.duration_ms * pixelsPerMs, bubbleHeight, textWidth + (displayLyric ? 20 : 0));
          const noteX = playheadX + (note.start_ms - ms) * pixelsPerMs;
          const noteY = pitchToYInLane(note.pitch, laneTopY, laneH, minPitch, maxPitch);

          if (noteX + noteWidth < 0 || noteX > width) continue;

          const isPast = note.end_ms <= ms;
          const isCurrent = ms >= note.start_ms && ms < note.end_ms;
          const isGolden = note.note_type === 'Golden' || note.note_type === 'RapGolden';
          const noteKey = `${note.start_ms}_${note.pitch}`;
          const allHitters = isCurrent ? currentHittingSingersRef.current.get(noteKey) : undefined;
          const activeHitters = playerIndex !== null
            ? allHitters?.filter((h) => h.singerIndex === playerIndex)
            : allHitters;
          const hasHitters = Boolean(activeHitters && activeHitters.length > 0);

          const topY = noteY - bubbleHeight / 2;
          const botY = noteY + bubbleHeight / 2;
          const cornerRadius = bubbleHeight / 2;
          const baseCol = isGolden ? '#F59E0B' : (laneColor || (song.is_duet ? (isP1 ? p1Color : p2Color) : p1Color));

          ctx.save();

          // 1. Hollow Capsule Body (High video transparency with subtle scrim for lyrics)
          ctx.beginPath();
          ctx.roundRect(noteX, topY, noteWidth, bubbleHeight, cornerRadius);
          ctx.fillStyle = 'rgba(10, 15, 28, 0.28)';
          ctx.fill();

          // 2. Liquid Neon Fill (ONLY FROM AND TO POINTS WHERE PITCH WAS CORRECT)
          const hitIntervals = noteHitsRef.current.get(noteKey);
          let totalHitMs = 0;
          if (hitIntervals && hitIntervals.length > 0) {
            ctx.save();
            ctx.beginPath();
            ctx.roundRect(noteX, topY, noteWidth, bubbleHeight, cornerRadius);
            ctx.clip();

            hitIntervals.forEach((inv) => {
              if (playerIndex !== null && inv.singerIndex !== playerIndex) return;
              totalHitMs += Math.max(0, inv.endMs - inv.startMs);

              const hitX1 = playheadX + (inv.startMs - ms) * pixelsPerMs;
              const hitX2 = playheadX + (inv.endMs - ms) * pixelsPerMs;
              const segX = Math.max(noteX, hitX1);
              const segW = Math.max(0, Math.min(noteX + noteWidth, hitX2) - segX);

              if (segW > 0) {
                const innerPad = 1.5;
                const fillY = topY + innerPad;
                const fillH = bubbleHeight - innerPad * 2;
                const fillR = fillH / 2;

                ctx.beginPath();
                ctx.roundRect(segX + innerPad, fillY, Math.max(fillR * 2, segW - innerPad * 2), fillH, fillR);

                const fillGrad = ctx.createLinearGradient(segX, topY, segX + segW, topY);
                if (isGolden) {
                  fillGrad.addColorStop(0, '#F59E0B');
                  fillGrad.addColorStop(0.7, '#FCD34D');
                  fillGrad.addColorStop(1, '#FFFFFF');
                } else {
                  fillGrad.addColorStop(0, `${inv.color}CC`);
                  fillGrad.addColorStop(0.75, inv.color);
                  fillGrad.addColorStop(1, '#FFFFFF');
                }
                ctx.fillStyle = fillGrad;
                ctx.shadowColor = inv.color;
                ctx.shadowBlur = 12;
                ctx.fill();

                // Laser spark head when actively singing on pitch at playhead
                if (isCurrent && ms - inv.endMs < 75 && Math.abs(segX + segW - playheadX) < 14) {
                  ctx.fillStyle = '#FFFFFF';
                  ctx.shadowColor = '#FFFFFF';
                  ctx.shadowBlur = 14;
                  ctx.fillRect(segX + segW - 3, fillY, 5, fillH);
                }
              }
            });

            ctx.restore();
          }

          // 3. Hollow Wireframe Outer Contour (Keeps authentic player color always - never turns grey)
          ctx.beginPath();
          ctx.roundRect(noteX, topY, noteWidth, bubbleHeight, cornerRadius);
          ctx.strokeStyle = (isCurrent && hasHitters) ? '#FFFFFF' : baseCol;
          ctx.lineWidth = (isCurrent && hasHitters) ? 2.4 : 1.8;
          ctx.shadowColor = baseCol;
          ctx.shadowBlur = (isCurrent && hasHitters) ? 14 : 7;
          ctx.stroke();

          // 4. Celebratory Golden Stars on successfully hit Golden Notes (Let's Sing "dans" detail)
          if (isGolden && isPast && totalHitMs > note.duration_ms * 0.55) {
            ctx.save();
            ctx.font = 'bold 11px sans-serif';
            ctx.fillStyle = '#FDE68A';
            ctx.fillText('✦', noteX - 7, topY - 2);
            ctx.fillText('★', noteX + noteWidth / 2, topY - 5);
            ctx.fillText('✦', noteX + noteWidth + 5, topY + 2);
            ctx.restore();
          }

          ctx.restore();

          // 6. Bold Syllable Text Cleanly Centered Inside the Glass Bar
          if (displayLyric) {
            ctx.save();
            ctx.font = isSplit ? '800 13px Plus Jakarta Sans, sans-serif' : '800 16px Plus Jakarta Sans, sans-serif';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'middle';
            const textX = noteX + noteWidth / 2;
            const textY = noteY - 0.5;

            ctx.shadowColor = 'rgba(0, 0, 0, 0.85)';
            ctx.shadowBlur = 5;
            ctx.shadowOffsetX = 0;
            ctx.shadowOffsetY = 1;

            ctx.fillStyle = isPast ? 'rgba(255, 255, 255, 0.55)' : '#FFFFFF';
            ctx.fillText(displayLyric, textX, textY);
            ctx.restore();
          }

          // 6. Duet Singer Badge (only in unified mode for clarity)
          if (song.is_duet && playerIndex === null) {
            ctx.save();
            ctx.font = 'bold 11px JetBrains Mono, monospace';
            ctx.textAlign = 'center';
            ctx.textBaseline = 'bottom';
            const trackLabel = isP1 ? 'P1' : 'P2';
            const trackColor = isP1 ? p1Color : p2Color;
            const textX = noteX + noteWidth / 2;
            const badgeY = topY - 3;

            ctx.shadowColor = 'rgba(0, 0, 0, 0.85)';
            ctx.shadowBlur = 3;
            ctx.shadowOffsetX = 0;
            ctx.shadowOffsetY = 1;

            ctx.fillStyle = trackColor;
            ctx.fillText(trackLabel, textX, badgeY);
            ctx.restore();
          }
        }
      }

      // 2. Draw Tone Height Teardrop Pointer Marker for active singers in this lane
      singersInLane.forEach((singer) => {
        const sIdx = normalizedSingers.indexOf(singer);
        const pitch =
          (micPitchRefs?.current && micPitchRefs.current[singer.mic.id]) ||
          (sIdx === 0 ? activePitchP1Ref.current : sIdx === 1 ? activePitchP2Ref.current : null);
        const sKey = singer.mic.id || `singer-${sIdx}`;

        const wasVoicing = prevVoicingMapRef.current.get(sKey) ?? false;
        const isVoicing = isVoicingMapRef.current.get(sKey) ?? false;

        let curAlpha = markerAlphaRef.current.get(sKey) ?? 0;
        const prevAlpha = curAlpha;
        if (isVoicing) {
          curAlpha = Math.min(1.0, curAlpha + 0.35); // Fast attack on singing
        } else {
          curAlpha = Math.max(0.0, curAlpha - 0.28); // Smooth clean fade out in ~60ms on silence
        }
        markerAlphaRef.current.set(sKey, curAlpha);

        // When needle is completely invisible (silence), clean up phrase state so next syllable starts pristine
        if (curAlpha < 0.04) {
          rollingPitchesRef.current.delete(sKey);
          smoothedPitchRef.current.delete(sKey);
          prevDisplayPitchRef.current.delete(sKey);
          lastRawMidiRef.current.delete(sKey);
          lastProcessedPitchTimeRef.current.delete(sKey);
          magneticAttractionRef.current.delete(sKey);
          return; // Completely disappear when silent (zero idle twitching!)
        }

        let rawMidi: number;
        let filteredMidi: number;
        let targetPitch: number;
        let smoothed: number;
        let displayPitch: number;
        let isCurrentlyHitting = false;

        if (!isVoicing) {
          // Freeze position in place while curAlpha gently fades out to 0!
          // Zero cursor whipping across the screen on breaths or pauses!
          const prevSm = smoothedPitchRef.current.get(sKey);
          displayPitch = prevSm ?? (minPitch + maxPitch) / 2;
          prevDisplayPitchRef.current.set(sKey, displayPitch);
          smoothed = displayPitch;
          rawMidi = lastRawMidiRef.current.get(sKey) ?? displayPitch;
          filteredMidi = rawMidi;
          targetPitch = displayPitch;
        } else {
          // 2. Continuous Pitch in Micro-Cents (True continuous floating pitch)
          rawMidi = (pitch && typeof pitch.midi_note === 'number' && !isNaN(pitch.midi_note))
            ? pitch.midi_note
            : (pitch ? pitch.semitone + (pitch.cents_offset || 0) / 100 : (minPitch + maxPitch) / 2);

          const prevRawMidi = lastRawMidiRef.current.get(sKey);

          // Sub-Bass Breath Plosive & AC Rumble Filter:
          // Human singing voice fundamental rarely drops below 75Hz (~MIDI 38, D#2).
          // If a microphone breath pop ("p", "t", "b" plosives) or desk bump produces a sub-bass surge (< 38 MIDI),
          // reject it so the needle never plunges into the bottom floor!
          if (rawMidi < 38.0) {
            rawMidi = prevRawMidi ?? (minPitch + (octaveOffsetRef.current.get(sKey) ?? 36));
          }

          // Vocal Cord Inertia & Consonant Spike Rejection:
          // Human vocal cords cannot physically leap > 5.5 semitones in 16ms with low clarity (< 0.75).
          // If a sudden jump occurs with low clarity (fricatives / plosives / unvoiced consonant bursts),
          // reject it and hold the previous stable vocal pitch!
          if (prevRawMidi !== undefined && wasVoicing && isVoicing) {
            const rawDelta = rawMidi - prevRawMidi;
            const absDelta = Math.abs(rawDelta);
            if (absDelta >= 5.5) {
              if ((pitch?.clarity || 0) < 0.75) {
                // Low-clarity consonant noise burst (e.g. "s", "t", "ch" producing false 800-1000Hz noise)
                rawMidi = prevRawMidi;
              } else {
                let harmonicShift = 0;
                if (Math.abs(absDelta - 12.0) < 1.8) {
                  harmonicShift = 12.0;
                } else if (Math.abs(absDelta - 19.02) < 1.8) {
                  harmonicShift = 19.02; // 3rd harmonic (octave + perfect fifth)
                } else if (Math.abs(absDelta - 24.0) < 1.8) {
                  harmonicShift = 24.0; // 4th harmonic (2 octaves)
                } else if (Math.abs(absDelta - 27.86) < 1.8) {
                  harmonicShift = 27.86; // 5th harmonic
                } else if (Math.abs(absDelta - 31.02) < 1.8) {
                  harmonicShift = 31.02; // 6th harmonic
                }

                if (harmonicShift > 0) {
                  const folded = rawDelta > 0 ? rawMidi - harmonicShift : rawMidi + harmonicShift;
                  if (Math.abs(folded - prevRawMidi) < 3.2) {
                    rawMidi = folded;
                  }
                }
              }
            }
          }
          lastRawMidiRef.current.set(sKey, rawMidi);

          // 3. 3-Point Rolling Median Filter (Rejects single-frame mic pops & overtone glitches)
          // Timestamp-gated to actual audio packet arrival times so 120Hz/144Hz high refresh displays
          // do not push duplicate frames into the median window!
          const prevRaw = prevRawMidi ?? rawMidi;
          const isIntentionalMelodicLeap = Math.abs(rawMidi - prevRaw) >= 2.5 && (pitch?.clarity || 0) >= 0.85;
          let window = rollingPitchesRef.current.get(sKey);
          const isNewOnset = !window || (!wasVoicing && isVoicing) || isIntentionalMelodicLeap;
          const lastPacketTime = lastProcessedPitchTimeRef.current.get(sKey);
          const isNewPacket = !lastPacketTime || Boolean(pitch && pitch.receivedAt && pitch.receivedAt !== lastPacketTime);

          if (isNewOnset || !window) {
            window = [rawMidi];
            rollingPitchesRef.current.set(sKey, window);
            filteredMidi = rawMidi;
            if (pitch?.receivedAt) lastProcessedPitchTimeRef.current.set(sKey, pitch.receivedAt);
          } else {
            if (isNewPacket) {
              window.push(rawMidi);
              if (window.length > 3) window.shift();
              if (pitch?.receivedAt) lastProcessedPitchTimeRef.current.set(sKey, pitch.receivedAt);
            }
            if (window.length === 1) {
              filteredMidi = window[0];
            } else if (window.length === 2) {
              filteredMidi = (window[0] + window[1]) / 2;
            } else {
              const sorted = [...window].sort((a, b) => a - b);
              filteredMidi = sorted[1];
            }
          }

          // 4. Direct Active Note Octave Projection
          // When octave tolerance is enabled:
          // For any active note (currentActiveNote), the singer's pitch is projected directly to that note's octave:
          //   candOffset = 12 * Math.round((filteredMidi - currentActiveNote.pitch) / 12)
          //   targetPitch = filteredMidi - effectiveOffset
          // This guarantees the pointer needle and the liquid neon filling capsule are ALWAYS 100% synchronized!
          // Whenever scoring registers a hit on currentActiveNote, the pointer is guaranteed to be on the capsule!
          // We lock the offset for the duration of the note, with an adaptive release if the singer was locked
          // on an attack consonant (> 4.5 st away) and now sings on target (<= 2.0 st).
          // In note gaps (currentActiveNote === null):
          // The needle continues tracking 1:1 with the last locked note offset (lastLockedOffsetRef).
          if (octaveTolerance) {
            const defaultOffset = 12 * Math.round((52 - songNoteMedian) / 12);
            let effectiveOffset = lastLockedOffsetRef.current.get(sKey) ?? defaultOffset;

            if (currentActiveNote && isVoicing) {
              const notePitch = currentActiveNote.pitch;
              const candOffset = 12 * Math.round((filteredMidi - notePitch) / 12);
              const distWithCand = Math.abs(filteredMidi - candOffset - notePitch);
              const existing = activeNoteOffsetRef.current.get(sKey);

              if (existing && existing.noteStartMs === currentActiveNote.start_ms) {
                // If existing offset leaves needle far from note (> 4.5 st) and cand is on target (<= 2.0 st):
                // adapt to singer's voice!
                const distWithExisting = Math.abs(filteredMidi - existing.offset - notePitch);
                if (distWithExisting > 4.5 && distWithCand <= 2.0) {
                  effectiveOffset = candOffset;
                  activeNoteOffsetRef.current.set(sKey, { noteStartMs: currentActiveNote.start_ms, offset: candOffset });
                } else {
                  effectiveOffset = existing.offset;
                }
              } else {
                // Active note onset: calibrate directly to match this active note!
                effectiveOffset = candOffset;
                activeNoteOffsetRef.current.set(sKey, { noteStartMs: currentActiveNote.start_ms, offset: effectiveOffset });
              }
              lastLockedOffsetRef.current.set(sKey, effectiveOffset);
              targetPitch = filteredMidi - effectiveOffset;
            } else {
              // In note gaps or unvoiced: track linearly with last active note offset
              targetPitch = filteredMidi - effectiveOffset;
            }

            octaveOffsetRef.current.set(sKey, effectiveOffset);
            // Gentle clamp within visible lane margins [minPitch - 0.8, maxPitch + 0.8]
            targetPitch = Math.max(minPitch - 0.8, Math.min(maxPitch + 0.8, targetPitch));
          } else {
            targetPitch = filteredMidi;
          }

          // 5. Continuous Fluid Smoothing with Adaptive Leap Acceleration
          const prevSmoothed = smoothedPitchRef.current.get(sKey);
          const lastActiveNoteStart = prevActiveNoteStartRef.current.get(sKey);
          const isNewNoteTransition = Boolean(
            currentActiveNote &&
            lastActiveNoteStart !== undefined &&
            lastActiveNoteStart !== currentActiveNote.start_ms
          );
          if (currentActiveNote) {
            prevActiveNoteStartRef.current.set(sKey, currentActiveNote.start_ms);
          }

          // Only snap needle directly if it was actually invisible (alpha <= 0.05) or uninitialized!
          // If the needle was still visible on screen after a short breath/pause, GLIDE smoothly to the new pitch!
          const wasInvisible = prevAlpha <= 0.05;
          const isPhraseOnset = (!wasVoicing && isVoicing && wasInvisible) || prevSmoothed === undefined || isNaN(prevSmoothed);

          if (isPhraseOnset) {
            // Invisible phrase onset from silence: snap needle directly to target pitch (zero lag, zero streaking!)
            smoothed = targetPitch;
          } else {
            const delta = Math.abs(targetPitch - prevSmoothed);
            // Critically damped smoothing:
            // For subtle vibrato & micro-pitch variations (< 0.6 st): steady alpha = 0.30
            // For intentional leaps (> 1.2 st): smoothstep ramp up to 0.85
            const t = Math.max(0, Math.min(1, (delta - 0.4) / 1.2));
            const smoothFactor = t * t * (3 - 2 * t);
            const dynamicAlpha = 0.30 + 0.55 * smoothFactor;
            const rawStep = (targetPitch - prevSmoothed) * dynamicAlpha;

            // Adaptive Slew Rate Limiter:
            // Subtle tremor: max 2.5 semitones per frame
            // Melodic leaps (> 1.8 st): expand cap up to 6.0 semitones per 16ms frame (360 st/sec)
            const maxStep = delta > 1.8 ? 6.0 : 2.5;
            const step = Math.sign(rawStep) * Math.min(maxStep, Math.abs(rawStep));
            smoothed = prevSmoothed + step;
          }
          smoothedPitchRef.current.set(sKey, smoothed);

          // 6. Zero-Delay Hermite Snap-To (Console-Grade Centerline Lock)
          // Unlike a delayed spring oscillator that resonates with 5-6 Hz human vibrato,
          // this algebraic Hermite smoothstep snap-to has ZERO phase delay (0ms lag).
          // When on-pitch (|dist| <= 0.40 st), natural vocal vibrato is completely absorbed onto the centerline.
          // When sliding off-pitch, it smoothly and continuously blends to true off-pitch performance.
          if (currentActiveNote && isVoicing) {
            const distFromNote = smoothed - currentActiveNote.pitch;
            const absDist = Math.abs(distFromNote);
            if (absDist <= 0.40) {
              // Rock-solid lock onto the horizontal centerline of the capsule
              displayPitch = currentActiveNote.pitch;
            } else if (absDist < 1.20) {
              // C^1 continuous cubic Hermite blend from centerline to true pitch
              const t = (absDist - 0.40) / 0.80;
              const blend = t * t * (3 - 2 * t); // smoothstep
              displayPitch = currentActiveNote.pitch + distFromNote * blend;
            } else {
              // Authentic off-pitch feedback
              displayPitch = smoothed;
            }
          } else {
            displayPitch = smoothed;
          }

          // Always clamp displayPitch within lane margins so the needle NEVER jumps to the top HUD
          displayPitch = Math.max(minPitch - 0.8, Math.min(maxPitch + 0.8, displayPitch));

          // If this was a note transition or phrase onset, synchronize prevDisplayPitch to avoid false delta spikes
          if (isPhraseOnset || isNewNoteTransition) {
            prevDisplayPitchRef.current.set(sKey, displayPitch);
          }

          if (currentActiveNote && isVoicing) {
            const msIntoNote = micMs - currentActiveNote.start_ms;
            const isNoteOnset = msIntoNote >= 0 && msIntoNote <= 160;
            const wrapDiff = Math.abs(wrapSemitones(filteredMidi - currentActiveNote.pitch));
            const pitchDist = Math.abs(displayPitch - currentActiveNote.pitch);
            isCurrentlyHitting = wrapDiff <= (isNoteOnset ? 1.5 : 1.1) || pitchDist <= (isNoteOnset ? 1.5 : 1.1);
          }

          // In-Flight Twitch Detection (Flight Recorder)
          // Strictly record when an unnatural needle glitch occurs:
          // 1. Needle moved >= 2.8 st while the singer's voice fundamental was steady (rawHop < 1.8 st) -> Octave / register flip!
          // 2. Needle jerked due to unsuppressed low-clarity consonant noise (clarity < 0.70)
          // 3. Needle jerked due to breath puff (rawMidi < 38)
          // Intentional melodic leaps (high clarity >= 0.70 where needle cleanly tracks voice) must NEVER trigger false alarms!
          const prevDisp = prevDisplayPitchRef.current.get(sKey);
          if (prevDisp !== undefined && wasVoicing && isVoicing && curAlpha > 0.4 && !isNewNoteTransition && !isPhraseOnset) {
            const frameDelta = Math.abs(displayPitch - prevDisp);
            const rawDelta = rawMidi - (prevRawMidi ?? rawMidi);
            const rawHop = Math.abs(rawDelta);

            // Note onset leniency: the first 200ms of an active note
            const msIntoNote = currentActiveNote ? (micMs - currentActiveNote.start_ms) : -1;
            const isNoteOnsetWindow = currentActiveNote && (msIntoNote >= -40 && msIntoNote <= 200);

            // Intentional vocal leap: singer's physical voice hopped >= 1.8 st with clarity >= 0.70
            // and the visual needle moved in the same direction
            const sameDirection = (frameDelta < 0.4) || (Math.sign(displayPitch - prevDisp) === Math.sign(rawDelta));
            const isIntentionalMelodicLeap = Boolean(
              (pitch?.clarity || 0) >= 0.70 &&
              rawHop >= 1.8 &&
              sameDirection
            );

            // In note gaps (when no active note is playing), suppress reporting low-energy trailing noise or trailing breaths
            const isGapTrailingNoise = !currentActiveNote && ((pitch?.rms || 0) < 0.015 || (pitch?.clarity || 0) < 0.75);

            const isGlitch = frameDelta >= 2.8 && !isNoteOnsetWindow && !isIntentionalMelodicLeap && !isGapTrailingNoise;
            if (isGlitch) {
              let cause = 'Rapid Pitch Discontinuity';
              if (rawHop >= 7.5 && (pitch?.clarity || 0) < 0.75) {
                cause = 'Consonant / Harmonic Attack Spike';
              } else if (rawMidi < 40.0) {
                cause = 'Sub-bass Plosive Breath Puff';
              } else if (rawHop < 1.8 && frameDelta >= 4.0) {
                cause = 'Octave Offset Flip (Register Shift)';
              } else if (Math.abs(targetPitch - smoothed) > 2.5) {
                cause = 'Dynamic Octave Leap';
              }
              recordGlitch({
                songMs: Math.round(ms),
                delta: Number(frameDelta.toFixed(2)),
                rawMidi: Number(rawMidi.toFixed(2)),
                prevRawMidi: Number((prevRawMidi ?? rawMidi).toFixed(2)),
                targetPitch: Number(targetPitch.toFixed(2)),
                displayPitch: Number(displayPitch.toFixed(2)),
                activeNotePitch: currentActiveNote ? currentActiveNote.pitch : null,
                cause,
                clarity: Number((pitch?.clarity || 0).toFixed(2)),
                rms: Number((pitch?.rms || 0).toFixed(4)),
              });
            }
          }
          prevDisplayPitchRef.current.set(sKey, displayPitch);
        }

        // Collect high-frequency telemetry for live oscilloscope
        if (sIdx === 0) {
          telemetryPointsRef.current.push({
            t: performance.now(),
            raw: rawMidi,
            display: displayPitch,
            note: currentActiveNote ? currentActiveNote.pitch : null,
            isVoicing,
          });
          if (telemetryPointsRef.current.length > 200) {
            telemetryPointsRef.current.shift();
          }
        }

        // Collect high-precision debug trace during 5s voice test
        if (debugRecordingActiveRef.current && sIdx === 0) {
          debugTraceRef.current.push({
            timeMs: Math.round(performance.now()),
            songMs: Math.round(ms),
            rawMidi: Number(rawMidi.toFixed(3)),
            filteredMidi: Number(filteredMidi.toFixed(3)),
            lockedOffset: octaveOffsetRef.current.get(sKey) ?? 0,
            targetPitch: Number(targetPitch.toFixed(3)),
            smoothed: Number(smoothed.toFixed(3)),
            displayPitch: Number(displayPitch.toFixed(3)),
            clarity: Number((pitch?.clarity || 0).toFixed(3)),
            rms: Number((pitch?.rms || 0).toFixed(4)),
            isVoicing,
            activeNotePitch: currentActiveNote ? currentActiveNote.pitch : null,
          });
        }

        const orbY = pitchToYInLane(displayPitch, laneTopY, laneH, minPitch, maxPitch);
        const color = singer.mic.color || laneColor || '#06B6D4';
        const orbX = isSplit ? playheadX : playheadX + (singersInLane.length > 1 ? (sIdx - (singersInLane.length - 1) / 2) * 12 : 0);

        const cx = orbX;
        const cy = orbY;
        const r = isSplit ? 11 : 14.5;
        const tipLen = r * 0.95;
        const d = r + tipLen;
        const tipX = cx + d;
        const theta = Math.acos(Math.min(0.95, r / d));

        ctx.save();
        ctx.globalAlpha = curAlpha;

        // 1. Sleek Teardrop / Arrowhead Needle Marker Shape
        ctx.beginPath();
        ctx.arc(cx, cy, r, theta, 2 * Math.PI - theta, false);
        ctx.lineTo(tipX, cy);
        ctx.closePath();

        // 2. Rich, vibrant player color in the middle
        ctx.fillStyle = color;
        ctx.shadowColor = isCurrentlyHitting ? color : 'rgba(0, 0, 0, 0.45)';
        ctx.shadowBlur = isCurrentlyHitting ? 16 : 6;
        ctx.fill();

        // 3. Thick crisp white outer rim (matching the Let's Sing reference)
        ctx.strokeStyle = '#FFFFFF';
        ctx.lineWidth = isSplit ? 3.0 : 3.8;
        ctx.lineJoin = 'round';
        ctx.shadowColor = isCurrentlyHitting ? '#FFFFFF' : 'rgba(255, 255, 255, 0.6)';
        ctx.shadowBlur = isCurrentlyHitting ? 10 : 3;
        ctx.stroke();

        // 4. Expanding Hit Energy Pulse Shockwave when actively hitting pitch
        if (isCurrentlyHitting) {
          const pulsePhase = (Date.now() % 600) / 600;
          const pulseR = r + pulsePhase * 16;
          ctx.beginPath();
          ctx.arc(cx, cy, pulseR, 0, Math.PI * 2);
          ctx.strokeStyle = `rgba(255, 255, 255, ${1 - pulsePhase})`;
          ctx.lineWidth = 2 * (1 - pulsePhase);
          ctx.shadowColor = '#FFFFFF';
          ctx.shadowBlur = 8;
          ctx.stroke();
        }

        // 5. In multiplayer only: draw clean micro badge so solo play is clean and unblocked
        if (singersInLane.length > 1) {
          ctx.font = 'bold 11px JetBrains Mono, monospace';
          const nameText = `P${sIdx + 1} ${singer.player.name}${isCurrentlyHitting ? ' ✓' : ''}`;
          const textWidth = ctx.measureText(nameText).width;
          const pillW = textWidth + 14;
          const pillH = 18;
          const pillX = cx - pillW / 2 + 4;
          let pillY = cy - r - pillH - 6;
          const minPillY = isAtScreenTop ? (isSplit ? 65 : 100) : laneTopY + 8;
          if (pillY < minPillY) {
            pillY = cy + r + 6;
          }

          ctx.beginPath();
          ctx.roundRect(pillX, pillY, pillW, pillH, 9);
          ctx.fillStyle = isCurrentlyHitting ? color : 'rgba(0, 0, 0, 0.8)';
          ctx.fill();
          ctx.strokeStyle = isCurrentlyHitting ? '#FFFFFF' : `${color}AA`;
          ctx.lineWidth = 1.2;
          ctx.stroke();

          ctx.fillStyle = '#FFFFFF';
          ctx.textAlign = 'center';
          ctx.textBaseline = 'middle';
          ctx.fillText(nameText, pillX + pillW / 2, pillY + pillH / 2);
        }

        ctx.restore();
      });

      ctx.restore();
    };

    const renderSplitDivider = () => {
      const dividerY = height / 2;

      ctx.save();
      const grad = ctx.createLinearGradient(0, dividerY, width, dividerY);
      grad.addColorStop(0, 'rgba(255, 255, 255, 0)');
      grad.addColorStop(0.15, 'rgba(255, 255, 255, 0.15)');
      grad.addColorStop(0.85, 'rgba(255, 255, 255, 0.15)');
      grad.addColorStop(1, 'rgba(255, 255, 255, 0)');

      ctx.strokeStyle = grad;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, dividerY);
      ctx.lineTo(width, dividerY);
      ctx.stroke();
      ctx.restore();
    };

    if (isSplit) {
      const halfH = height / 2;
      // Top Lane: Player 1
      renderHighwayLane({
        laneTopY: 0,
        laneH: halfH,
        playerIndex: 0,
        singersInLane: [normalizedSingers[0]],
        laneBadge: `P1 • ${p1Name}`,
        laneColor: p1Color,
      });

      // Split Line Divider
      renderSplitDivider();

      // Bottom Lane: Player 2
      renderHighwayLane({
        laneTopY: halfH,
        laneH: halfH,
        playerIndex: 1,
        singersInLane: [normalizedSingers[1]],
        laneBadge: `P2 • ${p2Name}`,
        laneColor: p2Color,
      });
    } else {
      // Normal Unified Single Highway
      renderHighwayLane({
        laneTopY: 0,
        laneH: height,
        playerIndex: null,
        singersInLane: normalizedSingers,
      });
    }

    // 4. Draw Particles across both lanes
    for (let i = particlesRef.current.length - 1; i >= 0; i--) {
      const p = particlesRef.current[i];
      p.x += p.vx;
      p.y += p.vy;
      p.life++;
      const progress = p.life / p.maxLife;

      ctx.save();
      ctx.beginPath();
      ctx.arc(p.x, p.y, Math.max(4 * (1 - progress), 1), 0, Math.PI * 2);
      ctx.fillStyle = p.color;
      ctx.globalAlpha = Math.max(1.0 - progress, 0);
      ctx.shadowColor = p.color;
      ctx.shadowBlur = 10;
      ctx.fill();
      ctx.restore();

      if (p.life >= p.maxLife) {
        particlesRef.current.splice(i, 1);
      }
    }
  };

  const PREVIEW_WINDOW_MS = 5000;

  const getLinePreviewText = (line: (typeof song.lines)[0]) => {
    return line.notes
      .map((n) => {
        let t = n.lyric;
        if (t === '~' || t === '=') return '';
        if (t.startsWith('~') || t.startsWith('=')) return t.slice(1);
        return t;
      })
      .join('');
  };

  const renderLyricNote = (
    note: (typeof song.lines)[0]['notes'][0],
    isCurrent: boolean,
    isPast: boolean,
    isP2 = false,
    color = isP2 ? p2Color : p1Color
  ) => {
    let text = note.lyric;
    if (text === '~' || text === '=') {
      text = '';
    } else if (text.startsWith('~') || text.startsWith('=')) {
      text = text.slice(1);
    }

    const isGolden = note.note_type === 'Golden' || note.note_type === 'RapGolden';

    return (
      <span
        key={`${note.start_beat}-${note.pitch}`}
        style={
          isCurrent
            ? isGolden
              ? { color: '#FACC15', filter: 'drop-shadow(0 0 16px rgba(250,204,21,0.95))' }
              : { color, filter: `drop-shadow(0 0 16px ${color})` }
            : {}
        }
        className={`inline whitespace-pre-wrap font-extrabold transition-colors duration-150 ${
          isCurrent
            ? ''
            : isPast
            ? 'text-white/90'
            : 'text-white/40'
        }`}
      >
        {text}
      </span>
    );
  };

  const getLineStatus = (lines: typeof song.lines, timeMs: number) => {
    if (!lines || lines.length === 0) {
      return { activeLine: null, nextLine: null, isInstrumental: false, secondsLeft: 0 };
    }

    let activeIdx = -1;
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      const next = lines[i + 1];
      const gracePeriodMs = 150;
      const lineDoneTime = next
        ? Math.min(line.end_ms + gracePeriodMs, next.start_ms)
        : line.end_ms + gracePeriodMs;

      if (timeMs < lineDoneTime) {
        activeIdx = i;
        break;
      }
    }

    if (activeIdx === -1) {
      return { activeLine: null, nextLine: null, isInstrumental: false, secondsLeft: 0 };
    }

    const currentLine = lines[activeIdx];
    const upcomingLine = lines[activeIdx + 1] || null;

    const msUntilCurrent = currentLine.start_ms - timeMs;
    if (msUntilCurrent > PREVIEW_WINDOW_MS) {
      return {
        activeLine: null,
        nextLine: currentLine,
        isInstrumental: true,
        secondsLeft: Math.ceil(msUntilCurrent / 1000),
      };
    }

    let nextLineToShow: typeof currentLine | null = null;
    if (upcomingLine) {
      // Show next sentence if it starts within 5 seconds of the end of the current sentence
      const msGapFromCurrentEnd = upcomingLine.start_ms - currentLine.end_ms;
      if (msGapFromCurrentEnd <= 5000) {
        nextLineToShow = upcomingLine;
      }
    }

    return {
      activeLine: currentLine,
      nextLine: nextLineToShow,
      isInstrumental: false,
      secondsLeft: 0,
    };
  };

  const soloStatus = useMemo(() => {
    if (song.is_duet) return null;
    return getLineStatus(song.lines, currentMs);
  }, [song.lines, song.is_duet, currentMs]);

  const duetP1Status = useMemo(() => {
    if (!song.is_duet) return null;
    const p1Lines = song.lines.filter((l) => l.player === 1);
    return getLineStatus(p1Lines, currentMs);
  }, [song.lines, song.is_duet, currentMs]);

  const duetP2Status = useMemo(() => {
    if (!song.is_duet) return null;
    const p2Lines = song.lines.filter((l) => l.player === 2);
    return getLineStatus(p2Lines, currentMs);
  }, [song.lines, song.is_duet, currentMs]);

  useGameInput({
    onStart: () => {
      setIsPlaying((prev) => !prev);
    },
    onConfirm: () => {
      setIsPlaying((prev) => !prev);
    },
    onCancel: () => {
      onExit();
    },
    onActionX: () => {
      handleRestart();
    },
    onNavigate: (dir) => {
      if (dir === 'left') {
        const target = Math.max(0, currentMsRef.current - 5000);
        handleSeek(target);
        setSyncToast('-5s');
      } else if (dir === 'right') {
        const target = Math.min(masterDurationMsRef.current, currentMsRef.current + 5000);
        handleSeek(target);
        setSyncToast('+5s');
      }
    },
  });

  return (
    <div className="relative w-full h-full flex flex-col bg-[#07090F] select-none overflow-hidden">
      {/* Live Sync Nudge Toast Overlay */}
      {syncToast && (
        <div className="fixed top-20 left-1/2 -translate-x-1/2 z-50 bg-black/85 border border-aura-accent/60 px-5 py-2.5 rounded-full text-aura-accent font-mono font-bold text-sm shadow-2xl backdrop-blur-md animate-in fade-in zoom-in-95 pointer-events-none">
          {syncToast}
        </div>
      )}

      {/* Loading Overlay while Rust decodes stems & prepares video */}
      {!playbackLoaded && (
        <div className="fixed inset-0 z-50 flex flex-col items-center justify-center bg-black/90 backdrop-blur-md">
          <div className="w-14 h-14 border-4 border-aura-accent border-t-transparent rounded-full animate-spin mb-4 shadow-lg shadow-aura-accent/20" />
          <h2 className="text-2xl font-black text-white tracking-wide">Loading Song & Media...</h2>
          <p className="text-xs text-aura-muted font-mono mt-1.5">Synchronizing high-precision Rust audio and video</p>
        </div>
      )}
      {/* Background Layer: Hardware-Accelerated Local Video, Rust Stream, or Cover Art */}
      <div className="absolute inset-0 z-0 overflow-hidden pointer-events-none">
        {rustVideoStreamUrl ? (
          <VideoCanvas
            wsUrl={rustVideoStreamUrl}
            isPlaying={isPlaying}
            className="w-full h-full opacity-95"
          />
        ) : bgCoverSrc ? (
          <div className="absolute inset-0 overflow-hidden">
            {/* Ambient blurred backdrop filling the screen with matching colors */}
            <img
              src={bgCoverSrc}
              alt="ambient background"
              className="absolute inset-0 w-full h-full object-cover blur-3xl scale-125 opacity-70"
            />
            {/* Crisp centered cover art */}
            <img
              src={bgCoverSrc}
              alt="cover art"
              className="absolute inset-0 w-full h-full object-contain opacity-90 p-12"
            />
          </div>
        ) : null}

        {/* Localized Gradients to protect HUD & Lyrics without dimming the video */}
        <div className="absolute top-0 left-0 right-0 h-32 bg-gradient-to-b from-black/80 via-black/25 to-transparent pointer-events-none" />
        <div className="absolute bottom-0 left-0 right-0 h-44 bg-gradient-to-t from-black/85 via-black/30 to-transparent pointer-events-none" />
      </div>

      {/* Top HUD Overlay (Supports Arbitrary Many Singers) */}
      <div className="absolute top-0 left-0 right-0 z-20 px-8 py-3.5 flex items-center justify-between bg-gradient-to-b from-black/90 via-black/60 to-transparent">
        {multiplayerLayout === 'split' ? (
          /* Split Mode: Top HUD shows Song info cleanly, while all player info is positioned right next to their tracks! */
          <div className="flex items-center space-x-3">
            <div className="text-left">
              <div className="flex items-center space-x-2">
                <h2 className="text-sm font-black text-white truncate max-w-sm">{song.header.title}</h2>
                {transposition !== 0 && (
                  <span className="px-2 py-0.5 rounded text-[10px] font-mono font-bold bg-amber-500/20 border border-amber-500/40 text-amber-300">
                    KEY {transposition > 0 ? `+${transposition}` : transposition}
                  </span>
                )}
              </div>
              <p className="text-[11px] font-semibold text-aura-accent truncate">{song.header.artist}</p>
            </div>
          </div>
        ) : normalizedSingers.length <= 2 ? (
          <>
            {/* Left: Player 1 Status */}
            <div className="flex items-center space-x-4">
              <div
                style={{ backgroundColor: `${p1Color}33`, borderColor: `${p1Color}66`, color: p1Color }}
                className="w-11 h-11 rounded-2xl border flex items-center justify-center font-black shadow-lg"
              >
                P1
              </div>
              <div>
                <div className="flex items-center space-x-2">
                  <span style={{ color: p1Color }} className="text-sm font-black">{p1Name}</span>
                  {comboP1 > 2 && (
                    <span
                      style={{ backgroundColor: `${p1Color}40`, color: '#FFFFFF' }}
                      className="text-[10px] px-2 py-0.5 rounded-full font-mono font-bold"
                    >
                      {comboP1}x Streak
                    </span>
                  )}
                </div>
                <div className="text-2xl font-black font-mono text-white tracking-tight">
                  {scoreP1.toLocaleString()} <span className="text-xs text-slate-400 font-normal">pts</span>
                </div>
              </div>
            </div>

            {/* Center: Song info */}
            <div className="text-center">
              <div className="flex items-center justify-center space-x-2">
                <h2 className="text-sm font-black text-white truncate max-w-xs">{song.header.title}</h2>
                {transposition !== 0 && (
                  <span className="px-2 py-0.5 rounded text-[10px] font-mono font-bold bg-amber-500/20 border border-amber-500/40 text-amber-300">
                    KEY {transposition > 0 ? `+${transposition}` : transposition}
                  </span>
                )}
              </div>
              <p className="text-[11px] font-semibold text-aura-accent truncate">{song.header.artist}</p>
            </div>

            {/* Right: Player 2 Status */}
            {isMulti && (
              <div className="flex items-center space-x-4 text-right">
                <div>
                  <div className="flex items-center justify-end space-x-2">
                    {comboP2 > 2 && (
                      <span
                        style={{ backgroundColor: `${p2Color}40`, color: '#FFFFFF' }}
                        className="text-[10px] px-2 py-0.5 rounded-full font-mono font-bold"
                      >
                        {comboP2}x Streak
                      </span>
                    )}
                    <span style={{ color: p2Color }} className="text-sm font-black">{p2Name}</span>
                  </div>
                  <div className="text-2xl font-black font-mono text-white tracking-tight">
                    {scoreP2.toLocaleString()} <span className="text-xs text-slate-400 font-normal">pts</span>
                  </div>
                </div>
                <div
                  style={{ backgroundColor: `${p2Color}33`, borderColor: `${p2Color}66`, color: p2Color }}
                  className="w-11 h-11 rounded-2xl border flex items-center justify-center font-black shadow-lg"
                >
                  P2
                </div>
              </div>
            )}
          </>
        ) : (
          /* Multi-Singer Party Bar (3+ singers) */
          <div className="flex items-center space-x-2.5 max-w-4xl overflow-x-auto py-1 pr-4 custom-scrollbar">
            {normalizedSingers.map((singer, idx) => {
              const st = singerStatsList[idx];
              const score = Math.min(Math.round(st?.s || 0), 10000);
              const combo = st?.c || 0;
              const color = singer.mic.color || '#06B6D4';
              const highestScore = Math.max(...singerStatsList.map((s) => Math.min(Math.round(s.s), 10000)));
              const isLeader = score === highestScore && score > 0;

              return (
                <div
                  key={`${singer.player.id}-${idx}`}
                  style={{
                    borderColor: isLeader ? `${color}80` : 'rgba(255,255,255,0.12)',
                    backgroundColor: isLeader ? `${color}15` : 'rgba(0,0,0,0.5)',
                  }}
                  className="flex items-center space-x-2 px-2.5 py-1.5 rounded-xl backdrop-blur-md border shadow-md flex-shrink-0"
                >
                  <div
                    style={{ backgroundColor: `${color}33`, color }}
                    className="w-7 h-7 rounded-lg flex items-center justify-center font-black text-xs relative flex-shrink-0"
                  >
                    P{idx + 1}
                    {isLeader && <Crown className="w-3.5 h-3.5 text-amber-400 absolute -top-1.5 -right-1.5" />}
                  </div>
                  <div className="text-left leading-tight">
                    <div className="flex items-center space-x-1">
                      <span style={{ color }} className="text-xs font-bold truncate max-w-[85px]">
                        {singer.player.name}
                      </span>
                      {combo > 2 && (
                        <span
                          style={{ backgroundColor: `${color}40` }}
                          className="text-[9px] px-1 py-0.2 rounded font-mono font-bold text-white"
                        >
                          {combo}x
                        </span>
                      )}
                    </div>
                    <div className="text-sm font-black font-mono text-white">
                      {score.toLocaleString()} <span className="text-[9px] text-slate-400 font-normal">pts</span>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {/* Global Controls & Vocal Balance */}
        <div className="flex items-center space-x-3 flex-shrink-0">
          {/* Player Microphone Mix to Speakers */}
          <div className="flex items-center space-x-2 bg-black/60 px-3.5 py-1.5 rounded-full border border-white/15 backdrop-blur-md shadow-lg mr-1">
            <Mic className="w-3.5 h-3.5 text-aura-accentCyan" />
            <span className="text-[11px] font-bold text-white/80">Mic Mix</span>
            <div
              onClick={(e) => {
                const rect = e.currentTarget.getBoundingClientRect();
                const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
                handleMicVolumeChange(ratio * 1.5);
              }}
              className="w-16 sm:w-24 h-2 rounded-full bg-white/20 cursor-pointer relative overflow-hidden group"
              title={`Microphone Output to Speakers: ${Math.round(micVolume * 100)}% (Click to adjust)`}
            >
              <div
                className="h-full bg-gradient-to-r from-aura-accentCyan to-emerald-400 rounded-full group-hover:brightness-125 transition-all"
                style={{ width: `${Math.min(100, (micVolume / 1.5) * 100)}%` }}
              />
            </div>
            <span className="text-[10px] font-mono text-aura-muted w-8 text-right">
              {Math.round(micVolume * 100)}%
            </span>
          </div>

          {hasVocalsTrack && (
            <div className="flex items-center space-x-2 bg-black/60 px-3.5 py-1.5 rounded-full border border-white/15 backdrop-blur-md shadow-lg mr-2">
              <Volume2 className="w-3.5 h-3.5 text-aura-accent" />
              <span className="text-[11px] font-bold text-white/80">Guide Vocals</span>
              <div
                onClick={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  const val = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
                  handleVocalVolumeChange(Math.round(val * 20) / 20);
                }}
                className="w-16 sm:w-24 h-2 rounded-full bg-white/20 cursor-pointer relative overflow-hidden group"
                title={`Guide Vocal Volume: ${Math.round(vocalVolume * 100)}%`}
              >
                <div
                  className="h-full bg-gradient-to-r from-aura-accent to-aura-accentCyan rounded-full group-hover:brightness-125 transition-all"
                  style={{ width: `${Math.round(vocalVolume * 100)}%` }}
                />
              </div>
              <span className="text-[10px] font-mono text-aura-muted w-7 text-right">
                {Math.round(vocalVolume * 100)}%
              </span>
            </div>
          )}

          {normalizedSingers.length >= 2 && (
            <button
              type="button"
              onClick={toggleMultiplayerLayout}
              className="flex items-center space-x-1.5 bg-black/60 hover:bg-white/10 px-3 py-1.5 rounded-full border border-white/15 backdrop-blur-md shadow-lg transition-all"
              title="Toggle Highway Layout (Hotkey: V)"
            >
              {multiplayerLayout === 'split' ? (
                <>
                  <Rows className="w-3.5 h-3.5 text-cyan-400" />
                  <span className="text-[11px] font-bold text-white tracking-wide">Split Lanes</span>
                </>
              ) : (
                <>
                  <Columns className="w-3.5 h-3.5 text-purple-400 rotate-90" />
                  <span className="text-[11px] font-bold text-white tracking-wide">Unified</span>
                </>
              )}
              <span className="px-1.5 py-0.2 rounded bg-white/15 text-[9px] font-mono text-slate-300">
                V
              </span>
            </button>
          )}

          {/* Pitch Accuracy / Difficulty Toggle Button */}
          <button
            type="button"
            onClick={cycleDifficulty}
            className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-full border backdrop-blur-md shadow-lg transition-all text-xs font-semibold ${
              activeDifficulty === 'easy'
                ? 'bg-emerald-500/20 hover:bg-emerald-500/30 text-emerald-300 border-emerald-500/40'
                : activeDifficulty === 'medium'
                ? 'bg-cyan-500/20 hover:bg-cyan-500/30 text-cyan-300 border-cyan-500/40'
                : activeDifficulty === 'hard'
                ? 'bg-amber-500/20 hover:bg-amber-500/30 text-amber-300 border-amber-500/40'
                : 'bg-purple-500/20 hover:bg-purple-500/30 text-purple-300 border-purple-500/40'
            }`}
            title={`Pitch Accuracy: ${PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.name} (${PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.toleranceText}) — Click to change difficulty`}
          >
            <Gauge className="w-3.5 h-3.5" />
            <span>{PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.name}</span>
            <span className="px-1.5 py-0.2 rounded bg-black/40 text-[9px] font-mono font-bold">
              {PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.badge}
            </span>
          </button>

          {/* Live Telemetry & Flight Recorder Toggle Button (D) */}
          <button
            type="button"
            onClick={() => setShowDebugHud((prev) => !prev)}
            className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-full border backdrop-blur-md shadow-lg transition-all text-xs font-semibold ${
              showDebugHud
                ? 'bg-cyan-600 text-white border-cyan-400 shadow-cyan-500/30'
                : 'bg-cyan-500/20 hover:bg-cyan-500/30 text-cyan-300 border-cyan-500/40'
            }`}
            title="Toggle Live Pitch Telemetry & Flight Recorder (Hotkey: D)"
          >
            <Activity className="w-3.5 h-3.5" />
            <span>Telemetry (D)</span>
            {glitchEvents.length > 0 && (
              <span className="ml-1 px-1.5 py-0.2 rounded-full bg-rose-500 text-white text-[10px] font-mono font-bold animate-pulse">
                {glitchEvents.length}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={handleStartDebugRecording}
            disabled={debugRecordingSecondsLeft !== null}
            className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-full border backdrop-blur-md shadow-lg transition-all text-xs font-semibold ${
              debugRecordingSecondsLeft !== null
                ? 'bg-rose-600 text-white border-rose-400 animate-pulse'
                : 'bg-rose-500/20 hover:bg-rose-500/30 text-rose-300 border-rose-500/40'
            }`}
            title="Record 5 seconds of vocal audio and pitch trace for debugging (Hotkey: F9)"
          >
            <span
              className={`w-2 h-2 rounded-full ${
                debugRecordingSecondsLeft !== null ? 'bg-white animate-ping' : 'bg-rose-400'
              }`}
            />
            <span>
              {debugRecordingSecondsLeft !== null
                ? `Recording (${debugRecordingSecondsLeft.toFixed(1)}s)...`
                : 'Rec Voice (F9)'}
            </span>
          </button>

          <div className="flex items-center space-x-2 border-l border-white/10 pl-4">
            <button
              onClick={onExit}
              className="p-2.5 rounded-xl bg-white/10 hover:bg-red-500/20 hover:text-red-400 text-white transition-all backdrop-blur-md"
              title="Exit Song"
            >
              <LogOut className="w-4 h-4" />
            </button>
          </div>
        </div>
      </div>

      {/* 5-Second Voice Debug Recording Overlay */}
      {debugRecordingSecondsLeft !== null && (
        <div className="absolute top-24 left-1/2 -translate-x-1/2 z-50 bg-rose-600/95 backdrop-blur-md text-white px-6 py-3.5 rounded-2xl shadow-2xl flex items-center gap-4 border border-rose-400/50 animate-bounce">
          <Mic className="w-5 h-5 text-white animate-pulse" />
          <span className="font-bold tracking-wide text-sm">
            RECORDING VOICE TEST ({debugRecordingSecondsLeft.toFixed(1)}s) — Sing a steady note now!
          </span>
        </div>
      )}
      {debugSavedMessage && (
        <div className="absolute top-24 left-1/2 -translate-x-1/2 z-50 bg-emerald-600/95 backdrop-blur-md text-white px-6 py-3.5 rounded-2xl shadow-2xl flex items-center gap-3 border border-emerald-400/50">
          <Check className="w-4 h-4 text-white" />
          <span className="font-bold text-sm tracking-wide">{debugSavedMessage}</span>
        </div>
      )}

      {/* Twitch Detection Toast */}
      {recentGlitchToast && !showDebugHud && (
        <div
          onClick={() => setShowDebugHud(true)}
          className="absolute top-24 right-6 z-50 bg-amber-600/95 hover:bg-amber-500 text-white px-5 py-3 rounded-2xl shadow-2xl flex items-center gap-3 border border-amber-400/60 cursor-pointer animate-bounce backdrop-blur-md transition-all"
          title="Click or press D to inspect real-time pitch telemetry"
        >
          <Bug className="w-5 h-5 text-amber-200" />
          <div>
            <div className="font-black text-[10px] uppercase tracking-wider text-amber-200">Twitch Captured</div>
            <div className="font-bold text-xs">{recentGlitchToast}</div>
          </div>
          <span className="text-[10px] bg-black/40 px-2 py-1 rounded-lg ml-2 font-mono text-amber-100 font-bold">Press D</span>
        </div>
      )}

      {/* Real-Time Live Pitch Telemetry & Flight Recorder HUD */}
      {showDebugHud && (
        <div className="absolute top-20 right-6 z-50 w-96 max-h-[85vh] flex flex-col bg-slate-950/92 backdrop-blur-2xl border border-cyan-500/30 rounded-3xl shadow-2xl overflow-hidden animate-in fade-in zoom-in-95 duration-150">
          {/* Header */}
          <div className="px-5 py-3.5 bg-gradient-to-r from-cyan-950/80 to-slate-900 border-b border-white/10 flex items-center justify-between">
            <div className="flex items-center space-x-2">
              <Activity className="w-4 h-4 text-cyan-400" />
              <span className="font-black text-sm text-white tracking-wide">Live Pitch Telemetry</span>
            </div>
            <div className="flex items-center space-x-1.5">
              <button
                onClick={() => setGlitchEvents([])}
                className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition-all text-xs"
                title="Clear Glitch History"
              >
                <RefreshCw className="w-3.5 h-3.5" />
              </button>
              <button
                onClick={() => setShowDebugHud(false)}
                className="p-1.5 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition-all"
                title="Close (Hotkey: D)"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
          </div>

          <div className="p-4 space-y-3.5 overflow-y-auto custom-scrollbar flex-1 text-xs">
            {/* Live Metrics Grid */}
            <div className="grid grid-cols-2 gap-2">
              {/* Singer Voice Pitch */}
              <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10">
                <div className="text-[10px] text-slate-400 font-semibold uppercase">Voice Pitch</div>
                <div className="text-base font-black text-white font-mono mt-0.5">
                  {liveTelemetry?.noteName || '-'} <span className="text-xs text-cyan-400 font-normal">({liveTelemetry?.hz || 0} Hz)</span>
                </div>
                <div className="text-[10px] text-slate-400 font-mono mt-0.5">
                  Raw MIDI: {liveTelemetry?.rawMidi || '-'}
                </div>
              </div>

              {/* Highway Target & Offset */}
              <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10">
                <div className="text-[10px] text-slate-400 font-semibold uppercase">Highway Needle</div>
                <div className="text-base font-black text-white font-mono mt-0.5">
                  {liveTelemetry?.displayPitch || '-'}
                  {liveTelemetry?.activeNotePitch !== null && liveTelemetry?.activeNotePitch !== undefined && (
                    <span className="text-xs text-amber-400 font-normal ml-1">/ {liveTelemetry.activeNotePitch}</span>
                  )}
                </div>
                <div className="text-[10px] text-slate-400 font-mono mt-0.5">
                  Octave Shift: {liveTelemetry?.octaveOffset ? `${liveTelemetry.octaveOffset > 0 ? '+' : ''}${liveTelemetry.octaveOffset} st` : '0 st'}
                </div>
              </div>

              {/* Voicing & Hit Status */}
              <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10">
                <div className="text-[10px] text-slate-400 font-semibold uppercase">Voicing State</div>
                <div className="flex items-center space-x-2 mt-1">
                  <span
                    className={`px-2 py-0.5 rounded-full text-[10px] font-bold ${
                      liveTelemetry?.isVoicing
                        ? 'bg-emerald-500/20 text-emerald-300 border border-emerald-500/40'
                        : 'bg-slate-800 text-slate-400 border border-white/10'
                    }`}
                  >
                    {liveTelemetry?.isVoicing ? 'Voicing Active' : 'Silent / Paused'}
                  </span>
                  {liveTelemetry?.isHit && (
                    <span className="px-2 py-0.5 rounded-full text-[10px] font-bold bg-cyan-500/20 text-cyan-300 border border-cyan-500/40">
                      Hit!
                    </span>
                  )}
                </div>
              </div>

              {/* Clarity & RMS meters */}
              <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10 space-y-1">
                <div className="flex justify-between text-[10px]">
                  <span className="text-slate-400">Clarity</span>
                  <span className="font-mono text-white font-bold">{Math.round((liveTelemetry?.clarity || 0) * 100)}%</span>
                </div>
                <div className="h-1.5 rounded-full bg-white/10 overflow-hidden">
                  <div
                    className="h-full bg-gradient-to-r from-amber-400 to-emerald-400 transition-all duration-75"
                    style={{ width: `${Math.round((liveTelemetry?.clarity || 0) * 100)}%` }}
                  />
                </div>
                <div className="flex justify-between text-[10px] pt-0.5">
                  <span className="text-slate-400">RMS Energy</span>
                  <span className="font-mono text-white font-bold">{liveTelemetry?.rms || 0}</span>
                </div>
              </div>
            </div>

            {/* Mic Delay & Input Latency Calibration */}
            <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10 space-y-1.5">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[10px] text-slate-400 font-semibold uppercase">Mic Delay Calibration</div>
                  <div className="text-xs text-white font-mono mt-0.5">
                    Hardware Delay: <span className="text-cyan-400 font-bold">{micLatencyMs}ms</span>
                  </div>
                </div>
                <div className="flex items-center space-x-1">
                  <button
                    onClick={() => handleUpdateLatency(micLatencyMs - 10)}
                    className="px-2 py-0.5 rounded-md bg-white/10 hover:bg-white/20 text-white font-mono text-[11px] font-bold transition-all"
                    title="Decrease by 10ms"
                  >
                    -10
                  </button>
                  <button
                    onClick={() => handleUpdateLatency(micLatencyMs - 5)}
                    className="px-2 py-0.5 rounded-md bg-white/10 hover:bg-white/20 text-white font-mono text-[11px] font-bold transition-all"
                    title="Decrease by 5ms"
                  >
                    -5
                  </button>
                  <button
                    onClick={() => handleUpdateLatency(micLatencyMs + 5)}
                    className="px-2 py-0.5 rounded-md bg-white/10 hover:bg-white/20 text-white font-mono text-[11px] font-bold transition-all"
                    title="Increase by 5ms"
                  >
                    +5
                  </button>
                  <button
                    onClick={() => handleUpdateLatency(micLatencyMs + 10)}
                    className="px-2 py-0.5 rounded-md bg-white/10 hover:bg-white/20 text-white font-mono text-[11px] font-bold transition-all"
                    title="Increase by 10ms"
                  >
                    +10
                  </button>
                </div>
              </div>
              <p className="text-[10px] text-slate-400 leading-tight">
                Align the cyan voice curve with the amber note line on the oscilloscope below.
              </p>
            </div>

            {/* Pitch Accuracy / Difficulty Mode */}
            <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10 space-y-1.5">
              <div className="flex items-center justify-between">
                <div>
                  <div className="text-[10px] text-slate-400 font-semibold uppercase">Pitch Accuracy Mode</div>
                  <div className="text-xs text-white font-mono mt-0.5">
                    Target Margin: <span className="text-cyan-400 font-bold">{PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.toleranceText}</span>
                  </div>
                </div>
                <div className="flex items-center space-x-1">
                  {(['easy', 'medium', 'hard', 'strict'] as PitchDifficulty[]).map((diff) => (
                    <button
                      key={diff}
                      type="button"
                      onClick={() => handleSetDifficulty(diff)}
                      className={`px-2 py-0.5 rounded-md font-mono text-[10px] font-bold transition-all ${
                        activeDifficulty === diff
                          ? 'bg-cyan-500 text-white shadow'
                          : 'bg-white/10 hover:bg-white/20 text-slate-300'
                      }`}
                    >
                      {PITCH_DIFFICULTY_CONFIGS[diff].name}
                    </button>
                  ))}
                </div>
              </div>
              <p className="text-[10px] text-slate-400 leading-tight">
                {PITCH_DIFFICULTY_CONFIGS[activeDifficulty]?.description}
              </p>
            </div>

            {/* Live Real-Time Oscilloscope */}
            <div className="p-2.5 rounded-xl bg-black/50 border border-white/10">
              <div className="flex items-center justify-between text-[10px] text-slate-400 mb-1.5">
                <span className="font-semibold uppercase tracking-wider">Live Oscilloscope (3s Waveform)</span>
                <div className="flex items-center space-x-2">
                  <span className="flex items-center space-x-1">
                    <span className="w-2 h-0.5 bg-amber-400 inline-block" />
                    <span>Target</span>
                  </span>
                  <span className="flex items-center space-x-1">
                    <span className="w-2 h-0.5 bg-cyan-400 inline-block" />
                    <span>Needle</span>
                  </span>
                </div>
              </div>
              <canvas
                ref={telemetryCanvasRef}
                width={340}
                height={80}
                className="w-full h-20 rounded-lg block border border-white/5"
              />
            </div>

            {/* Flight Recorder (Caught Glitches) */}
            <div className="p-2.5 rounded-xl bg-white/[0.04] border border-white/10">
              <div className="flex items-center justify-between mb-2">
                <div className="flex items-center space-x-1.5 font-bold text-white text-xs">
                  <Bug className="w-3.5 h-3.5 text-amber-400" />
                  <span>Captured Twitches ({glitchEvents.length})</span>
                </div>
                {glitchEvents.length > 0 && (
                  <button
                    onClick={() => {
                      const text = JSON.stringify(glitchEvents, null, 2);
                      navigator.clipboard.writeText(text);
                      setCopiedGlitchReport(true);
                      setTimeout(() => setCopiedGlitchReport(false), 2000);
                    }}
                    className="flex items-center space-x-1 px-2 py-0.5 rounded-md bg-white/10 hover:bg-white/20 text-slate-300 text-[10px] font-semibold transition-all"
                  >
                    {copiedGlitchReport ? (
                      <>
                        <Check className="w-3 h-3 text-emerald-400" />
                        <span className="text-emerald-400">Copied!</span>
                      </>
                    ) : (
                      <>
                        <Copy className="w-3 h-3" />
                        <span>Copy Report</span>
                      </>
                    )}
                  </button>
                )}
              </div>

              {glitchEvents.length === 0 ? (
                <div className="py-4 text-center text-slate-500 text-[11px] flex items-center justify-center space-x-1.5">
                  <Check className="w-3.5 h-3.5 text-emerald-400" />
                  <span>Zero twitches detected so far! Pointer motion is rock solid.</span>
                </div>
              ) : (
                <div className="space-y-1.5 max-h-40 overflow-y-auto custom-scrollbar pr-1">
                  {glitchEvents.map((g) => (
                    <div
                      key={g.id}
                      className="p-2 rounded-lg bg-red-950/30 border border-red-500/20 text-[11px] font-mono flex flex-col gap-0.5"
                    >
                      <div className="flex justify-between items-center text-rose-300 font-bold">
                        <span>{g.timeStr}</span>
                        <span className="text-amber-400">Δ {g.delta} st</span>
                      </div>
                      <div className="text-slate-300 text-[10px]">
                        {g.cause}
                      </div>
                      <div className="text-slate-400 text-[9px] flex justify-between">
                        <span>Raw: {g.prevRawMidi} → {g.rawMidi}</span>
                        <span>Disp: {g.displayPitch}</span>
                        <span>Clarity: {Math.round(g.clarity * 100)}%</span>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Main Highway Canvas */}
      <div className="flex-1 w-full min-h-0 relative z-10">
        <canvas
          ref={canvasRef}
          className="w-full h-full block"
        />

        {/* In Split Mode: Anchor Player 1 info next to Player 1 track, and Player 2 info next to Player 2 track! */}
        {multiplayerLayout === 'split' && normalizedSingers.length >= 2 && (
          <div className="absolute inset-0 pointer-events-none z-20">
            {/* Player 1 Track Card (Top Lane) */}
            <div className="absolute top-0 left-6 h-1/2 flex items-center">
              <div
                style={{
                  borderColor: `${p1Color}40`,
                  background: 'linear-gradient(135deg, rgba(10, 14, 26, 0.88) 0%, rgba(10, 14, 26, 0.65) 100%)',
                }}
                className="px-4 py-2.5 rounded-2xl border backdrop-blur-md shadow-2xl flex items-center space-x-3.5"
              >
                <div
                  style={{ backgroundColor: `${p1Color}33`, borderColor: `${p1Color}80`, color: p1Color }}
                  className="w-10 h-10 rounded-xl border flex items-center justify-center font-black text-sm shadow-md"
                >
                  P1
                </div>
                <div>
                  <div className="flex items-center space-x-2">
                    <span style={{ color: p1Color }} className="text-sm font-black tracking-wide">{p1Name}</span>
                    {comboP1 > 2 && (
                      <span
                        style={{ backgroundColor: `${p1Color}35`, borderColor: `${p1Color}60`, color: '#FFFFFF' }}
                        className="text-[10px] px-2 py-0.5 rounded-full font-mono font-bold border"
                      >
                        {comboP1}x
                      </span>
                    )}
                  </div>
                  <div className="text-xl font-black font-mono text-white tracking-tight mt-0.5">
                    {scoreP1.toLocaleString()} <span className="text-xs text-slate-400 font-normal">pts</span>
                  </div>
                </div>
              </div>
            </div>

            {/* Player 2 Track Card (Bottom Lane) */}
            <div className="absolute top-1/2 left-6 h-1/2 flex items-center">
              <div
                style={{
                  borderColor: `${p2Color}40`,
                  background: 'linear-gradient(135deg, rgba(10, 14, 26, 0.88) 0%, rgba(10, 14, 26, 0.65) 100%)',
                }}
                className="px-4 py-2.5 rounded-2xl border backdrop-blur-md shadow-2xl flex items-center space-x-3.5"
              >
                <div
                  style={{ backgroundColor: `${p2Color}33`, borderColor: `${p2Color}80`, color: p2Color }}
                  className="w-10 h-10 rounded-xl border flex items-center justify-center font-black text-sm shadow-md"
                >
                  P2
                </div>
                <div>
                  <div className="flex items-center space-x-2">
                    <span style={{ color: p2Color }} className="text-sm font-black tracking-wide">{p2Name}</span>
                    {comboP2 > 2 && (
                      <span
                        style={{ backgroundColor: `${p2Color}35`, borderColor: `${p2Color}60`, color: '#FFFFFF' }}
                        className="text-[10px] px-2 py-0.5 rounded-full font-mono font-bold border"
                      >
                        {comboP2}x
                      </span>
                    )}
                  </div>
                  <div className="text-xl font-black font-mono text-white tracking-tight mt-0.5">
                    {scoreP2.toLocaleString()} <span className="text-xs text-slate-400 font-normal">pts</span>
                  </div>
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Interactive Playback & Progress Timeline Bar */}
      <div className="w-full flex-shrink-0 z-30 px-6 py-1.5">
        <PlaybackProgressBar
          currentMs={currentMs}
          totalDurationMs={masterDurationMs}
          song={song}
          isPlaying={isPlaying}
          onSeek={handleSeek}
          onTogglePlay={() => setIsPlaying((prev) => !prev)}
          getCurrentMs={() => currentMsRef.current}
        />
      </div>

      {/* Bottom Karaoke Lyrics Bar */}
      <div className="flex-shrink-0 min-h-[130px] bg-gradient-to-t from-black via-black/95 to-transparent px-8 py-3 flex flex-col justify-center items-center text-center z-20">
        {!song.is_duet ? (
          // Solo / Battle Mode
          soloStatus?.activeLine ? (
            <div className="flex flex-col items-center justify-center max-w-4xl w-full min-h-[96px]">
              <div className="text-3xl md:text-4xl font-extrabold tracking-normal text-white drop-shadow-md text-center leading-relaxed whitespace-pre-wrap select-none">
                {soloStatus.activeLine.notes.map((note) => {
                  const isPast = note.end_ms <= currentMs;
                  const isCurrent = currentMs >= note.start_ms && currentMs < note.end_ms;
                  return renderLyricNote(note, isCurrent, isPast, false, p1Color);
                })}
              </div>

              {/* Next sentence preview: constant height placeholder to eliminate layout jumps */}
              <div
                className={`mt-2 text-base md:text-lg font-medium whitespace-pre-wrap text-center tracking-wide min-h-[1.75rem] transition-opacity duration-200 ${
                  soloStatus.nextLine
                    ? 'text-slate-400/80 opacity-100'
                    : 'opacity-0 select-none pointer-events-none'
                }`}
              >
                {soloStatus.nextLine ? getLinePreviewText(soloStatus.nextLine) : '\u00A0'}
              </div>
            </div>
          ) : soloStatus?.isInstrumental ? (
            <div className="flex flex-col items-center justify-center min-h-[96px] space-y-1.5">
              <p className="text-aura-accentCyan font-semibold text-lg flex items-center space-x-2">
                <span className="animate-pulse">♪</span>
                <span>Instrumental Break</span>
                <span className="text-xs bg-cyan-500/20 text-cyan-300 px-2.5 py-0.5 rounded-full font-mono font-bold">
                  {soloStatus.secondsLeft}s
                </span>
                <span className="animate-pulse">♪</span>
              </p>
              {soloStatus.nextLine && (
                <p className="text-sm text-slate-400/80 font-medium whitespace-pre-wrap min-h-[1.25rem]">
                  {getLinePreviewText(soloStatus.nextLine)}
                </p>
              )}
            </div>
          ) : (
            <div className="flex items-center justify-center min-h-[96px]">
              <p className="text-slate-500 font-medium text-lg italic">♪ Outro ♪</p>
            </div>
          )
        ) : (
          // Duet Mode: Dual lines or simultaneous singing
          <div className="flex flex-col items-center max-w-5xl w-full space-y-2">
            {duetP1Status?.activeLine && (
              <div className="flex items-center space-x-3 w-full justify-center">
                <span
                  style={{ backgroundColor: `${p1Color}33`, borderColor: `${p1Color}66`, color: p1Color }}
                  className="text-[10px] font-black uppercase tracking-widest px-2.5 py-0.5 rounded-full border flex-shrink-0"
                >
                  {track1Label}
                </span>
                <div className="text-2xl md:text-3xl font-extrabold text-white text-center whitespace-pre-wrap select-none">
                  {duetP1Status.activeLine.notes.map((note) => {
                    const isPast = note.end_ms <= currentMs;
                    const isCurrent = currentMs >= note.start_ms && currentMs < note.end_ms;
                    return renderLyricNote(note, isCurrent, isPast, false, p1Color);
                  })}
                </div>
              </div>
            )}
            {duetP2Status?.activeLine && (
              <div className="flex items-center space-x-3 w-full justify-center">
                <span
                  style={{ backgroundColor: `${p2Color}33`, borderColor: `${p2Color}66`, color: p2Color }}
                  className="text-[10px] font-black uppercase tracking-widest px-2.5 py-0.5 rounded-full border flex-shrink-0"
                >
                  {track2Label}
                </span>
                <div className="text-2xl md:text-3xl font-extrabold text-white text-center whitespace-pre-wrap select-none">
                  {duetP2Status.activeLine.notes.map((note) => {
                    const isPast = note.end_ms <= currentMs;
                    const isCurrent = currentMs >= note.start_ms && currentMs < note.end_ms;
                    return renderLyricNote(note, isCurrent, isPast, true, p2Color);
                  })}
                </div>
              </div>
            )}
            {!duetP1Status?.activeLine && !duetP2Status?.activeLine && (
              <div className="flex flex-col items-center space-y-1">
                <p className="text-slate-500 font-medium text-lg italic">♪ Instrumental Break ♪</p>
                {(duetP1Status?.nextLine || duetP2Status?.nextLine) && (
                  <p className="text-sm text-slate-500 whitespace-pre-wrap">
                    {getLinePreviewText((duetP1Status?.nextLine || duetP2Status?.nextLine)!)}
                  </p>
                )}
              </div>
            )}
          </div>
        )}
      </div>

      {/* Subtle Non-Intrusive Pause Indicator (No modal popup/menu) */}
      {!isPlaying && (
        <div className="absolute top-20 left-1/2 -translate-x-1/2 z-30 px-5 py-2.5 rounded-full bg-black/65 border border-white/20 backdrop-blur-md text-white text-xs font-black tracking-widest uppercase flex items-center space-x-2.5 shadow-2xl animate-in fade-in zoom-in-95 pointer-events-none">
          <Pause className="w-4 h-4 text-cyan-400 fill-current" />
          <span>PAUSED • Press Space to Resume</span>
        </div>
      )}
    </div>
  );
});
