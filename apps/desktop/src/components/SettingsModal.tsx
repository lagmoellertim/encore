import React, { useState, useEffect } from 'react';
import { X, Mic, Sliders, FolderOpen, Trash2, Plus, RefreshCw, Users, Volume2 } from 'lucide-react';
import { AudioDeviceInfo, ChannelRoute, PitchResult } from '../types';
import {
  fetchAudioDevices,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  openFolderDialog,
} from '../services/api';
import { ControllerHints, ControllerHintItem } from './ControllerHints';
import { useGameInput } from '../hooks/useGameInput';

interface SettingsModalProps {
  isOpen: boolean;
  onClose: () => void;
  // Player 1
  p1Mic: string;
  onSelectP1Mic: (mic: string) => void;
  p1Channel: ChannelRoute;
  onSelectP1Channel: (route: ChannelRoute) => void;
  // Player 2
  p2Mic: string;
  onSelectP2Mic: (mic: string) => void;
  p2Channel: ChannelRoute;
  onSelectP2Channel: (route: ChannelRoute) => void;
  // General
  latencyOffset: number;
  onChangeLatency: (ms: number) => void;
  octaveTolerance: boolean;
  onToggleOctaveTolerance: (enabled: boolean) => void;
  latestPitch: PitchResult | null;
  onLibraryUpdated: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  isOpen,
  onClose,
  p1Mic,
  onSelectP1Mic,
  p1Channel,
  onSelectP1Channel,
  p2Mic,
  onSelectP2Mic,
  p2Channel,
  onSelectP2Channel,
  latencyOffset,
  onChangeLatency,
  octaveTolerance,
  onToggleOctaveTolerance,
  latestPitch,
  onLibraryUpdated,
}) => {
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [loadingDevices, setLoadingDevices] = useState(false);
  const [libraryFolders, setLibraryFolders] = useState<string[]>([]);
  const [activeTab, setActiveTab] = useState<'audio' | 'library'>('audio');

  useEffect(() => {
    if (isOpen) {
      loadDevices();
      loadFolders();
    }
  }, [isOpen]);

  const loadDevices = async () => {
    setLoadingDevices(true);
    try {
      const list = await fetchAudioDevices();
      setDevices(list);
      if (!p1Mic && list.length > 0) {
        onSelectP1Mic(list[0].name);
      }
      if (!p2Mic && list.length > 0) {
        onSelectP2Mic(list[list.length > 1 ? 1 : 0].name);
      }
    } catch (e) {
      console.error('Error fetching audio devices:', e);
    } finally {
      setLoadingDevices(false);
    }
  };

  const loadFolders = async () => {
    try {
      const folders = await getLibraryFolders();
      setLibraryFolders(folders);
    } catch (e) {
      console.error('Error fetching library folders:', e);
    }
  };

  const handleAddFolder = async () => {
    try {
      const folder = await openFolderDialog();
      if (folder) {
        await addLibraryFolder(folder);
        await loadFolders();
        onLibraryUpdated();
      }
    } catch (e) {
      console.error('Error adding folder:', e);
    }
  };

  const handleRemoveFolder = async (folder: string) => {
    try {
      await removeLibraryFolder(folder);
      await loadFolders();
      onLibraryUpdated();
    } catch (e) {
      console.error('Error removing folder:', e);
    }
  };

  useGameInput({
    enabled: isOpen,
    onCancel: onClose,
    onPrevTab: () => setActiveTab('audio'),
    onNextTab: () => setActiveTab('library'),
    onNavigate: (dir) => {
      if (activeTab === 'audio') {
        if (dir === 'left') onChangeLatency(Math.max(latencyOffset - 10, -200));
        if (dir === 'right') onChangeLatency(Math.min(latencyOffset + 10, 200));
        if (dir === 'up' || dir === 'down') onToggleOctaveTolerance(!octaveTolerance);
      }
    },
    onConfirm: onClose,
  });

  const settingsHints: ControllerHintItem[] = [
    { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Done' },
    { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Close' },
    { gamepadBtn: 'LB', keyboardKey: 'Q', label: 'Audio Tab' },
    { gamepadBtn: 'RB', keyboardKey: 'E', label: 'Folders Tab' },
    { gamepadBtn: 'D-Pad', keyboardKey: '←/→', label: 'Adjust Latency' },
  ];

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-sm flex items-center justify-center p-4 select-none">
      <div className="bg-aura-card border border-aura-border rounded-3xl max-w-2xl w-full p-8 relative shadow-2xl animate-in fade-in zoom-in-95 duration-200 max-h-[90vh] flex flex-col">
        {/* Header */}
        <div className="flex items-center justify-between pb-5 border-b border-aura-border mb-6">
          <div className="flex items-center space-x-3">
            <div className="w-10 h-10 rounded-xl bg-aura-accent/20 border border-aura-accent/30 flex items-center justify-center text-aura-accent">
              <Sliders className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-xl font-bold text-white">Settings & Configuration</h2>
              <p className="text-xs text-slate-400">Microphones, multiplayer channels & song libraries</p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-xl text-slate-400 hover:text-white hover:bg-white/5 transition-all"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Navigation Tabs */}
        <div className="flex space-x-2 mb-6 border-b border-aura-border/60 pb-3">
          <button
            onClick={() => setActiveTab('audio')}
            className={`px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center space-x-2 ${
              activeTab === 'audio'
                ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/25'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            <Mic className="w-4 h-4" />
            <span>Audio & Players Setup</span>
          </button>

          <button
            onClick={() => setActiveTab('library')}
            className={`px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center space-x-2 ${
              activeTab === 'library'
                ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/25'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            <FolderOpen className="w-4 h-4" />
            <span>Song Library Folders ({libraryFolders.length})</span>
          </button>
        </div>

        {/* Content Body */}
        <div className="flex-1 overflow-y-auto pr-2 space-y-6">
          {activeTab === 'audio' ? (
            <>
              {/* Player 1 Microphone */}
              <div className="bg-aura-bg/70 border border-cyan-500/30 p-5 rounded-2xl">
                <div className="flex items-center justify-between mb-3">
                  <span className="text-xs font-black uppercase tracking-wider text-cyan-400 flex items-center space-x-2">
                    <Mic className="w-4 h-4" />
                    <span>Player 1 Microphone (Cyan)</span>
                  </span>
                  <span className="text-[10px] text-slate-400 font-mono">Channel routing supported</span>
                </div>

                <div className="grid grid-cols-3 gap-3">
                  <div className="col-span-2">
                    <select
                      value={p1Mic}
                      onChange={(e) => onSelectP1Mic(e.target.value)}
                      className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2.5 text-xs text-white focus:outline-none focus:border-cyan-400"
                    >
                      {devices.map((device) => (
                        <option key={device.id} value={device.name}>
                          {device.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <select
                      value={p1Channel}
                      onChange={(e) => onSelectP1Channel(e.target.value as ChannelRoute)}
                      className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2.5 text-xs text-white focus:outline-none focus:border-cyan-400"
                    >
                      <option value="All">All Channels</option>
                      <option value="LeftOnly">Left Channel (SingStar 1)</option>
                      <option value="RightOnly">Right Channel (SingStar 2)</option>
                    </select>
                  </div>
                </div>
              </div>

              {/* Player 2 Microphone */}
              <div className="bg-aura-bg/70 border border-pink-500/30 p-5 rounded-2xl">
                <div className="flex items-center justify-between mb-3">
                  <span className="text-xs font-black uppercase tracking-wider text-pink-400 flex items-center space-x-2">
                    <Mic className="w-4 h-4" />
                    <span>Player 2 Microphone (Pink)</span>
                  </span>
                  <span className="text-[10px] text-slate-400 font-mono">Head-to-head or duet mic</span>
                </div>

                <div className="grid grid-cols-3 gap-3">
                  <div className="col-span-2">
                    <select
                      value={p2Mic}
                      onChange={(e) => onSelectP2Mic(e.target.value)}
                      className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2.5 text-xs text-white focus:outline-none focus:border-pink-400"
                    >
                      {devices.map((device) => (
                        <option key={device.id} value={device.name}>
                          {device.name}
                        </option>
                      ))}
                    </select>
                  </div>
                  <div>
                    <select
                      value={p2Channel}
                      onChange={(e) => onSelectP2Channel(e.target.value as ChannelRoute)}
                      className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2.5 text-xs text-white focus:outline-none focus:border-pink-400"
                    >
                      <option value="All">All Channels</option>
                      <option value="LeftOnly">Left Channel (SingStar 1)</option>
                      <option value="RightOnly">Right Channel (SingStar 2)</option>
                    </select>
                  </div>
                </div>
              </div>

              {/* Live Pitch Calibration Monitor */}
              <div className="bg-aura-bg/80 border border-aura-border rounded-2xl p-4">
                <span className="text-[11px] font-bold uppercase tracking-wider text-slate-400 block mb-2">
                  Live Voice Pitch Monitor (McLeod Pitch Method)
                </span>
                {latestPitch ? (
                  <div className="flex items-center justify-between">
                    <div>
                      <div className="text-2xl font-black font-mono text-aura-accentCyan">
                        {latestPitch.note_name}
                      </div>
                      <div className="text-xs text-slate-400 font-mono">
                        {Math.round(latestPitch.frequency)} Hz • Clarity: {Math.round(latestPitch.clarity * 100)}%
                      </div>
                    </div>
                    <div className="text-right">
                      <div className="text-xs font-mono font-bold text-aura-hit">
                        {latestPitch.cents_offset > 0 ? '+' : ''}
                        {Math.round(latestPitch.cents_offset)} cents
                      </div>
                    </div>
                  </div>
                ) : (
                  <div className="text-xs text-slate-500 italic py-1">
                    Sing into either microphone to verify pitch tracking...
                  </div>
                )}
              </div>

              {/* Latency & Octave */}
              <div className="space-y-4 pt-2">
                <div>
                  <div className="flex items-center justify-between mb-2">
                    <label className="text-xs font-bold uppercase tracking-wider text-slate-300">
                      Audio Hardware Latency Offset
                    </label>
                    <span className="text-xs font-mono font-bold text-aura-accent">{latencyOffset} ms</span>
                  </div>
                  <input
                    type="range"
                    min="-100"
                    max="300"
                    step="5"
                    value={latencyOffset}
                    onChange={(e) => onChangeLatency(parseInt(e.target.value, 10))}
                    className="w-full accent-aura-accent cursor-pointer"
                  />
                </div>

                <div className="flex items-center justify-between p-4 bg-aura-bg/60 border border-aura-border rounded-2xl">
                  <div>
                    <div className="text-sm font-bold text-white">Octave Tolerance</div>
                    <div className="text-xs text-slate-400 mt-0.5">
                      Singers can sing 1 octave higher or lower comfortably without score penalty.
                    </div>
                  </div>
                  <button
                    onClick={() => onToggleOctaveTolerance(!octaveTolerance)}
                    className={`w-12 h-6 rounded-full transition-colors relative ${
                      octaveTolerance ? 'bg-aura-accent' : 'bg-aura-border'
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform absolute top-1 ${
                        octaveTolerance ? 'left-7' : 'left-1'
                      }`}
                    />
                  </button>
                </div>
              </div>
            </>
          ) : (
            /* Library Management Tab */
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-sm font-bold text-white">Scanned UltraStar Directories</h3>
                  <p className="text-xs text-slate-400">
                    AuraKaraoke scans all subfolders in these directories for songs.
                  </p>
                </div>
                <button
                  onClick={handleAddFolder}
                  className="px-4 py-2 rounded-xl bg-aura-accent text-white font-bold text-xs flex items-center space-x-2 shadow-md shadow-aura-accent/25 hover:opacity-95 transition-all"
                >
                  <Plus className="w-4 h-4" />
                  <span>Add Songs Folder...</span>
                </button>
              </div>

              <div className="space-y-2 mt-4">
                {libraryFolders.map((folder) => (
                  <div
                    key={folder}
                    className="p-3.5 bg-aura-bg/80 border border-aura-border rounded-2xl flex items-center justify-between"
                  >
                    <div className="flex items-center space-x-3 overflow-hidden">
                      <FolderOpen className="w-5 h-5 text-aura-accent flex-shrink-0" />
                      <span className="text-xs font-mono text-slate-200 truncate">{folder}</span>
                    </div>
                    {libraryFolders.length > 1 && (
                      <button
                        onClick={() => handleRemoveFolder(folder)}
                        className="p-2 text-slate-500 hover:text-red-400 hover:bg-red-500/10 rounded-lg transition-colors flex-shrink-0"
                        title="Remove folder from library"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="mt-6 pt-4 border-t border-aura-border flex items-center justify-between">
          <ControllerHints hints={settingsHints} />
          <button
            onClick={onClose}
            className="px-6 py-2.5 rounded-xl bg-aura-accent text-white font-bold text-sm shadow-md shadow-aura-accent/25 hover:opacity-95 transition-all"
          >
            Save & Done
          </button>
        </div>
      </div>
    </div>
  );
};
