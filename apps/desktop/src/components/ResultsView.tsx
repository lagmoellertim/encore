import React, { useEffect, useState } from 'react';
import confetti from 'canvas-confetti';
import { Trophy, RotateCcw, Home, Star, Target, Zap, Award, Crown, Swords } from 'lucide-react';
import { MatchResults, SongSummary } from '../types';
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

  const { isMultiplayer, p1, p2, p1Config, p2Config } = results;

  const winner = useMemoWinner();
  function useMemoWinner() {
    if (!isMultiplayer || !p2) return null;
    if (p1.score > p2.score) return { name: p1Config.name, color: 'text-cyan-400', bg: 'bg-cyan-500/20' };
    if (p2.score > p1.score) return { name: p2Config?.name || 'Player 2', color: 'text-pink-400', bg: 'bg-pink-500/20' };
    return { name: 'Tied Match!', color: 'text-amber-400', bg: 'bg-amber-500/20' };
  }

  return (
    <div className="flex-1 flex flex-col items-center justify-center p-8 bg-gradient-to-b from-[#0F131E] to-aura-bg select-none overflow-y-auto">
      <div className={`w-full ${isMultiplayer ? 'max-w-3xl' : 'max-w-xl'} bg-aura-card border border-aura-border rounded-3xl p-8 shadow-2xl flex flex-col items-center text-center relative overflow-hidden animate-in fade-in zoom-in-95 duration-300`}>
        {/* Glow */}
        <div className="absolute -top-24 left-1/2 -translate-x-1/2 w-80 h-80 bg-aura-accent/20 rounded-full blur-3xl pointer-events-none"></div>

        {/* Head-to-Head Banner */}
        {isMultiplayer && winner && (
          <div className="flex items-center space-x-2 px-5 py-2 rounded-full bg-gradient-to-r from-cyan-500/20 via-purple-500/20 to-pink-500/20 border border-white/10 mb-4 shadow-lg">
            <Crown className="w-5 h-5 text-amber-400 fill-amber-400" />
            <span className={`text-base font-black tracking-wide ${winner.color}`}>
              {winner.name.toUpperCase()} {winner.name.includes('Tied') ? '' : 'WINS!'}
            </span>
          </div>
        )}

        {!isMultiplayer && (
          <div className="w-16 h-16 rounded-2xl bg-gradient-to-tr from-aura-accent to-aura-accentPink flex items-center justify-center shadow-xl shadow-aura-accent/30 mb-3">
            <Trophy className="w-8 h-8 text-white" />
          </div>
        )}

        <h2 className="text-xl font-bold text-white truncate max-w-md">{summary.title}</h2>
        <p className="text-xs font-semibold text-aura-accent truncate mt-0.5">{summary.artist}</p>

        {/* Multiplayer Split Card or Solo View */}
        {isMultiplayer && p2 && p2Config ? (
          <div className="grid grid-cols-2 gap-6 w-full my-6 text-left">
            {/* Player 1 Card */}
            <div className={`p-5 rounded-2xl border ${p1.score >= p2.score ? 'bg-cyan-950/20 border-cyan-500/40 shadow-xl shadow-cyan-500/10' : 'bg-aura-bg/60 border-aura-border'}`}>
              <div className="flex items-center justify-between mb-3">
                <span className="text-sm font-black text-cyan-300">{p1Config.name}</span>
                {p1.score >= p2.score && <Crown className="w-4 h-4 text-amber-400 fill-amber-400" />}
              </div>
              <div className="text-4xl font-black font-mono text-white">{p1.score.toLocaleString()}</div>
              <div className="text-[10px] uppercase font-bold text-slate-400 mt-1 mb-4">Final Score</div>

              <div className="space-y-2 text-xs">
                <div className="flex justify-between text-slate-300">
                  <span>Accuracy</span>
                  <span className="font-mono font-bold text-cyan-300">{p1.accuracy}%</span>
                </div>
                <div className="flex justify-between text-slate-300">
                  <span>Max Combo</span>
                  <span className="font-mono font-bold">{p1.maxCombo}</span>
                </div>
                <div className="flex justify-between text-slate-300">
                  <span>Rating</span>
                  <span className="font-bold text-aura-gold">{p1.rating}</span>
                </div>
              </div>
            </div>

            {/* Player 2 Card */}
            <div className={`p-5 rounded-2xl border ${p2.score >= p1.score ? 'bg-pink-950/20 border-pink-500/40 shadow-xl shadow-pink-500/10' : 'bg-aura-bg/60 border-aura-border'}`}>
              <div className="flex items-center justify-between mb-3">
                <span className="text-sm font-black text-pink-300">{p2Config.name}</span>
                {p2.score >= p1.score && <Crown className="w-4 h-4 text-amber-400 fill-amber-400" />}
              </div>
              <div className="text-4xl font-black font-mono text-white">{p2.score.toLocaleString()}</div>
              <div className="text-[10px] uppercase font-bold text-slate-400 mt-1 mb-4">Final Score</div>

              <div className="space-y-2 text-xs">
                <div className="flex justify-between text-slate-300">
                  <span>Accuracy</span>
                  <span className="font-mono font-bold text-pink-300">{p2.accuracy}%</span>
                </div>
                <div className="flex justify-between text-slate-300">
                  <span>Max Combo</span>
                  <span className="font-mono font-bold">{p2.maxCombo}</span>
                </div>
                <div className="flex justify-between text-slate-300">
                  <span>Rating</span>
                  <span className="font-bold text-aura-gold">{p2.rating}</span>
                </div>
              </div>
            </div>
          </div>
        ) : (
          /* Solo View */
          <div className="w-full my-6 flex flex-col items-center">
            <h1 className="text-5xl font-black font-mono text-white tracking-tight drop-shadow-md">
              {p1.score.toLocaleString()}
            </h1>
            <p className="text-xs uppercase font-bold tracking-widest text-slate-400 mt-1 mb-6">
              Score out of 10,000 • {p1.rating}
            </p>

            <div className="grid grid-cols-2 gap-4 w-full text-left">
              <div className="bg-aura-bg/60 border border-aura-border p-3.5 rounded-2xl flex items-center space-x-3">
                <div className="w-9 h-9 rounded-xl bg-emerald-500/10 border border-emerald-500/20 flex items-center justify-center text-emerald-400">
                  <Target className="w-4 h-4" />
                </div>
                <div>
                  <div className="text-lg font-black font-mono text-white">{p1.accuracy}%</div>
                  <div className="text-[10px] uppercase font-bold text-slate-400">Accuracy</div>
                </div>
              </div>

              <div className="bg-aura-bg/60 border border-aura-border p-3.5 rounded-2xl flex items-center space-x-3">
                <div className="w-9 h-9 rounded-xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-amber-400">
                  <Zap className="w-4 h-4" />
                </div>
                <div>
                  <div className="text-lg font-black font-mono text-white">{p1.maxCombo}</div>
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
