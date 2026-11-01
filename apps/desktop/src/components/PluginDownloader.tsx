import React, { useState, useEffect } from 'react';
import { Download, Search, CheckCircle2, AlertCircle, Puzzle, Loader2, Video, Sparkles, ArrowLeft, Music } from 'lucide-react';
import { PluginManifest, SongSearchResult } from '../types';
import { fetchPlugins, searchPluginSongs, downloadSongWithPlugin } from '../services/api';
import { useGameInput } from '../hooks/useGameInput';

interface PluginDownloaderProps {
  onSongDownloaded: () => void;
  onBackToLibrary?: () => void;
}

export const PluginDownloader: React.FC<PluginDownloaderProps> = ({
  onSongDownloaded,
  onBackToLibrary,
}) => {
  const [plugins, setPlugins] = useState<PluginManifest[]>([]);
  const [selectedPlugin, setSelectedPlugin] = useState<PluginManifest | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [searchResults, setSearchResults] = useState<SongSearchResult[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  const [downloadingId, setDownloadingId] = useState<string | null>(null);
  const [statusMessage, setStatusMessage] = useState<{ text: string; isError: boolean } | null>(null);

  useEffect(() => {
    loadPlugins();
  }, []);

  const loadPlugins = async () => {
    try {
      const list = await fetchPlugins();
      setPlugins(list);
      if (list.length > 0) {
        setSelectedPlugin(list[0]);
      }
    } catch (e) {
      console.error('Failed to load plugins:', e);
    }
  };

  const handleSearch = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    if (!selectedPlugin) return;

    setIsSearching(true);
    setStatusMessage(null);
    try {
      const results = await searchPluginSongs(selectedPlugin.id, searchQuery);
      setSearchResults(results);
      if (results.length === 0) {
        setStatusMessage({ text: 'No songs found in USDB database for this query', isError: false });
      }
    } catch (e: any) {
      setStatusMessage({ text: 'Search error: ' + (e.message || e), isError: true });
    } finally {
      setIsSearching(false);
    }
  };

  const handleDownload = async (song: SongSearchResult) => {
    if (!selectedPlugin) return;
    setDownloadingId(song.id);
    setStatusMessage({ text: `Downloading '${song.title}' via external plugin...`, isError: false });

    try {
      const result = await downloadSongWithPlugin(selectedPlugin.id, song.id);
      if (result.success) {
        setStatusMessage({ text: `Successfully downloaded '${song.title}' to library!`, isError: false });
        onSongDownloaded();
      } else {
        setStatusMessage({ text: 'Download failed: ' + result.message, isError: true });
      }
    } catch (e: any) {
      setStatusMessage({ text: 'Download failed: ' + (e.message || e), isError: true });
    } finally {
      setDownloadingId(null);
    }
  };

  useGameInput({
    onCancel: () => {
      onBackToLibrary?.();
    },
  });

  return (
    <div className="flex-1 flex flex-col bg-[#0B0826]/75 backdrop-blur-2xl overflow-hidden select-none relative">
      <div className="flex-1 flex flex-col px-10 py-6 max-w-7xl mx-auto w-full overflow-y-auto scrollbar-none space-y-6">
        {/* Header Hero */}
        <div className="flex items-center justify-between pb-4 border-b border-white/10">
          <div>
            <div className="flex items-center space-x-3">
              <span className="p-2.5 rounded-2xl bg-cyan-500/20 border border-cyan-500/30 text-cyan-400">
                <Puzzle className="w-6 h-6" />
              </span>
              <div>
                <h2 className="text-2xl font-black text-white tracking-wide uppercase">
                  Community Store & Downloader
                </h2>
                <p className="text-xs text-slate-400 mt-0.5">
                  Fetch songs directly from community databases via sandboxed Python plugins
                </p>
              </div>
            </div>
          </div>

          {onBackToLibrary && (
            <button
              type="button"
              onClick={onBackToLibrary}
              className="px-4 py-2 rounded-xl bg-white/10 hover:bg-white/20 border border-white/15 text-slate-200 font-bold text-xs flex items-center space-x-2 transition-all cursor-pointer"
            >
              <ArrowLeft className="w-4 h-4" />
              <span>Return to Songs (B / Esc)</span>
            </button>
          )}
        </div>

        {/* Installed Plugins Strip */}
        <div className="p-5 rounded-3xl bg-[#130E40]/90 border border-white/15 space-y-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-black uppercase tracking-wider text-slate-400">
              Active Downloader Plugins
            </span>
            <span className="text-[10px] font-mono text-emerald-400 bg-emerald-500/15 px-2 py-0.5 rounded-full border border-emerald-500/30">
              SANDBOXED PROCESSES
            </span>
          </div>

          {plugins.length === 0 ? (
            <div className="text-xs text-slate-500 italic py-2">
              No downloader plugins detected in the <code className="text-aura-accentCyan">./plugins</code> folder.
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              {plugins.map((plugin) => {
                const isSelected = selectedPlugin?.id === plugin.id;
                return (
                  <div
                    key={plugin.id}
                    onClick={() => setSelectedPlugin(plugin)}
                    className={`p-4 rounded-2xl border transition-all cursor-pointer flex items-center justify-between ${
                      isSelected
                        ? 'bg-aura-accent/20 border-aura-accent shadow-[0_0_15px_rgba(139,92,246,0.3)] ring-1 ring-aura-accent'
                        : 'bg-white/[0.02] border-white/10 hover:border-white/20 hover:bg-white/[0.04]'
                    }`}
                  >
                    <div>
                      <div className="flex items-center space-x-2">
                        <span className="font-extrabold text-white text-sm">{plugin.name}</span>
                        <span className="text-[10px] font-mono bg-white/10 px-2 py-0.5 rounded text-slate-300">
                          v{plugin.version}
                        </span>
                      </div>
                      <p className="text-xs text-slate-400 mt-1 line-clamp-1">{plugin.description}</p>
                    </div>

                    <div className="w-3 h-3 rounded-full border-2 border-white/30 flex items-center justify-center ml-3 flex-shrink-0">
                      {isSelected && <div className="w-1.5 h-1.5 rounded-full bg-aura-accent" />}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Search Bar Deck */}
        <div className="p-6 rounded-3xl bg-[#0C101C]/80 border border-white/10 space-y-4">
          <form onSubmit={handleSearch} className="flex gap-3">
            <div className="relative flex-1">
              <Search className="w-5 h-5 absolute left-4 top-1/2 -translate-y-1/2 text-slate-400" />
              <input
                type="text"
                placeholder="Search community songs (e.g. Bohemian Rhapsody, ABBA, Never Gonna Give You Up)..."
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                className="w-full bg-black/50 border border-white/15 pl-12 pr-4 py-3.5 rounded-2xl text-sm font-bold placeholder:text-slate-500 focus:outline-none focus:border-aura-accent focus:ring-1 focus:ring-aura-accent transition-all"
              />
            </div>

            <button
              type="submit"
              disabled={isSearching}
              className="px-6 py-3.5 rounded-2xl bg-aura-accent hover:bg-aura-accent/90 text-white font-black text-xs uppercase tracking-wider shadow-lg shadow-aura-accent/25 transition-all flex items-center space-x-2 disabled:opacity-50 active:scale-95 flex-shrink-0"
            >
              {isSearching ? <Loader2 className="w-4 h-4 animate-spin" /> : <Search className="w-4 h-4" />}
              <span>Search Database</span>
            </button>
          </form>

          {/* Status Toast */}
          {statusMessage && (
            <div
              className={`p-3.5 rounded-2xl text-xs font-bold flex items-center space-x-2.5 ${
                statusMessage.isError
                  ? 'bg-rose-500/15 border border-rose-500/30 text-rose-300'
                  : 'bg-emerald-500/15 border border-emerald-500/30 text-emerald-300'
              }`}
            >
              {statusMessage.isError ? (
                <AlertCircle className="w-4 h-4 flex-shrink-0" />
              ) : (
                <CheckCircle2 className="w-4 h-4 flex-shrink-0" />
              )}
              <span>{statusMessage.text}</span>
            </div>
          )}

          {/* Results Grid / List */}
          <div className="space-y-2 pt-2">
            {searchResults.length > 0 ? (
              <div className="space-y-2">
                {searchResults.map((song) => {
                  const isDownloading = downloadingId === song.id;
                  return (
                    <div
                      key={song.id}
                      className="p-4 rounded-2xl bg-white/[0.02] border border-white/5 hover:border-white/15 hover:bg-white/[0.04] transition-all flex items-center justify-between gap-4"
                    >
                      <div className="flex items-center space-x-4 min-w-0">
                        <div className="w-12 h-12 rounded-xl bg-purple-900/30 border border-purple-500/20 flex items-center justify-center text-aura-accent flex-shrink-0">
                          <Music className="w-5 h-5" />
                        </div>
                        <div className="min-w-0">
                          <h4 className="font-extrabold text-white text-base truncate">{song.title}</h4>
                          <div className="flex items-center space-x-3 text-xs text-slate-400 mt-0.5">
                            <span className="font-bold text-aura-accent">{song.artist}</span>
                            {song.year && <span>• {song.year}</span>}
                            {song.genre && <span>• {song.genre}</span>}
                            {song.has_video && (
                              <span className="flex items-center space-x-1 text-aura-accentCyan font-bold">
                                <Video className="w-3.5 h-3.5" />
                                <span>HD Video</span>
                              </span>
                            )}
                          </div>
                        </div>
                      </div>

                      <button
                        type="button"
                        onClick={() => handleDownload(song)}
                        disabled={isDownloading}
                        className="px-5 py-2.5 rounded-xl bg-white/10 hover:bg-aura-accent text-white font-extrabold text-xs transition-all flex items-center space-x-2 disabled:opacity-50 flex-shrink-0 shadow-md active:scale-95"
                      >
                        {isDownloading ? (
                          <>
                            <Loader2 className="w-3.5 h-3.5 animate-spin" />
                            <span>Downloading...</span>
                          </>
                        ) : (
                          <>
                            <Download className="w-3.5 h-3.5" />
                            <span>Download to Library</span>
                          </>
                        )}
                      </button>
                    </div>
                  );
                })}
              </div>
            ) : (
              <div className="h-44 flex flex-col items-center justify-center text-center text-slate-500 text-xs">
                Enter an artist or title above to search community databases.
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
