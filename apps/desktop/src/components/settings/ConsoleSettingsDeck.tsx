import React, { useState, useEffect, useRef } from 'react';
import {
  Mic,
  Wand2,
  ShieldCheck,
  Users,
  FolderOpen,
  Sliders,
  Gamepad2,
  Gauge,
  Plus,
  Trash2,
  Activity,
  CheckCircle2,
  Volume2,
  RotateCcw,
  Sparkles,
  ArrowLeft,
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
} from '../../types';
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
} from '../../services/api';
import { gameSound } from '../../audio/gameAudio';
import { useGameInput } from '../../hooks/useGameInput';

export type SettingsCategory =
  | 'mics'
  | 'vocalfx'
  | 'echo'
  | 'players'
  | 'library'
  | 'latency'
  | 'gameplay'
  | 'controls';

interface ConsoleSettingsDeckProps {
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

export const ConsoleSettingsDeck: React.FC<ConsoleSettingsDeckProps> = ({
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

  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [libraryFolders, setLibraryFolders] = useState<string[]>([]);

  // Testing mic
  const [testingMicId, setTestingMicId] = useState<string | null>(null);
  const [livePitch, setLivePitch] = useState<PitchResult | null>(null);
  const activeTestCleanupRef = useRef<(() => void) | null>(null);

  // Monitor Volume
  const [micPlaybackVolume, setMicPlaybackVolumeState] = useState<number>(0.8);

  // Echo cancellation
  const [echoConfig, setEchoConfig] = useState<EchoCancellerConfig>({
    enabled: true,
    aggressiveness: 1.0,
    dynamic_gate_coupling: 0.35,
  });
  const [calibrationResult, setCalibrationResult] = useState<EchoCalibrationResult | null>(null);
  const [isCalibrating, setIsCalibrating] = useState(false);

  // Vocal FX
  const [vocalFx, setVocalFx] = useState<VocalFxConfig>(DEFAULT_VOCAL_FX);

  useEffect(() => {
    fetchAudioDevices().then(setDevices).catch(console.warn);
    getLibraryFolders().then(setLibraryFolders).catch(console.warn);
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

    try {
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
    } catch (e) {
      console.warn('Failed to start test mic:', e);
      setTestingMicId(null);
    }
  };

  const categories: { id: SettingsCategory; label: string; icon: React.ReactNode; desc: string }[] = [
    {
      id: 'mics',
      label: 'Microphones & Audio',
      icon: <Mic className="w-5 h-5" />,
      desc: 'Pair USB/XLR microphones, assign audio hardware interfaces, channels, and test live vocal pitch tracking.',
    },
    {
      id: 'vocalfx',
      label: 'Vocal FX & Studio',
      icon: <Wand2 className="w-5 h-5" />,
      desc: 'Studio reverb, delay, 3-band parametric EQ, and pitch correction.',
    },
    {
      id: 'echo',
      label: 'Echo Cancellation',
      icon: <ShieldCheck className="w-5 h-5" />,
      desc: 'Speaker bleed suppression and acoustic room delay calibration.',
    },
    {
      id: 'latency',
      label: 'AV Latency Calibration',
      icon: <Sliders className="w-5 h-5" />,
      desc: 'Align TV display audio latency so your voice trail matches the notes perfectly.',
    },
    {
      id: 'players',
      label: 'Players & Profiles',
      icon: <Users className="w-5 h-5" />,
      desc: 'Manage singer profiles, avatar colors, and default mic assignments.',
    },
    {
      id: 'library',
      label: 'Song Folders',
      icon: <FolderOpen className="w-5 h-5" />,
      desc: 'Manage UltraStar song directories on your local drive.',
    },
    {
      id: 'gameplay',
      label: 'Game Rules & Scoring',
      icon: <Gauge className="w-5 h-5" />,
      desc: 'Configure pitch difficulty tolerances and scoring rules.',
    },
    {
      id: 'controls',
      label: 'Controller & Shortcuts',
      icon: <Gamepad2 className="w-5 h-5" />,
      desc: 'Controller button layouts and living-room keyboard shortcuts.',
    },
  ];

  const currentCategoryIdx = categories.findIndex((c) => c.id === activeCategory);

  useGameInput({
    onNavigate: (dir) => {
      if (focusPane === 'categories') {
        if (dir === 'up' && currentCategoryIdx > 0) {
          setActiveCategory(categories[currentCategoryIdx - 1].id);
        } else if (dir === 'down' && currentCategoryIdx < categories.length - 1) {
          setActiveCategory(categories[currentCategoryIdx + 1].id);
        } else if (dir === 'right') {
          setFocusPane('options');
        }
      } else {
        if (dir === 'left') {
          setFocusPane('categories');
        }
      }
    },
    onConfirm: () => {
      if (focusPane === 'categories') {
        setFocusPane('options');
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
    },
    onNextTab: () => {
      const nextIdx = (currentCategoryIdx + 1) % categories.length;
      setActiveCategory(categories[nextIdx].id);
    },
  });

  return (
    <div className="flex-1 flex flex-col relative z-10 overflow-hidden select-none bg-[#0B0826]/75 backdrop-blur-2xl">
      <div className="flex-1 flex overflow-hidden px-8 lg:px-12 py-8 max-w-7xl mx-auto w-full gap-8">
        {/* Left Category Navigation Rail */}
        <aside className="w-80 flex-shrink-0 flex flex-col justify-between">
          <div className="space-y-2">
            <div className="pb-4 border-b border-white/10">
              <h2 className="text-xl font-black text-white uppercase tracking-wider">
                System Control Center
              </h2>
              <p className="text-xs text-slate-400 mt-0.5">
                Living-room hardware & game configuration
              </p>
            </div>

            <nav className="space-y-1.5 pt-2 pr-1 overflow-y-auto max-h-[calc(100vh-220px)] scrollbar-none">
              {categories.map((cat) => {
                const isSelected = activeCategory === cat.id;
                const isRailFocused = focusPane === 'categories' && isSelected;

                return (
                  <button
                    key={cat.id}
                    type="button"
                    onClick={() => {
                      setActiveCategory(cat.id);
                      setFocusPane('options');
                      gameSound.playTabSwitch();
                    }}
                    className={`w-full flex items-center space-x-3.5 px-4 py-3 rounded-2xl text-left transition-all cursor-pointer ${
                      isSelected
                        ? `bg-gradient-to-r from-violet-600 to-indigo-600 text-white shadow-[0_0_20px_rgba(139,92,246,0.5)] ${
                            isRailFocused ? 'ring-2 ring-white scale-102' : ''
                          }`
                        : 'text-slate-400 hover:text-white hover:bg-white/5'
                    }`}
                  >
                    <div
                      className={`p-2 rounded-xl ${
                        isSelected ? 'bg-white/20 text-white' : 'bg-white/5 text-slate-400'
                      }`}
                    >
                      {cat.icon}
                    </div>
                    <div className="truncate min-w-0">
                      <div className="font-extrabold text-xs sm:text-sm tracking-wide uppercase truncate">
                        {cat.label}
                      </div>
                    </div>
                  </button>
                );
              })}
            </nav>
          </div>

          {/* Quick Return to Tracks */}
          <button
            type="button"
            onClick={onBackToLibrary}
            className="w-full py-3 px-4 rounded-2xl bg-white/5 hover:bg-white/10 border border-white/10 text-slate-200 font-extrabold text-xs uppercase tracking-wider flex items-center justify-center space-x-2 transition-all cursor-pointer"
          >
            <ArrowLeft className="w-4 h-4 text-slate-300" />
            <span>Return to Song Library (B / Esc)</span>
          </button>
        </aside>

        {/* Right Settings Content Stage */}
        <main className="flex-1 flex flex-col bg-[#130E40]/90 border border-white/20 rounded-3xl p-8 lg:p-10 overflow-y-auto shadow-2xl relative scrollbar-none">
          {/* Active Category Header */}
          <div className="pb-6 border-b border-white/10 flex items-center justify-between">
            <div>
              <h1 className="text-2xl font-black text-white uppercase tracking-wider">
                {categories.find((c) => c.id === activeCategory)?.label}
              </h1>
              <p className="text-xs sm:text-sm text-slate-400 mt-1 max-w-xl">
                {categories.find((c) => c.id === activeCategory)?.desc}
              </p>
            </div>
          </div>

          {/* Body Content per Category */}
          <div className="py-6 space-y-6">
            {/* 1. Microphones & Audio */}
            {activeCategory === 'mics' && (
              <div className="space-y-6">
                <div className="grid grid-cols-1 gap-5">
                  {mics.map((mic, idx) => {
                    const isTesting = testingMicId === mic.id;
                    return (
                      <div
                        key={mic.id}
                        className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4"
                      >
                        <div className="flex items-center justify-between">
                          <div className="flex items-center space-x-3">
                            <span
                              className="w-3.5 h-3.5 rounded-full shadow-lg"
                              style={{ backgroundColor: mic.color || '#06B6D4' }}
                            />
                            <h3 className="text-base font-black text-white uppercase tracking-wider">
                              {mic.name}
                            </h3>
                          </div>

                          <button
                            type="button"
                            onClick={() => toggleTestMic(mic)}
                            className={`px-4 py-1.5 rounded-xl text-xs font-black uppercase tracking-wider transition-all cursor-pointer ${
                              isTesting
                                ? 'bg-emerald-500 text-black shadow-[0_0_15px_#10B981]'
                                : 'bg-white/10 hover:bg-white/20 text-white'
                            }`}
                          >
                            {isTesting ? 'Stop Test' : 'Test Microphone'}
                          </button>
                        </div>

                        {/* Device & Channel Selector */}
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                          <div>
                            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                              Audio Interface Device
                            </label>
                            <select
                              value={mic.deviceId || ''}
                              onChange={(e) => {
                                const next = [...mics];
                                const selectedDev = devices.find((d) => d.id === e.target.value);
                                next[idx].deviceId = e.target.value;
                                next[idx].deviceName = selectedDev?.display_name || 'Selected Device';
                                onChangeMics(next);
                              }}
                              className="w-full px-3 py-2 rounded-xl bg-white/10 border border-white/10 text-white text-xs font-bold focus:outline-none focus:border-cyan-400"
                            >
                              <option value="">Default Audio Interface</option>
                              {devices.map((d) => (
                                <option key={d.id} value={d.id} className="bg-[#121526]">
                                  {d.display_name} ({d.max_channels} In)
                                </option>
                              ))}
                            </select>
                          </div>

                          <div>
                            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                              Interface Input Channel
                            </label>
                            <select
                              value={mic.channel}
                              onChange={(e) => {
                                const next = [...mics];
                                next[idx].channel = Number(e.target.value);
                                onChangeMics(next);
                              }}
                              className="w-full px-3 py-2 rounded-xl bg-white/10 border border-white/10 text-white text-xs font-bold focus:outline-none focus:border-cyan-400"
                            >
                              <option value={1} className="bg-[#121526]">Channel 1 (Left / XLR 1)</option>
                              <option value={2} className="bg-[#121526]">Channel 2 (Right / XLR 2)</option>
                            </select>
                          </div>
                        </div>

                        {/* Live Pitch Meter if testing */}
                        {isTesting && livePitch && (
                          <div className="p-3 rounded-xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-between text-xs font-mono text-emerald-300">
                            <span>Detected Pitch: <strong>{livePitch.note_name || 'Silent'}</strong> ({livePitch.frequency ? `${Math.round(livePitch.frequency)} Hz` : '0 Hz'})</span>
                            <span>Clarity: {Math.round(livePitch.clarity * 100)}%</span>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>

                {/* Speaker Monitor Volume */}
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between">
                  <div>
                    <span className="text-sm font-black text-white uppercase tracking-wider block">
                      Live Voice Speaker Monitoring Volume
                    </span>
                    <span className="text-xs text-slate-400">
                      Mix your live singing voice into the TV speakers during gameplay
                    </span>
                  </div>
                  <div className="flex items-center space-x-3">
                    <input
                      type="range"
                      min={0}
                      max={1.5}
                      step={0.05}
                      value={micPlaybackVolume}
                      onChange={(e) => {
                        const val = parseFloat(e.target.value);
                        setMicPlaybackVolumeState(val);
                        setMicPlaybackVolume(val).catch(console.warn);
                      }}
                      className="w-48 accent-cyan-400"
                    />
                    <span className="font-mono text-sm font-bold text-white w-12 text-right">
                      {Math.round(micPlaybackVolume * 100)}%
                    </span>
                  </div>
                </div>
              </div>
            )}

            {/* 2. Vocal FX Studio */}
            {activeCategory === 'vocalfx' && (
              <div className="space-y-6">
                <div>
                  <h3 className="text-sm font-black text-white uppercase tracking-wider mb-3">
                    Quick Studio Presets
                  </h3>
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-4">
                    {Object.entries(VOCAL_FX_PRESETS).map(([name, preset]) => (
                      <button
                        key={name}
                        type="button"
                        onClick={() => {
                          setVocalFx((prev) => {
                            const updated = { ...prev, ...preset };
                            setVocalFxSettings(updated).catch(console.warn);
                            return updated;
                          });
                          gameSound.playConfirm();
                        }}
                        className="p-4 rounded-2xl bg-white/5 hover:bg-white/10 border border-white/10 text-left transition-all cursor-pointer group"
                      >
                        <Wand2 className="w-5 h-5 text-cyan-400 mb-2 group-hover:scale-110 transition-transform" />
                        <span className="font-black text-xs text-white uppercase block">
                          {name}
                        </span>
                        <span className="text-[10px] text-slate-400 block mt-0.5">
                          Instant Preset
                        </span>
                      </button>
                    ))}
                  </div>
                </div>

                {/* Studio Reverb & Compression Sliders */}
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                  <span className="text-sm font-black text-white uppercase tracking-wider block">
                    Concert Hall Reverb Mix
                  </span>
                  <div className="flex items-center space-x-4">
                    <input
                      type="range"
                      min={0}
                      max={1}
                      step={0.05}
                      value={vocalFx.reverb_mix}
                      onChange={(e) => {
                        const val = parseFloat(e.target.value);
                        setVocalFx((prev) => {
                          const updated = { ...prev, reverb_mix: val };
                          setVocalFxSettings(updated).catch(console.warn);
                          return updated;
                        });
                      }}
                      className="flex-1 accent-violet-400"
                    />
                    <span className="font-mono text-sm font-bold text-white w-12 text-right">
                      {Math.round(vocalFx.reverb_mix * 100)}%
                    </span>
                  </div>
                </div>
              </div>
            )}

            {/* 3. Echo Cancellation */}
            {activeCategory === 'echo' && (
              <div className="space-y-6">
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between">
                  <div>
                    <span className="text-sm font-black text-white uppercase tracking-wider block">
                      Acoustic Echo Cancellation
                    </span>
                    <span className="text-xs text-slate-400">
                      Prevents TV background music from scoring false singing notes
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      const next = !echoConfig.enabled;
                      setEchoConfig((prev) => ({ ...prev, enabled: next }));
                      setEchoCancellationSettings({ ...echoConfig, enabled: next }).catch(console.warn);
                    }}
                    className={`px-5 py-2 rounded-xl text-xs font-black uppercase transition-all cursor-pointer ${
                      echoConfig.enabled
                        ? 'bg-cyan-500 text-black shadow-[0_0_15px_#06B6D4]'
                        : 'bg-white/10 text-slate-400'
                    }`}
                  >
                    {echoConfig.enabled ? 'Enabled' : 'Disabled'}
                  </button>
                </div>

                {/* Room Calibration Button */}
                <div className="p-6 rounded-2xl bg-white/[0.03] border border-white/10 space-y-3">
                  <span className="text-sm font-black text-white uppercase tracking-wider block">
                    Room Acoustic Latency Sweep
                  </span>
                  <p className="text-xs text-slate-400">
                    Plays a safe acoustic chirp to calculate the physical air distance between TV speakers and microphones.
                  </p>
                  <button
                    type="button"
                    disabled={isCalibrating}
                    onClick={async () => {
                      setIsCalibrating(true);
                      try {
                        const res = await runRoomEchoCalibration(testingMicId || undefined);
                        setCalibrationResult(res);
                      } catch (e) {
                        console.warn(e);
                      } finally {
                        setIsCalibrating(false);
                      }
                    }}
                    className="px-6 py-2.5 rounded-xl bg-violet-600 hover:bg-violet-500 text-white font-extrabold text-xs uppercase tracking-wider shadow cursor-pointer disabled:opacity-50"
                  >
                    {isCalibrating ? 'Calibrating Room...' : 'Run Room Echo Calibration'}
                  </button>

                  {calibrationResult && (
                    <div className="mt-3 p-3 rounded-xl bg-cyan-950/40 border border-cyan-500/30 text-cyan-300 text-xs font-mono">
                      Measured Latency: <strong>{calibrationResult.delay_ms.toFixed(1)} ms</strong> | Coupling: {Math.round(calibrationResult.coupling_ratio * 100)}%
                    </div>
                  )}
                </div>
              </div>
            )}

            {/* 4. AV Latency Sync */}
            {activeCategory === 'latency' && (
              <div className="space-y-6">
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                  <div className="flex items-center justify-between">
                    <div>
                      <span className="text-sm font-black text-white uppercase tracking-wider block">
                        TV Audio/Visual Latency Offset
                      </span>
                      <span className="text-xs text-slate-400">
                        Compensates for Bluetooth soundbars, HDMI ARC, or TV image processing lag
                      </span>
                    </div>
                    <span className="font-mono text-lg font-black text-cyan-400">
                      {latencyOffset >= 0 ? `+${latencyOffset}` : latencyOffset} ms
                    </span>
                  </div>

                  {/* Stepper Buttons */}
                  <div className="flex items-center space-x-2">
                    <button
                      type="button"
                      onClick={() => onChangeLatency(latencyOffset - 10)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      -10 ms
                    </button>
                    <button
                      type="button"
                      onClick={() => onChangeLatency(latencyOffset - 1)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      -1 ms
                    </button>
                    <button
                      type="button"
                      onClick={() => onChangeLatency(0)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      Reset (0 ms)
                    </button>
                    <button
                      type="button"
                      onClick={() => onChangeLatency(latencyOffset + 1)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      +1 ms
                    </button>
                    <button
                      type="button"
                      onClick={() => onChangeLatency(latencyOffset + 10)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      +10 ms
                    </button>
                  </div>
                </div>

                {/* Octave Tolerance */}
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between">
                  <div>
                    <span className="text-sm font-black text-white uppercase tracking-wider block">
                      Octave Tolerance
                    </span>
                    <span className="text-xs text-slate-400">
                      Allows singing an octave higher or lower while still scoring 100% points
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => onToggleOctaveTolerance(!octaveTolerance)}
                    className={`px-5 py-2 rounded-xl text-xs font-black uppercase transition-all cursor-pointer ${
                      octaveTolerance
                        ? 'bg-emerald-500 text-black shadow-[0_0_15px_#10B981]'
                        : 'bg-white/10 text-slate-400'
                    }`}
                  >
                    {octaveTolerance ? 'Enabled' : 'Disabled'}
                  </button>
                </div>
              </div>
            )}

            {/* 5. Players & Profiles */}
            {activeCategory === 'players' && (
              <div className="space-y-4">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-400">
                    Singer Profiles
                  </span>
                  <button
                    type="button"
                    onClick={() => {
                      const newId = Date.now();
                      onChangePlayers([
                        ...players,
                        { id: newId, name: `Player ${players.length + 1}` },
                      ]);
                    }}
                    className="flex items-center space-x-1 px-3 py-1.5 rounded-xl bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                  >
                    <Plus className="w-3.5 h-3.5" />
                    <span>Add Profile</span>
                  </button>
                </div>

                {players.map((player, idx) => (
                  <div
                    key={player.id}
                    className="p-4 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between"
                  >
                    <input
                      type="text"
                      value={player.name}
                      onChange={(e) => {
                        const next = [...players];
                        next[idx].name = e.target.value;
                        onChangePlayers(next);
                      }}
                      className="px-3 py-2 rounded-xl bg-white/10 border border-white/10 text-white text-sm font-bold focus:outline-none focus:border-cyan-400"
                    />

                    {players.length > 1 && (
                      <button
                        type="button"
                        onClick={() => {
                          onChangePlayers(players.filter((p) => p.id !== player.id));
                        }}
                        className="p-2 text-slate-500 hover:text-rose-400 cursor-pointer"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    )}
                  </div>
                ))}
              </div>
            )}

            {/* 6. Song Folders */}
            {activeCategory === 'library' && (
              <div className="space-y-4">
                <div className="flex items-center justify-between mb-2">
                  <span className="text-xs font-bold uppercase tracking-wider text-slate-400">
                    Linked UltraStar Directories
                  </span>
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        const folder = await openFolderDialog();
                        if (folder) {
                          await addLibraryFolder(folder);
                          const updated = await getLibraryFolders();
                          setLibraryFolders(updated);
                          onLibraryUpdated();
                        }
                      } catch (e) {
                        console.warn(e);
                      }
                    }}
                    className="flex items-center space-x-1 px-4 py-2 rounded-xl bg-violet-600 hover:bg-violet-500 text-white text-xs font-extrabold cursor-pointer"
                  >
                    <FolderOpen className="w-4 h-4" />
                    <span>Add Song Folder</span>
                  </button>
                </div>

                {libraryFolders.map((folder) => (
                  <div
                    key={folder}
                    className="p-4 rounded-2xl bg-black/40 border border-white/10 flex items-center justify-between text-xs font-mono text-slate-300"
                  >
                    <span className="truncate max-w-lg">{folder}</span>
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          await removeLibraryFolder(folder);
                          const updated = await getLibraryFolders();
                          setLibraryFolders(updated);
                          onLibraryUpdated();
                        } catch (e) {
                          console.warn(e);
                        }
                      }}
                      className="text-slate-500 hover:text-rose-400 p-1 cursor-pointer"
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                ))}
              </div>
            )}

            {/* 7. Game Rules & Scoring */}
            {activeCategory === 'gameplay' && (
              <div className="space-y-6">
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                  <span className="text-sm font-black text-white uppercase tracking-wider block">
                    Default Pitch Difficulty
                  </span>
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                    {(['easy', 'medium', 'hard', 'strict'] as PitchDifficulty[]).map((diff) => {
                      const cfg = PITCH_DIFFICULTY_CONFIGS[diff];
                      const isSelected = pitchDifficulty === diff;
                      return (
                        <button
                          key={diff}
                          type="button"
                          onClick={() => onChangePitchDifficulty(diff)}
                          className={`p-4 rounded-2xl border text-left transition-all cursor-pointer ${
                            isSelected
                              ? 'bg-violet-600/30 border-violet-500 text-white shadow-lg'
                              : 'bg-white/5 border-white/10 text-slate-400 hover:text-white'
                          }`}
                        >
                          <span className="text-xs font-black uppercase block">{cfg.name}</span>
                          <span className="text-[10px] text-slate-400 block mt-1">
                            {cfg.description}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>
              </div>
            )}

            {/* 8. Controller & Shortcuts */}
            {activeCategory === 'controls' && (
              <div className="space-y-4">
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                  <div className="p-5 rounded-2xl bg-black/40 border border-white/10 space-y-3">
                    <span className="text-xs font-black uppercase text-cyan-400 tracking-wider block">
                      Gamepad Controls
                    </span>
                    <ul className="space-y-2 text-xs font-mono text-slate-300">
                      <li><strong>D-Pad / Left Stick:</strong> Move selection / tune key</li>
                      <li><strong>A / Cross:</strong> Select / Confirm / Start Show</li>
                      <li><strong>B / Circle:</strong> Back / Cancel</li>
                      <li><strong>X / Square:</strong> Shuffle track / Toggle Duet</li>
                      <li><strong>Y / Triangle:</strong> Search / Alphabet scrubber</li>
                      <li><strong>LB / RB:</strong> Previous / Next Tab</li>
                    </ul>
                  </div>

                  <div className="p-5 rounded-2xl bg-black/40 border border-white/10 space-y-3">
                    <span className="text-xs font-black uppercase text-violet-400 tracking-wider block">
                      Keyboard Shortcuts
                    </span>
                    <ul className="space-y-2 text-xs font-mono text-slate-300">
                      <li><strong>Arrow Keys / WASD:</strong> Navigate grid</li>
                      <li><strong>Enter / Space:</strong> Confirm / Start</li>
                      <li><strong>Esc / Backspace:</strong> Back</li>
                      <li><strong>Q / E or [/]:</strong> Tab Switch</li>
                      <li><strong>/ or F:</strong> Open Search</li>
                      <li><strong>M:</strong> Toggle Duet Mode</li>
                    </ul>
                  </div>
                </div>
              </div>
            )}
          </div>
        </main>
      </div>
    </div>
  );
};
