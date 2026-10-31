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
  ChannelRoute,
} from './types';
import { fetchSongLibrary, startPlayerMic, stopAllMics } from './services/api';
import { useGameInput } from './hooks/useGameInput';

export function App() {
  const [activeTab, setActiveTab] = useState<'library' | 'downloader'>('library');
  const [songs, setSongs] = useState<SongSummary[]>([]);
  const [currentSong, setCurrentSong] = useState<Song | null>(null);
  const [currentSummary, setCurrentSummary] = useState<SongSummary | null>(null);
  const [lastResults, setLastResults] = useState<MatchResults | null>(null);

  // Game state
  const [gameState, setGameState] = useState<'browsing' | 'playing' | 'results'>('browsing');
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);

  // Multiplayer config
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
  const [latencyOffset, setLatencyOffset] = useState(0);
  const [octaveTolerance, setOctaveTolerance] = useState(true);

  const cleanupP1Ref = useRef<(() => void) | null>(null);
  const cleanupP2Ref = useRef<(() => void) | null>(null);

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
    if (cleanupP1Ref.current) {
      cleanupP1Ref.current();
      cleanupP1Ref.current = null;
    }
    if (cleanupP2Ref.current) {
      cleanupP2Ref.current();
      cleanupP2Ref.current = null;
    }
    stopAllMics();
    setMicActive(false);
    setLatestPitchP1(null);
    setLatestPitchP2(null);
  };

  const startMicsForGameplay = async (multiplayer: boolean) => {
    stopActiveMics();

    // Start Player 1 Mic
    const cleanup1 = await startPlayerMic(
      1,
      p1Config.micDevice || undefined,
      p1Config.channelRoute,
      (pitch) => {
        pitchP1Ref.current = pitch;
        if (isSettingsOpen) setLatestPitchP1(pitch);
      }
    );
    cleanupP1Ref.current = cleanup1;

    // Start Player 2 Mic if multiplayer
    if (multiplayer) {
      const cleanup2 = await startPlayerMic(
        2,
        p2Config.micDevice || undefined,
        p2Config.channelRoute,
        (pitch) => {
          pitchP2Ref.current = pitch;
          if (isSettingsOpen) setLatestPitchP2(pitch);
        }
      );
      cleanupP2Ref.current = cleanup2;
    }

    setMicActive(true);
  };

  const handleToggleNavbarMic = async () => {
    if (micActive) {
      stopActiveMics();
    } else {
      const cleanup = await startPlayerMic(
        1,
        p1Config.micDevice || undefined,
        p1Config.channelRoute,
        (pitch) => setLatestPitchP1(pitch)
      );
      cleanupP1Ref.current = cleanup;
      setMicActive(true);
    }
  };

  const handleStartSong = async (
    song: Song,
    summary: SongSummary,
    multiplayer: boolean,
    p1Name: string,
    p2Name: string
  ) => {
    const updatedP1 = { ...p1Config, name: p1Name };
    const updatedP2 = { ...p2Config, name: p2Name };

    setP1Config(updatedP1);
    setP2Config(updatedP2);
    setIsMultiplayer(multiplayer);
    setCurrentSong(song);
    setCurrentSummary(summary);
    setGameState('playing');

    // Initialize microphones concurrently without blocking song start
    startMicsForGameplay(multiplayer).catch((err) => console.warn('Mic start warning:', err));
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
            pitchP1Ref={pitchP1Ref}
            pitchP2Ref={pitchP2Ref}
            latestPitchP1={latestPitchP1}
            latestPitchP2={latestPitchP2}
            isMultiplayer={isMultiplayer}
            p1Config={p1Config}
            p2Config={p2Config}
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
                startMicsForGameplay(isMultiplayer).catch((err) => console.warn('Mic start warning:', err));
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
        p1Mic={p1Config.micDevice}
        onSelectP1Mic={(dev) => setP1Config({ ...p1Config, micDevice: dev })}
        p1Channel={p1Config.channelRoute}
        onSelectP1Channel={(r) => setP1Config({ ...p1Config, channelRoute: r })}
        p2Mic={p2Config.micDevice}
        onSelectP2Mic={(dev) => setP2Config({ ...p2Config, micDevice: dev })}
        p2Channel={p2Config.channelRoute}
        onSelectP2Channel={(r) => setP2Config({ ...p2Config, channelRoute: r })}
        latencyOffset={latencyOffset}
        onChangeLatency={setLatencyOffset}
        octaveTolerance={octaveTolerance}
        onToggleOctaveTolerance={setOctaveTolerance}
        latestPitch={latestPitchP1}
        onLibraryUpdated={loadSongs}
      />
    </div>
  );
}

export default App;
