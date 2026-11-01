import React, { useState, useEffect } from 'react';
import { Sparkles, Wand2, Music, CheckCircle2, AlertCircle, Loader2, X, Play, RefreshCw, FileText, Info } from 'lucide-react';
import { SongSummary, AutoSyncProgress, AutoSyncResult } from '../types';
import { fetchLrcLibLyrics, startAutoSync } from '../services/api';

interface AiSyncModalProps {
  song: SongSummary;
  onClose: () => void;
  onSyncComplete: () => void;
  onPlaySong?: (song: SongSummary) => void;
}

export const AiSyncModal: React.FC<AiSyncModalProps> = ({
  song,
  onClose,
  onSyncComplete,
  onPlaySong,
}) => {
  const [title, setTitle] = useState(song.title);
  const [artist, setArtist] = useState(song.artist);
  const [lyrics, setLyrics] = useState('');
  const [manualOffset, setManualOffset] = useState<number>(0);
  const [isFetchingLyrics, setIsFetchingLyrics] = useState(false);
  const [lyricsStatus, setLyricsStatus] = useState<string | null>(null);

  const [isSyncing, setIsSyncing] = useState(false);
  const [progress, setProgress] = useState<AutoSyncProgress | null>(null);
  const [syncResult, setSyncResult] = useState<AutoSyncResult | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Auto-fetch reference lyrics when modal opens
  useEffect(() => {
    loadLyrics();
  }, [song]);

  const loadLyrics = async () => {
    setIsFetchingLyrics(true);
    setLyricsStatus('Fetching reference lyrics from LRCLIB...');
    try {
      const durSecs = song.duration_ms ? Math.round(song.duration_ms / 1000) : undefined;
      const res = await fetchLrcLibLyrics(title, artist, durSecs);
      if (res) {
        if (res.syncedLyrics) {
          setLyrics(res.syncedLyrics);
          setLyricsStatus('Timed lyrics found on LRCLIB (99%+ accuracy)');
        } else if (res.plainLyrics) {
          setLyrics(res.plainLyrics);
          setLyricsStatus('Plain lyrics found on LRCLIB');
        } else {
          setLyricsStatus('No lyrics found on LRCLIB. You can paste custom lyrics below.');
        }
      } else {
        setLyricsStatus('No online match found. You can paste lyrics below or proceed with default alignment.');
      }
    } catch (e: any) {
      setLyricsStatus('Could not reach lyrics service. You can paste custom lyrics below.');
    } finally {
      setIsFetchingLyrics(false);
    }
  };

  const handleStartSync = async () => {
    setIsSyncing(true);
    setErrorMessage(null);
    setProgress({ progress: 0.05, message: 'Starting pure Rust AI sync engine...' });

    try {
      const result = await startAutoSync(
        song.path,
        title,
        artist,
        lyrics.trim() ? lyrics : undefined,
        manualOffset !== 0 ? manualOffset : undefined,
        (p) => setProgress(p)
      );

      if (result.success) {
        setSyncResult(result);
        onSyncComplete();
      } else {
        setErrorMessage(result.message || 'Auto-sync failed');
      }
    } catch (e: any) {
      setErrorMessage(e.message || String(e));
    } finally {
      setIsSyncing(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-black/80 backdrop-blur-md flex items-center justify-center p-4">
      <div className="bg-aura-card border border-white/10 rounded-2xl max-w-2xl w-full p-6 shadow-2xl relative flex flex-col max-h-[90vh]">
        {/* Close Button */}
        <button
          onClick={onClose}
          disabled={isSyncing}
          className="absolute top-4 right-4 p-2 text-aura-muted hover:text-white rounded-lg hover:bg-white/10 transition-colors disabled:opacity-50"
        >
          <X className="w-5 h-5" />
        </button>

        {/* Modal Header */}
        <div className="flex items-center space-x-3 mb-6">
          <div className="w-12 h-12 rounded-xl bg-gradient-to-br from-aura-accent to-purple-600 flex items-center justify-center shadow-lg shadow-aura-accent/20">
            <Wand2 className="w-6 h-6 text-black" />
          </div>
          <div>
            <h2 className="text-xl font-bold text-white flex items-center gap-2">
              <span>AI Auto-Sync & Note Highway</span>
              <span className="text-xs bg-aura-accent/20 text-aura-accent px-2 py-0.5 rounded-full border border-aura-accent/30 font-semibold">
                Pure Rust Engine
              </span>
            </h2>
            <p className="text-sm text-aura-muted">
              Auto-generate pitch-matched note bubbles, synced lyrics, and isolated vocal stems
            </p>
          </div>
        </div>

        {/* Content Body */}
        <div className="flex-1 overflow-y-auto space-y-4 pr-1">
          {/* Metadata Inputs */}
          <div className="grid grid-cols-2 gap-4">
            <div>
              <label className="block text-xs font-semibold text-aura-muted uppercase tracking-wider mb-1">
                Artist Name
              </label>
              <input
                type="text"
                value={artist}
                onChange={(e) => setArtist(e.target.value)}
                disabled={isSyncing}
                className="w-full bg-aura-surface border border-white/10 rounded-lg px-3 py-2 text-white text-sm focus:outline-none focus:border-aura-accent"
              />
            </div>
            <div>
              <label className="block text-xs font-semibold text-aura-muted uppercase tracking-wider mb-1">
                Song Title
              </label>
              <input
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                disabled={isSyncing}
                className="w-full bg-aura-surface border border-white/10 rounded-lg px-3 py-2 text-white text-sm focus:outline-none focus:border-aura-accent"
              />
            </div>
          </div>

          {/* Reference Lyrics Section */}
          <div className="bg-aura-surface/60 border border-white/10 rounded-xl p-4 space-y-2">
            <div className="flex items-center justify-between">
              <div className="flex items-center space-x-2">
                <FileText className="w-4 h-4 text-aura-accent" />
                <span className="text-sm font-semibold text-white">Reference Lyrics (LRCLIB Mode)</span>
              </div>
              <button
                type="button"
                onClick={loadLyrics}
                disabled={isFetchingLyrics || isSyncing}
                className="flex items-center space-x-1 text-xs text-aura-accent hover:underline disabled:opacity-50"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${isFetchingLyrics ? 'animate-spin' : ''}`} />
                <span>Re-fetch LRCLIB</span>
              </button>
            </div>

            {lyricsStatus && (
              <p className="text-xs text-aura-muted flex items-center gap-1">
                {isFetchingLyrics && <Loader2 className="w-3 h-3 animate-spin text-aura-accent" />}
                <span>{lyricsStatus}</span>
              </p>
            )}

            <textarea
              value={lyrics}
              onChange={(e) => setLyrics(e.target.value)}
              disabled={isSyncing}
              placeholder="Paste custom lyrics or let LRCLIB auto-fetch timestamps..."
              rows={6}
              className="w-full bg-black/40 border border-white/10 rounded-lg p-2.5 text-xs text-white/90 font-mono focus:outline-none focus:border-aura-accent resize-none"
            />
            <p className="text-[11px] text-white/50 flex items-center">
              <Info className="w-3.5 h-3.5 mr-1 text-cyan-400 flex-shrink-0" />
              <span>Reference lyrics mode performs phoneme alignment and pitch tracking to ensure 99%+ lyric wording and timing accuracy.</span>
            </p>
          </div>

          {/* Sync Calibration Controls */}
          <div className="bg-aura-surface/40 border border-white/10 rounded-xl p-3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
            <div>
              <span className="text-xs font-bold text-white block">Audio Timing Calibration</span>
              <span className="text-[11px] text-aura-muted">
                Nudge if video intro differs from album timing
              </span>
            </div>
            <div className="flex items-center space-x-2">
              <button
                type="button"
                onClick={() => setManualOffset((prev) => prev - 500)}
                disabled={isSyncing}
                className="px-2.5 py-1 text-xs rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-white font-mono disabled:opacity-50"
              >
                -0.5s
              </button>
              <button
                type="button"
                onClick={() => setManualOffset((prev) => prev - 100)}
                disabled={isSyncing}
                className="px-2 py-1 text-xs rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-white font-mono disabled:opacity-50"
              >
                -0.1s
              </button>
              <span className="text-xs font-mono font-bold text-aura-accent px-2">
                {manualOffset >= 0 ? `+${manualOffset}ms` : `${manualOffset}ms`}
              </span>
              <button
                type="button"
                onClick={() => setManualOffset((prev) => prev + 100)}
                disabled={isSyncing}
                className="px-2 py-1 text-xs rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-white font-mono disabled:opacity-50"
              >
                +0.1s
              </button>
              <button
                type="button"
                onClick={() => setManualOffset((prev) => prev + 500)}
                disabled={isSyncing}
                className="px-2.5 py-1 text-xs rounded-lg bg-white/5 hover:bg-white/10 border border-white/10 text-white font-mono disabled:opacity-50"
              >
                +0.5s
              </button>
              {manualOffset !== 0 && (
                <button
                  type="button"
                  onClick={() => setManualOffset(0)}
                  disabled={isSyncing}
                  className="text-[10px] text-white/50 hover:text-white underline pl-1 disabled:opacity-50"
                >
                  Reset
                </button>
              )}
            </div>
          </div>

          {/* Progress / Success / Error Card */}
          {isSyncing && progress && (
            <div className="bg-black/60 border border-aura-accent/30 rounded-xl p-4 space-y-3">
              <div className="flex items-center justify-between text-xs">
                <span className="text-white font-medium flex items-center gap-2">
                  <Loader2 className="w-4 h-4 text-aura-accent animate-spin" />
                  <span>{progress.message}</span>
                </span>
                <span className="text-aura-accent font-bold">{Math.round(progress.progress * 100)}%</span>
              </div>
              <div className="w-full bg-white/10 rounded-full h-2 overflow-hidden">
                <div
                  className="bg-gradient-to-r from-aura-accent to-purple-500 h-full transition-all duration-300 rounded-full"
                  style={{ width: `${Math.round(progress.progress * 100)}%` }}
                />
              </div>
            </div>
          )}

          {syncResult && (
            <div className="bg-emerald-950/40 border border-emerald-500/30 rounded-xl p-4 space-y-3">
              <div className="flex items-center space-x-3 text-emerald-400">
                <CheckCircle2 className="w-6 h-6 flex-shrink-0" />
                <div>
                  <h4 className="font-bold text-sm text-white">Note Highway Ready!</h4>
                  <p className="text-xs text-emerald-300">
                    Generated {syncResult.note_count} note bubbles across {syncResult.line_count} lyric lines.
                    Vocal and instrumental tracks isolated for dual-track playback.
                  </p>
                </div>
              </div>
            </div>
          )}

          {errorMessage && (
            <div className="bg-rose-950/40 border border-rose-500/30 rounded-xl p-4 flex items-center space-x-3 text-rose-400">
              <AlertCircle className="w-5 h-5 flex-shrink-0" />
              <p className="text-xs">{errorMessage}</p>
            </div>
          )}
        </div>

        {/* Modal Footer */}
        <div className="pt-4 mt-4 border-t border-white/10 flex items-center justify-end space-x-3">
          <button
            onClick={onClose}
            disabled={isSyncing}
            className="px-4 py-2 rounded-xl text-sm font-semibold text-aura-muted hover:text-white hover:bg-white/5 transition-colors disabled:opacity-50"
          >
            {syncResult ? 'Close' : 'Cancel'}
          </button>

          {syncResult ? (
            <button
              onClick={() => {
                onClose();
                if (onPlaySong) {
                  onPlaySong({
                    ...song,
                    title: syncResult.title,
                    artist: syncResult.artist,
                    path: syncResult.txt_file,
                    note_count: syncResult.note_count,
                    needs_sync: false,
                  });
                }
              }}
              className="flex items-center space-x-2 px-5 py-2.5 rounded-xl text-sm font-bold bg-aura-accent text-black hover:bg-aura-accent/90 transition-transform active:scale-95 shadow-lg shadow-aura-accent/20"
            >
              <Play className="w-4 h-4 fill-current" />
              <span>Sing Now</span>
            </button>
          ) : (
            <button
              onClick={handleStartSync}
              disabled={isSyncing}
              className="flex items-center space-x-2 px-5 py-2.5 rounded-xl text-sm font-bold bg-gradient-to-r from-aura-accent to-purple-500 text-black hover:opacity-95 transition-transform active:scale-95 shadow-lg shadow-aura-accent/20 disabled:opacity-50"
            >
              {isSyncing ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin text-black" />
                  <span>Processing Audio...</span>
                </>
              ) : (
                <>
                  <Sparkles className="w-4 h-4" />
                  <span>Generate Notes (AI Sync)</span>
                </>
              )}
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
