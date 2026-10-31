import React from 'react';
import { useActiveInputType } from '../hooks/useGameInput';
import { Gamepad2, Keyboard } from 'lucide-react';

export interface ControllerHintItem {
  gamepadBtn: 'A' | 'B' | 'X' | 'Y' | 'LB' | 'RB' | 'LT' | 'RT' | 'Start' | 'Select' | 'D-Pad';
  keyboardKey: string;
  label: string;
}

interface ControllerHintsProps {
  hints: ControllerHintItem[];
  className?: string;
}

export const ControllerHints: React.FC<ControllerHintsProps> = ({ hints, className = '' }) => {
  const inputType = useActiveInputType();

  const getGamepadBadge = (btn: ControllerHintItem['gamepadBtn']) => {
    switch (btn) {
      case 'A':
        return (
          <span className="w-5 h-5 rounded-full bg-emerald-500/20 border border-emerald-400 text-emerald-300 font-black text-[11px] flex items-center justify-center shadow-[0_0_8px_rgba(16,185,129,0.4)]">
            A
          </span>
        );
      case 'B':
        return (
          <span className="w-5 h-5 rounded-full bg-rose-500/20 border border-rose-400 text-rose-300 font-black text-[11px] flex items-center justify-center shadow-[0_0_8px_rgba(244,63,94,0.4)]">
            B
          </span>
        );
      case 'X':
        return (
          <span className="w-5 h-5 rounded-full bg-blue-500/20 border border-blue-400 text-blue-300 font-black text-[11px] flex items-center justify-center shadow-[0_0_8px_rgba(59,130,246,0.4)]">
            X
          </span>
        );
      case 'Y':
        return (
          <span className="w-5 h-5 rounded-full bg-amber-500/20 border border-amber-400 text-amber-300 font-black text-[11px] flex items-center justify-center shadow-[0_0_8px_rgba(245,158,11,0.4)]">
            Y
          </span>
        );
      case 'LB':
      case 'RB':
      case 'LT':
      case 'RT':
        return (
          <span className="px-1.5 h-5 rounded-md bg-white/10 border border-white/20 text-white font-mono font-bold text-[10px] flex items-center justify-center">
            {btn}
          </span>
        );
      case 'Start':
        return (
          <span className="px-1.5 h-5 rounded-md bg-white/10 border border-white/20 text-white font-mono font-bold text-[10px] flex items-center justify-center">
            ☰
          </span>
        );
      case 'Select':
        return (
          <span className="px-1.5 h-5 rounded-md bg-white/10 border border-white/20 text-white font-mono font-bold text-[10px] flex items-center justify-center">
            ⧉
          </span>
        );
      case 'D-Pad':
        return (
          <span className="px-1.5 h-5 rounded-md bg-white/10 border border-white/20 text-white font-mono font-bold text-[10px] flex items-center justify-center">
            ❖
          </span>
        );
    }
  };

  const getKeyboardBadge = (keyText: string) => {
    return (
      <span className="px-1.5 min-w-[20px] h-5 rounded-md bg-white/10 border border-white/20 text-white font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
        {keyText}
      </span>
    );
  };

  return (
    <div
      className={`flex items-center space-x-5 py-2 px-4 rounded-full bg-black/60 border border-white/10 backdrop-blur-md shadow-2xl ${className}`}
    >
      <div className="flex items-center space-x-1.5 pr-2 border-r border-white/10 text-slate-400 text-xs">
        {inputType === 'gamepad' ? (
          <>
            <Gamepad2 className="w-3.5 h-3.5 text-aura-accentCyan" />
            <span className="text-[10px] uppercase font-bold tracking-wider text-slate-300">Gamepad</span>
          </>
        ) : (
          <>
            <Keyboard className="w-3.5 h-3.5 text-aura-accent" />
            <span className="text-[10px] uppercase font-bold tracking-wider text-slate-300">Keyboard</span>
          </>
        )}
      </div>

      <div className="flex items-center space-x-4 overflow-x-auto scrollbar-none">
        {hints.map((hint, idx) => (
          <div key={idx} className="flex items-center space-x-1.5 text-xs font-semibold whitespace-nowrap">
            {inputType === 'gamepad' ? getGamepadBadge(hint.gamepadBtn) : getKeyboardBadge(hint.keyboardKey)}
            <span className="text-slate-300 text-[11px]">{hint.label}</span>
          </div>
        ))}
      </div>
    </div>
  );
};
