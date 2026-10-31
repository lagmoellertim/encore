import React, { useState, useEffect, useMemo, useRef } from 'react';
import { Search, Play, Star, Clock, Music2, Disc3, FolderOpen, Users, User, Swords, Loader2, Video, Sparkles, Wand2, ArrowLeftRight, Mic } from 'lucide-react';
import { SongSummary, Song, MicConfig, PlayerConfig, ActiveSinger } from '../types';
import { loadSongDetails, openFolderDialog, addLibraryFolder, getMediaUrl } from '../services/api';
import { ControllerHints, ControllerHintItem } from './ControllerHints';
import { useGameInput } from '../hooks/useGameInput';
import { AiSyncModal } from './AiSyncModal';

interface SongBrowserProps {
  songs: SongSummary[];
  mics: MicConfig[];
  players: PlayerConfig[];
  onStartSong: (song: Song, summary: SongSummary, singers: ActiveSinger[]) => void;
  onRefreshLibrary: () => void;
}

const SongThumbnail: React.FC<{ coverPath?: string; title: string }> = ({ coverPath, title }) => {
  const [src, setSrc] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    if (coverPath) {
      getMediaUrl(coverPath).then((url) => {
        if (active && url) setSrc(url);
      });
    } else {
      setSrc(null);
    }
    return () => {
      active = false;
    };
  }, [coverPath]);

  if (src) {
    return (
      <img
        src={src}
        alt={title}
        className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-300"
        onError={() => setSrc(null)}
      />
    );
  }

  return <Music2 className="w-16 h-16 text-white/20 group-hover:text-aura-accent/40 transition-colors" />;
};

