import React, { useState, useEffect, useRef } from 'react';
import {
  Mic,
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
  PitchDifficulty,
  PITCH_DIFFICULTY_CONFIGS,
  Mic as RustMic,
} from '../../types';
import { micHex, MIC_COLOR_ENTRIES, type MicColor } from '../../design-system';
import {
  fetchAudioDevices,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  openFolderDialog,
  startIndividualMic,
  micsList,
  micAdd,
  micRemove,
  micSetGain,
  micSetColor,
  deviceSetLatency,
  deviceGetLatency,
  micSwap,
  listenMicsChanged,
} from '../../services/api';
import { gameSound } from '../../audio/gameAudio';
import { useGameInput } from '../../hooks/useGameInput';
import { useScope } from '../../input';
import { useSettings, type LaneMode } from '../../hooks/useSettings';

export type SettingsCategory =
  | 'mics'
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
  pitchDifficulty: PitchDifficulty;
  onChangePitchDifficulty: (difficulty: PitchDifficulty) => void;
  onLibraryUpdated: () => void;
  laneMode?: LaneMode;
  onChangeLaneMode?: (mode: LaneMode) => void;
}

export const ConsoleSettingsDeck: React.FC<ConsoleSettingsDeckProps> = ({
  onBackToLibrary,
  mics,
  onChangeMics,
  players,
  onChangePlayers,
  latencyOffset,
  onChangeLatency,
  pitchDifficulty,
  onChangePitchDifficulty,
  onLibraryUpdated,
  laneMode,
  onChangeLaneMode,
}) => {
  const { settings, updateSettings } = useSettings();
  const currentLaneMode = laneMode ?? settings.lane_mode ?? 'part';
  const setLaneMode = (mode: LaneMode) => {
    if (onChangeLaneMode) {
      onChangeLaneMode(mode);
    } else {
      updateSettings({ lane_mode: mode }).catch(() => {});
    }
  };

  const [activeCategory, setActiveCategory] = useState<SettingsCategory>('mics');
  const [focusPane, setFocusPane] = useState<'categories' | 'options'>('categories');
  const [gameplayRow, setGameplayRow] = useState<0 | 1>(0);
  const [laneFocusIdx, setLaneFocusIdx] = useState<0 | 1>(0);
  const [diffFocusIdx, setDiffFocusIdx] = useState<number>(1);

  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [libraryFolders, setLibraryFolders] = useState<string[]>([]);

  const [registryMics, setRegistryMics] = useState<RustMic[]>([]);

  const syncRegistryMics = (list: RustMic[]) => {
    setRegistryMics(list);
    if (list && list.length > 0) {
      const mapped = list.map((m) => ({
        id: `mic-${m.number}`,
        name: `Microphone ${m.number}`,
        deviceId: m.device_id,
        deviceName: m.device_name,
        channel: m.channel,
        color: m.color.startsWith('#') ? m.color : micHex(m.color),
        gain: m.gain,
      }));
      onChangeMics(mapped);
    }
  };

  // Testing mic
  const [testingMicId, setTestingMicId] = useState<string | null>(null);
  const [livePitch, setLivePitch] = useState<PitchResult | null>(null);
  const activeTestCleanupRef = useRef<(() => void) | null>(null);

  useEffect(() => {
    fetchAudioDevices().then(setDevices).catch(console.warn);
    getLibraryFolders().then(setLibraryFolders).catch(console.warn);

    let unlisten: (() => void) | undefined;
    micsList().then(syncRegistryMics).catch(console.warn);
    listenMicsChanged((event) => {
      syncRegistryMics(event.mics);
    }).then((fn) => {
      unlisten = fn;
    }).catch(console.warn);

    return () => {
      stopTestingMic();
      if (unlisten) unlisten();
    };
  }, []);

  const handleAddMic = async () => {
    try {
      const devId = devices[0]?.id || 'default';
      await micAdd(devId, 1, null);
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to add mic:', e);
    }
  };

  const handleRemoveMic = async (micNum: number) => {
    try {
      if (testingMicId === `mic-${micNum}`) {
        stopTestingMic();
      }
      await micRemove(micNum);
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to remove mic:', e);
    }
  };

  const handleSetMicColor = async (micNum: number, colorName: MicColor) => {
    try {
      await micSetColor(micNum, colorName);
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to set mic color:', e);
    }
  };

  const handleSetMicGain = async (micNum: number, gain: number) => {
    try {
      await micSetGain(micNum, Math.max(0.1, Math.min(10.0, gain)));
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to set mic gain:', e);
    }
  };

  const handleSetDeviceLatency = async (deviceId: string, ms: number) => {
    try {
      await deviceSetLatency(deviceId, ms);
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to set device latency:', e);
    }
  };

  const handleChangeDevice = async (micNum: number, newDeviceId: string, newChannel: number, color: MicColor) => {
    try {
      await micRemove(micNum);
      await micAdd(newDeviceId, newChannel, color);
      const updated = await micsList();
      syncRegistryMics(updated);
    } catch (e) {
      console.warn('Failed to change mic device:', e);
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

  const toggleTestMic = async (micNum: number, deviceId: string, channel: number, gain: number) => {
    const id = `mic-${micNum}`;
    if (testingMicId === id) {
      stopTestingMic();
      return;
    }
    stopTestingMic();
    setTestingMicId(id);

    try {
      const cleanup = await startIndividualMic(
        id,
        deviceId || undefined,
        channel,
        (pitch) => {
          setLivePitch(pitch);
        },
        gain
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

  useScope('settings');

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
        if (activeCategory === 'gameplay') {
          if (dir === 'left') {
            if (gameplayRow === 0) {
              if (laneFocusIdx > 0) {
                setLaneFocusIdx(0);
              } else {
                setFocusPane('categories');
              }
            } else {
              if (diffFocusIdx > 0) {
                setDiffFocusIdx(diffFocusIdx - 1);
              } else {
                setFocusPane('categories');
              }
            }
          } else if (dir === 'right') {
            if (gameplayRow === 0) {
              if (laneFocusIdx < 1) {
                setLaneFocusIdx(1);
              }
            } else {
              if (diffFocusIdx < 3) {
                setDiffFocusIdx(diffFocusIdx + 1);
              }
            }
          } else if (dir === 'up') {
            if (gameplayRow === 1) {
              setGameplayRow(0);
            }
          } else if (dir === 'down') {
            if (gameplayRow === 0) {
              setGameplayRow(1);
            }
          }
        } else {
          if (dir === 'left') {
            setFocusPane('categories');
          }
        }
      }
    },
    onConfirm: () => {
      if (focusPane === 'categories') {
        setFocusPane('options');
      } else if (activeCategory === 'gameplay') {
        if (gameplayRow === 0) {
          const selected: LaneMode = laneFocusIdx === 0 ? 'part' : 'mic';
          setLaneMode(selected);
          gameSound.playConfirm();
        } else {
          const diffs: PitchDifficulty[] = ['easy', 'normal', 'hard', 'strict'];
          onChangePitchDifficulty(diffs[diffFocusIdx]);
          gameSound.playConfirm();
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
                  {(registryMics.length > 0 ? registryMics : []).map((mic) => {
                    const micId = `mic-${mic.number}`;
                    const isTesting = testingMicId === micId;
                    const hexColor = mic.color.startsWith('#')
                      ? mic.color
                      : micHex(mic.color);

                    return (
                      <div
                        key={mic.number}
                        className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4"
                      >
                        <div className="flex items-center justify-between">
                          <div className="flex items-center space-x-3">
                            <span
                              className="w-3.5 h-3.5 rounded-full shadow-lg"
                              style={{ backgroundColor: hexColor }}
                            />
                            <h3 className="text-base font-black text-white uppercase tracking-wider">
                              Mic #{mic.number}
                            </h3>
                            {/* Status badge */}
                            <span
                              className={`px-2 py-0.5 rounded-full text-[10px] font-black uppercase tracking-wider ${
                                mic.status === 'connected'
                                  ? 'bg-emerald-500/20 text-emerald-400 border border-emerald-500/40'
                                  : mic.status === 'needs_identifying'
                                  ? 'bg-amber-500/20 text-amber-400 border border-amber-500/40'
                                  : 'bg-rose-500/20 text-rose-400 border border-rose-500/40'
                              }`}
                            >
                              {mic.status === 'connected'
                                ? 'Connected'
                                : mic.status === 'needs_identifying'
                                ? 'Needs Identifying'
                                : 'Missing'}
                            </span>
                          </div>

                          <div className="flex items-center space-x-2">
                            <button
                              type="button"
                              onClick={() => toggleTestMic(mic.number, mic.device_id, mic.channel, mic.gain)}
                              className={`px-4 py-1.5 rounded-xl text-xs font-black uppercase tracking-wider transition-all cursor-pointer ${
                                isTesting
                                  ? 'bg-emerald-500 text-black shadow-[0_0_15px_#10B981]'
                                  : 'bg-white/10 hover:bg-white/20 text-white'
                              }`}
                            >
                              {isTesting ? 'Stop Test' : 'Test Mic'}
                            </button>
                            <button
                              type="button"
                              onClick={() => handleRemoveMic(mic.number)}
                              title="Remove Microphone"
                              className="p-2 rounded-xl bg-rose-500/10 hover:bg-rose-500/20 text-rose-400 border border-rose-500/30 transition-all cursor-pointer"
                            >
                              <Trash2 className="w-4 h-4" />
                            </button>
                          </div>
                        </div>

                        {/* Color Selector */}
                        <div className="flex items-center space-x-2 pt-1">
                          <span className="text-[10px] font-black uppercase tracking-wider text-slate-400 mr-2">
                            Color:
                          </span>
                          {MIC_COLOR_ENTRIES.map(({ key, hex }) => {
                            const isSelected = mic.color === key || mic.color === hex;
                            return (
                              <button
                                key={key}
                                type="button"
                                onClick={() => handleSetMicColor(mic.number, key)}
                                className={`w-5 h-5 rounded-full transition-transform cursor-pointer ${
                                  isSelected ? 'scale-125 ring-2 ring-white ring-offset-2 ring-offset-black' : 'opacity-70 hover:opacity-100 hover:scale-110'
                                }`}
                                style={{ backgroundColor: hex }}
                                title={key}
                              />
                            );
                          })}
                        </div>

                        {/* Device & Channel Selector */}
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                          <div>
                            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                              Audio Interface Device
                            </label>
                            <select
                              value={mic.device_id || ''}
                              onChange={(e) => {
                                handleChangeDevice(mic.number, e.target.value, mic.channel, mic.color);
                              }}
                              className="w-full px-3 py-2 rounded-xl bg-white/10 border border-white/10 text-white text-xs font-bold focus:outline-none focus:border-cyan-400"
                            >
                              <option value="">Default Audio Interface</option>
                              {mic.device_id && !devices.some((d) => d.id === mic.device_id) && (
                                <option value={mic.device_id} className="bg-[#121526] text-amber-400">
                                  {mic.device_name || 'Device'} (not connected)
                                </option>
                              )}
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
                                handleChangeDevice(mic.number, mic.device_id, Number(e.target.value), mic.color);
                              }}
                              className="w-full px-3 py-2 rounded-xl bg-white/10 border border-white/10 text-white text-xs font-bold focus:outline-none focus:border-cyan-400"
                            >
                              {(() => {
                                const selectedDev = devices.find((d) => d.id === mic.device_id);
                                const maxChannels = Math.max(selectedDev ? selectedDev.max_channels : 2, 2);
                                const options = [
                                  <option key={0} value={0} className="bg-[#121526]">All Channels (Mixdown)</option>
                                ];
                                for (let ch = 1; ch <= maxChannels; ch++) {
                                  let label = `Channel ${ch}`;
                                  if (ch === 1) label += ' (Left / Mono / XLR 1)';
                                  else if (ch === 2) label += ' (Right / XLR 2)';
                                  else label += ` (In ${ch})`;
                                  options.push(
                                    <option key={ch} value={ch} className="bg-[#121526]">{label}</option>
                                  );
                                }
                                return options;
                              })()}
                            </select>
                          </div>
                        </div>

                        {/* Gain and Hardware Delay row */}
                        <div className="grid grid-cols-1 sm:grid-cols-2 gap-4 pt-1">
                          <div>
                            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                              Digital Gain: <span className="text-white font-mono">{mic.gain.toFixed(1)}x</span>
                            </label>
                            <div className="flex items-center space-x-2">
                              <button
                                type="button"
                                onClick={() => handleSetMicGain(mic.number, Math.round((mic.gain - 0.2) * 10) / 10)}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                -0.2x
                              </button>
                              <button
                                type="button"
                                onClick={() => handleSetMicGain(mic.number, 1.0)}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                1.0x
                              </button>
                              <button
                                type="button"
                                onClick={() => handleSetMicGain(mic.number, Math.round((mic.gain + 0.2) * 10) / 10)}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                +0.2x
                              </button>
                            </div>
                          </div>

                          <div>
                            <label className="text-[10px] font-black uppercase tracking-wider text-slate-400 block mb-1">
                              Hardware Latency: <span className="text-cyan-400 font-mono">+{mic.latency_ms} ms</span>
                            </label>
                            <div className="flex items-center space-x-2">
                              <button
                                type="button"
                                onClick={() => handleSetDeviceLatency(mic.device_id, Math.max(0, mic.latency_ms - 5))}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                -5 ms
                              </button>
                              <button
                                type="button"
                                onClick={() => handleSetDeviceLatency(mic.device_id, 0)}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                0 ms
                              </button>
                              <button
                                type="button"
                                onClick={() => handleSetDeviceLatency(mic.device_id, mic.latency_ms + 5)}
                                className="px-3 py-1 rounded-lg bg-white/10 hover:bg-white/20 text-white text-xs font-bold cursor-pointer"
                              >
                                +5 ms
                              </button>
                            </div>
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

                  {registryMics.length === 0 && (
                    <div className="p-8 rounded-2xl bg-black/20 border border-white/5 text-center text-slate-400 text-sm">
                      No microphones configured. Click "+ Add Microphone" below to add a mic.
                    </div>
                  )}

                  {/* Add Microphone button */}
                  <button
                    type="button"
                    onClick={handleAddMic}
                    className="w-full py-4 px-6 rounded-2xl bg-cyan-500/10 hover:bg-cyan-500/20 border border-cyan-500/30 text-cyan-300 font-extrabold text-xs uppercase tracking-wider flex items-center justify-center space-x-2 transition-all cursor-pointer"
                  >
                    <Plus className="w-4 h-4" />
                    <span>Add Microphone</span>
                  </button>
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
                      onClick={() => onChangeLatency(45)}
                      className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 text-white font-bold text-xs cursor-pointer"
                    >
                      Reset (45 ms)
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
                {/* Temporary Lanes row */}
                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                  <div>
                    <span className="text-sm font-black text-white uppercase tracking-wider block">
                      Lanes
                    </span>
                    <p className="text-xs text-slate-400 mt-0.5">
                      How note lanes are arranged during singing: one lane per song part, or one lane per microphone.
                    </p>
                  </div>
                  <div className="grid grid-cols-2 gap-3 max-w-md">
                    <button
                      type="button"
                      data-lane="part"
                      onClick={() => {
                        setLaneMode('part');
                        setGameplayRow(0);
                        setLaneFocusIdx(0);
                      }}
                      className={`p-4 rounded-2xl border text-left transition-all cursor-pointer ${
                        currentLaneMode === 'part'
                          ? 'bg-violet-600/30 border-violet-500 text-white shadow-lg'
                          : 'bg-white/5 border-white/10 text-slate-400 hover:text-white'
                      } ${
                        focusPane === 'options' && gameplayRow === 0 && laneFocusIdx === 0
                          ? 'ring-2 ring-lime-400 scale-[1.02]'
                          : ''
                      }`}
                    >
                      <span className="text-xs font-black uppercase block">Per part</span>
                      <span className="text-[10px] text-slate-400 block mt-1">
                        One lane per song part (default)
                      </span>
                    </button>

                    <button
                      type="button"
                      data-lane="mic"
                      onClick={() => {
                        setLaneMode('mic');
                        setGameplayRow(0);
                        setLaneFocusIdx(1);
                      }}
                      className={`p-4 rounded-2xl border text-left transition-all cursor-pointer ${
                        currentLaneMode === 'mic'
                          ? 'bg-violet-600/30 border-violet-500 text-white shadow-lg'
                          : 'bg-white/5 border-white/10 text-slate-400 hover:text-white'
                      } ${
                        focusPane === 'options' && gameplayRow === 0 && laneFocusIdx === 1
                          ? 'ring-2 ring-lime-400 scale-[1.02]'
                          : ''
                      }`}
                    >
                      <span className="text-xs font-black uppercase block">Per mic</span>
                      <span className="text-[10px] text-slate-400 block mt-1">
                        One lane per connected microphone
                      </span>
                    </button>
                  </div>
                </div>

                <div className="p-6 rounded-2xl bg-black/40 border border-white/10 space-y-4">
                  <span className="text-sm font-black text-white uppercase tracking-wider block">
                    Default Pitch Difficulty
                  </span>
                  <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
                    {(['easy', 'normal', 'hard', 'strict'] as PitchDifficulty[]).map((diff, idx) => {
                      const cfg = PITCH_DIFFICULTY_CONFIGS[diff];
                      const isSelected = pitchDifficulty === diff || (diff === 'normal' && pitchDifficulty === 'medium') || (diff === 'medium' && pitchDifficulty === 'normal');
                      const isFocused = focusPane === 'options' && gameplayRow === 1 && diffFocusIdx === idx;
                      return (
                        <button
                          key={diff}
                          type="button"
                          onClick={() => {
                            onChangePitchDifficulty(diff);
                            setGameplayRow(1);
                            setDiffFocusIdx(idx);
                          }}
                          className={`p-4 rounded-2xl border text-left transition-all cursor-pointer ${
                            isSelected
                              ? 'bg-violet-600/30 border-violet-500 text-white shadow-lg'
                              : 'bg-white/5 border-white/10 text-slate-400 hover:text-white'
                          } ${
                            isFocused ? 'ring-2 ring-lime-400 scale-[1.02]' : ''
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
