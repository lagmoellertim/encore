import React from 'react';
import { useActiveInputType } from '../../hooks/useGameInput';
import { useInputDevice } from '../../input';

export interface ControllerHintItem {
  gamepadBtn: 'A' | 'B' | 'X' | 'Y' | 'LB' | 'RB' | 'LT' | 'RT' | 'Start' | 'Select' | 'D-Pad';
  keyboardKey: string;
  label: string;
}

interface ControllerHintBarProps {
  hints: ControllerHintItem[];
  className?: string;
}

export const ControllerHintBar: React.FC<ControllerHintBarProps> = ({
  hints,
  className = '',
}) => {
  const { device } = useInputDevice();
  const inputType = useActiveInputType();

  const getGamepadBadge = (btn: ControllerHintItem['gamepadBtn']) => {
    switch (btn) {
      case 'A':
        return (
          <span className="w-5 h-5 rounded-full border border-white/60 bg-white/10 text-white font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
            ✕
          </span>
        );
      case 'B':
        return (
          <span className="w-5 h-5 rounded-full border border-white/60 bg-white/10 text-white font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
            ◯
          </span>
        );
      case 'X':
        return (
          <span className="w-5 h-5 rounded-md border border-white/60 bg-white/10 text-white font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
            □
          </span>
        );
      case 'Y':
        return (
          <span className="w-5 h-5 rounded-full border border-white/60 bg-white/10 text-white font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
            △
          </span>
        );
      case 'D-Pad':
        return (
          <span className="w-5 h-5 rounded-full border border-white/60 bg-white/10 text-white/90 font-mono text-xs flex items-center justify-center shadow-sm">
            ❖
          </span>
        );
      default:
        return (
          <span className="px-2 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/80 font-mono text-[10px] font-bold">
            {btn}
          </span>
        );
    }
  };

  const getKeyboardBadge = (keyText: string) => {
    return (
      <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/15 text-white/80 font-mono font-bold text-[10px] flex items-center justify-center shadow-sm">
        {keyText}
      </span>
    );
  };

  return (
    <footer
      className={`fixed bottom-6 left-12 right-12 flex items-center justify-between pointer-events-none select-none z-30 ${className}`}
    >
      <div className="flex items-center space-x-7">
        {hints.map((hint, idx) => (
          <div key={idx} className="flex items-center space-x-2 text-[11px] font-bold text-white/70 tracking-wider uppercase drop-shadow-sm">
            {device !== 'mouse' && (inputType === 'gamepad'
              ? getGamepadBadge(hint.gamepadBtn)
              : getKeyboardBadge(hint.keyboardKey))}
            <span>{hint.label}</span>
          </div>
        ))}
      </div>
    </footer>
  );
};
