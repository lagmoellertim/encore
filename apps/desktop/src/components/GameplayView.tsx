import React, { useEffect, useRef, useState, useMemo, useCallback } from 'react';
import { Play, Pause, LogOut, Flame, Swords, Crown, RotateCcw, Mic } from 'lucide-react';
import { Song, SongSummary, PitchResult, ScoreStats, PlayerConfig, MatchResults, ActiveSinger, PlayerMatchResult } from '../types';
import {
  getMediaUrl,
  startMediaPlayback,
  pauseMediaPlayback,
  resumeMediaPlayback,
  seekMediaPlayback,
  stopMediaPlayback,
  setMediaVocalVolume,
  listenPlaybackTick,
} from '../services/api';
import { ControllerHints, ControllerHintItem } from './ControllerHints';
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
  octaveTolerance?: boolean;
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
  song,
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
  octaveTolerance = true,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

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
  const [currentMs, setCurrentMs] = useState(0);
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

  const particlesRef = useRef<Particle[]>([]);
  const pitchHistoryRef = useRef<Map<string, PitchHistoryPoint[]>>(new Map());
  const currentHittingSingersRef = useRef<Map<string, HittingSingerInfo[]>>(new Map());

  // Canvas size auto-fit
  useEffect(() => {
    const updateSize = () => {
      const canvas = canvasRef.current;
      if (!canvas || !canvas.parentElement) return;
      const rect = canvas.parentElement.getBoundingClientRect();
      if (rect.width > 0 && rect.height > 0) {
        canvas.width = rect.width;
        canvas.height = rect.height;
      }
    };

    updateSize();
    window.addEventListener('resize', updateSize);
    return () => window.removeEventListener('resize', updateSize);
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
      resumeMediaPlayback().catch(() => {});
    } else {
      pauseMediaPlayback().catch(() => {});
    }
  }, [isPlaying]);

  const handleVocalVolumeChange = (vol: number) => {
    setVocalVolume(vol);
    setMediaVocalVolume(vol).catch(() => {});
  };

  // Interactive Seeking / Skipping
  const currentMsRef = useRef(0);
  currentMsRef.current = currentMs;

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
  }, []);

  // Live Sync Nudge Hotkeys: '[' (-100ms) and ']' (+100ms), and Arrow Keys for Seeking
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === '[' || e.key === '{') {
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
        handleSeek(currentMsRef.current - 5000);
      } else if (e.key === 'ArrowRight') {
        handleSeek(currentMsRef.current + 5000);
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, [handleSeek]);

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

  const pitchToY = (pitch: number, height: number, minP: number, maxP: number) => {
    const padding = 55;
    const availableHeight = height - padding * 2;
    const range = Math.max(maxP - minP, 1);
    const normalized = (pitch - minP) / range;
    return height - padding - normalized * availableHeight;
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
    });
  }, [normalizedSingers, onFinishMatch]);

  const finishMatchRef = useRef(finishMatch);
  finishMatchRef.current = finishMatch;

  // Main Game Animation Frame Loop
  useEffect(() => {
    let animationFrameId: number;
    let lastTimestamp = performance.now();
    let localMs = 0;

    const loop = (timestamp: number) => {
      const delta = timestamp - lastTimestamp;
      lastTimestamp = timestamp;

      if (!playbackLoaded) {
        renderCanvas(0);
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
        const cursorX = canvas ? canvas.width * 0.25 : 0;

        for (let i = 0; i < normalizedSingers.length; i++) {
          const singer = normalizedSingers[i];
          const st = stats[i];
          if (!st) continue;

          // Find active note for this singer at localMs
          let activeNote: (typeof song.lines)[0]['notes'][0] | null = null;
          for (const line of song.lines) {
            if (localMs >= line.start_ms && localMs <= line.end_ms) {
              if (song.is_duet && singer.trackNumber > 0 && line.player && line.player !== singer.trackNumber) {
                continue;
              }
              for (const note of line.notes) {
                if (localMs >= note.start_ms && localMs < note.end_ms) {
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

          let isHit = false;

          if (activeNote) {
            const isGolden = activeNote.note_type === 'Golden' || activeNote.note_type === 'RapGolden';
            const isFreestyle = activeNote.note_type === 'Freestyle';

            if (isGolden) st.gTot++;
            else if (!isFreestyle) st.tot++;

            let match = false;
            if (isFreestyle) {
              match = true;
            } else if (pitch && pitch.clarity > 0.45) {
              const diff = pitch.semitone - activeNote.pitch;
              if (octaveTolerance) {
                const mod = ((diff % 12) + 12) % 12;
                match = mod === 0 || mod === 1 || mod === 11;
              } else {
                match = Math.abs(diff) <= 1;
              }
            }

            if (match) {
              isHit = true;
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

              if (canvas) {
                const pitchY = pitchToY(activeNote.pitch, canvas.height, minPitch, maxPitch);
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
                ? pitchToY(
                    octaveTolerance
                      ? activeNote.pitch
                      : pitch
                      ? pitch.semitone
                      : activeNote.pitch,
                    canvas.height,
                    minPitch,
                    maxPitch
                  )
                : 0;
              const orbX =
                cursorX +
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
            } else {
              st.c = 0;
            }
          }

          // Record pitch history sample for trail visualization
          if (pitch && pitch.clarity > 0.35) {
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

    const width = canvas.width;
    const height = canvas.height;

    // Clear transparently so background is visible
    ctx.clearRect(0, 0, width, height);

    // Calculate lane sizes
    const laneCount = maxPitch - minPitch + 1;
    const laneHeight = (height - 110) / Math.max(laneCount, 1);
    const bubbleHeight = Math.max(14, Math.min(laneHeight * 0.85, 24));

    // Semitone Lanes
    for (let p = minPitch; p <= maxPitch; p++) {
      const y = pitchToY(p, height, minPitch, maxPitch);
      const isC = p % 12 === 0;

      ctx.beginPath();
      ctx.strokeStyle = isC ? 'rgba(139, 92, 246, 0.35)' : 'rgba(255, 255, 255, 0.05)';
      ctx.lineWidth = isC ? 1.5 : 1;
      ctx.moveTo(0, y);
      ctx.lineTo(width, y);
      ctx.stroke();

      if (isC) {
        ctx.fillStyle = 'rgba(139, 92, 246, 0.7)';
        ctx.font = '10px JetBrains Mono';
        ctx.fillText(`C${Math.floor(p / 12) - 1}`, 12, y - 3);
      }
    }

    // Playhead line
    const playheadX = width * 0.25;
    const pixelsPerMs = 0.28;

    ctx.strokeStyle = 'rgba(255, 255, 255, 0.4)';
    ctx.lineWidth = 2;
    ctx.setLineDash([4, 4]);
    ctx.beginPath();
    ctx.moveTo(playheadX, 20);
    ctx.lineTo(playheadX, height - 20);
    ctx.stroke();
    ctx.setLineDash([]);

    // Find active note for snap alignment
    let currentActiveNote = null;
    for (const line of song.lines) {
      if (ms >= line.start_ms && ms <= line.end_ms) {
        for (const note of line.notes) {
          if (ms >= note.start_ms && ms < note.end_ms) {
            currentActiveNote = note;
            break;
          }
        }
      }
    }

    // 1. Draw Target Tone Height Bubbles (Notes)
    for (const line of song.lines) {
      if (line.end_ms < ms - 2000 || line.start_ms > ms + 6000) continue;

      const isP1 = line.player === 1;

      for (const note of line.notes) {
        const noteX = playheadX + (note.start_ms - ms) * pixelsPerMs;
        const noteWidth = Math.max(note.duration_ms * pixelsPerMs, 16);
        const noteY = pitchToY(note.pitch, height, minPitch, maxPitch);

        if (noteX + noteWidth < 0 || noteX > width) continue;

        const isPast = note.end_ms <= ms;
        const isCurrent = ms >= note.start_ms && ms < note.end_ms;
        const isGolden = note.note_type === 'Golden' || note.note_type === 'RapGolden';
        const noteKey = `${note.start_ms}_${note.pitch}`;
        const activeHitters = isCurrent ? currentHittingSingersRef.current.get(noteKey) : undefined;
        const hasHitters = Boolean(activeHitters && activeHitters.length > 0);

        // Draw Tone Height Bubble Capsule
        ctx.save();
        ctx.beginPath();
        ctx.roundRect(noteX, noteY - bubbleHeight / 2, noteWidth, bubbleHeight, bubbleHeight / 2);

        if (isGolden) {
          const goldGrad = ctx.createLinearGradient(noteX, noteY, noteX + noteWidth, noteY);
          goldGrad.addColorStop(0, '#F59E0B');
          goldGrad.addColorStop(0.5, '#FEF08A');
          goldGrad.addColorStop(1, '#D97706');
          ctx.fillStyle = goldGrad;
          ctx.shadowColor = '#F59E0B';
          ctx.shadowBlur = isCurrent ? 20 : 10;
        } else if (song.is_duet) {
          const col = isP1 ? p1Color : p2Color;
          ctx.fillStyle = isCurrent ? col : isPast ? `${col}66` : `${col}CC`;
          ctx.shadowColor = col;
          ctx.shadowBlur = isCurrent ? 18 : 8;
        } else {
          ctx.fillStyle = isCurrent ? p1Color : isPast ? `${p1Color}66` : `${p1Color}CC`;
          ctx.shadowColor = p1Color;
          ctx.shadowBlur = isCurrent ? 18 : 8;
        }
        ctx.fill();

        // Multi-Singer Hit Progress Fills: When players lock onto the note, fill sung segment with singer colors
        if (isCurrent && hasHitters && activeHitters) {
          const sungWidth = Math.max(0, Math.min(noteWidth, playheadX - noteX));
          if (sungWidth > 0) {
            ctx.save();
            ctx.beginPath();
            ctx.roundRect(noteX, noteY - bubbleHeight / 2, noteWidth, bubbleHeight, bubbleHeight / 2);
            ctx.clip();

            const stripeHeight = bubbleHeight / activeHitters.length;
            activeHitters.forEach((hitter, hIdx) => {
              const stripeY = noteY - bubbleHeight / 2 + hIdx * stripeHeight;
              ctx.fillStyle = hitter.color;
              ctx.shadowColor = hitter.color;
              ctx.shadowBlur = 12;
              ctx.fillRect(noteX, stripeY, sungWidth, stripeHeight);

              // Shimmer overlay on active edge
              const edgeX = noteX + sungWidth;
              const shimmer = ctx.createLinearGradient(edgeX - 12, stripeY, edgeX, stripeY);
              shimmer.addColorStop(0, 'rgba(255,255,255,0)');
              shimmer.addColorStop(1, 'rgba(255,255,255,0.8)');
              ctx.fillStyle = shimmer;
              ctx.fillRect(edgeX - 12, stripeY, 12, stripeHeight);
            });
            ctx.restore();
          }
        }

        // Crisp bubble stroke with glow pulse when hit
        ctx.strokeStyle = hasHitters ? '#FFFFFF' : isCurrent ? '#FFFFFF' : 'rgba(255, 255, 255, 0.4)';
        ctx.lineWidth = hasHitters ? 3 : isCurrent ? 2 : 1;
        if (hasHitters) {
          ctx.shadowColor = '#FFFFFF';
          ctx.shadowBlur = 12;
        }
        ctx.stroke();
        ctx.restore();

        // Syllable text over bubble
        ctx.save();
        ctx.fillStyle = isCurrent ? '#FFFFFF' : 'rgba(255, 255, 255, 0.9)';
        ctx.font = 'bold 12px Plus Jakarta Sans, sans-serif';
        const label = song.is_duet ? `[${isP1 ? track1Label : track2Label}] ${note.lyric.trim()}` : note.lyric.trim();
        ctx.fillText(label, noteX + 6, noteY - bubbleHeight / 2 - 5);

        // If multiple singers are hitting, show active hit badge above note
        if (hasHitters && activeHitters && activeHitters.length > 0) {
          const hitBadge = `★ ${activeHitters.map((h) => `P${h.singerIndex + 1}`).join('+')}`;
          ctx.font = 'bold 10px monospace';
          ctx.fillStyle = '#FDE047';
          ctx.shadowColor = '#F59E0B';
          ctx.shadowBlur = 8;
          ctx.fillText(hitBadge, noteX + noteWidth - 36, noteY - bubbleHeight / 2 - 5);
        }
        ctx.restore();
      }
    }

    // 2. Draw Sung Pitch History Ribbon (Trails behind playhead needle for past 4.5 seconds)
    pitchHistoryRef.current.forEach((pts, singerKey) => {
      if (!pts || pts.length < 2) return;
      const singer = normalizedSingers.find((s) => (s.mic.id || '') === singerKey) || normalizedSingers[0];
      const sColor = singer.mic.color || '#06B6D4';

      // Group into contiguous segments (pause threshold <= 180ms)
      const segments: PitchHistoryPoint[][] = [];
      let curSeg: PitchHistoryPoint[] = [];
      for (let i = 0; i < pts.length; i++) {
        const pt = pts[i];
        if (curSeg.length > 0) {
          const prev = curSeg[curSeg.length - 1];
          if (pt.ms - prev.ms > 180) {
            segments.push(curSeg);
            curSeg = [];
          }
        }
        curSeg.push(pt);
      }
      if (curSeg.length > 0) segments.push(curSeg);

      // Render smooth trailing ribbon for each segment
      segments.forEach((seg) => {
        if (seg.length < 2) return;

        ctx.save();
        ctx.beginPath();
        for (let k = 0; k < seg.length; k++) {
          const pt = seg[k];
          const px = playheadX + (pt.ms - ms) * pixelsPerMs;
          const py = pitchToY(pt.pitch, height, minPitch, maxPitch);
          if (k === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        }

        ctx.strokeStyle = `${sColor}CC`;
        ctx.lineWidth = 3.5;
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        ctx.shadowColor = sColor;
        ctx.shadowBlur = 8;
        ctx.stroke();
        ctx.restore();

        // Glistening hit beads on note centers for hit pitch points
        seg.forEach((pt) => {
          if (pt.isHit) {
            const px = playheadX + (pt.ms - ms) * pixelsPerMs;
            const py = pitchToY(pt.pitch, height, minPitch, maxPitch);
            ctx.save();
            ctx.beginPath();
            ctx.arc(px, py, 2.5, 0, Math.PI * 2);
            ctx.fillStyle = '#FFFFFF';
            ctx.shadowColor = sColor;
            ctx.shadowBlur = 6;
            ctx.fill();
            ctx.restore();
          }
        });
      });
    });

    // 3. Draw Connecting Hit Lasers from Singer Tone Height Orbs to Target Notes
    currentHittingSingersRef.current.forEach((hitters) => {
      hitters.forEach((hitter) => {
        if (!currentActiveNote) return;
        const targetY = pitchToY(currentActiveNote.pitch, height, minPitch, maxPitch);
        ctx.save();
        ctx.beginPath();
        ctx.moveTo(hitter.orbX, hitter.orbY);
        ctx.lineTo(playheadX, targetY);
        ctx.strokeStyle = hitter.color;
        ctx.lineWidth = 2.5;
        ctx.shadowColor = hitter.color;
        ctx.shadowBlur = 10;
        ctx.stroke();
        ctx.restore();
      });
    });

    // 4. Draw Tone Height Bubbles for all active singers (Arbitrary Singers Support)
    normalizedSingers.forEach((singer, sIdx) => {
      const pitch =
        (micPitchRefs?.current && micPitchRefs.current[singer.mic.id]) ||
        (sIdx === 0 ? activePitchP1Ref.current : sIdx === 1 ? activePitchP2Ref.current : null);
      if (!pitch || pitch.clarity <= 0.4) return;

      let displayPitch = pitch.semitone;
      if (octaveTolerance) {
        if (currentActiveNote) {
          const diff = displayPitch - currentActiveNote.pitch;
          const octaves = Math.round(diff / 12);
          displayPitch = displayPitch - octaves * 12;
        } else {
          while (displayPitch < minPitch) displayPitch += 12;
          while (displayPitch > maxPitch) displayPitch -= 12;
        }
      }

      const orbY = pitchToY(displayPitch, height, minPitch, maxPitch);
      const color = singer.mic.color || '#06B6D4';
      const orbX = playheadX + (normalizedSingers.length > 1 ? (sIdx - (normalizedSingers.length - 1) / 2) * 12 : 0);

      ctx.save();
      // Outer glowing halo
      ctx.beginPath();
      ctx.arc(orbX, orbY, 14, 0, Math.PI * 2);
      ctx.fillStyle = `${color}40`;
      ctx.fill();

      // Main tone bubble
      ctx.beginPath();
      ctx.arc(orbX, orbY, 8, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.shadowColor = color;
      ctx.shadowBlur = 24;
      ctx.fill();

      // Core highlight
      ctx.beginPath();
      ctx.arc(orbX - 2, orbY - 2, 3, 0, Math.PI * 2);
      ctx.fillStyle = '#FFFFFF';
      ctx.fill();

      // Player nametag pill beside tone height orb e.g. [P1 Tim ✓]
      const isCurrentlyHitting = currentActiveNote && Math.abs(displayPitch - currentActiveNote.pitch) <= (octaveTolerance ? 1 : 1);
      ctx.font = 'bold 9px monospace';
      const nameText = `P${sIdx + 1} ${singer.player.name}${isCurrentlyHitting ? ' ✓' : ''}`;
      const textWidth = ctx.measureText(nameText).width;
      const pillW = textWidth + 12;
      const pillH = 16;
      const pillX = orbX + 14;
      const pillY = orbY - pillH / 2;

      ctx.beginPath();
      ctx.roundRect(pillX, pillY, pillW, pillH, 8);
      ctx.fillStyle = isCurrentlyHitting ? color : 'rgba(0, 0, 0, 0.75)';
      ctx.fill();
      ctx.strokeStyle = color;
      ctx.lineWidth = 1;
      ctx.stroke();

      ctx.fillStyle = '#FFFFFF';
      ctx.textAlign = 'left';
      ctx.textBaseline = 'middle';
      ctx.fillText(nameText, pillX + 6, orbY);

      ctx.restore();
    });

    // 4. Draw Particles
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
              ? { color: '#FACC15', textDecorationColor: '#FACC15', filter: 'drop-shadow(0 0 16px rgba(250,204,21,0.95))' }
              : { color, textDecorationColor: color, filter: `drop-shadow(0 0 16px ${color})` }
            : {}
        }
        className={`inline whitespace-pre-wrap transition-all duration-75 ${
          isCurrent
            ? 'font-black underline decoration-4 underline-offset-8'
            : isPast
            ? 'text-white font-bold opacity-90'
            : 'text-white/40 font-medium'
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

  const [pauseMenuIdx, setPauseMenuIdx] = useState(0);

  const handleRestart = () => {
    hasFinishedRef.current = false;
    pitchHistoryRef.current.clear();
    currentHittingSingersRef.current.clear();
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
  };

  useGameInput({
    onStart: () => {
      setIsPlaying((prev) => !prev);
    },
    onCancel: () => {
      if (isPlaying) {
        setIsPlaying(false);
        setPauseMenuIdx(0);
      } else {
        onExit();
      }
    },
    onNavigate: (dir) => {
      if (!isPlaying) {
        if (dir === 'up') setPauseMenuIdx((prev) => Math.max(prev - 1, 0));
        if (dir === 'down') setPauseMenuIdx((prev) => Math.min(prev + 1, 2));
      }
    },
    onConfirm: () => {
      if (!isPlaying) {
        if (pauseMenuIdx === 0) setIsPlaying(true);
        else if (pauseMenuIdx === 1) handleRestart();
        else if (pauseMenuIdx === 2) onExit();
      }
    },
    onActionX: () => {
      handleRestart();
    },
  });

  const gameplayHints: ControllerHintItem[] = !isPlaying
    ? [
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
        { gamepadBtn: 'Start', keyboardKey: 'Space', label: 'Resume' },
        { gamepadBtn: 'X', keyboardKey: 'R', label: 'Restart' },
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Exit to Songs' },
        { gamepadBtn: 'D-Pad', keyboardKey: '↑/↓', label: 'Navigate' },
      ]
    : [
        { gamepadBtn: 'Start', keyboardKey: 'Space', label: 'Pause' },
        { gamepadBtn: 'X', keyboardKey: 'R', label: 'Restart' },
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Pause / Exit' },
      ];

  return (
    <div className="relative w-full h-full flex flex-col bg-[#07090F] select-none overflow-hidden">
      {/* Live Sync Nudge Toast Overlay */}
      {syncToast && (
        <div className="fixed top-20 left-1/2 -translate-x-1/2 z-50 bg-black/85 border border-aura-accent/60 px-5 py-2.5 rounded-full text-aura-accent font-mono font-bold text-sm shadow-2xl backdrop-blur-md animate-in fade-in zoom-in-95 pointer-events-none">
          ⚡ {syncToast}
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
            className="w-full h-full object-cover opacity-50 blur-[1px]"
          />
        ) : bgCoverSrc ? (
          <img
            src={bgCoverSrc}
            alt="background"
            className="w-full h-full object-cover opacity-20 blur-md scale-105"
          />
        ) : null}

        {/* Ambient Dark Gradient Overlay */}
        <div className="absolute inset-0 bg-gradient-to-t from-black via-black/50 to-black/80" />
      </div>

      {/* Top HUD Overlay (Supports Arbitrary Many Singers) */}
      <div className="absolute top-0 left-0 right-0 z-20 px-8 py-3.5 flex items-center justify-between bg-gradient-to-b from-black/90 via-black/60 to-transparent">
        {normalizedSingers.length <= 2 ? (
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

            {/* Center: Song info or Battle Leader */}
            <div className="flex flex-col items-center">
              {isMulti ? (
                <div className="flex items-center space-x-2 px-4 py-1.5 rounded-full bg-aura-card border border-aura-border shadow-lg">
                  <Swords className="w-4 h-4 text-aura-gold" />
                  <span className="text-xs font-black font-mono">
                    {scoreDiff > 50
                      ? `${p1Name} +${scoreDiff} Leading`
                      : scoreDiff < -50
                      ? `${p2Name} +${Math.abs(scoreDiff)} Leading`
                      : 'Tied Match!'}
                  </span>
                </div>
              ) : (
                <div className="text-center">
                  <h2 className="text-sm font-black text-white truncate max-w-xs">{song.header.title}</h2>
                  <p className="text-[11px] font-semibold text-aura-accent truncate">{song.header.artist}</p>
                </div>
              )}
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
          {hasVocalsTrack && (
            <div className="flex items-center space-x-2 bg-black/60 px-3.5 py-1.5 rounded-full border border-white/15 backdrop-blur-md shadow-lg mr-2">
              <Mic className="w-3.5 h-3.5 text-aura-accent" />
              <span className="text-[11px] font-bold text-white/80">Vocals</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={vocalVolume}
                onChange={(e) => handleVocalVolumeChange(parseFloat(e.target.value))}
                className="w-16 sm:w-24 accent-aura-accent cursor-pointer h-1.5 rounded-lg bg-white/20"
                title={`Guide Vocal Volume: ${Math.round(vocalVolume * 100)}%`}
              />
              <span className="text-[10px] font-mono text-aura-muted w-7 text-right">
                {Math.round(vocalVolume * 100)}%
              </span>
            </div>
          )}

          <div className="flex items-center space-x-2 border-l border-white/10 pl-5">
            <button
              onClick={() => setIsPlaying(!isPlaying)}
              className="p-2.5 rounded-xl bg-white/10 hover:bg-white/20 text-white transition-all backdrop-blur-md"
            >
              {isPlaying ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4 fill-current" />}
            </button>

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

      {/* Main Highway Canvas */}
      <div className="flex-1 w-full min-h-0 relative z-10">
        <canvas
          ref={canvasRef}
          className="w-full h-full block"
        />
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

      {/* Full-Screen Controller & Keyboard Pause Menu Overlay */}
      {!isPlaying && (
        <div className="absolute inset-0 z-50 bg-black/85 backdrop-blur-md flex flex-col items-center justify-center p-6 animate-in fade-in duration-200">
          <div className="bg-aura-card/95 border border-aura-border rounded-3xl p-8 max-w-md w-full text-center shadow-2xl relative overflow-hidden flex flex-col items-center">
            <div className="w-12 h-12 rounded-2xl bg-white/10 flex items-center justify-center text-aura-accentCyan mb-3 shadow-lg">
              <Pause className="w-6 h-6 fill-current" />
            </div>
            <h2 className="text-2xl font-black text-white tracking-wider mb-1">STAGE PAUSED</h2>
            <p className="text-xs font-semibold text-aura-accent mb-6 truncate max-w-xs">
              {song.header.title} — {song.header.artist}
            </p>

            {hasVocalsTrack && (
              <div className="w-full bg-white/5 border border-white/10 rounded-2xl p-4 mb-3 text-left">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-bold text-white flex items-center gap-1.5">
                    <Mic className="w-4 h-4 text-aura-accent" />
                    <span>Vocal Guide / Backing Balance</span>
                  </span>
                  <span className="text-xs font-bold text-aura-accent font-mono">
                    {vocalVolume === 0 ? 'Pure Instrumental' : vocalVolume === 1 ? 'Full Vocals' : `${Math.round(vocalVolume * 100)}%`}
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={1}
                  step={0.05}
                  value={vocalVolume}
                  onChange={(e) => handleVocalVolumeChange(parseFloat(e.target.value))}
                  className="w-full accent-aura-accent cursor-pointer h-2 rounded-lg bg-white/20"
                />
                <div className="flex justify-between text-[10px] text-white/40 mt-1">
                  <span>0% (Karaoke Backing)</span>
                  <span>50% (Guide Assist)</span>
                  <span>100% (Original)</span>
                </div>
              </div>
            )}

            {/* Sync Calibration Nudge in Pause Menu */}
            <div className="w-full bg-white/5 border border-white/10 rounded-2xl p-3.5 mb-5 text-left">
              <div className="flex items-center justify-between mb-1.5">
                <span className="text-xs font-bold text-white">Audio Sync Calibration</span>
                <span className="text-xs font-bold font-mono text-aura-accent">
                  {liveOffsetMs >= 0 ? `+${liveOffsetMs}ms` : `${liveOffsetMs}ms`}
                </span>
              </div>
              <div className="flex items-center space-x-1.5">
                <button
                  type="button"
                  onClick={() => setLiveOffsetMs((prev) => prev - 500)}
                  className="flex-1 py-1.5 bg-white/5 hover:bg-white/15 rounded-lg text-xs font-mono text-white transition-colors"
                >
                  -0.5s
                </button>
                <button
                  type="button"
                  onClick={() => setLiveOffsetMs((prev) => prev - 100)}
                  className="flex-1 py-1.5 bg-white/5 hover:bg-white/15 rounded-lg text-xs font-mono text-white transition-colors"
                >
                  -0.1s
                </button>
                <button
                  type="button"
                  onClick={() => setLiveOffsetMs((prev) => prev + 100)}
                  className="flex-1 py-1.5 bg-white/5 hover:bg-white/15 rounded-lg text-xs font-mono text-white transition-colors"
                >
                  +0.1s
                </button>
                <button
                  type="button"
                  onClick={() => setLiveOffsetMs((prev) => prev + 500)}
                  className="flex-1 py-1.5 bg-white/5 hover:bg-white/15 rounded-lg text-xs font-mono text-white transition-colors"
                >
                  +0.5s
                </button>
                {liveOffsetMs !== 0 && (
                  <button
                    type="button"
                    onClick={() => setLiveOffsetMs(0)}
                    className="px-2 py-1.5 text-xs text-white/50 hover:text-white underline font-medium"
                  >
                    Reset
                  </button>
                )}
              </div>
              <p className="text-[10px] text-white/40 mt-1.5">
                💡 Shortcut: Press <kbd className="px-1 py-0.5 bg-white/10 rounded font-mono text-[9px] text-white">[</kbd> and <kbd className="px-1 py-0.5 bg-white/10 rounded font-mono text-[9px] text-white">]</kbd> keys during gameplay to nudge sync live.
              </p>
            </div>

            {/* Timeline & Progress Bar in Pause Menu */}
            <div className="w-full bg-white/5 border border-white/10 rounded-2xl p-3.5 mb-5 text-left">
              <span className="text-xs font-bold text-white mb-1.5 block">Skip & Timeline Navigation</span>
              <PlaybackProgressBar
                currentMs={currentMs}
                totalDurationMs={masterDurationMs}
                song={song}
                isPlaying={isPlaying}
                onSeek={handleSeek}
                onTogglePlay={() => setIsPlaying(true)}
                getCurrentMs={() => currentMsRef.current}
                className="px-0 py-0"
              />
            </div>

            <div className="flex flex-col space-y-3 w-full mb-6">
              <button
                onClick={() => setIsPlaying(true)}
                className={`w-full py-3.5 px-6 rounded-2xl font-bold text-sm transition-all flex items-center justify-center space-x-3 ${
                  pauseMenuIdx === 0
                    ? 'bg-gradient-to-r from-aura-accent to-aura-accentPink text-white shadow-lg shadow-aura-accent/30 ring-2 ring-aura-accentCyan scale-[1.02]'
                    : 'bg-white/5 border border-white/10 text-slate-300 hover:text-white'
                }`}
              >
                <Play className="w-4 h-4 fill-current" />
                <span>Resume Singing</span>
              </button>

              <button
                onClick={handleRestart}
                className={`w-full py-3.5 px-6 rounded-2xl font-bold text-sm transition-all flex items-center justify-center space-x-3 ${
                  pauseMenuIdx === 1
                    ? 'bg-gradient-to-r from-aura-accent to-aura-accentPink text-white shadow-lg shadow-aura-accent/30 ring-2 ring-aura-accentCyan scale-[1.02]'
                    : 'bg-white/5 border border-white/10 text-slate-300 hover:text-white'
                }`}
              >
                <RotateCcw className="w-4 h-4" />
                <span>Restart Song</span>
              </button>

              <button
                onClick={onExit}
                className={`w-full py-3.5 px-6 rounded-2xl font-bold text-sm transition-all flex items-center justify-center space-x-3 ${
                  pauseMenuIdx === 2
                    ? 'bg-red-500/30 border border-red-500 text-red-200 ring-2 ring-red-400 scale-[1.02]'
                    : 'bg-white/5 border border-white/10 text-slate-300 hover:text-red-400'
                }`}
              >
                <LogOut className="w-4 h-4" />
                <span>Exit to Song Library</span>
              </button>
            </div>

            <ControllerHints hints={gameplayHints} />
          </div>
        </div>
      )}
    </div>
  );
});