export const SongBrowser: React.FC<SongBrowserProps> = ({
  songs,
  mics,
  players,
  onStartSong,
  onRefreshLibrary,
}) => {
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedGenre, setSelectedGenre] = useState<string>('All');
  const [selectedSong, setSelectedSong] = useState<SongSummary | null>(null);
  const [modalCoverUrl, setModalCoverUrl] = useState<string | null>(null);
  const [aiSyncSong, setAiSyncSong] = useState<SongSummary | null>(null);
  const [loadingSong, setLoadingSong] = useState(false);
  const [importingFolder, setImportingFolder] = useState(false);
  const [importNotice, setImportNotice] = useState<string | null>(null);

  // Player & Microphone assignment for the selected song
  const [isMultiplayer, setIsMultiplayer] = useState(false);
  const [selectedP1Id, setSelectedP1Id] = useState<string>('');
  const [selectedP2Id, setSelectedP2Id] = useState<string>('');
  const [p1MicId, setP1MicId] = useState<string>('');
  const [p2MicId, setP2MicId] = useState<string>('');

  // Keyboard & Gamepad Grid Navigation
  const [focusedIndex, setFocusedIndex] = useState(0);
  const searchInputRef = useRef<HTMLInputElement>(null);
  const songCardRefs = useRef<{ [idx: number]: HTMLDivElement | null }>({});

  const genres = useMemo(() => {
    const set = new Set<string>();
    songs.forEach((s) => {
      if (s.genre) set.add(s.genre);
    });
    return ['All', 'Duets Only', ...Array.from(set)];
  }, [songs]);

  const filteredSongs = useMemo(() => {
    return songs.filter((s) => {
      const matchesSearch =
        s.title.toLowerCase().includes(searchQuery.toLowerCase()) ||
        s.artist.toLowerCase().includes(searchQuery.toLowerCase()) ||
        (s.genre && s.genre.toLowerCase().includes(searchQuery.toLowerCase()));

      let matchesGenre = true;
      if (selectedGenre === 'Duets Only') {
        matchesGenre = s.is_duet;
      } else if (selectedGenre !== 'All') {
        matchesGenre = s.genre?.toLowerCase() === selectedGenre.toLowerCase();
      }

      return matchesSearch && matchesGenre;
    });
  }, [songs, searchQuery, selectedGenre]);

  const getGridCols = () => {
    if (typeof window === 'undefined') return 4;
    const w = window.innerWidth;
    if (w < 640) return 1;
    if (w < 768) return 2;
    if (w < 1024) return 3;
    return 4;
  };

  const navigateGrid = (dir: 'up' | 'down' | 'left' | 'right') => {
    if (selectedSong) {
      // In modal: Left/Right toggles solo vs battle mode
      if (dir === 'left' || dir === 'right') {
        setIsMultiplayer((prev) => !prev);
      }
      return;
    }

    if (filteredSongs.length === 0) return;

    const cols = getGridCols();
    setFocusedIndex((prev) => {
      let next = prev;
      if (dir === 'left') {
        next = Math.max(prev - 1, 0);
      } else if (dir === 'right') {
        next = Math.min(prev + 1, filteredSongs.length - 1);
      } else if (dir === 'up') {
        next = Math.max(prev - cols, 0);
      } else if (dir === 'down') {
        next = Math.min(prev + cols, filteredSongs.length - 1);
      }
      return next;
    });
  };

  // Scroll focused song into view
  useEffect(() => {
    if (!selectedSong && songCardRefs.current[focusedIndex]) {
      songCardRefs.current[focusedIndex]?.scrollIntoView({
        behavior: 'smooth',
        block: 'nearest',
      });
    }
  }, [focusedIndex, selectedSong]);

  // Reset focus when query or filter changes
  useEffect(() => {
    setFocusedIndex(0);
  }, [searchQuery, selectedGenre]);

  // Gamepad & Keyboard Hook
  useGameInput({
    onNavigate: navigateGrid,
    onConfirm: () => {
      if (selectedSong) {
        handlePlaySong(selectedSong);
      } else if (filteredSongs[focusedIndex]) {
        handleOpenSongModal(filteredSongs[focusedIndex]);
      }
    },
    onCancel: () => {
      if (selectedSong) {
        setSelectedSong(null);
      } else if (document.activeElement === searchInputRef.current) {
        searchInputRef.current?.blur();
      }
    },
    onActionX: () => {
      if (selectedSong) {
        setIsMultiplayer((prev) => !prev);
      } else if (filteredSongs[focusedIndex]) {
        const song = filteredSongs[focusedIndex];
        setSelectedSong(song);
        setIsMultiplayer(true);
      }
    },
    onActionY: () => {
      searchInputRef.current?.focus();
    },
    onPrevTab: () => {
      const idx = genres.indexOf(selectedGenre);
      const nextIdx = (idx - 1 + genres.length) % genres.length;
      setSelectedGenre(genres[nextIdx]);
    },
    onNextTab: () => {
      const idx = genres.indexOf(selectedGenre);
      const nextIdx = (idx + 1) % genres.length;
      setSelectedGenre(genres[nextIdx]);
    },
    onPageUp: () => {
      setFocusedIndex((prev) => Math.max(prev - 8, 0));
    },
    onPageDown: () => {
      setFocusedIndex((prev) => Math.min(prev + 8, filteredSongs.length - 1));
    },
  });

  const browserHints: ControllerHintItem[] = selectedSong
    ? [
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Start Singing!' },
        { gamepadBtn: 'B', keyboardKey: 'Esc', label: 'Cancel' },
        { gamepadBtn: 'X', keyboardKey: 'Tab', label: 'Toggle Mode' },
        { gamepadBtn: 'D-Pad', keyboardKey: '←/→', label: 'Select Mode' },
      ]
    : [
        { gamepadBtn: 'A', keyboardKey: 'Enter', label: 'Select' },
        { gamepadBtn: 'X', keyboardKey: 'Tab', label: 'Battle Mode' },
        { gamepadBtn: 'Y', keyboardKey: '/', label: 'Search' },
        { gamepadBtn: 'LB', keyboardKey: 'Q', label: 'Prev' },
        { gamepadBtn: 'RB', keyboardKey: 'E', label: 'Next' },
        { gamepadBtn: 'D-Pad', keyboardKey: 'Arrows', label: 'Navigate' },
      ];

  const handleOpenSongModal = async (song: SongSummary) => {
    setSelectedSong(song);
    setIsMultiplayer(song.is_duet);

    const firstPlayerId = String(players[0]?.id || 'p1');
    const secondPlayerId = String(players[1]?.id || firstPlayerId);
    setSelectedP1Id(firstPlayerId);
    setSelectedP2Id(secondPlayerId);

    const firstMicId = players[0]?.assignedMicId || mics[0]?.id || 'mic-1';
    const secondMicId = players[1]?.assignedMicId || mics[1]?.id || firstMicId;
    setP1MicId(firstMicId);
    setP2MicId(secondMicId);

    if (song.cover) {
      const url = await getMediaUrl(song.cover);
      setModalCoverUrl(url || null);
    } else {
      setModalCoverUrl(null);
    }
  };

  const handlePlaySong = async (summary: SongSummary) => {
    setLoadingSong(true);
    try {
      const fullSong = await loadSongDetails(summary.path);
      const p1 = players.find((p) => String(p.id) === String(selectedP1Id)) || players[0] || { id: 'p1', name: 'Player 1' };
      const m1 = mics.find((m) => m.id === p1MicId) || mics[0] || { id: 'mic-1', name: 'Microphone 1', color: '#06B6D4', deviceId: '', deviceName: '', channel: 1 };

      const singers: ActiveSinger[] = [{ player: p1, mic: m1, trackNumber: 1 }];

      if (isMultiplayer) {
        const p2 = players.find((p) => String(p.id) === String(selectedP2Id)) || players[1] || { id: 'p2', name: 'Player 2' };
        const m2 = mics.find((m) => m.id === p2MicId) || mics[1] || mics[0] || { id: 'mic-2', name: 'Microphone 2', color: '#EC4899', deviceId: '', deviceName: '', channel: 2 };
        singers.push({ player: p2, mic: m2, trackNumber: 2 });
      }

      onStartSong(fullSong, summary, singers);
      setSelectedSong(null);
    } catch (e) {
      console.error('Error loading song:', e);
      alert('Could not load song file: ' + e);
    } finally {
      setLoadingSong(false);
    }
  };

  const handleImportFolder = async () => {
    setImportingFolder(true);
    setImportNotice(null);
    try {
      const folder = await openFolderDialog();
      if (folder) {
        setImportNotice(`Scanning library folder: ${folder}...`);
        const updatedSongs = await addLibraryFolder(folder);
        setImportNotice(`✓ Successfully imported! Library now has ${updatedSongs.length} songs.`);
        onRefreshLibrary();
        setTimeout(() => setImportNotice(null), 5000);
      }
    } catch (e: any) {
      console.error('Import error:', e);
      setImportNotice('Import failed: ' + (e.message || e));
    } finally {
      setImportingFolder(false);
    }
  };

  const formatDuration = (ms: number) => {
    const totalSecs = Math.floor(ms / 1000);
    const mins = Math.floor(totalSecs / 60);
    const secs = totalSecs % 60;
    return `${mins}:${secs < 10 ? '0' : ''}${secs}`;
  };

  return (
    <div className="flex-1 flex flex-col overflow-hidden bg-gradient-to-b from-[#0F131E] to-aura-bg">
      {/* Top Search & Filter Bar */}
      <div className="px-8 pt-8 pb-4 flex flex-col space-y-4 max-w-7xl mx-auto w-full">
        <div className="flex items-center justify-between gap-4">
          {/* Search Input */}
          <div className="relative flex-1 max-w-xl">
            <Search className="w-5 h-5 absolute left-4 top-1/2 -translate-y-1/2 text-slate-400" />
            <input
              ref={searchInputRef}
              type="text"
              placeholder="Search by title, artist, duet, or genre..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full bg-aura-card border border-aura-border/80 pl-12 pr-4 py-3 rounded-2xl text-sm placeholder:text-slate-500 focus:outline-none focus:border-aura-accent focus:ring-1 focus:ring-aura-accent transition-all shadow-inner"
            />
          </div>

          {/* Action buttons: Import Folder & Rescan */}
          <div className="flex items-center space-x-3">
            <button
              onClick={handleImportFolder}
              disabled={importingFolder}
              className="px-4 py-2.5 rounded-xl bg-gradient-to-r from-aura-accent/20 to-aura-accentPink/20 border border-aura-accent/40 text-xs font-bold text-white hover:bg-aura-accent hover:shadow-lg hover:shadow-aura-accent/20 transition-all flex items-center space-x-2"
              title="Add existing UltraStar folder to library"
            >
              {importingFolder ? (
                <Loader2 className="w-4 h-4 animate-spin text-aura-accent" />
              ) : (
                <FolderOpen className="w-4 h-4 text-aura-accent" />
              )}
              <span>Import Songs Folder</span>
            </button>

            <button
              onClick={onRefreshLibrary}
              className="px-4 py-2.5 rounded-xl bg-aura-card border border-aura-border text-xs font-bold text-slate-300 hover:text-white hover:border-slate-600 transition-all flex items-center space-x-2"
            >
              <Disc3 className="w-4 h-4 text-aura-accent" />
              <span>Rescan</span>
            </button>
          </div>
        </div>

        {/* Import Notification Banner */}
        {importNotice && (
          <div className="bg-aura-accent/15 border border-aura-accent/40 text-white text-xs font-semibold px-4 py-2.5 rounded-xl flex items-center justify-between animate-in fade-in">
            <span>{importNotice}</span>
            <button onClick={() => setImportNotice(null)} className="text-slate-400 hover:text-white">✕</button>
          </div>
        )}

        {/* Genre & Duet Pill Filters */}
        <div className="flex items-center space-x-2 overflow-x-auto pb-2 scrollbar-none">
          {genres.map((genre) => (
            <button
              key={genre}
              onClick={() => setSelectedGenre(genre)}
              className={`px-4 py-1.5 rounded-full text-xs font-semibold whitespace-nowrap transition-all ${
                selectedGenre === genre
                  ? 'bg-aura-accent text-white shadow-md shadow-aura-accent/25'
                  : 'bg-aura-card/80 border border-aura-border text-slate-400 hover:text-white hover:border-slate-600'
              }`}
            >
              {genre === 'Duets Only' ? '👥 Duets Only' : genre}
            </button>
          ))}
        </div>
      </div>

      {/* Song Grid */}
      <div className="flex-1 overflow-y-auto px-8 pb-12 max-w-7xl mx-auto w-full">
        {filteredSongs.length === 0 ? (
          <div className="h-64 flex flex-col items-center justify-center text-center space-y-3">
            <Music2 className="w-12 h-12 text-slate-600" />
            <p className="text-slate-400 font-medium">No songs found</p>
            <p className="text-xs text-slate-500">
              Click <strong>"Import Songs Folder"</strong> above to point AuraKaraoke to your existing UltraStar directory!
            </p>
          </div>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-6">
            {filteredSongs.map((song, idx) => {
              const isFocused = focusedIndex === idx && !selectedSong;
              return (
                <div
                  key={song.id}
                  ref={(el) => {
                    songCardRefs.current[idx] = el;
                  }}
                  onClick={() => {
                    setFocusedIndex(idx);
                    handleOpenSongModal(song);
                  }}
                  className={`group relative bg-aura-card rounded-2xl p-4 flex flex-col justify-between transition-all duration-200 cursor-pointer overflow-hidden ${
                    isFocused
                      ? 'border-2 border-aura-accentCyan ring-4 ring-aura-accentCyan/40 scale-[1.03] shadow-[0_0_35px_rgba(6,182,212,0.45)] z-10'
                      : 'border border-aura-border hover:border-aura-accent/60 hover:shadow-2xl hover:shadow-aura-accent/15'
                  }`}
                >
                {/* Visual Cover Art Thumbnail */}
                <div className="relative aspect-square w-full rounded-xl overflow-hidden mb-4 bg-gradient-to-tr from-purple-900/60 via-indigo-900/40 to-aura-card border border-white/5 flex items-center justify-center">
                  <SongThumbnail coverPath={song.cover} title={song.title} />

                  {/* Badges */}
                  <div className="absolute top-2.5 right-2.5 flex flex-col space-y-1 items-end pointer-events-none">
                    {song.needs_sync && (
                      <div className="bg-gradient-to-r from-purple-500 to-aura-accent text-black text-[10px] font-black px-2 py-0.5 rounded-full flex items-center space-x-1 shadow-lg animate-pulse">
                        <Sparkles className="w-3 h-3 fill-current" />
                        <span>NEEDS AI SYNC</span>
                      </div>
                    )}
                    {song.is_duet && (
                      <div className="bg-gradient-to-r from-blue-500 to-pink-500 text-white text-[10px] font-black px-2 py-0.5 rounded-full flex items-center space-x-1 shadow-lg">
                        <Users className="w-3 h-3" />
                        <span>DUET</span>
                      </div>
                    )}
                    {song.has_golden_notes && (
                      <div className="bg-aura-gold/90 text-black text-[10px] font-black px-2 py-0.5 rounded-full flex items-center space-x-1 shadow-lg">
                        <Star className="w-3 h-3 fill-current" />
                        <span>GOLDEN</span>
                      </div>
                    )}
                    {song.video && (
                      <div className="bg-cyan-500/80 text-black text-[10px] font-black px-1.5 py-0.5 rounded-full flex items-center shadow-lg">
                        <Video className="w-3 h-3 text-white" />
                      </div>
                    )}
                  </div>

                  {/* Play Overlay Button */}
                  <div className="absolute inset-0 bg-black/40 opacity-0 group-hover:opacity-100 backdrop-blur-[2px] transition-opacity flex items-center justify-center">
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        handleOpenSongModal(song);
                      }}
                      className="w-14 h-14 rounded-full bg-aura-accent text-white flex items-center justify-center shadow-xl shadow-aura-accent/50 hover:scale-110 active:scale-95 transition-all"
                    >
                      <Play className="w-6 h-6 fill-current ml-1" />
                    </button>
                  </div>
                </div>

                {/* Song Details */}
                <div className="flex-1 flex flex-col justify-between">
                  <div>
                    <h3 className="font-bold text-white text-base truncate group-hover:text-aura-accent transition-colors">
                      {song.title}
                    </h3>
                    <p className="text-xs text-slate-400 font-medium truncate mt-0.5">{song.artist}</p>
                  </div>

                  {/* Metadata Tags */}
                  {song.needs_sync ? (
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setAiSyncSong(song);
                      }}
                      className="mt-3 w-full py-2 px-3 rounded-xl bg-gradient-to-r from-purple-600 to-aura-accent text-black font-extrabold text-xs flex items-center justify-center space-x-1.5 shadow-md shadow-purple-500/20 hover:brightness-110 active:scale-98 transition-all"
                    >
                      <Wand2 className="w-3.5 h-3.5" />
                      <span>Auto-Generate Notes</span>
                    </button>
                  ) : (
                    <div className="flex items-center justify-between text-[11px] text-slate-500 font-mono mt-4 pt-3 border-t border-aura-border/60">
                      <span className="flex items-center space-x-1">
                        <Clock className="w-3 h-3" />
                        <span>{formatDuration(song.duration_ms)}</span>
                      </span>
                      <span className="bg-white/5 px-2 py-0.5 rounded text-slate-400 font-sans font-medium text-[10px]">
                        {song.genre || (song.is_duet ? 'Duet' : 'Vocal')}
                      </span>
                      <span>{Math.round(song.bpm)} BPM</span>
                    </div>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
      </div>

      {/* Selected Song Preview & Mode Selection Modal */}
      {selectedSong && (
        <div className="fixed inset-0 bg-black/75 backdrop-blur-sm z-50 flex items-center justify-center p-4">
          <div className="bg-aura-card border border-aura-border rounded-3xl max-w-lg w-full p-8 relative shadow-2xl animate-in fade-in zoom-in-95 duration-200">
            <div className="flex items-center space-x-5 mb-6">
              <div className="w-24 h-24 rounded-2xl bg-gradient-to-tr from-aura-accent to-aura-accentPink overflow-hidden flex items-center justify-center shadow-lg shadow-aura-accent/30 flex-shrink-0 border border-white/10">
                {modalCoverUrl ? (
                  <img src={modalCoverUrl} alt={selectedSong.title} className="w-full h-full object-cover" />
                ) : (
                  <Music2 className="w-12 h-12 text-white" />
                )}
              </div>
              <div className="overflow-hidden">
                <h2 className="text-2xl font-black text-white truncate">{selectedSong.title}</h2>
                <p className="text-sm font-semibold text-aura-accent mt-0.5 truncate">{selectedSong.artist}</p>
                <div className="flex items-center space-x-2 text-xs text-slate-400 mt-2 font-mono">
                  <span>{selectedSong.year || 'Classic'}</span>
                  <span>•</span>
                  <span>{selectedSong.genre || 'Rhythm'}</span>
                  <span>•</span>
                  <span>{selectedSong.note_count} Notes</span>
                </div>
              </div>
            </div>

            {/* Raw Audio / Needs Sync Notice */}
            {selectedSong.needs_sync && (
              <div className="mb-6 p-4 rounded-2xl bg-purple-950/40 border border-purple-500/30 text-left space-y-2">
                <div className="flex items-center space-x-2 text-aura-accent font-bold text-sm">
                  <Sparkles className="w-4 h-4" />
                  <span>Raw Audio Detected</span>
                </div>
                <p className="text-xs text-purple-200">
                  This song does not have lyrics synchronization or pitch bubbles yet. Run the pure Rust AI sync engine to automatically detect pitches, isolate vocal stems, and generate note bubbles!
                </p>
                <button
                  onClick={() => {
                    const s = selectedSong;
                    setSelectedSong(null);
                    setAiSyncSong(s);
                  }}
                  className="w-full mt-2 py-2 px-4 rounded-xl bg-gradient-to-r from-purple-500 to-aura-accent text-black font-extrabold text-xs flex items-center justify-center space-x-2 shadow-lg hover:brightness-110 active:scale-98 transition-all"
                >
                  <Wand2 className="w-4 h-4" />
                  <span>Auto-Generate Notes (AI Sync)</span>
                </button>
              </div>
            )}

            {/* Game Mode Selector */}
            <div className="mb-6">
              <label className="text-xs font-bold uppercase tracking-wider text-slate-300 block mb-2">
                Choose Game Mode
              </label>
              <div className="grid grid-cols-2 gap-3">
                <button
                  type="button"
                  onClick={() => setIsMultiplayer(false)}
                  className={`p-3.5 rounded-2xl border text-left flex items-center space-x-3 transition-all ${
                    !isMultiplayer
                      ? 'bg-aura-accent/20 border-aura-accent text-white shadow-md shadow-aura-accent/20'
                      : 'bg-aura-bg border-aura-border text-slate-400 hover:text-white'
                  }`}
                >
                  <User className="w-5 h-5 text-aura-accent" />
                  <div>
                    <div className="text-sm font-bold">Solo Singer</div>
                    <div className="text-[10px] text-slate-400">1 Player Practice / Score</div>
                  </div>
                </button>

                <button
                  type="button"
                  onClick={() => setIsMultiplayer(true)}
                  className={`p-3.5 rounded-2xl border text-left flex items-center space-x-3 transition-all ${
                    isMultiplayer
                      ? 'bg-gradient-to-r from-blue-500/20 to-pink-500/20 border-pink-500 text-white shadow-md'
                      : 'bg-aura-bg border-aura-border text-slate-400 hover:text-white'
                  }`}
                >
                  <Swords className="w-5 h-5 text-pink-400" />
                  <div>
                    <div className="text-sm font-bold">
                      {selectedSong.is_duet ? '2-Player Duet' : '2-Player Battle'}
                    </div>
                    <div className="text-[10px] text-slate-400">Head-to-Head 2 Mics</div>
                  </div>
                </button>
              </div>
            </div>

            {/* Player & Microphone Assignment */}
            <div className="bg-aura-bg/70 border border-aura-border p-4 rounded-2xl mb-6 space-y-4">
              <div className="flex items-center justify-between">
                <div className="text-xs font-bold uppercase tracking-wider text-slate-300 flex items-center space-x-2">
                  <Mic className="w-4 h-4 text-aura-accent" />
                  <span>Singers & Microphones</span>
                </div>
                {isMultiplayer && (
                  <button
                    type="button"
                    onClick={() => {
                      const tmp = p1MicId;
                      setP1MicId(p2MicId);
                      setP2MicId(tmp);
                    }}
                    className="px-2.5 py-1 rounded-lg bg-white/5 hover:bg-white/10 text-slate-300 hover:text-white text-[10px] font-bold flex items-center space-x-1.5 transition-all"
                    title="Swap physical microphones between players"
                  >
                    <ArrowLeftRight className="w-3 h-3 text-cyan-400" />
                    <span>Swap Mics</span>
                  </button>
                )}
              </div>

              {!isMultiplayer ? (
                /* Solo Singer Setup */
                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1">
                      Singer
                    </label>
                    <select
                      value={selectedP1Id}
                      onChange={(e) => {
                        const nextId = e.target.value;
                        setSelectedP1Id(nextId);
                        const player = players.find((p) => String(p.id) === nextId);
                        if (player?.assignedMicId) setP1MicId(player.assignedMicId);
                      }}
                      className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-400"
                    >
                      {players.map((p) => (
                        <option key={String(p.id)} value={String(p.id)}>
                          {p.name}
                        </option>
                      ))}
                    </select>
                  </div>

                  <div>
                    <label className="text-[10px] font-bold text-slate-400 uppercase tracking-wider block mb-1">
                      Microphone
                    </label>
                    <div className="flex items-center space-x-2">
                      <div
                        style={{
                          backgroundColor: mics.find((m) => m.id === p1MicId)?.color || '#06B6D4',
                        }}
                        className="w-3.5 h-3.5 rounded-full flex-shrink-0 ring-1 ring-white/30"
                      />
                      <select
                        value={p1MicId}
                        onChange={(e) => setP1MicId(e.target.value)}
                        className="w-full bg-aura-card border border-aura-border rounded-xl px-3 py-2 text-xs text-white focus:outline-none focus:border-cyan-400"
                      >
                        {mics.map((m) => (
                          <option key={m.id} value={m.id}>
                            {m.name} ({m.channel === 0 ? 'Mix' : `Ch ${m.channel}`})
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>
                </div>
              ) : (
                /* Duet / 2-Player Battle Setup */
                <div className="space-y-3">
                  {/* Singer 1 (Track 1) */}
                  <div className="p-3 rounded-xl bg-white/5 border border-white/10 space-y-2">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-cyan-300 block">
                      {selectedSong.p1_name ? `Track 1: ${selectedSong.p1_name}` : 'Singer 1 (Track 1)'}
                    </span>
                    <div className="grid grid-cols-2 gap-2">
                      <select
                        value={selectedP1Id}
                        onChange={(e) => {
                          const nextId = e.target.value;
                          setSelectedP1Id(nextId);
                          const player = players.find((p) => String(p.id) === nextId);
                          if (player?.assignedMicId) setP1MicId(player.assignedMicId);
                        }}
                        className="w-full bg-aura-card border border-aura-border rounded-xl px-2.5 py-1.5 text-xs text-white focus:outline-none focus:border-cyan-400"
                      >
                        {players.map((p) => (
                          <option key={String(p.id)} value={String(p.id)}>
                            {p.name}
                          </option>
                        ))}
                      </select>

                      <div className="flex items-center space-x-2">
                        <div
                          style={{
                            backgroundColor: mics.find((m) => m.id === p1MicId)?.color || '#06B6D4',
                          }}
                          className="w-3.5 h-3.5 rounded-full flex-shrink-0 ring-1 ring-white/30"
                        />
                        <select
                          value={p1MicId}
                          onChange={(e) => setP1MicId(e.target.value)}
                          className="w-full bg-aura-card border border-aura-border rounded-xl px-2.5 py-1.5 text-xs text-white focus:outline-none focus:border-cyan-400"
                        >
                          {mics.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.name} ({m.channel === 0 ? 'Mix' : `Ch ${m.channel}`})
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>

                  {/* Singer 2 (Track 2) */}
                  <div className="p-3 rounded-xl bg-white/5 border border-white/10 space-y-2">
                    <span className="text-[10px] font-bold uppercase tracking-wider text-pink-300 block">
                      {selectedSong.p2_name ? `Track 2: ${selectedSong.p2_name}` : 'Singer 2 (Track 2)'}
                    </span>
                    <div className="grid grid-cols-2 gap-2">
                      <select
                        value={selectedP2Id}
                        onChange={(e) => {
                          const nextId = e.target.value;
                          setSelectedP2Id(nextId);
                          const player = players.find((p) => String(p.id) === nextId);
                          if (player?.assignedMicId) setP2MicId(player.assignedMicId);
                        }}
                        className="w-full bg-aura-card border border-aura-border rounded-xl px-2.5 py-1.5 text-xs text-white focus:outline-none focus:border-pink-400"
                      >
                        {players.map((p) => (
                          <option key={String(p.id)} value={String(p.id)}>
                            {p.name}
                          </option>
                        ))}
                      </select>

                      <div className="flex items-center space-x-2">
                        <div
                          style={{
                            backgroundColor: mics.find((m) => m.id === p2MicId)?.color || '#EC4899',
                          }}
                          className="w-3.5 h-3.5 rounded-full flex-shrink-0 ring-1 ring-white/30"
                        />
                        <select
                          value={p2MicId}
                          onChange={(e) => setP2MicId(e.target.value)}
                          className="w-full bg-aura-card border border-aura-border rounded-xl px-2.5 py-1.5 text-xs text-white focus:outline-none focus:border-pink-400"
                        >
                          {mics.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.name} ({m.channel === 0 ? 'Mix' : `Ch ${m.channel}`})
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>
                </div>
              )}
            </div>

            <div className="flex items-center space-x-3">
              <button
                onClick={() => setSelectedSong(null)}
                className="flex-1 py-3 rounded-xl border border-aura-border text-sm font-bold text-slate-300 hover:text-white hover:bg-white/5 transition-all"
              >
                Cancel
              </button>
              <button
                onClick={() => handlePlaySong(selectedSong)}
                disabled={loadingSong}
                className="flex-[2] py-3 rounded-xl bg-gradient-to-r from-aura-accent to-aura-accentPink text-white text-sm font-bold shadow-lg shadow-aura-accent/40 hover:opacity-95 active:scale-95 transition-all flex items-center justify-center space-x-2"
              >
                <Play className="w-4 h-4 fill-current" />
                <span>
                  {loadingSong
                    ? 'Preparing Stage...'
                    : isMultiplayer
                    ? 'Start 2-Player Match!'
                    : 'Sing Solo!'}
                </span>
              </button>
            </div>
          </div>
        </div>
      )}

      {/* AI Auto-Sync Modal */}
      {aiSyncSong && (
        <AiSyncModal
          song={aiSyncSong}
          onClose={() => setAiSyncSong(null)}
          onSyncComplete={() => {
            onRefreshLibrary();
          }}
          onPlaySong={async (s) => {
            setAiSyncSong(null);
            try {
              const full = await loadSongDetails(s.path);
              const p1 = players[0] || { id: 'p1', name: 'Player 1' };
              const m1 = mics[0] || { id: 'mic-1', name: 'Microphone 1', color: '#06B6D4', deviceId: '', deviceName: '', channel: 1 };
              onStartSong(full, s, [{ player: p1, mic: m1, trackNumber: 1 }]);
            } catch (e) {
              console.warn('Could not launch auto-synced song:', e);
            }
          }}
        />
      )}

      {/* Floating Gamepad & Keyboard Controller Hints */}
      <div className="fixed bottom-4 left-1/2 -translate-x-1/2 z-40">
        <ControllerHints hints={browserHints} />
      </div>
    </div>
  );
};
