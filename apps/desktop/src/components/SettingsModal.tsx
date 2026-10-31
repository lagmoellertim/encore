import React, { useState, useEffect, useRef } from 'react';
import { X, Mic, FolderOpen, Trash2, Plus, Volume2, Users, Sliders, Check, Music, Sparkles, ShieldCheck, Activity, Radio } from 'lucide-react';
import { AudioDeviceInfo, MicConfig, PlayerConfig, PitchResult, EchoCancellerConfig, EchoCalibrationResult } from '../types';
import {
  fetchAudioDevices,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  openFolderDialog,
  startIndividualMic,
  getEchoCancellationSettings,
  setEchoCancellationSettings,
  runRoomEchoCalibration,
} from '../services/api';
import { ControllerHints, ControllerHintItem } from './ControllerHints';
import { useGameInput } from '../hooks/useGameInput';

export const MIC_COLOR_PRESETS = [
  { name: 'Cyan', hex: '#06B6D4', glow: 'shadow-[0_0_12px_#06B6D4]' },
  { name: 'Pink', hex: '#EC4899', glow: 'shadow-[0_0_12px_#EC4899]' },
  { name: 'Emerald', hex: '#10B981', glow: 'shadow-[0_0_12px_#10B981]' },
  { name: 'Amber', hex: '#F59E0B', glow: 'shadow-[0_0_12px_#F59E0B]' },
  { name: 'Purple', hex: '#8B5CF6', glow: 'shadow-[0_0_12px_#8B5CF6]' },
  { name: 'Sky', hex: '#38BDF8', glow: 'shadow-[0_0_12px_#38BDF8]' },
  { name: 'Orange', hex: '#F97316', glow: 'shadow-[0_0_12px_#F97316]' },
  { name: 'Rose', hex: '#F43F5E', glow: 'shadow-[0_0_12px_#F43F5E]' },
];

