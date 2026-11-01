import React from 'react';
import {
  Sparkles,
  Flame,
  History,
  Trophy,
  Users,
  Music,
  Mic,
  Search,
  Sliders,
} from 'lucide-react';
import { useActiveInputType } from '../../hooks/useGameInput';
import { gameSound } from '../../audio/gameAudio';
import { MicConfig } from '../../types';

export type PrimarySortMode = 'recommended' | 'title' | 'artist' | 'year' | 'genre';
export type SubCategoryFilter = 'for_you' | 'to_begin' | 'timeless' | 'local_top' | 'duets' | 'all';
export type NavZone = 'carousel' | 'group_headers' | 'sub_filters' | 'primary_sorts';

interface TopGameBarProps {
  primarySort: PrimarySortMode;
  onSelectPrimarySort: (sort: PrimarySortMode) => void;
  subFilter: SubCategoryFilter;
  onSelectSubFilter: (filter: SubCategoryFilter) => void;
  mics?: MicConfig[];
  onOpenSettings: () => void;
  onOpenSearch?: () => void;
  focusedZone?: NavZone;
  focusedPrimaryIdx?: number;
  focusedSubIdx?: number;
}

export const TopGameBar: React.FC<TopGameBarProps> = ({
  primarySort,
  onSelectPrimarySort,
  subFilter,
  onSelectSubFilter,
  onOpenSettings,
  onOpenSearch,
  focusedZone = 'carousel',
  focusedPrimaryIdx = 0,
  focusedSubIdx = 0,
}) => {
  const inputType = useActiveInputType();

  const primarySorts: { id: PrimarySortMode; label: string }[] = [
    { id: 'recommended', label: 'RECOMMENDED' },
    { id: 'title', label: 'TITLE' },
    { id: 'artist', label: 'ARTIST' },
    { id: 'year', label: 'YEAR' },
    { id: 'genre', label: 'GENRE' },
  ];

  const subFilters: { id: SubCategoryFilter; label: string; icon: React.ReactNode }[] = [
    { id: 'for_you', label: 'For you', icon: <Sparkles className="w-3.5 h-3.5 text-cyan-400" /> },
    { id: 'to_begin', label: 'To begin', icon: <Flame className="w-3.5 h-3.5 text-amber-400" /> },
    { id: 'timeless', label: 'Timeless', icon: <History className="w-3.5 h-3.5 text-violet-400" /> },
    { id: 'local_top', label: 'Local Top', icon: <Trophy className="w-3.5 h-3.5 text-amber-300" /> },
    { id: 'duets', label: 'Duet Battles', icon: <Users className="w-3.5 h-3.5 text-pink-400" /> },
    { id: 'all', label: 'All songs', icon: <Music className="w-3.5 h-3.5 text-indigo-400" /> },
  ];

  return (
    <header className="relative z-30 pt-6 pb-2 px-10 flex flex-col items-center justify-between select-none">
      <div className="w-full flex items-center justify-between">
        {/* 1. Left: Authentic Brand Identity */}
        <div className="flex items-center space-x-2.5 min-w-[200px]">
          <div className="w-7 h-7 rounded-xl bg-cyan-400 text-slate-950 flex items-center justify-center shadow-[0_0_15px_rgba(34,211,238,0.4)]">
            <Mic className="w-4 h-4 text-slate-950" />
          </div>
          <span className="text-base sm:text-lg font-black tracking-[0.16em] text-white/95 uppercase font-sans">
            AuraKaraoke
          </span>
        </div>

        {/* 2. Center: Tier 1 Sorting Navigation (L1 / R1) */}
        <div className="flex items-center space-x-3">
          <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/15 text-[10px] font-mono font-bold text-white/80 shadow-sm">
            {inputType === 'gamepad' ? 'L1' : 'Q'}
          </span>

          <nav className="flex items-center space-x-2">
            {primarySorts.map((sort, idx) => {
              const isSelected = primarySort === sort.id;
              const isNavFocused = focusedZone === 'primary_sorts' && focusedPrimaryIdx === idx;
              return (
                <button
                  key={sort.id}
                  type="button"
                  onClick={() => {
                    gameSound.playTabSwitch();
                    onSelectPrimarySort(sort.id);
                  }}
                  className={`px-5 py-1 rounded-full text-xs font-black uppercase tracking-wider transition-all duration-150 cursor-pointer ${
                    isNavFocused
                      ? 'ring-2 ring-cyan-400 bg-white/25 text-white scale-105 shadow-[0_0_18px_rgba(34,211,238,0.6)]'
                      : isSelected
                      ? 'bg-white/15 text-white border border-white/50 shadow-[0_0_15px_rgba(255,255,255,0.2)]'
                      : 'text-white/45 hover:text-white/90 hover:bg-white/5'
                  }`}
                >
                  {sort.label}
                </button>
              );
            })}
          </nav>

          <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/15 text-[10px] font-mono font-bold text-white/80 shadow-sm">
            {inputType === 'gamepad' ? 'R1' : 'E'}
          </span>
        </div>

        {/* 3. Right: Search & Settings */}
        <div className="flex items-center justify-end space-x-2.5 min-w-[200px]">
          {onOpenSearch && (
            <button
              type="button"
              onClick={() => {
                gameSound.playConfirm();
                onOpenSearch();
              }}
              className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-full border transition-all text-xs font-bold shadow-sm cursor-pointer ${
                focusedZone === 'primary_sorts' && focusedPrimaryIdx === 5
                  ? 'ring-2 ring-cyan-400 bg-white/25 text-white scale-105 border-cyan-400 shadow-[0_0_18px_rgba(34,211,238,0.6)]'
                  : 'bg-white/10 hover:bg-white/15 border-white/15 text-white/80 hover:text-white'
              }`}
              title="Search Tracks (/)"
            >
              <Search className="w-3.5 h-3.5 text-cyan-400" />
              <span className="uppercase text-[10px] tracking-wider">Search</span>
              <span className="px-1.5 py-0.2 rounded bg-white/10 text-[9px] font-mono text-white/60">/</span>
            </button>
          )}

          {/* Explicit Settings Button */}
          <button
            type="button"
            onClick={() => {
              gameSound.playConfirm();
              onOpenSettings();
            }}
            className={`flex items-center space-x-1.5 px-3 py-1.5 rounded-full border transition-all text-xs font-bold shadow-sm cursor-pointer ${
              focusedZone === 'primary_sorts' && focusedPrimaryIdx === 6
                ? 'ring-2 ring-cyan-400 bg-white/25 text-white scale-105 border-cyan-400 shadow-[0_0_18px_rgba(34,211,238,0.6)]'
                : 'bg-white/10 hover:bg-white/15 border-white/15 text-white/80 hover:text-white'
            }`}
            title="System Settings (Start / F1)"
          >
            <Sliders className="w-3.5 h-3.5 text-violet-400" />
            <span className="uppercase text-[10px] tracking-wider">Settings</span>
            <span className="px-1.5 py-0.2 rounded bg-white/10 text-[9px] font-mono text-white/60">F1</span>
          </button>
        </div>
      </div>

      {/* Center Row 2: Sub-Categories / Playlists (L2 / R2) */}
      <div className="flex items-center space-x-3 mt-3.5">
        <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/15 text-[10px] font-mono font-bold text-white/80 shadow-sm">
          {inputType === 'gamepad' ? 'L2' : '1'}
        </span>

        <div className="flex items-center space-x-1.5">
          {subFilters.map((sub, idx) => {
            const isSelected = subFilter === sub.id;
            const isNavFocused = focusedZone === 'sub_filters' && focusedSubIdx === idx;
            return (
              <button
                key={sub.id}
                type="button"
                onClick={() => {
                  gameSound.playTabSwitch();
                  onSelectSubFilter(sub.id);
                }}
                className={`flex items-center space-x-2 px-4 py-1.5 rounded-full text-xs font-bold transition-all duration-150 cursor-pointer ${
                  isNavFocused
                    ? 'ring-2 ring-cyan-400 bg-white/25 text-white scale-105 shadow-[0_0_18px_rgba(34,211,238,0.6)]'
                    : isSelected
                    ? 'bg-white/20 text-white shadow-md border border-white/30'
                    : 'text-white/55 hover:text-white hover:bg-white/5'
                }`}
              >
                <span className="opacity-95">{sub.icon}</span>
                <span className="tracking-wide">{sub.label}</span>
              </button>
            );
          })}
        </div>

        <span className="px-2.5 py-0.5 rounded-full bg-white/10 border border-white/15 text-[10px] font-mono font-bold text-white/80 shadow-sm">
          {inputType === 'gamepad' ? 'R2' : '2'}
        </span>
      </div>
    </header>
  );
};
