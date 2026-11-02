import React, { useState, useEffect, useRef } from 'react';
import { TopGameBar, PrimarySortMode, SubCategoryFilter, NavZone } from './components/shell/TopGameBar';
import { ControllerHintBar, ControllerHintItem } from './components/shell/ControllerHintBar';
import { AmbientBackdrop } from './components/shell/AmbientBackdrop';
import { SongSelectionStage } from './components/songs/SongSelectionStage';
import { ReadyLobbyScreen } from './components/songs/ReadyLobbyScreen';
import { ConsoleSettingsDeck } from './components/settings/ConsoleSettingsDeck';
import { GameplayView } from './components/GameplayView';
import { ResultsView } from './components/ResultsView';
import {
  Song,
  SongSummary,
  PitchResult,
  MatchResults,
  PlayerConfig,
  MicConfig,
  ActiveSinger,
  PitchDifficulty,
  Mic,
} from './types';
import {
  fetchSongLibrary,
  startIndividualMic,
  stopAllMics,
  micsList,
  micAdd,
  listenMicsChanged,
} from './services/api';
import { events } from './ipc/bindings';
import { useGameInput } from './hooks/useGameInput';
import { useSettings } from './hooks/useSettings';
import { gameSound } from './audio/gameAudio';

const DEFAULT_MICS: MicConfig[] = [
  { id: 'mic-1', name: 'Microphone 1', deviceId: '', deviceName: 'Default Interface', channel: 1, color: '#06B6D4', gain: 2.5 },
  { id: 'mic-2', name: 'Microphone 2', deviceId: '', deviceName: 'Default Interface', channel: 2, color: '#EC4899', gain: 2.5 },
];

const DEFAULT_PLAYERS: PlayerConfig[] = [
  { id: 1, name: 'Player 1', assignedMicId: 'mic-1' },
  { id: 2, name: 'Player 2', assignedMicId: 'mic-2' },
];

