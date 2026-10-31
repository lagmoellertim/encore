import React from 'react';
import { Mic, MicOff, Music, Download, Settings, Sparkles } from 'lucide-react';
import { PitchResult } from '../types';

interface NavbarProps {
  activeTab: 'library' | 'downloader';
  onSelectTab: (tab: 'library' | 'downloader') => void;
  onOpenSettings: () => void;
  micActive: boolean;
  onToggleMic: () => void;
  latestPitch: PitchResult | null;
}

export const Navbar: React.FC<NavbarProps> = ({
  activeTab,
  onSelectTab,
  onOpenSettings,
  micActive,
  onToggleMic,
  latestPitch,
}) => {
  return (
    <header className="h-16 border-b border-aura-border bg-aura-bg/80 backdrop-blur-md px-6 flex items-center justify-between z-30 select-none">
      {/* Brand Logo */}
      <div className="flex items-center space-x-3 cursor-pointer" onClick={() => onSelectTab('library')}>
        <div className="w-10 h-10 rounded-xl bg-gradient-to-tr from-aura-accent to-aura-accentPink flex items-center justify-center shadow-lg shadow-aura-accent/25">
          <Sparkles className="w-5 h-5 text-white" />
        </div>
        <div>
          <h1 className="text-lg font-extrabold tracking-tight bg-gradient-to-r from-white via-slate-200 to-aura-accent text-transparent bg-clip-text">
            AuraKaraoke
          </h1>
          <p className="text-[10px] uppercase font-bold tracking-widest text-slate-400">Next-Gen Rhythm Game</p>
        </div>
      </div>

      {/* Center Navigation Tabs */}
      <nav className="flex items-center space-x-1 bg-aura-card/60 border border-aura-border/80 p-1 rounded-xl">
        <button
          onClick={() => onSelectTab('library')}
          className={`flex items-center space-x-2 px-4 py-2 rounded-lg text-sm font-semibold transition-all ${
            activeTab === 'library'
              ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/30'
              : 'text-slate-400 hover:text-white hover:bg-white/5'
          }`}
        >
          <Music className="w-4 h-4" />
          <span>Library</span>
        </button>

        <button
          onClick={() => onSelectTab('downloader')}
          className={`flex items-center space-x-2 px-4 py-2 rounded-lg text-sm font-semibold transition-all ${
            activeTab === 'downloader'
              ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/30'
              : 'text-slate-400 hover:text-white hover:bg-white/5'
          }`}
        >
          <Download className="w-4 h-4" />
          <span>Get Songs & Plugins</span>
        </button>
      </nav>

      {/* Right Controls: Mic status, Settings */}
      <div className="flex items-center space-x-3">
        {/* Live Pitch Badge */}
        {micActive && latestPitch && (
          <div className="flex items-center space-x-2 bg-aura-card border border-aura-border px-3 py-1.5 rounded-lg text-xs font-mono">
            <span className="w-2 h-2 rounded-full bg-aura-hit animate-pulse"></span>
            <span className="font-bold text-aura-accentCyan">{latestPitch.note_name}</span>
            <span className="text-slate-400">{Math.round(latestPitch.frequency)} Hz</span>
          </div>
        )}

        {/* Microphone Toggle Button */}
        <button
          onClick={onToggleMic}
          className={`flex items-center space-x-2 px-3.5 py-2 rounded-xl text-xs font-bold transition-all border ${
            micActive
              ? 'bg-aura-hit/15 border-aura-hit/40 text-aura-hit hover:bg-aura-hit/25'
              : 'bg-aura-card border-aura-border text-slate-400 hover:text-white hover:border-slate-600'
          }`}
        >
          {micActive ? <Mic className="w-4 h-4" /> : <MicOff className="w-4 h-4 text-slate-500" />}
          <span>{micActive ? 'Mic Active' : 'Mic Off'}</span>
        </button>

        {/* Settings Button */}
        <button
          onClick={onOpenSettings}
          className="p-2.5 rounded-xl bg-aura-card border border-aura-border text-slate-400 hover:text-white hover:border-slate-600 transition-all"
          title="Settings"
        >
          <Settings className="w-4 h-4" />
        </button>
      </div>
    </header>
  );
};
