import React, { useState, useEffect, useRef } from 'react';
import {
  Play,
  ChevronLeft,
  ChevronRight,
  Music2,
  Users,
  Mic,
  Gauge,
  Sparkles,
  Sliders,
  Activity,
  Loader2,
  User,
} from 'lucide-react';
import {
  Song,
  SongSummary,
  PlayerConfig,
  MicConfig,
  ActiveSinger,
  PitchDifficulty,
  PITCH_DIFFICULTY_CONFIGS,
  PitchResult,
} from '../../types';
import { loadSongDetails, getMediaUrlSync, startIndividualMic } from '../../services/api';
import { gameSound } from '../../audio/gameAudio';
import { useGameInput, useActiveInputType } from '../../hooks/useGameInput';

interface ReadyLobbyScreenProps {
  song: SongSummary;
  mics: MicConfig[];
  players: PlayerConfig[];
  pitchDifficulty: PitchDifficulty;
  onChangePitchDifficulty: (difficulty: PitchDifficulty) => void;
  onStartSong: (song: Song, summary: SongSummary, singers: ActiveSinger[], transposition?: number) => void;
  onClose: () => void;
}

interface SingerSlot {
  slotId: string;
  playerId: string;
  micId: string;
  trackNumber: number;
}

type FocusTarget =
  | 'back'
  | 'mode'
  | 's1_player'
  | 's1_mic'
  | 's2_player'
  | 's2_mic'
  | 'transpose'
  | 'difficulty'
  | 'start';

const DIFFICULTIES: PitchDifficulty[] = ['easy', 'normal', 'hard', 'strict'];

