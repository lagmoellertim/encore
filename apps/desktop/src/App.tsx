import React, { useState, useEffect, useRef } from 'react';
import { Navbar } from './components/Navbar';
import { SongBrowser } from './components/SongBrowser';
import { GameplayView } from './components/GameplayView';
import { ResultsView } from './components/ResultsView';
import { PluginDownloader } from './components/PluginDownloader';
import { SettingsModal } from './components/SettingsModal';
import {
  Song,
  SongSummary,
  PitchResult,
  MatchResults,
  PlayerConfig,
  MicConfig,
  ActiveSinger,
} from './types';
import { fetchSongLibrary, startIndividualMic, stopAllMics } from './services/api';
import { useGameInput } from './hooks/useGameInput';

const DEFAULT_MICS: MicConfig[] = [
  { id: 'mic-1', name: 'Microphone 1', deviceId: '', deviceName: 'Default Interface', channel: 1, color: '#06B6D4' },
  { id: 'mic-2', name: 'Microphone 2', deviceId: '', deviceName: 'Default Interface', channel: 2, color: '#EC4899' },
];

const DEFAULT_PLAYERS: PlayerConfig[] = [
  { id: 1, name: 'Player 1', assignedMicId: 'mic-1' },
  { id: 2, name: 'Player 2', assignedMicId: 'mic-2' },
];

export function App() {
  const [activeTab, setActiveTab] = useState<'library' | 'downloader'>('library');
  const [songs, setSongs] = useState<SongSummary[]>([]);
  const [currentSong, setCurrentSong] = useState<Song | null>(null);
  const [currentSummary, setCurrentSummary] = useState<SongSummary | null>(null);
  const [lastResults, setLastResults] = useState<MatchResults | null>(null);

  // Game state
  const [gameState, setGameState] = useState<'browsing' | 'playing' | 'results'>('browsing');
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);

  // Mics and Players pools with localStorage persistence
  const [mics, setMics] = useState<MicConfig[]>(() => {
    try {
      const saved = localStorage.getItem('aura_mics');
      if (saved) return JSON.parse(saved);
    } catch (e) {
      console.warn('Failed to load mics from localStorage:', e);
    }
    return DEFAULT_MICS;
  });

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
    localStorage.setItem('aura_mics', JSON.stringify(mics));
  }, [mics]);

  useEffect(() => {
    localStorage.setItem('aura_players', JSON.stringify(players));
  }, [players]);

  // Active singers for the current round
  const [activeSingers, setActiveSingers] = useState<ActiveSinger[]>([]);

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
  const [latestPitchP1, setLatestPitchP1] = useState<PitchResult | null>(null);
  const [latestPitchP2, setLatestPitchP2] = useState<PitchResult | null>(null);
  const pitchP1Ref = useRef<PitchResult | null>(null);
  const pitchP2Ref = useRef<PitchResult | null>(null);
  const micPitchRefs = useRef<Record<string, PitchResult | null>>({});
  const activeMicCleanupsRef = useRef<Record<string, () => void>>({});

  const [latencyOffset, setLatencyOffset] = useState(0);
  const [octaveTolerance, setOctaveTolerance] = useState(true);

  useGameInput({
    enabled: gameState === 'browsing' && !isSettingsOpen,
    onStart: () => {
      setIsSettingsOpen(true);
    },
    onSelect: () => {
      setActiveTab((prev) => (prev === 'library' ? 'downloader' : 'library'));
    },
  });

  useEffect(() => {
    loadSongs();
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
    setLatestPitchP1(null);
    setLatestPitchP2(null);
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
            micPitchRefs.current[mic.id] = pitch;
            if (mic.id === mics[0]?.id) {
              pitchP1Ref.current = pitch;
              setLatestPitchP1(pitch);
            } else if (mic.id === mics[1]?.id) {
              pitchP2Ref.current = pitch;
              setLatestPitchP2(pitch);
            }
          }
        );
        activeMicCleanupsRef.current[mic.id] = cleanup;
      } catch (err) {
        console.warn(`Failed to start mic ${mic.name} (${mic.id}):`, err);
      }
    }

    setMicActive(true);
  };

  const handleToggleNavbarMic = async () => {
    if (micActive) {
      stopActiveMics();
    } else {
      const primaryMic = mics[0] || DEFAULT_MICS[0];
      try {
        const cleanup = await startIndividualMic(
          primaryMic.id,
          primaryMic.deviceId || undefined,
          primaryMic.channel,
          (pitch) => {
            micPitchRefs.current[primaryMic.id] = pitch;
            pitchP1Ref.current = pitch;
            setLatestPitchP1(pitch);
          }
        );
        activeMicCleanupsRef.current[primaryMic.id] = cleanup;
        setMicActive(true);
      } catch (e) {
        console.warn('Failed to start navbar mic:', e);
      }
    }
  };

  const handleStartSong = (
    song: Song,
    summary: SongSummary,
    singers: ActiveSinger[]
  ) => {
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
    setCurrentSong(null);
    setCurrentSummary(null);
  };

  return (
    <div className="w-screen h-screen flex flex-col bg-[#0B0D14] text-white overflow-hidden select-none">
      {/* Navbar when browsing */}
      {gameState !== 'playing' && (
        <Navbar
          activeTab={activeTab}
          onSelectTab={(tab) => {
            setActiveTab(tab);
            setGameState('browsing');
          }}
          onOpenSettings={() => setIsSettingsOpen(true)}
          micActive={micActive}
          onToggleMic={handleToggleNavbarMic}
          latestPitch={latestPitchP1}
        />
      )}

      {/* Main View */}
      <main className="flex-1 flex overflow-hidden relative">
        {gameState === 'playing' && currentSong && currentSummary ? (
          <GameplayView
            song={currentSong}
            summary={currentSummary}
            singers={activeSingers}
            micPitchRefs={micPitchRefs}
            pitchP1Ref={pitchP1Ref}
            pitchP2Ref={pitchP2Ref}
            latestPitchP1={latestPitchP1}
            latestPitchP2={latestPitchP2}
            isMultiplayer={isMultiplayer}
            p1Config={activeSingers[0]?.player || p1Config}
            p2Config={activeSingers[1]?.player || p2Config}
            onFinishMatch={handleFinishMatch}
            onExit={handleExitSong}
            octaveTolerance={octaveTolerance}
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
          <SongBrowser
            songs={songs}
            mics={mics}
            players={players}
            onStartSong={handleStartSong}
            onRefreshLibrary={loadSongs}
          />
        ) : (
          <PluginDownloader onSongDownloaded={loadSongs} />
        )}
      </main>

      {/* Settings Modal */}
      <SettingsModal
        isOpen={isSettingsOpen}
        onClose={() => setIsSettingsOpen(false)}
        mics={mics}
        onChangeMics={setMics}
        players={players}
        onChangePlayers={setPlayers}
        latencyOffset={latencyOffset}
        onChangeLatency={setLatencyOffset}
        octaveTolerance={octaveTolerance}
        onToggleOctaveTolerance={setOctaveTolerance}
        onLibraryUpdated={loadSongs}
      />
    </div>
  );
}

export default App;
