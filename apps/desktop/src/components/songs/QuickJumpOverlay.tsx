import React, { useRef, useEffect, useState } from 'react';
import { Search, X, Check, ArrowRight } from 'lucide-react';
import { useGameInput } from '../../hooks/useGameInput';
import { useScope } from '../../input';

interface QuickJumpOverlayProps {
  isOpen: boolean;
  onClose: () => void;
  searchQuery: string;
  onSearchChange: (query: string) => void;
  onSelectLetter: (letter: string) => void;
  totalMatches: number;
}

const ALPHABET = ['ALL', ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split(''), '#'];

export const QuickJumpOverlay: React.FC<QuickJumpOverlayProps> = ({
  isOpen,
  onClose,
  searchQuery,
  onSearchChange,
  onSelectLetter,
  totalMatches,
}) => {
  const inputRef = useRef<HTMLInputElement>(null);
  const [selectedLetterIdx, setSelectedLetterIdx] = useState(0);

  useScope('quick-jump', isOpen);

  useEffect(() => {
    if (isOpen) {
      setTimeout(() => inputRef.current?.focus(), 80);
    }
  }, [isOpen]);

  useGameInput({
    enabled: isOpen,
    onNavigate: (dir) => {
      if (dir === 'left') {
        setSelectedLetterIdx((prev) => Math.max(0, prev - 1));
      } else if (dir === 'right') {
        setSelectedLetterIdx((prev) => Math.min(ALPHABET.length - 1, prev + 1));
      }
    },
    onConfirm: () => {
      const letter = ALPHABET[selectedLetterIdx];
      if (letter === 'ALL') {
        onSearchChange('');
      } else {
        onSelectLetter(letter);
      }
      onClose();
    },
    onCancel: () => {
      onClose();
    },
  });

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 bg-[#07051C]/90 backdrop-blur-3xl z-50 flex items-center justify-center p-6 select-none animate-in fade-in duration-200">
      <div className="w-full max-w-2xl bg-[#120D3E]/95 border-2 border-white/20 rounded-3xl p-8 shadow-[0_20px_70px_rgba(0,0,0,0.9)] space-y-6">
        {/* Header */}
        <div className="flex items-center justify-between pb-4 border-b border-white/10">
          <div className="flex items-center space-x-3">
            <div className="p-2.5 rounded-2xl bg-cyan-500/20 text-cyan-400">
              <Search className="w-6 h-6" />
            </div>
            <div>
              <h2 className="text-xl font-black text-white uppercase tracking-wider">
                Quick Track Jump & Search
              </h2>
              <p className="text-xs text-slate-400 mt-0.5">
                Type with keyboard or use controller D-Pad to scrub letters
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-2 rounded-xl bg-white/5 hover:bg-white/10 text-slate-400 hover:text-white transition-colors cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Text Input */}
        <div className="relative">
          <input
            ref={inputRef}
            type="text"
            placeholder="Search by artist or track title..."
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' || e.key === 'Escape') {
                e.preventDefault();
                onClose();
              }
            }}
            className="w-full px-5 py-4 rounded-2xl bg-black/60 border-2 border-white/15 text-white text-lg font-bold placeholder:text-slate-500 focus:outline-none focus:border-cyan-400 focus:ring-4 focus:ring-cyan-500/20"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => onSearchChange('')}
              className="absolute right-4 top-1/2 -translate-y-1/2 p-1.5 rounded-lg bg-white/10 text-slate-300 hover:text-white"
            >
              <X className="w-4 h-4" />
            </button>
          )}
        </div>

        {/* A-Z Controller Scrubber Ribbon */}
        <div className="space-y-2">
          <span className="text-xs font-bold uppercase tracking-wider text-slate-400 block">
            Alphabet Scrubber (D-Pad Left / Right)
          </span>
          <div className="flex items-center justify-between bg-[#18124C]/80 p-2 rounded-2xl border border-white/10 overflow-x-auto scrollbar-none gap-1">
            {ALPHABET.map((letter, idx) => {
              const isSelected = idx === selectedLetterIdx;
              return (
                <button
                  key={letter}
                  type="button"
                  onClick={() => {
                    setSelectedLetterIdx(idx);
                    if (letter === 'ALL') {
                      onSearchChange('');
                    } else {
                      onSelectLetter(letter);
                    }
                    onClose();
                  }}
                  className={`px-3 py-2 rounded-xl text-xs font-black transition-all cursor-pointer ${
                    isSelected
                      ? 'bg-cyan-500 text-black shadow-[0_0_15px_#06B6D4] scale-110'
                      : 'text-slate-400 hover:text-white hover:bg-white/10'
                  }`}
                >
                  {letter}
                </button>
              );
            })}
          </div>
        </div>

        {/* Footer Meta & Confirmation */}
        <div className="flex items-center justify-between pt-3 border-t border-white/10">
          <span className="text-sm font-mono font-bold text-cyan-400">
            {totalMatches} {totalMatches === 1 ? 'Track' : 'Tracks'} Matched
          </span>
          <button
            type="button"
            onClick={onClose}
            className="px-6 py-2.5 rounded-xl bg-gradient-to-r from-cyan-500 to-indigo-600 hover:from-cyan-400 hover:to-indigo-500 text-white font-extrabold text-xs uppercase tracking-wider shadow-lg cursor-pointer"
          >
            Apply & Close (Enter / A)
          </button>
        </div>
      </div>
    </div>
  );
};
