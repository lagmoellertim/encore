import React, { useState, useEffect, useRef } from 'react';
import {
  Mic,
  ShieldCheck,
  Users,
  FolderOpen,
  Sliders,
  Sparkles,
  Gamepad2,
  Trash2,
  Plus,
  Play,
  Square,
  Activity,
  CheckCircle2,
  RotateCcw,
  Volume2,
  Gauge,
  Check,
  Wand2,
} from 'lucide-react';
import {
  AudioDeviceInfo,
  MicConfig,
  PlayerConfig,
  PitchResult,
  EchoCancellerConfig,
  EchoCalibrationResult,
  PitchDifficulty,
  PITCH_DIFFICULTY_CONFIGS,
  VocalFxConfig,
  DEFAULT_VOCAL_FX,
  VOCAL_FX_PRESETS,
} from '../types';
import {
  fetchAudioDevices,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  openFolderDialog,
  startIndividualMic,
  getMicPlaybackVolume,
  setMicPlaybackVolume,
  getEchoCancellationSettings,
  setEchoCancellationSettings,
  runRoomEchoCalibration,
  getVocalFxSettings,
  setVocalFxSettings,
} from '../services/api';
import { GameToggle, GameStepper, GameSelect, GameSlider } from './ui/GameControls';
import { useGameInput } from '../hooks/useGameInput';

export const MIC_COLOR_PRESETS = [
  { name: 'Cyan', hex: '#06B6D4' },
  { name: 'Pink', hex: '#EC4899' },
  { name: 'Emerald', hex: '#10B981' },
  { name: 'Amber', hex: '#F59E0B' },
  { name: 'Purple', hex: '#8B5CF6' },
  { name: 'Sky', hex: '#38BDF8' },
  { name: 'Orange', hex: '#F97316' },
  { name: 'Rose', hex: '#F43F5E' },
];

export type SettingsCategory =
  | 'mics'
  | 'vocalfx'
  | 'echo'
  | 'players'
  | 'library'
  | 'latency'
  | 'gameplay'
  | 'controls';

