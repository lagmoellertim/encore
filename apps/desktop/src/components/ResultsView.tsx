import React, { useEffect, useState } from 'react';
import confetti from 'canvas-confetti';
import { Trophy, RotateCcw, Home, Star, Target, Zap, Award, Crown, Swords, Gauge } from 'lucide-react';
import { MatchResults, SongSummary, PITCH_DIFFICULTY_CONFIGS } from '../types';
import { ControllerHints, ControllerHintItem } from './ControllerHints';
import { useGameInput } from '../hooks/useGameInput';

interface ResultsViewProps {
  results: MatchResults;
  summary: SongSummary;
  onPlayAgain: () => void;
  onBackToLibrary: () => void;
}

export const ResultsView: React.FC<ResultsViewProps> = ({
  results,
  summary,
  onPlayAgain,
  onBackToLibrary,
}) => {
  const [selectedBtnIdx, setSelectedBtnIdx] = useState(1); // Default focused on "Sing Again"

  useEffect(() => {
    confetti({
      particleCount: 120,
      spread: 80,
      origin: { y: 0.6 },
      colors: ['#06B6D4', '#EC4899', '#8B5CF6', '#F59E0B'],
    });
  }, []);

  useGameInput({
    onNavigate: (dir) => {
      if (dir === 'left') setSelectedBtnIdx(0);
      if (dir === 'right') setSelectedBtnIdx(1);
    },
    onConfirm: () => {
      if (selectedBtnIdx === 0) onBackToLibrary();
      else onPlayAgain();
    },
    onCancel: () => {
      onBackToLibrary();
    },
    onActionX: () => {
      onPlayAgain();
    },
  });

  const resultsHints: ControllerHintItem[] = [
    { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
    { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Library' },
    { gamepadBtn: 'X', keyboardKey: 'R', label: 'Sing Again' },
    { gamepadBtn: 'D-Pad', keyboardKey: '←/→', label: 'Choose' },
  ];

  const singers = results.singers && results.singers.length > 0 ? results.singers : [
    {
      player: results.p1Config,
      mic: { id: 'mic-1', name: 'Microphone 1', color: results.p1Config.color || '#06B6D4', deviceId: '', deviceName: '', channel: 1 },
      stats: results.p1,
      trackNumber: 1,
    },
    ...(results.p2 && results.p2Config ? [{
      player: results.p2Config,
      mic: { id: 'mic-2', name: 'Microphone 2', color: results.p2Config.color || '#EC4899', deviceId: '', deviceName: '', channel: 2 },
      stats: results.p2,
      trackNumber: 2,
    }] : []),
  ];

  const isMulti = Boolean(results.isMultiplayer || singers.length > 1);
  const sortedSingers = [...singers].sort((a, b) => b.stats.score - a.stats.score);
  const highestScore = sortedSingers[0]?.stats.score || 0;
  const isTied = isMulti && sortedSingers.length > 1 && sortedSingers[0].stats.score === sortedSingers[1].stats.score;

  const winner = !isMulti || singers.length < 2 ? null : isTied ? {
    name: 'Tied Match!',
    color: '#F59E0B',
  } : {
    name: sortedSingers[0].player.name,
    color: sortedSingers[0].mic.color || '#06B6D4',
  };

  return (
    <div className="flex-1 flex flex-col items-center justify-center p-8 bg-gradient-to-br from-[#0B0826] via-[#120B44] to-[#1C0A72] select-none overflow-y-auto">
      <div className={`w-full ${singers.length > 2 ? 'max-w-5xl' : isMulti ? 'max-w-3xl' : 'max-w-xl'} bg-[#130E40]/95 border-2 border-white/15 rounded-3xl p-8 shadow-[0_25px_80px_rgba(0,0,0,0.8)] flex flex-col items-center text-center relative overflow-hidden animate-in fade-in zoom-in-95 duration-300`}>
        {/* Glow */}
        <div className="absolute -top-24 left-1/2 -translate-x-1/2 w-80 h-80 bg-aura-accent/20 rounded-full blur-3xl pointer-events-none"></div>

        {/* Head-to-Head Banner */}
        {isMulti && winner && (
          <div className="flex items-center space-x-2 px-5 py-2 rounded-full bg-gradient-to-r from-cyan-500/20 via-purple-500/20 to-pink-500/20 border border-white/10 mb-4 shadow-lg">
            <Crown className="w-5 h-5 text-amber-400 fill-amber-400" />
            <span
              style={{ color: winner.color }}
              className="text-base font-black tracking-wide"
            >
              {winner.name.toUpperCase()} {winner.name.includes('Tied') ? '' : 'WINS!'}
            </span>
          </div>
        )}

        {!isMulti && (
          <div className="w-16 h-16 rounded-2xl bg-gradient-to-tr from-aura-accent to-aura-accentPink flex items-center justify-center shadow-xl shadow-aura-accent/30 mb-3">
            <Trophy className="w-8 h-8 text-white" />
          </div>
        )}

        <h2 className="text-xl font-bold text-white truncate max-w-md">{summary.title}</h2>
        <p className="text-xs font-semibold text-aura-accent truncate mt-0.5">{summary.artist}</p>

        {results.difficulty && (
          <div className="flex items-center justify-center mt-2">
            <span className="inline-flex items-center space-x-1.5 px-3 py-1 rounded-full bg-white/5 border border-white/10 text-xs font-semibold text-slate-300">
              <Gauge className="w-3.5 h-3.5 text-aura-accentCyan" />
              <span>Difficulty: {PITCH_DIFFICULTY_CONFIGS[results.difficulty]?.name}</span>
              <span className="text-[10px] font-mono text-cyan-400 font-bold">
                ({PITCH_DIFFICULTY_CONFIGS[results.difficulty]?.toleranceText})
              </span>
            </span>
          </div>
        )}

        {/* Multiplayer Split Card or Solo View (Arbitrary Singers Support) */}
        {isMulti && singers.length > 1 ? (
          <div className={`grid grid-cols-1 ${singers.length === 2 ? 'md:grid-cols-2' : singers.length === 3 ? 'md:grid-cols-3' : 'sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4'} gap-4 w-full my-6 text-left`}>
            {singers.map((s) => {
              const color = s.mic.color || '#06B6D4';
              const isWinner = s.stats.score === highestScore && !isTied;
              const rank = sortedSingers.findIndex((item) => item.player.id === s.player.id && item.trackNumber === s.trackNumber) + 1;

              return (
                <div
                  key={`${s.player.id}-${s.trackNumber}`}
                  style={{
                    backgroundColor: isWinner ? `${color}18` : 'rgba(255,255,255,0.03)',
                    borderColor: isWinner ? `${color}80` : 'rgba(255,255,255,0.1)',
                  }}
                  className="p-5 rounded-2xl border shadow-xl relative"
                >
                  <div className="flex items-center justify-between mb-3">
                    <div className="flex items-center space-x-2">
                      <div
                        style={{ backgroundColor: color }}
                        className="w-3 h-3 rounded-full ring-2 ring-white/20"
                      />
                      <span style={{ color }} className="text-sm font-black truncate max-w-[130px]">{s.player.name}</span>
                    </div>
                    {isWinner ? (
                      <Crown className="w-5 h-5 text-amber-400 fill-amber-400 flex-shrink-0" />
                    ) : (
                      <span className="text-xs font-mono font-bold text-slate-500">#{rank}</span>
                    )}
                  </div>
                  <div className="text-3xl font-black font-mono text-white">{s.stats.score.toLocaleString()}</div>
                  <div className="text-[10px] uppercase font-bold text-slate-400 mt-1 mb-4">Final Score</div>

                  <div className="space-y-2 text-xs">
                    <div className="flex justify-between text-slate-300">
                      <span>Accuracy</span>
                      <span style={{ color }} className="font-mono font-bold">{s.stats.accuracy}%</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>Max Combo</span>
                      <span className="font-mono font-bold">{s.stats.maxCombo}</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>Rating</span>
                      <span className="font-bold text-aura-gold">{s.stats.rating}</span>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          /* Solo View */
          <div className="w-full my-6 flex flex-col items-center">
            <h1 className="text-5xl font-black font-mono text-white tracking-tight drop-shadow-md">
              {results.p1.score.toLocaleString()}
            </h1>
            <p className="text-xs uppercase font-bold tracking-widest text-slate-400 mt-1 mb-6">
              Score out of 10,000 • {results.p1.rating}
            </p>

            <div className="grid grid-cols-2 gap-4 w-full text-left">
              <div className="bg-aura-bg/60 border border-aura-border p-3.5 rounded-2xl flex items-center space-x-3">
                <div className="w-9 h-9 rounded-xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-400">
                  <Target className="w-4 h-4" />
                </div>
                <div>
                  <div className="text-lg font-black font-mono text-white">{results.p1.accuracy}%</div>
                  <div className="text-[10px] uppercase font-bold text-slate-400">Accuracy</div>
                </div>
              </div>

              <div className="bg-aura-bg/60 border border-aura-border p-3.5 rounded-2xl flex items-center space-x-3">
                <div className="w-9 h-9 rounded-xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-amber-400">
                  <Zap className="w-4 h-4" />
                </div>
                <div>
                  <div className="text-lg font-black font-mono text-white">{results.p1.maxCombo}</div>
                  <div className="text-[10px] uppercase font-bold text-slate-400">Max Combo</div>
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Action Buttons with Keyboard / Gamepad Focus */}
        <div className="flex items-center space-x-4 w-full mt-2">
          <button
            onClick={onBackToLibrary}
            className={`flex-1 py-3.5 rounded-2xl text-sm font-bold transition-all flex items-center justify-center space-x-2 ${
              selectedBtnIdx === 0
                ? 'bg-white/20 border-2 border-aura-accentCyan text-white ring-4 ring-aura-accentCyan/40 scale-[1.03] shadow-lg shadow-aura-accentCyan/20'
                : 'border border-aura-border text-slate-300 hover:text-white hover:bg-white/5'
            }`}
          >
            <Home className="w-4 h-4" />
            <span>Library</span>
          </button>

          <button
            onClick={onPlayAgain}
            className={`flex-1 py-3.5 rounded-2xl text-white text-sm font-bold shadow-lg transition-all flex items-center justify-center space-x-2 ${
              selectedBtnIdx === 1
                ? 'bg-gradient-to-r from-aura-accent to-aura-accentPink ring-4 ring-pink-500/50 scale-[1.03] shadow-aura-accent/40'
                : 'bg-gradient-to-r from-aura-accent/70 to-aura-accentPink/70 opacity-80 hover:opacity-100'
            }`}
          >
            <RotateCcw className="w-4 h-4" />
            <span>Sing Again</span>
          </button>
        </div>

        <div className="mt-6">
          <ControllerHints hints={resultsHints} />
        </div>
      </div>
    </div>
  );
};
