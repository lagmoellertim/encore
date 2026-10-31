import React, { useState, useEffect } from 'react';
import { Download, Search, CheckCircle2, AlertCircle, Puzzle, Loader2, FolderOpen, Video } from 'lucide-react';
import { PluginManifest, SongSearchResult } from '../types';
import { fetchPlugins, searchPluginSongs, downloadSongWithPlugin } from '../services/api';

interface PluginDownloaderProps {
  onSongDownloaded: () => void;
}

export const PluginDownloader: React.FC<PluginDownloaderProps> = ({ onSongDownloaded }) => {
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
        setStatusMessage({ text: `✓ Successfully downloaded '${song.title}' to library!`, isError: false });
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

  return (
    <div className="flex-1 flex flex-col p-8 overflow-y-auto max-w-6xl mx-auto w-full select-none">
      {/* Header Info */}
      <div className="mb-8">
        <h1 className="text-3xl font-black text-white tracking-tight flex items-center space-x-3">
          <Puzzle className="w-8 h-8 text-aura-accent" />
          <span>Decoupled Plugins & Downloader</span>
        </h1>
        <p className="text-sm text-slate-400 mt-1 max-w-2xl">
          Search and download UltraStar songs directly from community databases (USDB, YouTube) using
          isolated external plugins. All scrapers and downloaders run in external processes without touching
          the main application core.
        </p>
      </div>

      {/* Installed Plugins Bar */}
      <div className="bg-aura-card border border-aura-border rounded-2xl p-5 mb-8">
        <h2 className="text-xs font-bold uppercase tracking-wider text-slate-400 mb-3">
          Active Decoupled Plugins (plugins/)
        </h2>

        {plugins.length === 0 ? (
          <div className="text-sm text-slate-500 italic">No plugins found in the plugins directory.</div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            {plugins.map((plugin) => (
              <div
                key={plugin.id}
                onClick={() => setSelectedPlugin(plugin)}
                className={`p-4 rounded-xl border transition-all cursor-pointer flex items-start justify-between ${
                  selectedPlugin?.id === plugin.id
                    ? 'bg-aura-accent/15 border-aura-accent shadow-md shadow-aura-accent/20'
                    : 'bg-aura-bg/50 border-aura-border hover:border-slate-600'
                }`}
              >
                <div>
                  <div className="flex items-center space-x-2">
                    <span className="font-bold text-white text-sm">{plugin.name}</span>
                    <span className="text-[10px] font-mono bg-white/10 px-2 py-0.5 rounded text-slate-300">
                      v{plugin.version}
                    </span>
                  </div>
                  <p className="text-xs text-slate-400 mt-1">{plugin.description}</p>
                </div>
                <span className="text-[10px] font-bold text-aura-hit bg-aura-hit/15 px-2.5 py-1 rounded-full">
                  SANDBOXED
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Search & Download Section */}
      <div className="bg-aura-card border border-aura-border rounded-2xl p-6 flex-1 flex flex-col">
        <div className="flex items-center justify-between mb-4">
          <h2 className="text-lg font-bold text-white">Search Community Song Database</h2>
          <span className="text-xs font-mono text-slate-400">Target: USDB + yt-dlp</span>
        </div>

        {/* Search Bar Form */}
        <form onSubmit={handleSearch} className="flex gap-3 mb-6">
          <div className="relative flex-1">
            <Search className="w-5 h-5 absolute left-4 top-1/2 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              placeholder="Search song title or artist (e.g. Bohemian Rhapsody, Rick Astley, Take On Me)..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full bg-aura-bg border border-aura-border pl-12 pr-4 py-3 rounded-xl text-sm placeholder:text-slate-500 focus:outline-none focus:border-aura-accent focus:ring-1 focus:ring-aura-accent transition-all"
            />
          </div>

          <button
            type="submit"
            disabled={isSearching}
            className="px-6 py-3 rounded-xl bg-aura-accent hover:bg-aura-accent/90 text-white font-bold text-sm shadow-md shadow-aura-accent/25 transition-all flex items-center space-x-2 disabled:opacity-50"
          >
            {isSearching ? <Loader2 className="w-4 h-4 animate-spin" /> : <Search className="w-4 h-4" />}
            <span>Search</span>
          </button>
        </form>

        {/* Status Toast */}
        {statusMessage && (
          <div
            className={`p-3.5 rounded-xl mb-6 text-xs font-semibold flex items-center space-x-2 ${
              statusMessage.isError
                ? 'bg-red-500/10 border border-red-500/30 text-red-400'
                : 'bg-emerald-500/10 border border-emerald-500/30 text-emerald-400'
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

        {/* Results Table */}
        <div className="flex-1 overflow-x-auto">
          {searchResults.length > 0 ? (
            <div className="divide-y divide-aura-border/60">
              {searchResults.map((song) => (
                <div key={song.id} className="py-4 flex items-center justify-between hover:bg-white/[0.02] px-2 rounded-xl transition-colors">
                  <div className="flex items-center space-x-4">
                    <div className="w-10 h-10 rounded-xl bg-purple-900/30 border border-purple-500/20 flex items-center justify-center text-aura-accent font-bold">
                      ♫
                    </div>
                    <div>
                      <h4 className="font-bold text-white text-sm">{song.title}</h4>
                      <div className="flex items-center space-x-3 text-xs text-slate-400 mt-0.5">
                        <span className="font-medium text-aura-accent">{song.artist}</span>
                        {song.year && <span>• {song.year}</span>}
                        {song.genre && <span>• {song.genre}</span>}
                        {song.has_video && (
                          <span className="flex items-center space-x-1 text-aura-accentCyan">
                            <Video className="w-3 h-3" />
                            <span>Video</span>
                          </span>
                        )}
                      </div>
                    </div>
                  </div>

                  <button
                    onClick={() => handleDownload(song)}
                    disabled={downloadingId === song.id}
                    className="px-4 py-2 rounded-xl bg-white/10 hover:bg-aura-accent text-white font-bold text-xs transition-all flex items-center space-x-2 disabled:opacity-50"
                  >
                    {downloadingId === song.id ? (
                      <>
                        <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        <span>Downloading...</span>
                      </>
                    ) : (
                      <>
                        <Download className="w-3.5 h-3.5" />
                        <span>Download</span>
                      </>
                    )}
                  </button>
                </div>
              ))}
            </div>
          ) : (
            <div className="h-44 flex flex-col items-center justify-center text-center text-slate-500 text-sm">
              Enter a search query above to browse thousands of songs from the community database.
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
