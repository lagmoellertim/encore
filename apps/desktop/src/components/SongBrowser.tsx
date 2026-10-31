import React, { useState, useEffect, useMemo, useRef } from 'react';
import { Search, Play, Star, Clock, Music2, Disc3, FolderOpen, Users, User, Swords, Loader2, Video, Sparkles, Wand2, ArrowLeftRight, Mic, Plus, Trash2 } from 'lucide-react';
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

  // Player & Microphone assignment for the selected song (Arbitrary Singers Support)
  interface SingerSlot {
    slotId: string;
    playerId: string;
    micId: string;
    trackNumber: number; // 1 = Part 1, 2 = Part 2, 0 = All/Unison
  }

  const [singerSlots, setSingerSlots] = useState<SingerSlot[]>([]);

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
      if (dir === 'left' && singerSlots.length > 1) {
        setSingerSlots((prev) => prev.slice(0, prev.length - 1));
      } else if (dir === 'right') {
        handleAddSinger();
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
        setSingerSlots((prev) => (prev.length === 1 ? buildSingerSlots(2) : buildSingerSlots(1)));
      } else if (filteredSongs[focusedIndex]) {
        handleOpenSongModal(filteredSongs[focusedIndex]);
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

  const buildSingerSlots = (count: number): SingerSlot[] => {
    const slots: SingerSlot[] = [];
    const usedPlayerIds = new Set<string>();
    const usedMicIds = new Set<string>();

    for (let i = 0; i < count; i++) {
      const availablePlayer = players.find((p) => !usedPlayerIds.has(String(p.id)));
      const player = availablePlayer || {
        id: `p-${Date.now()}-${i}`,
        name: `Player ${i + 1}`,
      };
      usedPlayerIds.add(String(player.id));

      const availableMic =
        (player.assignedMicId && !usedMicIds.has(player.assignedMicId) && mics.find((m) => m.id === player.assignedMicId)) ||
        mics.find((m) => !usedMicIds.has(m.id)) ||
        mics[i % Math.max(1, mics.length)] || { id: `mic-${i + 1}`, color: '#06B6D4' };
      usedMicIds.add(availableMic.id);

      slots.push({
        slotId: `slot-${Date.now()}-${i}`,
        playerId: String(player.id),
        micId: availableMic.id,
        trackNumber: (i % 2) + 1,
      });
    }
    return slots;
  };

  const handleOpenSongModal = async (song: SongSummary) => {
    setSelectedSong(song);
    const count = song.is_duet ? 2 : 1;
    setSingerSlots(buildSingerSlots(count));

    if (song.cover) {
      const url = await getMediaUrl(song.cover);
      setModalCoverUrl(url || null);
    } else {
      setModalCoverUrl(null);
    }
  };

  const handleAddSinger = () => {
    const nextIdx = singerSlots.length;
    const usedPlayerIds = new Set(singerSlots.map((s) => s.playerId));
    const usedMicIds = new Set(singerSlots.map((s) => s.micId));

    const availablePlayer = players.find((p) => !usedPlayerIds.has(String(p.id)));
    const player = availablePlayer || {
      id: `p-${Date.now()}-${nextIdx}`,
      name: `Player ${nextIdx + 1}`,
    };

    const availableMic =
      (player.assignedMicId && !usedMicIds.has(player.assignedMicId) && mics.find((m) => m.id === player.assignedMicId)) ||
      mics.find((m) => !usedMicIds.has(m.id)) ||
      mics[nextIdx % Math.max(1, mics.length)] || { id: `mic-${nextIdx + 1}`, color: '#06B6D4' };

    setSingerSlots([
      ...singerSlots,
      {
        slotId: `slot-${Date.now()}-${nextIdx}`,
        playerId: String(player.id),
        micId: availableMic.id,
        trackNumber: (nextIdx % 2) + 1,
      },
    ]);
  };

  const handleRemoveSinger = (slotId: string) => {
    if (singerSlots.length <= 1) return;
    setSingerSlots(singerSlots.filter((s) => s.slotId !== slotId));
  };

  const handleSwapMics = () => {
    if (singerSlots.length < 2) return;
    const micIds = singerSlots.map((s) => s.micId);
    const rotated = [...micIds.slice(1), micIds[0]];
    setSingerSlots(
      singerSlots.map((slot, idx) => ({
        ...slot,
        micId: rotated[idx],
      }))
    );
  };

  const handlePlaySong = async (summary: SongSummary) => {
    setLoadingSong(true);
    try {
      const fullSong = await loadSongDetails(summary.path);
      const activeSingers: ActiveSinger[] = singerSlots.map((slot, idx) => {
        const p = players.find((pl) => String(pl.id) === String(slot.playerId)) || {
          id: slot.playerId || `p${idx + 1}`,
          name: `Player ${idx + 1}`,
        };
        const m = mics.find((mc) => mc.id === slot.micId) || mics[idx % Math.max(1, mics.length)] || {
          id: `mic-${idx + 1}`,
          name: `Microphone ${idx + 1}`,
          color: '#06B6D4',
          deviceId: '',
          deviceName: 'Default Interface',
          channel: (idx % 2) + 1,
        };
        return {
          player: p,
          mic: m,
          trackNumber: slot.trackNumber,
        };
      });

      onStartSong(fullSong, summary, activeSingers);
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

            {/* Quick Game Mode Presets */}
            <div className="mb-5">
              <label className="text-xs font-bold uppercase tracking-wider text-slate-300 block mb-2">
                Singer Mode
              </label>
              <div className="grid grid-cols-3 gap-2.5">
                <button
                  type="button"
                  onClick={() => setSingerSlots(buildSingerSlots(1))}
                  className={`p-2.5 rounded-xl border text-center transition-all ${
                    singerSlots.length === 1
                      ? 'bg-aura-accent/20 border-aura-accent text-white shadow-md'
                      : 'bg-aura-bg/80 border-aura-border text-slate-400 hover:text-white'
                  }`}
                >
                  <User className="w-4 h-4 mx-auto mb-1 text-aura-accent" />
                  <div className="text-xs font-bold">Solo (1)</div>
                </button>

                <button
                  type="button"
                  onClick={() => setSingerSlots(buildSingerSlots(2))}
                  className={`p-2.5 rounded-xl border text-center transition-all ${
                    singerSlots.length === 2
                      ? 'bg-gradient-to-r from-blue-500/20 to-pink-500/20 border-pink-500 text-white shadow-md'
                      : 'bg-aura-bg/80 border-aura-border text-slate-400 hover:text-white'
                  }`}
                >
                  <Swords className="w-4 h-4 mx-auto mb-1 text-pink-400" />
                  <div className="text-xs font-bold">{selectedSong.is_duet ? 'Duet (2)' : 'Battle (2)'}</div>
                </button>

                <button
                  type="button"
                  onClick={() => setSingerSlots(buildSingerSlots(Math.max(3, singerSlots.length)))}
                  className={`p-2.5 rounded-xl border text-center transition-all ${
                    singerSlots.length >= 3
                      ? 'bg-purple-500/20 border-purple-500 text-purple-200 shadow-md'
                      : 'bg-aura-bg/80 border-aura-border text-slate-400 hover:text-white'
                  }`}
                >
                  <Users className="w-4 h-4 mx-auto mb-1 text-purple-400" />
                  <div className="text-xs font-bold">Party ({singerSlots.length >= 3 ? singerSlots.length : '3+'})</div>
                </button>
              </div>
            </div>

            {/* Singers & Microphones List (Arbitrary Singers) */}
            <div className="bg-aura-bg/70 border border-aura-border p-4 rounded-2xl mb-6 space-y-3 text-left">
              <div className="flex items-center justify-between">
                <div className="text-xs font-bold uppercase tracking-wider text-slate-300 flex items-center space-x-2">
                  <Mic className="w-4 h-4 text-aura-accent" />
                  <span>Active Singers ({singerSlots.length})</span>
                </div>
                <div className="flex items-center space-x-2">
                  {singerSlots.length > 1 && (
                    <button
                      type="button"
                      onClick={handleSwapMics}
                      className="px-2.5 py-1 rounded-lg bg-white/5 hover:bg-white/10 text-slate-300 hover:text-white text-[10px] font-bold flex items-center space-x-1.5 transition-all"
                      title="Rotate microphone assignments between singers"
                    >
                      <ArrowLeftRight className="w-3 h-3 text-cyan-400" />
                      <span>Swap Mics</span>
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={handleAddSinger}
                    className="px-2.5 py-1 rounded-lg bg-aura-accent/20 hover:bg-aura-accent/30 text-aura-accent hover:text-white text-[10px] font-bold flex items-center space-x-1 border border-aura-accent/30 transition-all"
                  >
                    <Plus className="w-3 h-3" />
                    <span>Add Singer</span>
                  </button>
                </div>
              </div>

              {/* Scrollable list of singer slots */}
              <div className="max-h-56 overflow-y-auto space-y-2 pr-1 custom-scrollbar">
                {singerSlots.map((slot, idx) => {
                  const assignedMic = mics.find((m) => m.id === slot.micId) || mics[idx % Math.max(1, mics.length)];
                  const micColor = assignedMic?.color || '#06B6D4';

                  return (
                    <div
                      key={slot.slotId}
                      className="p-2.5 rounded-xl bg-white/5 border border-white/10 flex items-center space-x-2.5"
                    >
                      {/* Avatar Badge with Singer Number & Mic Color */}
                      <div
                        style={{ backgroundColor: `${micColor}33`, borderColor: `${micColor}66`, color: micColor }}
                        className="w-7 h-7 rounded-lg border flex items-center justify-center font-black text-xs flex-shrink-0"
                        title={`Singer ${idx + 1}`}
                      >
                        P{idx + 1}
                      </div>

                      {/* Player Select (Disallow duplicate player selections) */}
                      <div className="flex-1 min-w-0">
                        <select
                          value={slot.playerId}
                          onChange={(e) => {
                            const newPlayerId = e.target.value;
                            const pl = players.find((p) => String(p.id) === newPlayerId);
                            setSingerSlots((prev) =>
                              prev.map((s) =>
                                s.slotId === slot.slotId
                                  ? {
                                      ...s,
                                      playerId: newPlayerId,
                                      micId: pl?.assignedMicId || s.micId,
                                    }
                                  : s
                              )
                            );
                          }}
                          className="w-full bg-aura-card border border-aura-border rounded-lg px-2 py-1 text-xs text-white focus:outline-none focus:border-cyan-400 truncate"
                        >
                          {players
                            .filter(
                              (p) =>
                                String(p.id) === slot.playerId ||
                                !singerSlots.some((s) => s.slotId !== slot.slotId && s.playerId === String(p.id))
                            )
                            .map((p) => (
                              <option key={String(p.id)} value={String(p.id)}>
                                {p.name}
                              </option>
                            ))}
                          {!players.some((p) => String(p.id) === slot.playerId) && (
                            <option value={slot.playerId}>
                              {`Player ${idx + 1}`}
                            </option>
                          )}
                        </select>
                      </div>

                      {/* Microphone Select with Color Swatch */}
                      <div className="flex-[1.2] min-w-0 flex items-center space-x-1.5">
                        <div
                          style={{ backgroundColor: micColor }}
                          className="w-3 h-3 rounded-full flex-shrink-0 ring-1 ring-white/30"
                        />
                        <select
                          value={slot.micId}
                          onChange={(e) => {
                            const newMicId = e.target.value;
                            setSingerSlots((prev) =>
                              prev.map((s) => (s.slotId === slot.slotId ? { ...s, micId: newMicId } : s))
                            );
                          }}
                          className="w-full bg-aura-card border border-aura-border rounded-lg px-2 py-1 text-xs text-white focus:outline-none focus:border-cyan-400 truncate"
                        >
                          {mics.map((m) => (
                            <option key={m.id} value={m.id}>
                              {m.name} ({m.channel === 0 ? 'Mix' : `Ch ${m.channel}`})
                            </option>
                          ))}
                        </select>
                      </div>

                      {/* Track / Part Select (if duet) */}
                      {selectedSong.is_duet && (
                        <div className="w-28 flex-shrink-0">
                          <select
                            value={slot.trackNumber}
                            onChange={(e) => {
                              const newTrack = parseInt(e.target.value, 10);
                              setSingerSlots((prev) =>
                                prev.map((s) => (s.slotId === slot.slotId ? { ...s, trackNumber: newTrack } : s))
                              );
                            }}
                            className="w-full bg-aura-card border border-aura-border rounded-lg px-2 py-1 text-[11px] text-white focus:outline-none focus:border-cyan-400"
                          >
                            <option value={1}>{selectedSong.p1_name ? `P1: ${selectedSong.p1_name}` : 'Part 1 (P1)'}</option>
                            <option value={2}>{selectedSong.p2_name ? `P2: ${selectedSong.p2_name}` : 'Part 2 (P2)'}</option>
                            <option value={0}>All Parts</option>
                          </select>
                        </div>
                      )}

                      {/* Remove Button */}
                      {singerSlots.length > 1 && (
                        <button
                          type="button"
                          onClick={() => handleRemoveSinger(slot.slotId)}
                          className="p-1 rounded-md text-slate-500 hover:text-red-400 hover:bg-red-500/10 transition-colors flex-shrink-0"
                          title="Remove Singer"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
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
                    : singerSlots.length === 1
                    ? 'Sing Solo!'
                    : selectedSong.is_duet
                    ? `Start Duet (${singerSlots.length} Singers)!`
                    : `Start Party Battle (${singerSlots.length} Singers)!`}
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