export function App() {
  const [activeTab, setActiveTab] = useState<'library' | 'settings'>('library');
  const [primarySort, setPrimarySort] = useState<PrimarySortMode>('recommended');
  const [subFilter, setSubFilter] = useState<SubCategoryFilter>('for_you');
  const [navZone, setNavZone] = useState<NavZone>('carousel');
  const [focusedPrimaryIdx, setFocusedPrimaryIdx] = useState<number>(0);
  const [focusedSubIdx, setFocusedSubIdx] = useState<number>(0);
  const [readySong, setReadySong] = useState<SongSummary | null>(null);
  const [isSearchOpen, setIsSearchOpen] = useState(false);
  const [songs, setSongs] = useState<SongSummary[]>([]);
  const [currentSong, setCurrentSong] = useState<Song | null>(null);
  const [currentSummary, setCurrentSummary] = useState<SongSummary | null>(null);
  const [lastResults, setLastResults] = useState<MatchResults | null>(null);

  // Game state
  const [gameState, setGameState] = useState<'browsing' | 'playing' | 'results'>('browsing');

  const PALETTE_HEX: Record<string, string> = {
    cyan: '#4CC9F0',
    pink: '#FF6FA5',
    amber: '#FFB547',
    violet: '#A78BFA',
    mint: '#5EE6A8',
    coral: '#FF7A59',
    blue: '#7AA2FF',
    magenta: '#E879F9',
    yellow: '#FACC15',
    orange: '#FB923C',
    white: '#FFFFFF',
    grey: '#9CA3AF',
  };

  // Mics are owned and persisted by the Rust MicRegistry.
  // We keep a local state of MicConfig[] for legacy compatibility.
  const [mics, setMics] = useState<MicConfig[]>(DEFAULT_MICS);

  const [players, setPlayers] = useState<PlayerConfig[]>(() => {
    try {
      const saved = localStorage.getItem('aura_players');
      if (saved) return JSON.parse(saved);
    } catch (e) {
      console.warn('Failed to load players from localStorage:', e);
    }
    return DEFAULT_PLAYERS;
  });

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const syncMics = (rustMics: Mic[]) => {
      if (rustMics && rustMics.length > 0) {
        const mapped = rustMics.map((m) => ({
          id: `mic-${m.number}`,
          name: `Microphone ${m.number}`,
          deviceId: m.device_id,
          deviceName: m.device_name,
          channel: m.channel,
          color: m.color.startsWith('#') ? m.color : (PALETTE_HEX[m.color] || '#4CC9F0'),
          gain: m.gain,
        }));
        setMics(mapped);
      }
    };

    micsList().then(syncMics).catch(console.warn);

    listenMicsChanged((event) => {
      syncMics(event.mics);
    }).then((fn) => {
      unlisten = fn;
    }).catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (import.meta.env.DEV) {
      (window as any).__setMics = async (newMics: MicConfig[]) => {
        setMics(newMics);
        const existing = await micsList().catch(() => []);
        for (const mic of newMics) {
          const match = existing.find(
            (m) => m.device_id === mic.deviceId && m.channel === mic.channel
          );
          if (!match) {
            try {
              await micAdd(mic.deviceId, mic.channel, mic.color);
            } catch (e) {
              console.warn('Failed to add mic to registry from __setMics:', e);
            }
          }
        }
      };
    }
  }, []);

  useEffect(() => {
    localStorage.setItem('aura_players', JSON.stringify(players));
  }, [players]);

  // Active singers for the current round
  const [activeSingers, setActiveSingers] = useState<ActiveSinger[]>([]);
  const [transposition, setTransposition] = useState<number>(0);

  // Multiplayer config (legacy compat)
  const [isMultiplayer, setIsMultiplayer] = useState(false);
  const [p1Config, setP1Config] = useState<PlayerConfig>({
    id: 1,
    name: 'Player 1',
    color: '#06B6D4',
    micDevice: '',
    channelRoute: 'All',
  });
  const [p2Config, setP2Config] = useState<PlayerConfig>({
    id: 2,
    name: 'Player 2',
    color: '#EC4899',
    micDevice: '',
    channelRoute: 'All',
  });

  // Audio / Mic pitch tracking
  const [micActive, setMicActive] = useState(false);
  const pitchP1Ref = useRef<PitchResult | null>(null);
  const pitchP2Ref = useRef<PitchResult | null>(null);
  const micPitchRefs = useRef<Record<string, PitchResult | null>>({});
  const activeMicCleanupsRef = useRef<Record<string, () => void>>({});

  const { settings, updateSettings } = useSettings();
  const pitchDifficulty = (settings.default_difficulty as PitchDifficulty) || 'normal';
  const handlePitchDifficultyChange = (diff: PitchDifficulty) => {
    updateSettings({ default_difficulty: diff as any }).catch(() => {});
  };
  const handleLatencyChange = (lat: number) => {
    updateSettings({ default_latency_ms: lat }).catch(() => {});
  };

  const primarySortList: PrimarySortMode[] = ['recommended', 'title', 'artist', 'year', 'genre'];
  const subFilterList: SubCategoryFilter[] = ['for_you', 'to_begin', 'timeless', 'local_top', 'duets', 'all'];

  // Keep focused indexes synchronized when modes change externally
  useEffect(() => {
    const idx = primarySortList.indexOf(primarySort);
    if (idx >= 0 && navZone !== 'primary_sorts') {
      setFocusedPrimaryIdx(idx);
    }
  }, [primarySort, navZone]);

  useEffect(() => {
    const idx = subFilterList.indexOf(subFilter);
    if (idx >= 0 && navZone !== 'sub_filters') {
      setFocusedSubIdx(idx);
    }
  }, [subFilter, navZone]);

  useGameInput({
    enabled: gameState === 'browsing',
    onStart: () => {
      gameSound.playToggle();
      setActiveTab((prev) => (prev === 'settings' ? 'library' : 'settings'));
    },
    onCancel: () => {
      if (readySong) {
        gameSound.playCancel();
        setReadySong(null);
      } else if (activeTab === 'settings') {
        gameSound.playCancel();
        setActiveTab('library');
      } else if (isSearchOpen) {
        gameSound.playCancel();
        setIsSearchOpen(false);
      } else if (navZone !== 'carousel') {
        gameSound.playCancel();
        setNavZone('carousel');
      }
    },
    onNavigate: (dir) => {
      if (activeTab !== 'library' || readySong || isSearchOpen || navZone === 'carousel' || navZone === 'group_headers') return;

      if (navZone === 'sub_filters') {
        if (dir === 'left') {
          gameSound.playNavigate();
          setFocusedSubIdx((prev) => (prev - 1 + subFilterList.length) % subFilterList.length);
        } else if (dir === 'right') {
          gameSound.playNavigate();
          setFocusedSubIdx((prev) => (prev + 1) % subFilterList.length);
        } else if (dir === 'up') {
          gameSound.playNavigate();
          setNavZone('primary_sorts');
          setFocusedPrimaryIdx(Math.max(0, primarySortList.indexOf(primarySort)));
        } else if (dir === 'down') {
          gameSound.playNavigate();
          setNavZone('group_headers');
        }
      } else if (navZone === 'primary_sorts') {
        const TOTAL_PRIMARY_ITEMS = 7; // 0..4 sorts, 5: search, 6: settings
        if (dir === 'left') {
          gameSound.playNavigate();
          setFocusedPrimaryIdx((prev) => (prev - 1 + TOTAL_PRIMARY_ITEMS) % TOTAL_PRIMARY_ITEMS);
        } else if (dir === 'right') {
          gameSound.playNavigate();
          setFocusedPrimaryIdx((prev) => (prev + 1) % TOTAL_PRIMARY_ITEMS);
        } else if (dir === 'down') {
          gameSound.playNavigate();
          setNavZone('sub_filters');
          setFocusedSubIdx(Math.max(0, subFilterList.indexOf(subFilter)));
        }
      }
    },
    onConfirm: () => {
      if (activeTab !== 'library' || readySong || isSearchOpen || navZone === 'carousel' || navZone === 'group_headers') return;

      if (navZone === 'sub_filters') {
        gameSound.playConfirm();
        setSubFilter(subFilterList[focusedSubIdx]);
        setNavZone('carousel');
      } else if (navZone === 'primary_sorts') {
        gameSound.playConfirm();
        if (focusedPrimaryIdx >= 0 && focusedPrimaryIdx < primarySortList.length) {
          setPrimarySort(primarySortList[focusedPrimaryIdx]);
          setNavZone('carousel');
        } else if (focusedPrimaryIdx === 5) {
          setIsSearchOpen(true);
        } else if (focusedPrimaryIdx === 6) {
          setActiveTab('settings');
        }
      }
    },
    onPrevTab: () => {
      if (activeTab === 'library') {
        gameSound.playTabSwitch();
        setPrimarySort((curr) => {
          const idx = primarySortList.indexOf(curr);
          const next = primarySortList[(idx - 1 + primarySortList.length) % primarySortList.length];
          setFocusedPrimaryIdx(primarySortList.indexOf(next));
          return next;
        });
      }
    },
    onNextTab: () => {
      if (activeTab === 'library') {
        gameSound.playTabSwitch();
        setPrimarySort((curr) => {
          const idx = primarySortList.indexOf(curr);
          const next = primarySortList[(idx + 1) % primarySortList.length];
          setFocusedPrimaryIdx(primarySortList.indexOf(next));
          return next;
        });
      }
    },
    onPageUp: () => {
      if (activeTab === 'library') {
        gameSound.playTabSwitch();
        setSubFilter((curr) => {
          const idx = subFilterList.indexOf(curr);
          const next = subFilterList[(idx - 1 + subFilterList.length) % subFilterList.length];
          setFocusedSubIdx(subFilterList.indexOf(next));
          return next;
        });
      }
    },
    onPageDown: () => {
      if (activeTab === 'library') {
        gameSound.playTabSwitch();
        setSubFilter((curr) => {
          const idx = subFilterList.indexOf(curr);
          const next = subFilterList[(idx + 1) % subFilterList.length];
          setFocusedSubIdx(subFilterList.indexOf(next));
          return next;
        });
      }
    },
  });

  useEffect(() => {
    loadSongs();
    const unlistenPromise = events.libraryScanProgress.listen((e) => {
      if (e.payload.done) {
        loadSongs();
      }
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, []);

  const loadSongs = async () => {
    try {
      const list = await fetchSongLibrary();
      setSongs(list);
    } catch (e) {
      console.error('Failed to load songs:', e);
    }
  };

  const stopActiveMics = () => {
    Object.values(activeMicCleanupsRef.current).forEach((cleanup) => {
      try {
        cleanup();
      } catch (e) {
        console.warn('Error cleaning up mic stream:', e);
      }
    });
    activeMicCleanupsRef.current = {};
    micPitchRefs.current = {};
    pitchP1Ref.current = null;
    pitchP2Ref.current = null;
    stopAllMics();
    setMicActive(false);
  };

  const startMicsForGameplay = async (singers: ActiveSinger[]) => {
    stopActiveMics();
    setActiveSingers(singers);

    // Collect unique mics
    const uniqueMics = new Map<string, MicConfig>();
    for (const singer of singers) {
      if (singer.mic && singer.mic.id) {
        uniqueMics.set(singer.mic.id, singer.mic);
      }
    }

    if (uniqueMics.size === 0 && mics.length > 0) {
      uniqueMics.set(mics[0].id, mics[0]);
    }

    for (const mic of uniqueMics.values()) {
      try {
        const cleanup = await startIndividualMic(
          mic.id,
          mic.deviceId || undefined,
          mic.channel,
          (pitch) => {
            // Direct zero-latency ref mutations with high-precision timestamping
            const pitchWithTime = { ...pitch, receivedAt: performance.now() };
            micPitchRefs.current[mic.id] = pitchWithTime;
            if (mic.id === mics[0]?.id) {
              pitchP1Ref.current = pitchWithTime;
            } else if (mic.id === mics[1]?.id) {
              pitchP2Ref.current = pitchWithTime;
            }
          },
          mic.gain
        );
        activeMicCleanupsRef.current[mic.id] = cleanup;
      } catch (err) {
        console.warn(`Failed to start mic ${mic.name} (${mic.id}):`, err);
      }
    }

    setMicActive(true);
  };

  const handleStartSong = (
    song: Song,
    summary: SongSummary,
    singers: ActiveSinger[],
    transpose: number = 0
  ) => {
    setTransposition(transpose);
    setIsMultiplayer(singers.length > 1);
    setCurrentSong(song);
    setCurrentSummary(summary);
    setActiveSingers(singers);
    setGameState('playing');

    // Initialize microphones concurrently without blocking song start
    startMicsForGameplay(singers).catch((err) => console.warn('Mic start warning:', err));
  };

  const handleFinishMatch = (results: MatchResults) => {
    stopActiveMics();
    setLastResults(results);
    setGameState('results');
  };

  const handleExitSong = () => {
    stopActiveMics();
    setGameState('browsing');
    setReadySong(null);
    setCurrentSong(null);
    setCurrentSummary(null);
  };

  const getContextualHints = (): ControllerHintItem[] => {
    if (activeTab === 'library') {
      if (navZone === 'group_headers') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: '←/→', label: 'Skip Group' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Enter Group' },
          { gamepadBtn: 'D-Pad', keyboardKey: '↑', label: 'Sub-Filters' },
        ];
      }
      if (navZone === 'primary_sorts') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Navigate' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
          { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        ];
      }
      if (navZone === 'sub_filters') {
        return [
          { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back to Songs' },
          { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Navigate' },
          { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Apply Filter' },
          { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        ];
      }
      return [
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
        { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Browse' },
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Confirm' },
        { gamepadBtn: 'X', keyboardKey: 'R', label: 'Surprise Me' },
        { gamepadBtn: 'Y', keyboardKey: '/', label: 'Search' },
      ];
    }
    if (activeTab === 'settings') {
      return [
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
        { gamepadBtn: 'LB', keyboardKey: 'Q', label: 'Category' },
      ];
    }
    return [
      { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
      { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Back' },
    ];
  };

  return (
    <div className="w-screen h-screen flex flex-col bg-[#07051A] text-white overflow-hidden select-none relative">
      {/* 1. Dynamic Ambient Stage Backdrop */}
      <AmbientBackdrop coverPath={currentSummary?.cover} />

      {/* 2. Sleek Modern Game Header when browsing library */}
      {gameState === 'browsing' && activeTab === 'library' && !readySong && (
        <TopGameBar
          primarySort={primarySort}
          onSelectPrimarySort={(sort) => {
            setPrimarySort(sort);
            setNavZone('carousel');
          }}
          subFilter={subFilter}
          onSelectSubFilter={(filter) => {
            setSubFilter(filter);
            setNavZone('carousel');
          }}
          mics={mics}
          onOpenSettings={() => setActiveTab('settings')}
          onOpenSearch={() => setIsSearchOpen(true)}
          focusedZone={navZone}
          focusedPrimaryIdx={focusedPrimaryIdx}
          focusedSubIdx={focusedSubIdx}
        />
      )}

      {/* 3. Main Stage Deck */}
      <main className="flex-1 flex overflow-hidden relative z-10 pb-10">
        {gameState === 'playing' && currentSong && currentSummary ? (
          <GameplayView
            song={currentSong}
            summary={currentSummary}
            singers={activeSingers}
            micPitchRefs={micPitchRefs}
            pitchP1Ref={pitchP1Ref}
            pitchP2Ref={pitchP2Ref}
            isMultiplayer={isMultiplayer}
            p1Config={activeSingers[0]?.player || p1Config}
            p2Config={activeSingers[1]?.player || p2Config}
            onFinishMatch={handleFinishMatch}
            onExit={handleExitSong}
            transposition={transposition}
            octaveTolerance={true}
            pitchDifficulty={pitchDifficulty}
            onUpdatePitchDifficulty={handlePitchDifficultyChange}
          />
        ) : gameState === 'results' && lastResults && currentSummary ? (
          <ResultsView
            results={lastResults}
            summary={currentSummary}
            onPlayAgain={() => {
              if (currentSong && currentSummary) {
                setGameState('playing');
                startMicsForGameplay(activeSingers).catch((err) => console.warn('Mic start warning:', err));
              }
            }}
            onBackToLibrary={() => {
              setGameState('browsing');
              setActiveTab('library');
            }}
          />
        ) : activeTab === 'library' ? (
          <>
            <SongSelectionStage
              songs={songs}
              mics={mics}
              players={players}
              pitchDifficulty={pitchDifficulty}
              onChangePitchDifficulty={handlePitchDifficultyChange}
              onRefreshLibrary={loadSongs}
              primarySort={primarySort}
              subFilter={subFilter}
              onSelectSubFilter={(filter) => {
                setSubFilter(filter);
                setNavZone('carousel');
              }}
              onSelectSongForReady={(song) => {
                setNavZone('carousel');
                setReadySong(song);
              }}
              isSearchOpen={isSearchOpen}
              onOpenSearch={() => setIsSearchOpen(true)}
              onCloseSearch={() => setIsSearchOpen(false)}
              focusedZone={navZone}
              onZoneChange={setNavZone}
              onRequestFocusCarousel={() => {
                if (navZone !== 'carousel') {
                  setNavZone('carousel');
                }
              }}
            />
            {readySong && (
              <ReadyLobbyScreen
                song={readySong}
                mics={mics}
                players={players}
                pitchDifficulty={pitchDifficulty}
                onChangePitchDifficulty={handlePitchDifficultyChange}
                onStartSong={handleStartSong}
                onClose={() => setReadySong(null)}
              />
            )}
          </>
        ) : (
          <ConsoleSettingsDeck
            onBackToLibrary={() => setActiveTab('library')}
            mics={mics}
            onChangeMics={setMics}
            players={players}
            onChangePlayers={setPlayers}
            latencyOffset={settings.default_latency_ms}
            onChangeLatency={handleLatencyChange}
            pitchDifficulty={pitchDifficulty}
            onChangePitchDifficulty={handlePitchDifficultyChange}
            onLibraryUpdated={loadSongs}
          />
        )}
      </main>

      {/* 4. Bottom Contextual Console Hint Bar */}
      {gameState !== 'playing' && gameState !== 'results' && !readySong && (
        <ControllerHintBar hints={getContextualHints()} />
      )}
    </div>
  );
}

export default App;