export const ReadyLobbyScreen: React.FC<ReadyLobbyScreenProps> = ({
  song,
  mics,
  players,
  pitchDifficulty,
  onChangePitchDifficulty,
  onStartSong,
  onClose,
}) => {
  const inputType = useActiveInputType();
  const [singerSlots, setSingerSlots] = useState<SingerSlot[]>([]);
  const [transposition, setTransposition] = useState<number>(0);
  const [focusedTarget, setFocusedTarget] = useState<FocusTarget>('start');
  const [isLoading, setIsLoading] = useState(false);
  const coverUrl = getMediaUrlSync(song.cover);

  // Live Soundcheck VU meters
  const [livePitches, setLivePitches] = useState<Record<string, PitchResult>>({});
  const micCleanupsRef = useRef<Record<string, () => void>>({});

  // Build default singer slots
  const buildSingerSlots = (count: number): SingerSlot[] => {
    const slots: SingerSlot[] = [];
    const usedPlayerIds = new Set<string>();
    const usedMicIds = new Set<string>();

    for (let i = 0; i < count; i++) {
      const availablePlayer = players.find((p) => !usedPlayerIds.has(String(p.id)));
      const player =
        availablePlayer || {
          id: `p-${i + 1}`,
          name: `Player ${i + 1}`,
        };
      usedPlayerIds.add(String(player.id));

      const availableMic =
        (player.assignedMicId &&
          !usedMicIds.has(player.assignedMicId) &&
          mics.find((m) => m.id === player.assignedMicId)) ||
        mics.find((m) => !usedMicIds.has(m.id)) ||
        mics[i % Math.max(1, mics.length)] || {
          id: `mic-${i + 1}`,
          name: `Microphone ${i + 1}`,
          color: i === 0 ? '#06B6D4' : '#EC4899',
        };
      usedMicIds.add(availableMic.id);

      slots.push({
        slotId: `slot-${i + 1}`,
        playerId: String(player.id),
        micId: availableMic.id,
        trackNumber: (i % 2) + 1,
      });
    }
    return slots;
  };

  useEffect(() => {
    const defaultCount = song.is_duet ? 2 : 1;
    setSingerSlots(buildSingerSlots(defaultCount));
  }, [song.id]);

  // Start soundcheck streams for active lobby mics
  useEffect(() => {
    Object.values(micCleanupsRef.current).forEach((cleanup) => {
      try {
        cleanup();
      } catch (_) {}
    });
    micCleanupsRef.current = {};

    singerSlots.forEach((slot) => {
      const targetMic = mics.find((m) => m.id === slot.micId);
      if (targetMic) {
        startIndividualMic(
          targetMic.id,
          targetMic.deviceId || undefined,
          targetMic.channel,
          (pitch) => {
            setLivePitches((prev) => ({ ...prev, [slot.micId]: pitch }));
          },
          targetMic.gain
        )
          .then((cleanup) => {
            micCleanupsRef.current[slot.micId] = cleanup;
          })
          .catch((e) => console.warn('Lobby soundcheck warning:', e));
      }
    });

    return () => {
      Object.values(micCleanupsRef.current).forEach((cleanup) => {
        try {
          cleanup();
        } catch (_) {}
      });
      micCleanupsRef.current = {};
    };
  }, [singerSlots.map((s) => s.micId).join(',')]);

  const handleLaunch = async () => {
    if (isLoading) return;
    setIsLoading(true);
    gameSound.playStartShow();
    try {
      const fullSong = await loadSongDetails(song.path);
      const activeSingers: ActiveSinger[] = singerSlots.map((slot, idx) => {
        const p = players.find((pl) => String(pl.id) === String(slot.playerId)) || {
          id: slot.playerId || `p${idx + 1}`,
          name: `Player ${idx + 1}`,
        };
        const m = mics.find((mc) => mc.id === slot.micId) ||
          mics[idx % Math.max(1, mics.length)] || {
            id: `mic-${idx + 1}`,
            name: `Microphone ${idx + 1}`,
            color: idx === 0 ? '#06B6D4' : '#EC4899',
            deviceId: '',
            deviceName: 'Default Interface',
            channel: (idx % 2) + 1,
          };
        return {
          player: p,
          mic: m,
          trackNumber: slot.trackNumber,
        };
      });

      onStartSong(fullSong, song, activeSingers, transposition);
    } catch (e) {
      console.error('Error starting song:', e);
      setIsLoading(false);
    }
  };

  // Helper steppers
  const stepPlayer = (slotIdx: number, direction: 'prev' | 'next') => {
    if (players.length <= 1) return;
    gameSound.playToggle();
    setSingerSlots((prev) => {
      const next = [...prev];
      const currPlayerId = next[slotIdx].playerId;
      const currIdx = players.findIndex((p) => String(p.id) === currPlayerId);
      const delta = direction === 'next' ? 1 : -1;
      const newIdx = (currIdx + delta + players.length) % players.length;
      next[slotIdx].playerId = String(players[newIdx].id);
      return next;
    });
  };

  const stepMic = (slotIdx: number, direction: 'prev' | 'next') => {
    if (mics.length <= 1) return;
    gameSound.playToggle();
    setSingerSlots((prev) => {
      const next = [...prev];
      const currMicId = next[slotIdx].micId;
      const currIdx = mics.findIndex((m) => m.id === currMicId);
      const delta = direction === 'next' ? 1 : -1;
      const newIdx = (currIdx + delta + mics.length) % mics.length;
      next[slotIdx].micId = mics[newIdx].id;
      return next;
    });
  };

  const stepTranspose = (delta: number) => {
    gameSound.playToggle();
    setTransposition((t) => Math.max(-6, Math.min(6, t + delta)));
  };

  const stepDifficulty = (direction: 'prev' | 'next') => {
    gameSound.playToggle();
    const normalizedDiff = pitchDifficulty === 'medium' ? 'normal' : pitchDifficulty;
    const currIdx = Math.max(0, DIFFICULTIES.indexOf(normalizedDiff));
    const delta = direction === 'next' ? 1 : -1;
    const newIdx = (currIdx + delta + DIFFICULTIES.length) % DIFFICULTIES.length;
    onChangePitchDifficulty(DIFFICULTIES[newIdx]);
  };

  const toggleMode = () => {
    gameSound.playToggle();
    setSingerSlots((prev) => buildSingerSlots(prev.length === 1 ? 2 : 1));
  };

  // Focus navigation order
  const getNavOrder = (): FocusTarget[] => {
    const isDuet = singerSlots.length >= 2;
    if (isDuet) {
      return [
        'back',
        'mode',
        's1_player',
        's1_mic',
        's2_player',
        's2_mic',
        'transpose',
        'difficulty',
        'start',
      ];
    }
    return ['back', 'mode', 's1_player', 's1_mic', 'transpose', 'difficulty', 'start'];
  };

  // 100% Gamepad & Keyboard 2D navigation
  useGameInput({
    scope: 'get-ready',
    onNavigate: (dir) => {
      const order = getNavOrder();
      const currentIdx = order.indexOf(focusedTarget);

      if (dir === 'up') {
        gameSound.playNavigate();
        const nextIdx = Math.max(0, currentIdx - 1);
        setFocusedTarget(order[nextIdx]);
      } else if (dir === 'down') {
        gameSound.playNavigate();
        const nextIdx = Math.min(order.length - 1, currentIdx + 1);
        setFocusedTarget(order[nextIdx]);
      } else if (dir === 'left') {
        // Handle value decrements
        if (focusedTarget === 'mode') {
          toggleMode();
        } else if (focusedTarget === 's1_player') {
          stepPlayer(0, 'prev');
        } else if (focusedTarget === 's1_mic') {
          stepMic(0, 'prev');
        } else if (focusedTarget === 's2_player') {
          stepPlayer(1, 'prev');
        } else if (focusedTarget === 's2_mic') {
          stepMic(1, 'prev');
        } else if (focusedTarget === 'transpose') {
          stepTranspose(-1);
        } else if (focusedTarget === 'difficulty') {
          stepDifficulty('prev');
        }
      } else if (dir === 'right') {
        // Handle value increments
        if (focusedTarget === 'mode') {
          toggleMode();
        } else if (focusedTarget === 's1_player') {
          stepPlayer(0, 'next');
        } else if (focusedTarget === 's1_mic') {
          stepMic(0, 'next');
        } else if (focusedTarget === 's2_player') {
          stepPlayer(1, 'next');
        } else if (focusedTarget === 's2_mic') {
          stepMic(1, 'next');
        } else if (focusedTarget === 'transpose') {
          stepTranspose(1);
        } else if (focusedTarget === 'difficulty') {
          stepDifficulty('next');
        }
      }
    },
    onConfirm: () => {
      if (focusedTarget === 'back') {
        gameSound.playCancel();
        onClose();
      } else if (focusedTarget === 'mode') {
        toggleMode();
      } else if (focusedTarget === 'start') {
        handleLaunch();
      } else {
        // On steppers, confirm also launches the show
        handleLaunch();
      }
    },
    onCancel: () => {
      gameSound.playCancel();
      onClose();
    },
    onActionX: () => {
      toggleMode();
    },
  });

  const formatDuration = (ms: number) => {
    const totalSecs = Math.floor(ms / 1000);
    const mins = Math.floor(totalSecs / 60);
    const secs = totalSecs % 60;
    return `${mins}:${secs < 10 ? '0' : ''}${secs}`;
  };

  const isDuet = singerSlots.length >= 2;

  return (
    <div className="fixed inset-0 z-50 bg-[#07051A] text-white flex flex-col justify-between overflow-hidden select-none">
      {/* Background Stage Aura */}
      <div
        className="absolute inset-0 pointer-events-none"
        style={{
          background:
            'radial-gradient(circle 800px at 50% 45%, rgba(30, 23, 110, 0.75) 0%, rgba(18, 12, 68, 0.45) 55%, rgba(7, 5, 26, 0.95) 100%)',
        }}
      />

      {/* 1. Theatrical Top Bar */}
      <header className="relative z-30 pt-6 pb-4 px-10 flex items-center justify-between border-b border-white/10">
        {/* Back Button */}
        <button
          type="button"
          onClick={() => {
            gameSound.playCancel();
            onClose();
          }}
          className={`flex items-center space-x-2 px-4 py-2 rounded-full transition-all cursor-pointer ${
            focusedTarget === 'back'
              ? 'bg-white/25 text-white ring-2 ring-white scale-102 shadow-lg'
              : 'bg-white/10 text-white/80 hover:bg-white/15 hover:text-white'
          }`}
        >
          <ChevronLeft className="w-4 h-4" />
          <span className="text-xs font-black uppercase tracking-wider">
            Back to Library (B / Esc)
          </span>
        </button>

        {/* Center Title */}
        <div className="flex items-center space-x-2.5">
          <span className="w-2.5 h-2.5 rounded-full bg-emerald-400 animate-pulse shadow-[0_0_10px_#34D399]" />
          <h2 className="text-sm sm:text-base font-black uppercase tracking-[0.25em] text-white/95">
            STAGE READY ROOM
          </h2>
        </div>

        {/* Solo vs Duet Battle Switcher */}
        <div
          onClick={toggleMode}
          className={`flex items-center space-x-1 p-1 rounded-full border transition-all cursor-pointer ${
            focusedTarget === 'mode'
              ? 'ring-2 ring-cyan-400 border-cyan-400 bg-white/15 scale-102 shadow-[0_0_20px_rgba(34,211,238,0.35)]'
              : 'bg-white/10 border-white/15 hover:bg-white/15'
          }`}
        >
          <button
            type="button"
            className={`px-4 py-1 rounded-full text-xs font-black uppercase tracking-wider transition-all cursor-pointer ${
              !isDuet
                ? 'bg-violet-600 text-white shadow-md'
                : 'text-white/60 hover:text-white'
            }`}
          >
            Solo
          </button>
          <button
            type="button"
            className={`px-4 py-1 rounded-full text-xs font-black uppercase tracking-wider transition-all cursor-pointer ${
              isDuet
                ? 'bg-pink-600 text-white shadow-md'
                : 'text-white/60 hover:text-white'
            }`}
          >
            Duet Battle
          </button>
        </div>
      </header>

      {/* 2. Main Theatrical Stage Content */}
      <main className="flex-1 flex flex-col justify-center px-10 py-6 max-w-6xl mx-auto w-full relative z-20 space-y-5">
        {/* Track Hero Banner */}
        <div className="flex items-center space-x-6 p-4 rounded-3xl bg-white/[0.04] border border-white/10 shadow-lg">
          <div className="w-20 h-20 rounded-2xl overflow-hidden bg-slate-900 shadow-xl flex-shrink-0">
            {coverUrl ? (
              <img src={coverUrl} alt={song.title} className="w-full h-full object-cover" />
            ) : (
              <div className="w-full h-full flex items-center justify-center bg-indigo-950">
                <Music2 className="w-10 h-10 text-white/20" />
              </div>
            )}
          </div>
          <div className="min-w-0 flex-1">
            <span className="text-xs font-black uppercase tracking-wider text-cyan-400">
              {song.artist} {song.year ? `• ${song.year}` : ''}
            </span>
            <h1 className="text-2xl lg:text-3xl font-black text-white leading-tight truncate mt-0.5">
              {song.title}
            </h1>
            <div className="flex items-center space-x-4 mt-1.5 text-xs font-mono text-slate-300">
              <span>{formatDuration(song.duration_ms)}</span>
              <span>•</span>
              <span>{Math.round(song.bpm)} BPM</span>
              <span>•</span>
              <span className="text-emerald-400 font-bold">{song.note_count} NOTES</span>
              {song.has_golden_notes && (
                <>
                  <span>•</span>
                  <span className="text-amber-400 font-bold">GOLDEN NOTES</span>
                </>
              )}
            </div>
          </div>
        </div>

        {/* Singer Setup Pods (Solo or 2-Player Duet Matchup) */}
        <div className={`grid gap-6 ${isDuet ? 'grid-cols-2' : 'grid-cols-1 max-w-2xl mx-auto w-full'}`}>
          {singerSlots.map((slot, idx) => {
            const isP1 = idx === 0;
            const accentHex = isP1 ? '#06B6D4' : '#EC4899';
            const livePitch = livePitches[slot.micId];
            const currentRms = livePitch ? Math.min(1, livePitch.rms * 3) : 0;
            const isVoicing = livePitch ? livePitch.clarity >= 0.70 && livePitch.frequency > 0 : false;

            const currentPlayer = players.find((p) => String(p.id) === slot.playerId) || {
              id: slot.playerId,
              name: `Player ${idx + 1}`,
            };
            const currentMic = mics.find((m) => m.id === slot.micId) || {
              id: slot.micId,
              name: `Microphone ${idx + 1}`,
              deviceName: 'Default Interface',
            };

            const isPlayerFocused = focusedTarget === (isP1 ? 's1_player' : 's2_player');
            const isMicFocused = focusedTarget === (isP1 ? 's1_mic' : 's2_mic');

            return (
              <div
                key={slot.slotId}
                data-singer-slot={idx + 1}
                className="ready-lobby-singer p-5 rounded-3xl bg-[#120D3E]/90 border border-white/10 shadow-xl space-y-4"
                style={{
                  boxShadow: isVoicing ? `0 0 30px ${accentHex}44` : 'none',
                }}
              >
                {/* Pod Header */}
                <div className="flex items-center justify-between">
                  <div className="flex items-center space-x-2.5">
                    <span
                      className="w-3.5 h-3.5 rounded-full shadow-md"
                      style={{ backgroundColor: accentHex }}
                    />
                    <h3 className="text-sm font-black uppercase tracking-wider text-white">
                      Singer {idx + 1}
                    </h3>
                  </div>

                  <div className="flex items-center space-x-1.5 px-3 py-1 rounded-full bg-white/5 border border-white/10 text-[11px] font-mono font-bold text-slate-300">
                    <Mic className="w-3.5 h-3.5 text-cyan-400" />
                    <span>{isVoicing ? <span className="text-emerald-400">VOICE LIVE</span> : 'SOUNDCHECK'}</span>
                  </div>
                </div>

                {/* Console Stepper 1: Player Profile */}
                <div>
                  <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                    Player Profile
                  </label>
                  <div
                    onClick={() => setFocusedTarget(isP1 ? 's1_player' : 's2_player')}
                    className={`flex items-center justify-between px-3 py-2 rounded-2xl transition-all cursor-pointer ${
                      isPlayerFocused
                        ? 'bg-white/20 border-2 border-cyan-400 shadow-[0_0_20px_rgba(34,211,238,0.35)] scale-101'
                        : 'bg-white/5 border border-white/10 hover:bg-white/10'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        stepPlayer(idx, 'prev');
                      }}
                      className="p-1 rounded-lg bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
                    >
                      <ChevronLeft className="w-4 h-4" />
                    </button>
                    <span className="text-xs sm:text-sm font-black text-white uppercase tracking-wide truncate px-2">
                      {currentPlayer.name}
                    </span>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        stepPlayer(idx, 'next');
                      }}
                      className="p-1 rounded-lg bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
                    >
                      <ChevronRight className="w-4 h-4" />
                    </button>
                  </div>
                </div>

                {/* Console Stepper 2: Microphone Assignment */}
                <div>
                  <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                    Assigned Microphone
                  </label>
                  <div
                    onClick={() => setFocusedTarget(isP1 ? 's1_mic' : 's2_mic')}
                    className={`flex items-center justify-between px-3 py-2 rounded-2xl transition-all cursor-pointer ${
                      isMicFocused
                        ? 'bg-white/20 border-2 border-cyan-400 shadow-[0_0_20px_rgba(34,211,238,0.35)] scale-101'
                        : 'bg-white/5 border border-white/10 hover:bg-white/10'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        stepMic(idx, 'prev');
                      }}
                      className="p-1 rounded-lg bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
                    >
                      <ChevronLeft className="w-4 h-4" />
                    </button>
                    <span className="text-xs sm:text-sm font-bold text-white tracking-wide truncate px-2">
                      {currentMic.name}
                    </span>
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        stepMic(idx, 'next');
                      }}
                      className="p-1 rounded-lg bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
                    >
                      <ChevronRight className="w-4 h-4" />
                    </button>
                  </div>
                </div>

                {/* Live VU Level Meter */}
                <div className="pt-1">
                  <div className="flex items-center justify-between text-[11px] font-mono text-slate-400 mb-1">
                    <span>Live Mic Volume</span>
                    <span className="text-white font-bold">
                      {livePitch && livePitch.note_name ? `Note: ${livePitch.note_name}` : 'Ready'}
                    </span>
                  </div>
                  <div className="h-2.5 w-full rounded-full bg-white/10 p-0.5 overflow-hidden flex items-center">
                    <div
                      className="h-full rounded-full transition-all duration-75"
                      style={{
                        width: `${Math.max(4, Math.round(currentRms * 100))}%`,
                        backgroundColor: accentHex,
                        boxShadow: `0 0 10px ${accentHex}`,
                      }}
                    />
                  </div>
                </div>
              </div>
            );
          })}
        </div>

        {/* Modifiers Row: Key Transpose & Pitch Difficulty */}
        <div className="grid grid-cols-2 gap-6">
          {/* Key Transpose Stepper */}
          <div
            onClick={() => setFocusedTarget('transpose')}
            className={`p-4 rounded-3xl transition-all cursor-pointer ${
              focusedTarget === 'transpose'
                ? 'bg-[#150F46] border-2 border-cyan-400 shadow-[0_0_20px_rgba(34,211,238,0.35)] scale-101'
                : 'bg-white/[0.04] border border-white/10 hover:bg-white/[0.07]'
            }`}
          >
            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-2">
              Key Transpose
            </label>
            <div className="flex items-center justify-between">
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  stepTranspose(-1);
                }}
                className="p-1.5 rounded-xl bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
              >
                <ChevronLeft className="w-5 h-5" />
              </button>
              <span
                className={`text-sm sm:text-base font-black font-mono ${
                  transposition === 0
                    ? 'text-emerald-400'
                    : transposition > 0
                    ? 'text-amber-400'
                    : 'text-cyan-400'
                }`}
              >
                {transposition === 0 ? 'Original Key' : `${transposition > 0 ? `+${transposition}` : transposition} st`}
              </span>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  stepTranspose(1);
                }}
                className="p-1.5 rounded-xl bg-white/10 hover:bg-white/20 text-white transition-colors cursor-pointer"
              >
                <ChevronRight className="w-5 h-5" />
              </button>
            </div>
          </div>

          {/* Pitch Accuracy / Difficulty Selector */}
          <div
            onClick={() => setFocusedTarget('difficulty')}
            className={`p-4 rounded-3xl transition-all cursor-pointer ${
              focusedTarget === 'difficulty'
                ? 'bg-[#150F46] border-2 border-cyan-400 shadow-[0_0_20px_rgba(34,211,238,0.35)] scale-101'
                : 'bg-white/[0.04] border border-white/10 hover:bg-white/[0.07]'
            }`}
          >
            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-2">
              Pitch Accuracy
            </label>
            <div className="flex bg-black/40 p-1 rounded-2xl border border-white/10">
              {DIFFICULTIES.map((diff) => {
                const cfg = PITCH_DIFFICULTY_CONFIGS[diff];
                const isSelected = pitchDifficulty === diff || (diff === 'normal' && pitchDifficulty === 'medium') || (diff === 'medium' && pitchDifficulty === 'normal');
                return (
                  <button
                    key={diff}
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      gameSound.playToggle();
                      onChangePitchDifficulty(diff);
                    }}
                    className={`flex-1 py-1 rounded-xl text-xs font-black uppercase transition-all cursor-pointer ${
                      isSelected
                        ? 'bg-violet-600 text-white shadow-md'
                        : 'text-slate-400 hover:text-white'
                    }`}
                  >
                    {cfg.name}
                  </button>
                );
              })}
            </div>
          </div>
        </div>

        {/* 3. Glowing Theatrical Start CTA */}
        <div className="pt-2">
          <button
            type="button"
            disabled={isLoading}
            onClick={handleLaunch}
            onMouseEnter={() => setFocusedTarget('start')}
            className={`w-full py-4 rounded-2xl font-black text-lg sm:text-xl uppercase tracking-widest transition-all duration-200 flex items-center justify-center space-x-3 cursor-pointer ${
              focusedTarget === 'start'
                ? 'bg-gradient-to-r from-emerald-400 via-teal-400 to-cyan-500 text-slate-950 scale-102 shadow-[0_0_40px_rgba(16,185,129,0.6)] ring-2 ring-white'
                : 'bg-gradient-to-r from-emerald-500/80 via-teal-500/80 to-cyan-600/80 text-white hover:text-slate-950 hover:from-emerald-400 hover:to-cyan-400'
            }`}
          >
            {isLoading ? (
              <>
                <Loader2 className="w-6 h-6 animate-spin" />
                <span>Preparing Stage & Audio...</span>
              </>
            ) : (
              <>
                <Play className="w-6 h-6 fill-current" />
                <span>START PERFORMANCE (A / ENTER)</span>
              </>
            )}
          </button>
        </div>
      </main>

      {/* 4. Dedicated Contextual Hint Bar for Ready Stage */}
      <footer className="relative z-30 pb-6 px-10 flex items-center justify-between border-t border-white/10 pt-4">
        <div className="flex items-center space-x-6 text-[11px] font-bold text-white/70 tracking-wider uppercase">
          <div className="flex items-center space-x-1.5">
            <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/90 font-mono text-[10px]">
              {inputType === 'gamepad' ? 'B' : 'Esc'}
            </span>
            <span>Back</span>
          </div>

          <div className="flex items-center space-x-1.5">
            <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/90 font-mono text-[10px]">
              {inputType === 'gamepad' ? '▲ / ▼' : 'Arrows'}
            </span>
            <span>Select Option</span>
          </div>

          <div className="flex items-center space-x-1.5">
            <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/90 font-mono text-[10px]">
              ◀ / ▶
            </span>
            <span>Adjust Value</span>
          </div>

          <div className="flex items-center space-x-1.5">
            <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/90 font-mono text-[10px]">
              {inputType === 'gamepad' ? 'X' : 'F'}
            </span>
            <span>Toggle Solo/Duet</span>
          </div>

          <div className="flex items-center space-x-1.5">
            <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/90 font-mono text-[10px]">
              {inputType === 'gamepad' ? 'A' : 'Enter'}
            </span>
            <span>Start Performance</span>
          </div>
        </div>
      </footer>
    </div>
  );
};