interface SettingsModalProps {
  isOpen: boolean;
  onClose: () => void;
  mics: MicConfig[];
  onChangeMics: (mics: MicConfig[]) => void;
  players: PlayerConfig[];
  onChangePlayers: (players: PlayerConfig[]) => void;
  latencyOffset: number;
  onChangeLatency: (ms: number) => void;
  octaveTolerance: boolean;
  onToggleOctaveTolerance: (enabled: boolean) => void;
  onLibraryUpdated: () => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  isOpen,
  onClose,
  mics,
  onChangeMics,
  players,
  onChangePlayers,
  latencyOffset,
  onChangeLatency,
  octaveTolerance,
  onToggleOctaveTolerance,
  onLibraryUpdated,
}) => {
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [loadingDevices, setLoadingDevices] = useState(false);
  const [libraryFolders, setLibraryFolders] = useState<string[]>([]);
  const [activeTab, setActiveTab] = useState<'mics' | 'players' | 'library'>('mics');

  // Real-time testing pitches keyed by mic id
  const [testingMicId, setTestingMicId] = useState<string | null>(null);
  const [livePitch, setLivePitch] = useState<PitchResult | null>(null);
  const activeTestCleanupRef = useRef<(() => void) | null>(null);

  // Acoustic Echo Cancellation & Speaker Bleed Compensation
  const [echoConfig, setEchoConfig] = useState<EchoCancellerConfig>({
    enabled: true,
    aggressiveness: 1.0,
    dynamic_gate_coupling: 0.35,
  });
  const [calibrationResult, setCalibrationResult] = useState<EchoCalibrationResult | null>(null);
  const [isCalibrating, setIsCalibrating] = useState(false);

  useEffect(() => {
    if (isOpen) {
      loadDevices();
      loadFolders();
      getEchoCancellationSettings().then(setEchoConfig).catch(console.warn);
    } else {
      stopTestingMic();
    }
  }, [isOpen]);

  const handleUpdateEchoConfig = async (patch: Partial<EchoCancellerConfig>) => {
    const next = { ...echoConfig, ...patch };
    setEchoConfig(next);
    await setEchoCancellationSettings(next);
  };

  const handleRunCalibration = async () => {
    setIsCalibrating(true);
    try {
      const res = await runRoomEchoCalibration(testingMicId || undefined);
      setCalibrationResult(res);
      const nextConfig: EchoCancellerConfig = {
        ...echoConfig,
        manual_delay_ms: Math.round(res.delay_ms * 10) / 10,
        dynamic_gate_coupling: Math.round(res.coupling_ratio * 100) / 100,
      };
      setEchoConfig(nextConfig);
      await setEchoCancellationSettings(nextConfig);
    } catch (e) {
      console.warn('Echo calibration failed:', e);
    } finally {
      setIsCalibrating(false);
    }
  };

  const stopTestingMic = () => {
    if (activeTestCleanupRef.current) {
      activeTestCleanupRef.current();
      activeTestCleanupRef.current = null;
    }
    setTestingMicId(null);
    setLivePitch(null);
  };

  const toggleTestMic = async (mic: MicConfig) => {
    if (testingMicId === mic.id) {
      stopTestingMic();
      return;
    }

    stopTestingMic();
    setTestingMicId(mic.id);

    const cleanup = await startIndividualMic(
      mic.id,
      mic.deviceId || undefined,
      mic.channel,
      (pitch) => {
        setLivePitch(pitch);
      }
    );
    activeTestCleanupRef.current = cleanup;
  };

  const loadDevices = async () => {
    setLoadingDevices(true);
    try {
      const list = await fetchAudioDevices();
      setDevices(list);

      // Auto-assign default interface to mics that don't have one selected yet
      if (list.length > 0) {
        let changed = false;
        const updated = mics.map((m, idx) => {
          if (!m.deviceId) {
            changed = true;
            const targetDev = list[idx % list.length];
            return {
              ...m,
              deviceId: targetDev.id,
              deviceName: targetDev.display_name,
            };
          }
          return m;
        });
        if (changed) {
          onChangeMics(updated);
        }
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

  // --- Microphone Management ---
  const handleAddMic = () => {
    const nextIdx = mics.length + 1;
    const defaultColor = MIC_COLOR_PRESETS[(nextIdx - 1) % MIC_COLOR_PRESETS.length].hex;
    const defaultDev = devices[0];
    const newMic: MicConfig = {
      id: `mic-${Date.now()}`,
      name: `Microphone ${nextIdx}`,
      deviceId: defaultDev ? defaultDev.id : '',
      deviceName: defaultDev ? defaultDev.display_name : 'Default Interface',
      channel: nextIdx <= (defaultDev?.max_channels || 2) ? nextIdx : 1,
      color: defaultColor,
    };
    onChangeMics([...mics, newMic]);
  };

  const handleUpdateMic = (id: string, updates: Partial<MicConfig>) => {
    onChangeMics(
      mics.map((m) => {
        if (m.id === id) {
          const next = { ...m, ...updates };
          // If deviceId changed, sync deviceName
          if (updates.deviceId !== undefined) {
            const dev = devices.find((d) => d.id === updates.deviceId);
            if (dev) {
              next.deviceName = dev.display_name;
            }
          }
          return next;
        }
        return m;
      })
    );
  };

  const handleDeleteMic = (id: string) => {
    if (mics.length <= 1) return;
    if (testingMicId === id) stopTestingMic();
    onChangeMics(mics.filter((m) => m.id !== id));
  };

  // --- Player Management ---
  const handleAddPlayer = () => {
    const nextIdx = players.length + 1;
    const assignedMic = mics[(nextIdx - 1) % mics.length]?.id || mics[0]?.id || '';
    const newPlayer: PlayerConfig = {
      id: `player-${Date.now()}`,
      name: `Player ${nextIdx}`,
      assignedMicId: assignedMic,
    };
    onChangePlayers([...players, newPlayer]);
  };

  const handleUpdatePlayer = (id: string | number, updates: Partial<PlayerConfig>) => {
    onChangePlayers(
      players.map((p) => (p.id === id ? { ...p, ...updates } : p))
    );
  };

  const handleDeletePlayer = (id: string | number) => {
    if (players.length <= 1) return;
    onChangePlayers(players.filter((p) => p.id !== id));
  };

  useGameInput({
    enabled: isOpen,
    onCancel: onClose,
    onPrevTab: () => {
      if (activeTab === 'library') setActiveTab('players');
      else if (activeTab === 'players') setActiveTab('mics');
    },
    onNextTab: () => {
      if (activeTab === 'mics') setActiveTab('players');
      else if (activeTab === 'players') setActiveTab('library');
    },
    onNavigate: (dir) => {
      if (dir === 'left') onChangeLatency(Math.max(latencyOffset - 10, -200));
      if (dir === 'right') onChangeLatency(Math.min(latencyOffset + 10, 200));
      if (dir === 'up' || dir === 'down') onToggleOctaveTolerance(!octaveTolerance);
    },
    onConfirm: onClose,
  });

  const settingsHints: ControllerHintItem[] = [
    { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Done' },
    { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Close' },
    { gamepadBtn: 'LB', keyboardKey: 'Q', label: 'Prev Tab' },
    { gamepadBtn: 'RB', keyboardKey: 'E', label: 'Next Tab' },
  ];

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/85 backdrop-blur-md animate-in fade-in duration-200">
      <div className="bg-aura-card border border-aura-border w-full max-w-4xl rounded-3xl p-6 shadow-2xl flex flex-col max-h-[90vh] overflow-hidden">
        {/* Header */}
        <div className="flex items-center justify-between pb-4 border-b border-aura-border">
          <div className="flex items-center space-x-3">
            <div className="w-10 h-10 rounded-2xl bg-aura-accent/20 border border-aura-accent/30 flex items-center justify-center text-aura-accent">
              <Sliders className="w-5 h-5" />
            </div>
            <div>
              <h2 className="text-xl font-black text-white tracking-wide">Settings & Hardware</h2>
              <p className="text-xs text-slate-400">Microphones, multichannel interfaces, players & library</p>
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
        <div className="flex space-x-2 my-4 border-b border-aura-border/60 pb-3">
          <button
            onClick={() => setActiveTab('mics')}
            className={`px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center space-x-2 ${
              activeTab === 'mics'
                ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/25'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            <Mic className="w-4 h-4" />
            <span>Microphones & Channels ({mics.length})</span>
          </button>

          <button
            onClick={() => setActiveTab('players')}
            className={`px-4 py-2 rounded-xl text-xs font-bold transition-all flex items-center space-x-2 ${
              activeTab === 'players'
                ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/25'
                : 'text-slate-400 hover:text-white hover:bg-white/5'
            }`}
          >
            <Users className="w-4 h-4" />
            <span>Players Pool ({players.length})</span>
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
            <span>Library & Calibration</span>
          </button>
        </div>

        {/* Content Body */}
        <div className="flex-1 overflow-y-auto pr-2 space-y-6">
          {activeTab === 'mics' && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-sm font-bold text-white">Physical Microphones</h3>
                  <p className="text-xs text-slate-400">
                    Map each microphone to an audio interface, channel index (mono or up to 100+ ch), and distinctive color.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={handleAddMic}
                  className="px-3.5 py-1.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs flex items-center space-x-1.5 shadow-md shadow-aura-accent/20 active:scale-95 transition-all"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>Add Microphone</span>
                </button>
              </div>

              {/* Mics List */}
              <div className="space-y-3.5">
                {mics.map((mic, idx) => {
                  const currentDev = devices.find((d) => d.id === mic.deviceId);
                  const maxCh = currentDev?.max_channels || 2;
                  const isTesting = testingMicId === mic.id;

                  return (
                    <div
                      key={mic.id}
                      style={{ borderColor: `${mic.color}40` }}
                      className="bg-aura-bg/70 border p-4 rounded-2xl transition-all relative overflow-hidden"
                    >
                      {/* Top Bar: Color Indicator, Name & Actions */}
                      <div className="flex items-center justify-between mb-3">
                        <div className="flex items-center space-x-2.5">
                          {/* Color Swatch / Dot */}
                          <div
                            style={{ backgroundColor: mic.color, boxShadow: `0 0 10px ${mic.color}` }}
                            className="w-4 h-4 rounded-full ring-2 ring-white/20 flex-shrink-0"
                          />
                          <input
                            type="text"
                            value={mic.name}
                            onChange={(e) => handleUpdateMic(mic.id, { name: e.target.value })}
                            className="bg-black/30 border border-white/10 rounded-lg px-2.5 py-1 text-xs font-bold text-white focus:outline-none focus:border-cyan-400 w-44"
                            placeholder="Mic Name"
                          />
                        </div>

                        <div className="flex items-center space-x-2">
                          {/* Live Test Button */}
                          <button
                            type="button"
                            onClick={() => toggleTestMic(mic)}
                            style={{
                              borderColor: isTesting ? mic.color : 'rgba(255,255,255,0.15)',
                              color: isTesting ? mic.color : 'rgba(255,255,255,0.7)',
                            }}
                            className={`px-3 py-1 rounded-xl text-xs font-bold border transition-all flex items-center space-x-1.5 ${
                              isTesting ? 'bg-white/10' : 'bg-black/20 hover:bg-white/5 hover:text-white'
                            }`}
                          >
                            <Volume2 className={`w-3.5 h-3.5 ${isTesting ? 'animate-pulse' : ''}`} />
                            <span>{isTesting ? 'Testing (Sing/Tap)...' : 'Test Mic'}</span>
                          </button>

                          {/* Delete Mic */}
                          {mics.length > 1 && (
                            <button
                              type="button"
                              onClick={() => handleDeleteMic(mic.id)}
                              className="p-1.5 text-slate-500 hover:text-red-400 hover:bg-red-500/10 rounded-lg transition-colors"
                              title="Delete Microphone"
                            >
                              <Trash2 className="w-3.5 h-3.5" />
                            </button>
                          )}
                        </div>
                      </div>

                      {/* Interface & Channel Row */}
                      <div className="grid grid-cols-1 md:grid-cols-12 gap-3 mb-3">
                        {/* Audio Interface (by Device ID) */}
                        <div className="md:col-span-7">
                          <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1">
                            Audio Interface (Device)
                          </label>
                          <select
                            value={mic.deviceId}
                            onChange={(e) => handleUpdateMic(mic.id, { deviceId: e.target.value })}
                            className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-400 truncate"
                          >
                            {devices.map((device) => (
                              <option key={device.id} value={device.id}>
                                {device.display_name} {device.max_channels > 1 ? `(${device.max_channels} Ch)` : '(Mono)'}
                              </option>
                            ))}
                          </select>
                        </div>

                        {/* Channel Selection */}
                        <div className="md:col-span-5">
                          <div className="flex items-center justify-between mb-1">
                            <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider">
                              Channel
                            </label>
                            <span className="text-[10px] text-slate-500 font-mono">
                              {maxCh === 1 ? 'Mono' : `Max ${maxCh} Ch`}
                            </span>
                          </div>

                          <select
                            value={mic.channel}
                            onChange={(e) => handleUpdateMic(mic.id, { channel: parseInt(e.target.value, 10) })}
                            className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-400"
                          >
                            <option value={0}>Mixdown (All Channels)</option>
                            {Array.from({ length: Math.min(maxCh, 64) }).map((_, i) => (
                              <option key={i + 1} value={i + 1}>
                                Channel {i + 1} {i === 0 && maxCh === 2 ? '(Left)' : i === 1 && maxCh === 2 ? '(Right)' : ''}
                              </option>
                            ))}
                          </select>
                        </div>
                      </div>

                      {/* Color Palette Selector */}
                      <div>
                        <span className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1.5">
                          Microphone Color
                        </span>
                        <div className="flex items-center space-x-2">
                          {MIC_COLOR_PRESETS.map((preset) => (
                            <button
                              key={preset.hex}
                              type="button"
                              onClick={() => handleUpdateMic(mic.id, { color: preset.hex })}
                              style={{ backgroundColor: preset.hex }}
                              className={`w-6 h-6 rounded-full transition-transform active:scale-95 flex items-center justify-center ${
                                mic.color.toLowerCase() === preset.hex.toLowerCase()
                                  ? 'ring-2 ring-white scale-110 shadow-lg'
                                  : 'opacity-70 hover:opacity-100'
                              }`}
                              title={preset.name}
                            >
                              {mic.color.toLowerCase() === preset.hex.toLowerCase() && (
                                <Check className="w-3.5 h-3.5 text-white stroke-[3]" />
                              )}
                            </button>
                          ))}

                          {/* Custom Hex Color Input */}
                          <div className="flex items-center space-x-1 ml-2">
                            <input
                              type="color"
                              value={mic.color}
                              onChange={(e) => handleUpdateMic(mic.id, { color: e.target.value })}
                              className="w-6 h-6 rounded-md bg-transparent border-0 cursor-pointer p-0"
                              title="Custom Color"
                            />
                            <span className="text-[10px] font-mono text-slate-400 uppercase">{mic.color}</span>
                          </div>
                        </div>
                      </div>

                      {/* Live Pitch Feedback (when test active) */}
                      {isTesting && (
                        <div
                          style={{ borderColor: `${mic.color}60` }}
                          className="mt-3 pt-3 border-t flex items-center justify-between text-xs animate-in fade-in duration-150"
                        >
                          <div className="flex items-center space-x-2">
                            <span
                              style={{ backgroundColor: mic.color }}
                              className="w-2 h-2 rounded-full animate-ping"
                            />
                            <span className="font-bold text-white">Listening on {mic.name}...</span>
                          </div>
                          {livePitch && livePitch.clarity > 0.4 ? (
                            <div className="flex items-center space-x-2 font-mono">
                              <span
                                style={{ color: mic.color }}
                                className="font-black text-sm"
                              >
                                {livePitch.note_name}
                              </span>
                              <span className="text-slate-400 text-xs">
                                ({Math.round(livePitch.frequency)} Hz)
                              </span>
                              <span className="text-slate-500 text-[10px]">
                                Clarity: {Math.round(livePitch.clarity * 100)}%
                              </span>
                            </div>
                          ) : (
                            <span className="text-slate-500 italic text-[11px]">Sing or hum into the microphone...</span>
                          )}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>

              {/* Speaker Bleed & Acoustic Echo Compensation Card */}
              <div className="bg-aura-bg/90 border border-cyan-500/30 rounded-2xl p-4.5 space-y-4 shadow-xl">
                <div className="flex items-center justify-between">
                  <div className="flex items-center space-x-2.5">
                    <div className="w-8 h-8 rounded-xl bg-cyan-500/20 border border-cyan-500/40 flex items-center justify-center text-cyan-400">
                      <ShieldCheck className="w-4 h-4" />
                    </div>
                    <div>
                      <h4 className="text-xs font-black text-white uppercase tracking-wider flex items-center space-x-2">
                        <span>Speaker Bleed Compensation (AEC)</span>
                        <span className="text-[10px] bg-cyan-500/20 text-cyan-300 font-bold px-2 py-0.5 rounded-full">
                          Real-Time NLMS
                        </span>
                      </h4>
                      <p className="text-[11px] text-slate-400">
                        Cancels speaker music bleeding into your microphones and prevents false notes during loud songs.
                      </p>
                    </div>
                  </div>

                  {/* Master Toggle */}
                  <button
                    type="button"
                    onClick={() => handleUpdateEchoConfig({ enabled: !echoConfig.enabled })}
                    className={`relative inline-flex h-6 w-11 items-center rounded-full transition-colors focus:outline-none cursor-pointer ${
                      echoConfig.enabled ? 'bg-cyan-500' : 'bg-slate-700'
                    }`}
                  >
                    <span
                      className={`inline-block h-4 w-4 transform rounded-full bg-white transition-transform ${
                        echoConfig.enabled ? 'translate-x-6' : 'translate-x-1'
                      }`}
                    />
                  </button>
                </div>

                {echoConfig.enabled && (
                  <div className="pt-2 border-t border-white/10 space-y-3.5">
                    {/* Aggressiveness Presets */}
                    <div>
                      <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1.5">
                        Bleed Suppression Strength
                      </label>
                      <div className="grid grid-cols-3 gap-2">
                        {[
                          { label: 'Subtle', val: 0.6, desc: 'Quiet rooms' },
                          { label: 'Balanced', val: 1.0, desc: 'Standard speakers' },
                          { label: 'Aggressive', val: 1.6, desc: 'Loud party audio' },
                        ].map((mode) => (
                          <button
                            key={mode.label}
                            type="button"
                            onClick={() => handleUpdateEchoConfig({ aggressiveness: mode.val })}
                            className={`p-2 rounded-xl text-left border transition-all cursor-pointer ${
                              Math.abs(echoConfig.aggressiveness - mode.val) < 0.1
                                ? 'bg-cyan-500/20 border-cyan-400 text-white shadow-sm shadow-cyan-500/20'
                                : 'bg-black/20 border-white/10 text-slate-400 hover:text-white hover:bg-white/5'
                            }`}
                          >
                            <div className="text-xs font-bold">{mode.label}</div>
                            <div className="text-[10px] text-slate-400 opacity-80">{mode.desc}</div>
                          </button>
                        ))}
                      </div>
                    </div>

                    {/* Room Calibration & Delay Row */}
                    <div className="bg-black/30 border border-white/10 rounded-xl p-3 flex flex-col md:flex-row items-center justify-between gap-3">
                      <div>
                        <span className="text-xs font-bold text-white flex items-center space-x-1.5">
                          <Activity className="w-3.5 h-3.5 text-cyan-400" />
                          <span>Acoustic Room Sync</span>
                        </span>
                        <p className="text-[11px] text-slate-400">
                          {calibrationResult
                            ? calibrationResult.description
                            : echoConfig.manual_delay_ms
                            ? `Custom delay: ${echoConfig.manual_delay_ms}ms (${Math.round(echoConfig.dynamic_gate_coupling * 100)}% coupling)`
                            : 'Auto-adapting in real-time. Or click calibrate to pinpoint room acoustics.'}
                        </p>
                      </div>

                      <button
                        type="button"
                        onClick={handleRunCalibration}
                        disabled={isCalibrating}
                        className="px-3.5 py-1.5 rounded-xl bg-gradient-to-r from-cyan-500 to-blue-500 hover:from-cyan-400 hover:to-blue-400 text-white font-bold text-xs flex items-center space-x-1.5 shadow-md shadow-cyan-500/25 active:scale-95 transition-all whitespace-nowrap cursor-pointer disabled:opacity-50"
                      >
                        <Sparkles className={`w-3.5 h-3.5 ${isCalibrating ? 'animate-spin' : ''}`} />
                        <span>{isCalibrating ? 'Playing Chirp & Measuring...' : 'Calibrate Room'}</span>
                      </button>
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}

          {activeTab === 'players' && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div>
                  <h3 className="text-sm font-bold text-white">Registered Players</h3>
                  <p className="text-xs text-slate-400">
                    Add party participants and assign their preferred default microphone.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={handleAddPlayer}
                  className="px-3.5 py-1.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs flex items-center space-x-1.5 shadow-md shadow-aura-accent/20 active:scale-95 transition-all"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>Add Player</span>
                </button>
              </div>

              {/* Players Grid */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
                {players.map((player) => {
                  const assignedMic = mics.find((m) => m.id === player.assignedMicId) || mics[0];

                  return (
                    <div
                      key={player.id}
                      style={{ borderColor: assignedMic ? `${assignedMic.color}40` : 'rgba(255,255,255,0.1)' }}
                      className="bg-aura-bg/70 border p-4 rounded-2xl flex flex-col justify-between space-y-3"
                    >
                      <div className="flex items-center justify-between">
                        <div className="flex items-center space-x-2.5">
                          <div
                            style={{ backgroundColor: assignedMic?.color || '#06B6D4' }}
                            className="w-8 h-8 rounded-xl flex items-center justify-center text-black font-black text-xs shadow-md"
                          >
                            {player.name.charAt(0).toUpperCase()}
                          </div>
                          <input
                            type="text"
                            value={player.name}
                            onChange={(e) => handleUpdatePlayer(player.id, { name: e.target.value })}
                            className="bg-black/30 border border-white/10 rounded-lg px-2.5 py-1 text-xs font-bold text-white focus:outline-none focus:border-cyan-400"
                            placeholder="Player Name"
                          />
                        </div>

                        {players.length > 1 && (
                          <button
                            type="button"
                            onClick={() => handleDeletePlayer(player.id)}
                            className="p-1.5 text-slate-500 hover:text-red-400 hover:bg-red-500/10 rounded-lg transition-colors"
                            title="Remove Player"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>

                      {/* Default Mic Mapping */}
                      <div>
                        <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1">
                          Assigned Microphone
                        </label>
                        <select
                          value={player.assignedMicId || mics[0]?.id}
                          onChange={(e) => handleUpdatePlayer(player.id, { assignedMicId: e.target.value })}
                          className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-400"
                        >
                          {mics.map((mic) => (
                            <option key={mic.id} value={mic.id}>
                              {mic.name} ({mic.deviceName})
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {activeTab === 'library' && (
            <div className="space-y-6">
              {/* Latency & Octave Tolerance */}
              <div className="bg-aura-bg/70 border border-aura-border p-5 rounded-2xl space-y-4">
                <h3 className="text-sm font-bold text-white flex items-center space-x-2">
                  <Sliders className="w-4 h-4 text-aura-accent" />
                  <span>Audio Latency & Pitch Tolerance</span>
                </h3>

                <div>
                  <div className="flex justify-between items-center mb-1">
                    <span className="text-xs font-semibold text-slate-300">Microphone Latency Compensation</span>
                    <span className="text-xs font-mono font-bold text-aura-accent">{latencyOffset} ms</span>
                  </div>
                  <input
                    type="range"
                    min="-200"
                    max="200"
                    step="5"
                    value={latencyOffset}
                    onChange={(e) => onChangeLatency(parseInt(e.target.value, 10))}
                    className="w-full accent-aura-accent cursor-pointer h-2 rounded-lg bg-white/20"
                  />
                  <div className="flex justify-between text-[10px] text-slate-500 mt-1">
                    <span>-200ms (Earliest)</span>
                    <span>0ms (Default)</span>
                    <span>+200ms (Delayed)</span>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-2 border-t border-white/5">
                  <div>
                    <span className="text-xs font-semibold text-slate-300 block">Octave Tolerance</span>
                    <span className="text-[10px] text-slate-400">
                      Allows singing an octave higher or lower than the original artist (vital for male/female songs)
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => onToggleOctaveTolerance(!octaveTolerance)}
                    className={`px-3 py-1.5 rounded-xl text-xs font-bold transition-all border ${
                      octaveTolerance
                        ? 'bg-aura-accent text-white border-aura-accent shadow-md shadow-aura-accent/25'
                        : 'bg-aura-card border-aura-border text-slate-400'
                    }`}
                  >
                    {octaveTolerance ? 'Enabled' : 'Disabled'}
                  </button>
                </div>
              </div>

              {/* Song Library Folders */}
              <div className="bg-aura-bg/70 border border-aura-border p-5 rounded-2xl">
                <div className="flex items-center justify-between mb-4">
                  <div>
                    <h4 className="text-sm font-bold text-white">Song Library Folders</h4>
                    <p className="text-xs text-slate-400">UltraStar .txt songs, audio and video directories</p>
                  </div>
                  <button
                    type="button"
                    onClick={handleAddFolder}
                    className="flex items-center space-x-1.5 px-3 py-1.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs shadow-md shadow-aura-accent/20 active:scale-95 transition-all"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    <span>Add Folder</span>
                  </button>
                </div>

                {libraryFolders.length === 0 ? (
                  <div className="text-center py-6 border border-dashed border-aura-border/60 rounded-xl">
                    <p className="text-xs text-slate-500 mb-2">No song folders added yet</p>
                    <button
                      type="button"
                      onClick={handleAddFolder}
                      className="text-xs text-aura-accent font-bold hover:underline"
                    >
                      Browse folder on disk
                    </button>
                  </div>
                ) : (
                  <div className="space-y-2">
                    {libraryFolders.map((folder) => (
                      <div
                        key={folder}
                        className="flex items-center justify-between p-3 rounded-xl bg-aura-card/60 border border-aura-border"
                      >
                        <span className="text-xs font-mono text-slate-300 truncate max-w-lg">{folder}</span>
                        <button
                          type="button"
                          onClick={() => handleRemoveFolder(folder)}
                          className="p-1.5 rounded-lg text-slate-400 hover:text-red-400 hover:bg-red-500/10 transition-colors"
                          title="Remove folder"
                        >
                          <Trash2 className="w-4 h-4" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="pt-4 border-t border-aura-border flex items-center justify-between">
          <ControllerHints hints={settingsHints} />
          <button
            onClick={onClose}
            className="px-6 py-2 rounded-xl bg-gradient-to-r from-aura-accent to-aura-accentPink text-white font-bold text-xs shadow-lg shadow-aura-accent/30 active:scale-95 transition-all"
          >
            Done
          </button>
        </div>
      </div>
    </div>
  );
};