interface SettingsViewProps {
  onBackToLibrary: () => void;
  mics: MicConfig[];
  onChangeMics: (mics: MicConfig[]) => void;
  players: PlayerConfig[];
  onChangePlayers: (players: PlayerConfig[]) => void;
  latencyOffset: number;
  onChangeLatency: (ms: number) => void;
  octaveTolerance: boolean;
  onToggleOctaveTolerance: (enabled: boolean) => void;
  pitchDifficulty: PitchDifficulty;
  onChangePitchDifficulty: (difficulty: PitchDifficulty) => void;
  onLibraryUpdated: () => void;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  onBackToLibrary,
  mics,
  onChangeMics,
  players,
  onChangePlayers,
  latencyOffset,
  onChangeLatency,
  octaveTolerance,
  onToggleOctaveTolerance,
  pitchDifficulty,
  onChangePitchDifficulty,
  onLibraryUpdated,
}) => {
  const [activeCategory, setActiveCategory] = useState<SettingsCategory>('mics');
  const [focusPane, setFocusPane] = useState<'categories' | 'options'>('categories');
  const [focusedOptionIdx, setFocusedOptionIdx] = useState<number>(0);

  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [libraryFolders, setLibraryFolders] = useState<string[]>([]);

  // Testing mic
  const [testingMicId, setTestingMicId] = useState<string | null>(null);
  const [livePitch, setLivePitch] = useState<PitchResult | null>(null);
  const activeTestCleanupRef = useRef<(() => void) | null>(null);

  // Microphone Output to Speakers Mix Volume
  const [micPlaybackVolume, setMicPlaybackVolumeState] = useState<number>(() => {
    const saved = localStorage.getItem('aura_mic_playback_volume');
    return saved !== null ? Number(saved) : 0.8;
  });

  // Acoustic Echo Cancellation
  const [echoConfig, setEchoConfig] = useState<EchoCancellerConfig>({
    enabled: true,
    aggressiveness: 1.0,
    dynamic_gate_coupling: 0.35,
  });
  const [calibrationResult, setCalibrationResult] = useState<EchoCalibrationResult | null>(null);
  const [isCalibrating, setIsCalibrating] = useState(false);

  // Vocal FX & Studio Processing
  const [vocalFx, setVocalFx] = useState<VocalFxConfig>(DEFAULT_VOCAL_FX);

  useEffect(() => {
    loadDevices();
    loadFolders();
    getEchoCancellationSettings().then(setEchoConfig).catch(console.warn);
    getVocalFxSettings().then(setVocalFx).catch(console.warn);
    getMicPlaybackVolume().then((v) => {
      if (typeof v === 'number' && !isNaN(v)) {
        setMicPlaybackVolumeState(v);
      }
    }).catch(console.warn);

    return () => {
      stopTestingMic();
    };
  }, []);

  const handleUpdateVocalFx = (partial: Partial<VocalFxConfig>) => {
    setVocalFx((prev) => {
      const updated = { ...prev, ...partial };
      setVocalFxSettings(updated).catch(console.warn);
      return updated;
    });
  };

  const handleApplyVocalPreset = (presetKey: string) => {
    const preset = VOCAL_FX_PRESETS[presetKey];
    if (preset) {
      handleUpdateVocalFx(preset);
    }
  };

  const handleMicPlaybackVolumeChange = (vol: number) => {
    const clamped = Math.max(0, Math.min(1.5, Math.round(vol * 20) / 20));
    setMicPlaybackVolumeState(clamped);
    try {
      localStorage.setItem('aura_mic_playback_volume', String(clamped));
    } catch (_) {}
    setMicPlaybackVolume(clamped).catch(console.warn);
  };

  const loadDevices = async () => {
    try {
      const list = await fetchAudioDevices();
      setDevices(list);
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
      console.warn('Failed to load audio devices:', e);
    }
  };

  const loadFolders = async () => {
    try {
      const folders = await getLibraryFolders();
      setLibraryFolders(folders);
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  };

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
      },
      mic.gain
    );
    activeTestCleanupRef.current = cleanup;
  };

  const categories: { id: SettingsCategory; label: string; icon: React.ReactNode; desc: string }[] = [
    {
      id: 'mics',
      label: 'Microphones & Audio',
      icon: <Mic className="w-5 h-5" />,
      desc: 'Pair USB/XLR microphones, assign audio interfaces, hardware channels, and test live pitch note tracking.',
    },
    {
      id: 'vocalfx',
      label: 'Vocal FX & Studio',
      icon: <Wand2 className="w-5 h-5" />,
      desc: 'Real-time studio reverb, slapback delay, 3-band parametric EQ, and pop-star Auto-Tune.',
    },
    {
      id: 'echo',
      label: 'Echo Cancellation',
      icon: <ShieldCheck className="w-5 h-5" />,
      desc: 'Speaker bleed suppression and acoustic room calibration so background music never scores false notes.',
    },
    {
      id: 'players',
      label: 'Players & Profiles',
      icon: <Users className="w-5 h-5" />,
      desc: 'Configure singer profiles, avatar colors, and default microphone routing.',
    },
    {
      id: 'library',
      label: 'Song Folders',
      icon: <FolderOpen className="w-5 h-5" />,
      desc: 'Manage directories where UltraStar .txt songs and karaoke tracks are stored.',
    },
    {
      id: 'latency',
      label: 'AV Latency Sync',
      icon: <Sliders className="w-5 h-5" />,
      desc: 'Calibrate TV display audio latency so the pitch trail perfectly matches speaker audio.',
    },
    {
      id: 'gameplay',
      label: 'Gameplay Rules',
      icon: <Sparkles className="w-5 h-5" />,
      desc: 'Octave tolerance, scoring multipliers, and pitch accuracy windows.',
    },
    {
      id: 'controls',
      label: 'Controller Mapping',
      icon: <Gamepad2 className="w-5 h-5" />,
      desc: 'Gamepad and keyboard button shortcuts for big-screen party gameplay.',
    },
  ];

  const currentCategoryIdx = categories.findIndex((c) => c.id === activeCategory);
  const currentCategoryObj = categories[currentCategoryIdx] || categories[0];

  // Game Input Navigation
  useGameInput({
    onNavigate: (dir) => {
      if (focusPane === 'categories') {
        if (dir === 'up' && currentCategoryIdx > 0) {
          setActiveCategory(categories[currentCategoryIdx - 1].id);
          setFocusedOptionIdx(0);
        } else if (dir === 'down' && currentCategoryIdx < categories.length - 1) {
          setActiveCategory(categories[currentCategoryIdx + 1].id);
          setFocusedOptionIdx(0);
        } else if (dir === 'right') {
          setFocusPane('options');
          setFocusedOptionIdx(0);
        }
      } else {
        // focusPane === 'options'
        if (dir === 'left') {
          if (activeCategory === 'gameplay' && focusedOptionIdx === 0) {
            const list: PitchDifficulty[] = ['easy', 'medium', 'hard', 'strict'];
            const curIdx = list.indexOf(pitchDifficulty);
            if (curIdx > 0) {
              onChangePitchDifficulty(list[curIdx - 1]);
              return;
            }
          }
          // If on edge, return to categories
          setFocusPane('categories');
        } else if (dir === 'right') {
          if (activeCategory === 'gameplay' && focusedOptionIdx === 0) {
            const list: PitchDifficulty[] = ['easy', 'medium', 'hard', 'strict'];
            const curIdx = list.indexOf(pitchDifficulty);
            if (curIdx < list.length - 1) {
              onChangePitchDifficulty(list[curIdx + 1]);
            }
          }
        } else if (dir === 'up') {
          setFocusedOptionIdx((prev) => Math.max(0, prev - 1));
        } else if (dir === 'down') {
          setFocusedOptionIdx((prev) => prev + 1);
        }
      }
    },
    onConfirm: () => {
      if (focusPane === 'categories') {
        setFocusPane('options');
        setFocusedOptionIdx(0);
      } else if (focusPane === 'options') {
        if (activeCategory === 'gameplay') {
          if (focusedOptionIdx === 0) {
            const list: PitchDifficulty[] = ['easy', 'medium', 'hard', 'strict'];
            const curIdx = list.indexOf(pitchDifficulty);
            onChangePitchDifficulty(list[(curIdx + 1) % list.length]);
          } else if (focusedOptionIdx === 1) {
            onToggleOctaveTolerance(!octaveTolerance);
          }
        }
      }
    },
    onCancel: () => {
      if (focusPane === 'options') {
        setFocusPane('categories');
      } else {
        onBackToLibrary();
      }
    },
    onPrevTab: () => {
      const nextIdx = (currentCategoryIdx - 1 + categories.length) % categories.length;
      setActiveCategory(categories[nextIdx].id);
      setFocusedOptionIdx(0);
    },
    onNextTab: () => {
      const nextIdx = (currentCategoryIdx + 1) % categories.length;
      setActiveCategory(categories[nextIdx].id);
      setFocusedOptionIdx(0);
    },
  });

  return (
    <div className="flex-1 flex flex-col bg-[#090A0F] overflow-hidden select-none relative">
      {/* Settings Stage Body */}
      <div className="flex-1 flex overflow-hidden px-8 py-6 max-w-7xl mx-auto w-full gap-6">
        {/* 1. Left Category Rail */}
        <div className="w-72 flex-shrink-0 flex flex-col space-y-2">
          <div className="px-3 pb-3 border-b border-white/10">
            <h2 className="text-lg font-black text-white uppercase tracking-wider">Settings</h2>
            <p className="text-xs text-slate-400 mt-0.5">Big screen system configuration</p>
          </div>

          <div className="flex-1 overflow-y-auto space-y-1 pt-2 pr-1 scrollbar-none">
            {categories.map((cat, idx) => {
              const isSelected = activeCategory === cat.id;
              const isRailFocused = focusPane === 'categories' && isSelected;

              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => {
                    setActiveCategory(cat.id);
                    setFocusPane('categories');
                    setFocusedOptionIdx(0);
                  }}
                  className={`w-full flex items-center space-x-3 px-3.5 py-3 rounded-xl text-left transition-all duration-150 ${
                    isSelected
                      ? `bg-violet-600 text-white shadow-md ${
                          isRailFocused ? 'ring-2 ring-white outline-none' : ''
                        }`
                      : 'text-slate-400 hover:text-white hover:bg-white/5'
                  }`}
                >
                  <div className={`p-1.5 rounded-lg ${isSelected ? 'bg-white/20 text-white' : 'bg-white/5 text-slate-400'}`}>
                    {cat.icon}
                  </div>
                  <div className="truncate">
                    <div className="font-extrabold text-xs tracking-wide uppercase truncate">{cat.label}</div>
                  </div>
                </button>
              );
            })}
          </div>

          {/* Quick Return Button */}
          <button
            type="button"
            onClick={onBackToLibrary}
            className="w-full py-2.5 px-4 rounded-xl bg-white/5 hover:bg-white/10 border border-white/10 text-slate-300 font-bold text-xs flex items-center justify-center space-x-2 transition-colors active:scale-98"
          >
            <span>← Return to Tracks</span>
          </button>
        </div>

        {/* 2. Right Content Deck */}
        <div className="flex-1 flex flex-col bg-[#0E101A] border border-white/10 rounded-2xl p-7 overflow-y-auto shadow-2xl relative">
          {/* Section Header */}
          <div className="mb-6 pb-4 border-b border-white/10">
            <div className="flex items-center space-x-3">
              <span className="p-2 rounded-xl bg-violet-600/20 border border-violet-500/30 text-violet-400">
                {currentCategoryObj.icon}
              </span>
              <div>
                <h3 className="text-xl font-black text-white">{currentCategoryObj.label}</h3>
                <p className="text-xs text-slate-400 mt-0.5">{currentCategoryObj.desc}</p>
              </div>
            </div>
          </div>

          {/* Live Diagnostic Bar (visible on Mics, Vocal FX & Echo tabs) */}
          {(activeCategory === 'mics' || activeCategory === 'echo' || activeCategory === 'vocalfx') && (
            <div className="mb-6 p-4 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between">
              <div className="flex items-center space-x-3">
                <div className={`w-3 h-3 rounded-full ${testingMicId ? 'bg-emerald-400 animate-ping' : 'bg-slate-600'}`} />
                <div>
                  <span className="text-xs font-bold text-slate-300 uppercase tracking-wider">Live Voice Diagnostic</span>
                  <div className="text-xs text-slate-400">
                    {testingMicId
                      ? `Testing active on mic #${testingMicId}`
                      : 'Click "Test Live Voice" on any microphone to verify pitch tracking'}
                  </div>
                </div>
              </div>

              <div className="flex items-center space-x-3">
                <div className="flex items-center space-x-1.5 px-3 py-1 rounded-xl bg-black/40 border border-white/10 text-[11px] font-mono text-slate-300">
                  <Volume2 className="w-3.5 h-3.5 text-aura-accentCyan" />
                  <span>Speaker Output:</span>
                  <span className="font-bold text-aura-accentCyan">{Math.round(micPlaybackVolume * 100)}%</span>
                </div>

                {testingMicId && livePitch ? (
                  <div className="flex items-center space-x-3">
                    <div className="px-3 py-1 rounded-xl bg-aura-accentCyan/20 border border-aura-accentCyan/40 text-aura-accentCyan font-mono font-black text-sm shadow-[0_0_10px_rgba(6,182,212,0.3)]">
                      {livePitch.note_name}
                    </div>
                    <div className="font-mono text-xs text-slate-300">
                      {Math.round(livePitch.frequency)} Hz
                    </div>
                    <div className="w-24 h-2 rounded-full bg-white/10 overflow-hidden">
                      <div
                        className="h-full bg-emerald-400 rounded-full transition-all"
                        style={{ width: `${Math.min(100, (livePitch.rms || 0) * 800)}%` }}
                      />
                    </div>
                  </div>
                ) : (
                  <div className="text-xs font-mono text-slate-500">Standby</div>
                )}
              </div>
            </div>
          )}

          {/* SECTION: Microphones & Audio */}
          {activeCategory === 'mics' && (
            <div className="space-y-6">
              {/* Master Microphone Mix to Speakers Card */}
              <div className="p-5 rounded-2xl bg-gradient-to-r from-white/[0.04] to-cyan-500/[0.04] border border-white/10 space-y-4">
                <div className="flex items-start justify-between">
                  <div className="space-y-1">
                    <div className="flex items-center space-x-2">
                      <Volume2 className="w-4 h-4 text-aura-accentCyan" />
                      <h4 className="text-sm font-bold text-white tracking-wide">Microphone Output to Speakers</h4>
                      <span className="px-2 py-0.5 rounded-full bg-cyan-500/20 text-cyan-300 font-mono text-[10px] font-bold">
                        Live PA Mix
                      </span>
                    </div>
                    <p className="text-xs text-slate-400 max-w-xl">
                      Route live singing audio directly into the mix output to the speakers with customizable volume, allowing players to hear their performance over large speakers.
                    </p>
                  </div>
                  <div className="px-3.5 py-1.5 rounded-xl bg-black/40 border border-white/10 font-mono font-bold text-sm text-cyan-400">
                    {Math.round(micPlaybackVolume * 100)}%
                  </div>
                </div>

                <GameSlider
                  label="Microphone Playback Volume"
                  value={micPlaybackVolume}
                  min={0.0}
                  max={1.5}
                  step={0.05}
                  onChange={handleMicPlaybackVolumeChange}
                  formatValue={(v) => `${Math.round(v * 100)}% (${v === 0 ? 'Muted / Pitch Only' : v <= 0.5 ? 'Soft' : v <= 1.0 ? 'Default PA' : 'High Output'})`}
                />
              </div>

              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-base font-bold text-white">Configured Microphones</h4>
                  <p className="text-xs text-slate-400">Map multiple audio interfaces and channels for multiplayer battles</p>
                </div>

                <button
                  type="button"
                  onClick={() => {
                    const nextId = `mic-${Date.now()}`;
                    const color = MIC_COLOR_PRESETS[mics.length % MIC_COLOR_PRESETS.length].hex;
                    const defaultDev = devices[0]?.id || '';
                    const defaultName = devices[0]?.display_name || 'Default Interface';
                    onChangeMics([
                      ...mics,
                      {
                        id: nextId,
                        name: `Microphone ${mics.length + 1}`,
                        deviceId: defaultDev,
                        deviceName: defaultName,
                        channel: mics.length + 1,
                        color,
                      },
                    ]);
                  }}
                  className={`px-4 py-2.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs flex items-center space-x-2 shadow-lg shadow-aura-accent/25 transition-all active:scale-95 ${
                    focusPane === 'options' && focusedOptionIdx === 0 ? 'ring-2 ring-aura-accentCyan' : ''
                  }`}
                >
                  <Plus className="w-4 h-4" />
                  <span>Add Microphone</span>
                </button>
              </div>

              {mics.length === 0 ? (
                <div className="p-8 rounded-2xl bg-white/[0.02] border border-white/10 text-center text-slate-400">
                  No microphones configured. Click "Add Microphone" above to connect an audio input.
                </div>
              ) : (
                <div className="grid grid-cols-1 gap-4">
                  {mics.map((mic, idx) => {
                    const isTesting = testingMicId === mic.id;
                    const currentDev = devices.find((d) => d.id === mic.deviceId);
                    const maxCh = currentDev?.max_channels || 2;

                    const channelOptions = [
                      { value: 0, label: '0 • Mixdown (All Channels)' },
                      ...Array.from({ length: Math.min(16, Math.max(2, maxCh)) }, (_, i) => ({
                        value: i + 1,
                        label: `Channel ${i + 1}`,
                      })),
                    ];

                    const deviceOptions = devices.map((d) => ({
                      value: d.id,
                      label: `${d.display_name} (${d.max_channels}ch)`,
                    }));

                    const isCardFocused = focusPane === 'options' && focusedOptionIdx === idx + 1;

                    return (
                      <div
                        key={mic.id}
                        className={`p-5 rounded-2xl bg-white/[0.03] border transition-all space-y-4 ${
                          isCardFocused ? 'border-aura-accentCyan ring-2 ring-aura-accentCyan/80 bg-white/[0.06]' : 'border-white/10 hover:border-white/20'
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <div className="flex items-center space-x-3">
                            <span
                              className="w-4 h-4 rounded-full shadow-[0_0_10px_currentColor]"
                              style={{ backgroundColor: mic.color, color: mic.color }}
                            />
                            <input
                              type="text"
                              value={mic.name}
                              onChange={(e) => {
                                const next = [...mics];
                                next[idx].name = e.target.value;
                                onChangeMics(next);
                              }}
                              className="bg-black/30 border border-white/10 font-black text-white text-base focus:outline-none focus:ring-2 focus:ring-aura-accentCyan px-3 py-1.5 rounded-xl"
                              placeholder="Microphone Name"
                            />
                          </div>

                          <div className="flex items-center space-x-2">
                            {/* Live Test Button */}
                            <button
                              type="button"
                              onClick={() => toggleTestMic(mic)}
                              className={`px-3.5 py-1.5 rounded-xl font-bold text-xs flex items-center space-x-2 transition-all ${
                                isTesting
                                  ? 'bg-rose-500/20 text-rose-300 border border-rose-500/40'
                                  : 'bg-white/10 text-white hover:bg-white/20 border border-white/10'
                              }`}
                            >
                              {isTesting ? <Square className="w-3.5 h-3.5 fill-current" /> : <Play className="w-3.5 h-3.5 fill-current" />}
                              <span>{isTesting ? 'Stop Test' : 'Test Voice'}</span>
                            </button>

                            {/* Delete Mic */}
                            {mics.length > 1 && (
                              <button
                                type="button"
                                onClick={() => {
                                  if (testingMicId === mic.id) stopTestingMic();
                                  onChangeMics(mics.filter((m) => m.id !== mic.id));
                                }}
                                className="p-2 rounded-xl text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors"
                                title="Remove Microphone"
                              >
                                <Trash2 className="w-4 h-4" />
                              </button>
                            )}
                          </div>
                        </div>

                        {/* Controls Row */}
                        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                          <GameSelect
                            label="Audio Interface"
                            value={mic.deviceId}
                            options={deviceOptions}
                            onChange={(val) => {
                              const dev = devices.find((d) => d.id === val);
                              const next = [...mics];
                              next[idx].deviceId = val;
                              next[idx].deviceName = dev?.display_name || val;
                              onChangeMics(next);
                            }}
                          />

                          <GameSelect
                            label="Hardware Channel"
                            value={mic.channel}
                            options={channelOptions}
                            onChange={(ch) => {
                              const next = [...mics];
                              next[idx].channel = Number(ch);
                              onChangeMics(next);
                            }}
                          />
                        </div>

                        {/* Color Selector */}
                        <div>
                          <label className="block text-[11px] font-bold uppercase tracking-wider text-slate-400 mb-2">
                            Singer Color Marker
                          </label>
                          <div className="flex items-center space-x-2">
                            {MIC_COLOR_PRESETS.map((preset) => (
                              <button
                                key={preset.hex}
                                type="button"
                                onClick={() => {
                                  const next = [...mics];
                                  next[idx].color = preset.hex;
                                  onChangeMics(next);
                                }}
                                className={`w-7 h-7 rounded-full transition-transform ${
                                  mic.color.toLowerCase() === preset.hex.toLowerCase()
                                    ? 'scale-125 ring-2 ring-white ring-offset-2 ring-offset-black'
                                    : 'hover:scale-110 opacity-70 hover:opacity-100'
                                }`}
                                style={{ backgroundColor: preset.hex }}
                                title={preset.name}
                              />
                            ))}
                          </div>
                        </div>

                        {/* Mic Gain / Boost Slider */}
                        <div className="pt-2 border-t border-white/5">
                          <GameSlider
                            label="Microphone Sensitivity Boost"
                            value={mic.gain ?? 2.5}
                            min={1.0}
                            max={6.0}
                            step={0.5}
                            onChange={(gain) => {
                              const next = [...mics];
                              next[idx].gain = gain;
                              onChangeMics(next);
                            }}
                            formatValue={(v) => `${v.toFixed(1)}x (${v <= 1.5 ? 'Raw' : v <= 3.5 ? 'Optimal' : 'High Boost'})`}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          )}

          {/* SECTION: Vocal FX & Studio Processing */}
          {activeCategory === 'vocalfx' && (
            <div className="space-y-6">
              {/* Master Vocal FX Toggle */}
              <GameToggle
                isFocused={focusPane === 'options' && focusedOptionIdx === 0}
                checked={vocalFx.enabled}
                onChange={(enabled) => handleUpdateVocalFx({ enabled })}
                label="Enable Studio Vocal Processing"
                description="Real-time studio DSP effects (Reverb, Slapback Delay, 3-Band Parametric EQ, and Auto-Tune) on the singer's voice. MPM pitch detection remains 100% dry and uncompromised."
              />

              {/* Quick Presets */}
              <div className="p-4 rounded-2xl bg-white/[0.03] border border-white/10 space-y-3">
                <div className="flex items-center space-x-2 text-xs font-bold text-slate-300 uppercase tracking-wider">
                  <Wand2 className="w-4 h-4 text-violet-400" />
                  <span>1-Click Studio Presets</span>
                </div>
                <div className="grid grid-cols-2 md:grid-cols-5 gap-2">
                  {[
                    { id: 'flat', label: 'Clean / Dry', desc: 'No processing' },
                    { id: 'studio', label: 'Studio Vocal', desc: 'Warm room & presence' },
                    { id: 'crisp_pop', label: 'Crisp Pop', desc: 'Bright air & slap delay' },
                    { id: 'warm_hall', label: 'Warm Hall', desc: 'Lush concert reverb' },
                    { id: 'autotune_party', label: 'Party Auto-Tune', desc: 'T-Pain snap & echo' },
                  ].map((p) => (
                    <button
                      key={p.id}
                      type="button"
                      onClick={() => handleApplyVocalPreset(p.id)}
                      className="p-3 rounded-xl bg-white/5 hover:bg-white/10 border border-white/10 hover:border-violet-500/50 flex flex-col text-left transition-all active:scale-98"
                    >
                      <span className="text-xs font-bold text-white">{p.label}</span>
                      <span className="text-[10px] text-slate-400 mt-0.5">{p.desc}</span>
                    </button>
                  ))}
                </div>
              </div>

              {/* 1. Algorithmic Reverb Card */}
              <div className="p-5 rounded-2xl bg-white/[0.02] border border-white/10 space-y-4">
                <div className="flex items-center justify-between pb-3 border-b border-white/5">
                  <div className="flex items-center space-x-2">
                    <span className="w-2 h-2 rounded-full bg-cyan-400 shadow-[0_0_8px_rgba(6,182,212,0.8)]" />
                    <h4 className="text-sm font-bold text-white uppercase tracking-wider">Algorithmic Studio Reverb</h4>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleUpdateVocalFx({ reverb_enabled: !vocalFx.reverb_enabled })}
                    className={`px-3 py-1 rounded-xl text-xs font-bold border transition-colors ${
                      vocalFx.reverb_enabled
                        ? 'bg-cyan-500/20 border-cyan-500/40 text-cyan-300'
                        : 'bg-white/5 border-white/10 text-slate-400'
                    }`}
                  >
                    {vocalFx.reverb_enabled ? 'Active' : 'Bypassed'}
                  </button>
                </div>

                <div className="space-y-4">
                  <GameSlider
                    label="Reverb Wet Mix"
                    value={vocalFx.reverb_mix}
                    min={0.0}
                    max={0.80}
                    step={0.02}
                    onChange={(reverb_mix) => handleUpdateVocalFx({ reverb_mix })}
                    formatValue={(v) => `${Math.round(v * 100)}%`}
                  />

                  <GameSlider
                    label="Virtual Room Size"
                    value={vocalFx.reverb_room_size}
                    min={0.20}
                    max={0.95}
                    step={0.05}
                    onChange={(reverb_room_size) => handleUpdateVocalFx({ reverb_room_size })}
                    formatValue={(v) => `${Math.round(v * 100)}% (${v < 0.4 ? 'Vocal Booth' : v < 0.65 ? 'Studio Room' : v < 0.85 ? 'Concert Hall' : 'Cathedral'})`}
                  />

                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <GameSlider
                      label="High Damping"
                      value={vocalFx.reverb_damping}
                      min={0.0}
                      max={0.80}
                      step={0.05}
                      onChange={(reverb_damping) => handleUpdateVocalFx({ reverb_damping })}
                      formatValue={(v) => `${Math.round(v * 100)}% (${v < 0.3 ? 'Bright' : 'Warm'})`}
                    />

                    <GameSlider
                      label="Stereo Width"
                      value={vocalFx.reverb_width}
                      min={0.0}
                      max={1.0}
                      step={0.05}
                      onChange={(reverb_width) => handleUpdateVocalFx({ reverb_width })}
                      formatValue={(v) => `${Math.round(v * 100)}% (${v < 0.2 ? 'Mono' : 'Wide'})`}
                    />
                  </div>
                </div>
              </div>

              {/* 2. Tape Slapback & Delay Card */}
              <div className="p-5 rounded-2xl bg-white/[0.02] border border-white/10 space-y-4">
                <div className="flex items-center justify-between pb-3 border-b border-white/5">
                  <div className="flex items-center space-x-2">
                    <span className="w-2 h-2 rounded-full bg-pink-400 shadow-[0_0_8px_rgba(236,72,153,0.8)]" />
                    <h4 className="text-sm font-bold text-white uppercase tracking-wider">Analog Slapback & Delay</h4>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleUpdateVocalFx({ delay_enabled: !vocalFx.delay_enabled })}
                    className={`px-3 py-1 rounded-xl text-xs font-bold border transition-colors ${
                      vocalFx.delay_enabled
                        ? 'bg-pink-500/20 border-pink-500/40 text-pink-300'
                        : 'bg-white/5 border-white/10 text-slate-400'
                    }`}
                  >
                    {vocalFx.delay_enabled ? 'Active' : 'Bypassed'}
                  </button>
                </div>

                <div className="space-y-4">
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                    <GameSlider
                      label="Delay Wet Mix"
                      value={vocalFx.delay_mix}
                      min={0.0}
                      max={0.60}
                      step={0.02}
                      onChange={(delay_mix) => handleUpdateVocalFx({ delay_mix })}
                      formatValue={(v) => `${Math.round(v * 100)}%`}
                    />

                    <GameSlider
                      label="Feedback (Repeats)"
                      value={vocalFx.delay_feedback}
                      min={0.0}
                      max={0.75}
                      step={0.05}
                      onChange={(delay_feedback) => handleUpdateVocalFx({ delay_feedback })}
                      formatValue={(v) => `${Math.round(v * 100)}%`}
                    />
                  </div>

                  <GameSlider
                    label="Delay Time"
                    value={vocalFx.delay_time_ms}
                    min={50.0}
                    max={600.0}
                    step={10.0}
                    onChange={(delay_time_ms) => handleUpdateVocalFx({ delay_time_ms })}
                    formatValue={(v) => `${Math.round(v)}ms (${v <= 100 ? 'Doubler' : v <= 180 ? 'Slapback' : v <= 320 ? 'Rhythmic' : 'Long Echo'})`}
                  />
                </div>
              </div>

              {/* 3. 3-Band Parametric EQ & High-Pass Card */}
              <div className="p-5 rounded-2xl bg-white/[0.02] border border-white/10 space-y-4">
                <div className="flex items-center justify-between pb-3 border-b border-white/5">
                  <div className="flex items-center space-x-2">
                    <span className="w-2 h-2 rounded-full bg-emerald-400 shadow-[0_0_8px_rgba(16,185,129,0.8)]" />
                    <h4 className="text-sm font-bold text-white uppercase tracking-wider">3-Band Parametric EQ & High-Pass</h4>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleUpdateVocalFx({ eq_enabled: !vocalFx.eq_enabled })}
                    className={`px-3 py-1 rounded-xl text-xs font-bold border transition-colors ${
                      vocalFx.eq_enabled
                        ? 'bg-emerald-500/20 border-emerald-500/40 text-emerald-300'
                        : 'bg-white/5 border-white/10 text-slate-400'
                    }`}
                  >
                    {vocalFx.eq_enabled ? 'Active' : 'Bypassed'}
                  </button>
                </div>

                <div className="space-y-4">
                  <GameToggle
                    checked={vocalFx.hpf_enabled}
                    onChange={(hpf_enabled) => handleUpdateVocalFx({ hpf_enabled })}
                    label="80 Hz High-Pass Rumble Filter"
                    description="Eliminates microphone handling rumbles, plosive air puffs, and desk vibrations without impacting vocal fullness."
                  />

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-2">
                    <GameSlider
                      label="Low Warmth (200Hz)"
                      value={vocalFx.eq_low_gain_db}
                      min={-6.0}
                      max={6.0}
                      step={0.5}
                      onChange={(eq_low_gain_db) => handleUpdateVocalFx({ eq_low_gain_db })}
                      formatValue={(v) => `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`}
                    />

                    <GameSlider
                      label="Vocal Presence (3.2kHz)"
                      value={vocalFx.eq_mid_gain_db}
                      min={-6.0}
                      max={6.0}
                      step={0.5}
                      onChange={(eq_mid_gain_db) => handleUpdateVocalFx({ eq_mid_gain_db })}
                      formatValue={(v) => `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`}
                    />

                    <GameSlider
                      label="Air Sheen (10kHz)"
                      value={vocalFx.eq_high_gain_db}
                      min={-6.0}
                      max={6.0}
                      step={0.5}
                      onChange={(eq_high_gain_db) => handleUpdateVocalFx({ eq_high_gain_db })}
                      formatValue={(v) => `${v > 0 ? '+' : ''}${v.toFixed(1)} dB`}
                    />
                  </div>
                </div>
              </div>

              {/* 4. Party Auto-Tune Card */}
              <div className="p-5 rounded-2xl bg-gradient-to-r from-violet-900/20 to-pink-900/20 border border-violet-500/30 space-y-4">
                <div className="flex items-center justify-between pb-3 border-b border-white/5">
                  <div className="flex items-center space-x-2">
                    <span className="w-2 h-2 rounded-full bg-violet-400 shadow-[0_0_8px_rgba(139,92,246,0.8)]" />
                    <h4 className="text-sm font-bold text-white uppercase tracking-wider">Party Auto-Tune Mode</h4>
                  </div>
                  <button
                    type="button"
                    onClick={() => handleUpdateVocalFx({ autotune_enabled: !vocalFx.autotune_enabled })}
                    className={`px-3 py-1 rounded-xl text-xs font-bold border transition-colors ${
                      vocalFx.autotune_enabled
                        ? 'bg-violet-500/30 border-violet-400 text-violet-200'
                        : 'bg-white/5 border-white/10 text-slate-400'
                    }`}
                  >
                    {vocalFx.autotune_enabled ? 'Active' : 'Disabled'}
                  </button>
                </div>

                <div className="space-y-4">
                  <p className="text-xs text-slate-300 leading-relaxed">
                    Quantizes microphone monitor audio in real-time to nearest pitch semitones for modern pop and trap vocal party effects.
                  </p>

                  <GameSlider
                    label="Correction Snap Speed"
                    value={vocalFx.autotune_speed}
                    min={0.3}
                    max={1.0}
                    step={0.05}
                    onChange={(autotune_speed) => handleUpdateVocalFx({ autotune_speed })}
                    formatValue={(v) => `${Math.round(v * 100)}% (${v >= 0.8 ? 'Hard T-Pain' : 'Smooth Vocal Polish'})`}
                  />
                </div>
              </div>
            </div>
          )}

          {/* SECTION: Echo Cancellation & Bleed */}
          {activeCategory === 'echo' && (
            <div className="space-y-6">
              <GameToggle
                isFocused={focusPane === 'options' && focusedOptionIdx === 0}
                checked={echoConfig.enabled}
                onChange={(enabled) => handleUpdateEchoConfig({ enabled })}
                label="Acoustic Echo Cancellation (AEC)"
                description="Subtracted speaker sound from microphone feeds so karaoke accompaniment doesn't trigger false singer pitch detection."
              />

              <div className="space-y-4">
                <GameSlider
                  isFocused={focusPane === 'options' && focusedOptionIdx === 1}
                  label="Cancellation Aggressiveness"
                  value={echoConfig.aggressiveness}
                  min={0.5}
                  max={2.5}
                  step={0.1}
                  onChange={(aggressiveness) => handleUpdateEchoConfig({ aggressiveness })}
                  formatValue={(v) => `${Math.round(v * 10) / 10}x`}
                />

                <GameSlider
                  isFocused={focusPane === 'options' && focusedOptionIdx === 2}
                  label="Dynamic Gate Coupling"
                  value={echoConfig.dynamic_gate_coupling}
                  min={0.05}
                  max={0.95}
                  step={0.05}
                  onChange={(dynamic_gate_coupling) => handleUpdateEchoConfig({ dynamic_gate_coupling })}
                  formatValue={(v) => `${Math.round(v * 100)}%`}
                />
              </div>

              {/* Calibration Tool */}
              <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                <div className="flex items-center justify-between">
                  <div>
                    <h5 className="font-bold text-white text-sm">Room Echo Calibration</h5>
                    <p className="text-xs text-slate-400 mt-0.5">
                      Plays a brief audio chirp sequence to calculate exact acoustic room delay and speaker bleed.
                    </p>
                  </div>

                  <button
                    type="button"
                    disabled={isCalibrating}
                    onClick={handleRunCalibration}
                    className={`px-5 py-2.5 rounded-xl bg-gradient-to-r from-aura-accent to-aura-accentCyan text-white font-bold text-xs flex items-center space-x-2 shadow-lg shadow-aura-accent/30 disabled:opacity-50 transition-all active:scale-95 ${
                      focusPane === 'options' && focusedOptionIdx === 3 ? 'ring-2 ring-aura-accentCyan' : ''
                    }`}
                  >
                    <Activity className={`w-4 h-4 ${isCalibrating ? 'animate-spin' : ''}`} />
                    <span>{isCalibrating ? 'Calibrating Room...' : 'Run Room Test'}</span>
                  </button>
                </div>

                {calibrationResult && (
                  <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/30 text-emerald-300 text-xs space-y-1">
                    <div className="font-bold flex items-center space-x-2">
                      <CheckCircle2 className="w-4 h-4 text-emerald-400" />
                      <span>{calibrationResult.description}</span>
                    </div>
                    <div className="font-mono text-[11px] text-emerald-400/80">
                      Measured Latency: {calibrationResult.delay_ms} ms • Coupling Ratio:{' '}
                      {Math.round(calibrationResult.coupling_ratio * 100)}% • Correlation:{' '}
                      {Math.round(calibrationResult.correlation_score * 100)}%
                    </div>
                  </div>
                )}
              </div>
            </div>
          )}

          {/* SECTION: Players & Profiles */}
          {activeCategory === 'players' && (
            <div className="space-y-6">
              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-base font-bold text-white">Singer Profiles</h4>
                  <p className="text-xs text-slate-400">Configure players and their default assigned microphones</p>
                </div>

                <button
                  type="button"
                  onClick={() => {
                    const nextId = players.length + 1;
                    onChangePlayers([
                      ...players,
                      {
                        id: nextId,
                        name: `Player ${nextId}`,
                        assignedMicId: mics[0]?.id || 'mic-1',
                        color: MIC_COLOR_PRESETS[players.length % MIC_COLOR_PRESETS.length].hex,
                      },
                    ]);
                  }}
                  className={`px-4 py-2.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs flex items-center space-x-2 shadow-lg shadow-aura-accent/25 transition-all active:scale-95 ${
                    focusPane === 'options' && focusedOptionIdx === 0 ? 'ring-2 ring-aura-accentCyan' : ''
                  }`}
                >
                  <Plus className="w-4 h-4" />
                  <span>Add Player</span>
                </button>
              </div>

              <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                {players.map((player, idx) => {
                  const micOptions = mics.map((m) => ({
                    value: m.id,
                    label: m.name,
                    color: m.color,
                  }));

                  const isPlayerFocused = focusPane === 'options' && focusedOptionIdx === idx + 1;

                  return (
                    <div
                      key={player.id}
                      className={`p-5 rounded-2xl bg-white/[0.03] border transition-all space-y-4 ${
                        isPlayerFocused ? 'border-aura-accentCyan ring-2 ring-aura-accentCyan/80 bg-white/[0.06]' : 'border-white/10 hover:border-white/20'
                      }`}
                    >
                      <div className="flex items-center justify-between">
                        <div className="flex items-center space-x-3">
                          <div
                            className="w-8 h-8 rounded-xl flex items-center justify-center font-black text-xs text-white shadow-md"
                            style={{ backgroundColor: player.color || '#8B5CF6' }}
                          >
                            P{idx + 1}
                          </div>
                          <input
                            type="text"
                            value={player.name}
                            onChange={(e) => {
                              const next = [...players];
                              next[idx].name = e.target.value;
                              onChangePlayers(next);
                            }}
                            className="bg-black/30 border border-white/10 font-bold text-white text-sm focus:outline-none focus:ring-2 focus:ring-aura-accentCyan px-3 py-1.5 rounded-xl"
                            placeholder="Player Name"
                          />
                        </div>

                        {players.length > 1 && (
                          <button
                            type="button"
                            onClick={() => onChangePlayers(players.filter((p) => p.id !== player.id))}
                            className="p-2 rounded-xl text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors"
                          >
                            <Trash2 className="w-4 h-4" />
                          </button>
                        )}
                      </div>

                      <GameSelect
                        label="Default Assigned Microphone"
                        value={player.assignedMicId || (mics[0]?.id ?? '')}
                        options={micOptions}
                        onChange={(micId) => {
                          const next = [...players];
                          next[idx].assignedMicId = micId;
                          onChangePlayers(next);
                        }}
                      />
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {/* SECTION: Song Folders */}
          {activeCategory === 'library' && (
            <div className="space-y-6">
              <div className="flex items-center justify-between">
                <div>
                  <h4 className="text-base font-bold text-white">Song Directories</h4>
                  <p className="text-xs text-slate-400">AuraKaraoke scans these folders recursively for UltraStar .txt songs</p>
                </div>

                <div className="flex items-center space-x-3">
                  <button
                    type="button"
                    onClick={async () => {
                      const selected = await openFolderDialog();
                      if (selected) {
                        await addLibraryFolder(selected);
                        await loadFolders();
                        onLibraryUpdated();
                      }
                    }}
                    className={`px-4 py-2.5 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-xs flex items-center space-x-2 shadow-lg shadow-aura-accent/25 transition-all active:scale-95 ${
                      focusPane === 'options' && focusedOptionIdx === 0 ? 'ring-2 ring-aura-accentCyan' : ''
                    }`}
                  >
                    <Plus className="w-4 h-4" />
                    <span>Add Local Folder</span>
                  </button>

                  <button
                    type="button"
                    onClick={onLibraryUpdated}
                    className="px-4 py-2.5 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs flex items-center space-x-2 transition-all active:scale-95"
                  >
                    <RotateCcw className="w-4 h-4" />
                    <span>Rescan Library</span>
                  </button>
                </div>
              </div>

              <div className="space-y-3">
                {libraryFolders.length === 0 ? (
                  <div className="p-8 rounded-2xl bg-white/[0.02] border border-white/10 text-center text-slate-400">
                    No custom folders configured. AuraKaraoke uses the default local <code className="text-aura-accentCyan">./songs</code> folder.
                  </div>
                ) : (
                  libraryFolders.map((folder) => (
                    <div
                      key={folder}
                      className="p-4 rounded-2xl bg-white/[0.03] border border-white/10 flex items-center justify-between"
                    >
                      <div className="flex items-center space-x-3 truncate">
                        <FolderOpen className="w-5 h-5 text-aura-accent flex-shrink-0" />
                        <span className="font-mono text-xs text-slate-300 truncate">{folder}</span>
                      </div>

                      <button
                        type="button"
                        onClick={async () => {
                          await removeLibraryFolder(folder);
                          await loadFolders();
                          onLibraryUpdated();
                        }}
                        className="p-2 rounded-xl text-slate-500 hover:text-rose-400 hover:bg-rose-500/10 transition-colors ml-4 flex-shrink-0"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    </div>
                  ))
                )}
              </div>
            </div>
          )}

          {/* SECTION: Audio Calibration & Latency */}
          {activeCategory === 'latency' && (
            <div className="space-y-6">
              <GameSlider
                isFocused={focusPane === 'options' && focusedOptionIdx === 0}
                label="Audio-to-Video Latency Offset"
                value={latencyOffset}
                min={-200}
                max={200}
                step={5}
                onChange={onChangeLatency}
                unit="ms"
              />

              <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-3">
                <div className="flex items-center space-x-2 text-aura-accentCyan font-bold text-sm">
                  <Sliders className="w-4 h-4" />
                  <span>How to calibrate for your TV / Home Cinema</span>
                </div>
                <p className="text-xs text-slate-400 leading-relaxed">
                  If your TV or soundbar introduces audio delay via HDMI or Bluetooth, adjust the slider so that the notes on screen match the exact moment the vocals play through the speakers.
                  Negative offsets make note highway bubbles arrive earlier; positive offsets delay them.
                </p>
              </div>
            </div>
          )}

          {/* SECTION: Gameplay & Rules */}
          {activeCategory === 'gameplay' && (
            <div className="space-y-6">
              {/* Pitch Accuracy & Scoring Difficulty Selector */}
              <div
                className={`p-6 rounded-2xl border transition-all ${
                  focusPane === 'options' && focusedOptionIdx === 0
                    ? 'bg-white/[0.09] border-aura-accentCyan ring-2 ring-aura-accentCyan shadow-[0_0_25px_rgba(6,182,212,0.45)]'
                    : 'bg-aura-card/60 border-aura-border'
                }`}
              >
                <div className="flex items-center justify-between mb-4">
                  <div>
                    <div className="flex items-center space-x-2">
                      <Gauge className="w-5 h-5 text-aura-accentCyan" />
                      <h4 className="font-bold text-white text-base">Pitch Accuracy & Difficulty</h4>
                    </div>
                    <p className="text-xs text-slate-400 mt-1">
                      Control how strictly sung pitch must match target notes to score points and streak combo.
                    </p>
                  </div>
                  <span className="px-3 py-1 rounded-full bg-white/10 text-xs font-mono font-bold text-cyan-300 border border-cyan-500/30">
                    {PITCH_DIFFICULTY_CONFIGS[pitchDifficulty]?.toleranceText}
                  </span>
                </div>

                <div className="grid grid-cols-1 md:grid-cols-2 gap-3 mt-4">
                  {(['easy', 'medium', 'hard', 'strict'] as PitchDifficulty[]).map((diff) => {
                    const cfg = PITCH_DIFFICULTY_CONFIGS[diff];
                    const isSelected = pitchDifficulty === diff;
                    return (
                      <button
                        key={diff}
                        type="button"
                        onClick={() => onChangePitchDifficulty(diff)}
                        className={`p-4 rounded-xl border text-left transition-all relative ${
                          isSelected
                            ? 'bg-gradient-to-r from-aura-accent/20 to-cyan-500/20 border-cyan-400 shadow-[0_0_20px_rgba(6,182,212,0.25)] ring-1 ring-cyan-400'
                            : 'bg-black/30 border-white/5 hover:border-white/20 hover:bg-white/[0.03]'
                        }`}
                      >
                        <div className="flex items-center justify-between">
                          <div className="flex items-center space-x-2">
                            <span className="font-bold text-sm text-white">{cfg.name}</span>
                            <span
                              className={`text-[10px] px-2 py-0.5 rounded-full font-mono font-bold ${
                                isSelected
                                  ? 'bg-cyan-400 text-black'
                                  : 'bg-white/10 text-slate-300'
                              }`}
                            >
                              {cfg.badge}
                            </span>
                          </div>
                          {isSelected && <Check className="w-4 h-4 text-cyan-400" />}
                        </div>
                        <p className="text-xs text-slate-400 mt-2 leading-relaxed">
                          {cfg.description}
                        </p>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Octave Tolerance */}
              <GameToggle
                isFocused={focusPane === 'options' && focusedOptionIdx === 1}
                checked={octaveTolerance}
                onChange={onToggleOctaveTolerance}
                label="Octave Tolerance"
                description="Allows male singers to hit high female notes an octave lower (and vice-versa) without penalty. Recommended for casual party play."
              />

              {/* Scoring Rules Summary */}
              <div className="p-6 rounded-2xl bg-white/[0.02] border border-white/10 space-y-3">
                <h5 className="font-bold text-white text-sm">Active Scoring Engine Rules</h5>
                <div className="grid grid-cols-2 gap-3 text-xs pt-1">
                  <div className="p-3 rounded-xl bg-black/30 border border-white/5">
                    <span className="text-slate-400 block text-[10px] uppercase font-bold">Accuracy Tolerance</span>
                    <span className="text-white font-mono font-bold text-sm mt-0.5 block">
                      {PITCH_DIFFICULTY_CONFIGS[pitchDifficulty]?.toleranceText}
                    </span>
                  </div>
                  <div className="p-3 rounded-xl bg-black/30 border border-white/5">
                    <span className="text-slate-400 block text-[10px] uppercase font-bold">Vocal Attack Scoop</span>
                    <span className="text-emerald-400 font-mono font-bold text-sm mt-0.5 block">
                      {PITCH_DIFFICULTY_CONFIGS[pitchDifficulty]?.allowOnsetScoop ? '160ms Window' : 'Disabled (Strict)'}
                    </span>
                  </div>
                  <div className="p-3 rounded-xl bg-black/30 border border-white/5">
                    <span className="text-slate-400 block text-[10px] uppercase font-bold">Golden Note Multiplier</span>
                    <span className="text-aura-accent font-mono font-bold text-sm mt-0.5 block">2.0x</span>
                  </div>
                  <div className="p-3 rounded-xl bg-black/30 border border-white/5">
                    <span className="text-slate-400 block text-[10px] uppercase font-bold">Freestyle Notes</span>
                    <span className="text-cyan-400 font-mono font-bold text-sm mt-0.5 block">Full Points</span>
                  </div>
                </div>
              </div>
            </div>
          )}

          {/* SECTION: Controller Mapping */}
          {activeCategory === 'controls' && (
            <div className="space-y-6">
              <div className="p-6 rounded-2xl bg-white/[0.02] border border-white/10 space-y-4">
                <h5 className="font-bold text-white text-sm">Gamepad & Remote Layout</h5>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4 text-xs">
                  <div className="p-4 rounded-xl bg-black/30 border border-white/5 space-y-2">
                    <span className="font-bold text-aura-accentCyan block">Menu Navigation</span>
                    <div className="flex justify-between text-slate-300">
                      <span>D-Pad / Left Stick</span>
                      <span className="font-mono text-white">Navigate Grid & Options</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>A / Cross / Enter</span>
                      <span className="font-mono text-white">Select / Go to Stage</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>B / Circle / Esc</span>
                      <span className="font-mono text-white">Back / Exit Stage</span>
                    </div>
                  </div>

                  <div className="p-4 rounded-xl bg-black/30 border border-white/5 space-y-2">
                    <span className="font-bold text-aura-accentPink block">Quick Actions</span>
                    <div className="flex justify-between text-slate-300">
                      <span>LB / RB (Q / E)</span>
                      <span className="font-mono text-white">Switch Modes / Tabs</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>Y / Triangle ( / )</span>
                      <span className="font-mono text-white">Global Track Search</span>
                    </div>
                    <div className="flex justify-between text-slate-300">
                      <span>X / Square</span>
                      <span className="font-mono text-white">Toggle Solo / Duet Mode</span>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
