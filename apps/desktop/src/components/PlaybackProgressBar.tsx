import React, { useState, useRef, useMemo, useCallback } from 'react';
import { Play, Pause, SkipBack, SkipForward, FastForward, Mic, Music } from 'lucide-react';
import { Song, Line } from '../types';

interface PlaybackProgressBarProps {
  currentMs: number;
  totalDurationMs: number;
  song: Song;
  isPlaying: boolean;
  onSeek: (targetMs: number) => void;
  onTogglePlay?: () => void;
  className?: string;
}

interface SingingSegment {
  startMs: number;
  endMs: number;
  player: number;
  hasGolden: boolean;
  preview: string;
}

interface InstrumentalBreak {
  startMs: number;
  endMs: number;
  durationSec: number;
}

function formatTime(ms: number): string {
  const totalSecs = Math.max(0, Math.floor(ms / 1000));
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  return `${mins.toString().padStart(2, '0')}:${secs.toString().padStart(2, '0')}`;
}

export const PlaybackProgressBar: React.FC<PlaybackProgressBarProps> = ({
  currentMs,
  totalDurationMs,
  song,
  isPlaying,
  onSeek,
  onTogglePlay,
  className = '',
}) => {
  const barRef = useRef<HTMLDivElement | null>(null);
  const [isHovered, setIsHovered] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const [hoverPosition, setHoverPosition] = useState<{ x: number; ms: number } | null>(null);

  const duration = Math.max(totalDurationMs, 1000);
  const progressRatio = Math.min(1, Math.max(0, currentMs / duration));
  const progressPercent = progressRatio * 100;

  // Extract singing segments from song lines
  const singingSegments = useMemo<SingingSegment[]>(() => {
    if (!song.lines || song.lines.length === 0) return [];
    return song.lines.map((line) => {
      const preview = line.notes.map((n) => n.lyric).join('').trim();
      const hasGolden = line.notes.some((n) => n.note_type === 'Golden');
      return {
        startMs: line.start_ms,
        endMs: line.end_ms,
        player: line.player || 1,
        hasGolden,
        preview,
      };
    });
  }, [song]);

  // Identify major instrumental breaks (> 5.0 seconds of no singing)
  const instrumentalBreaks = useMemo<InstrumentalBreak[]>(() => {
    if (singingSegments.length === 0) {
      return [{ startMs: 0, endMs: duration, durationSec: Math.round(duration / 1000) }];
    }

    const breaks: InstrumentalBreak[] = [];
    // Intro break
    if (singingSegments[0].startMs > 5000) {
      breaks.push({
        startMs: 0,
        endMs: singingSegments[0].startMs,
        durationSec: Math.round(singingSegments[0].startMs / 1000),
      });
    }

    // Interludes
    for (let i = 0; i < singingSegments.length - 1; i++) {
      const gap = singingSegments[i + 1].startMs - singingSegments[i].endMs;
      if (gap >= 5000) {
        breaks.push({
          startMs: singingSegments[i].endMs,
          endMs: singingSegments[i + 1].startMs,
          durationSec: Math.round(gap / 1000),
        });
      }
    }

    // Outro break
    const last = singingSegments[singingSegments.length - 1];
    if (duration - last.endMs >= 5000) {
      breaks.push({
        startMs: last.endMs,
        endMs: duration,
        durationSec: Math.round((duration - last.endMs) / 1000),
      });
    }

    return breaks;
  }, [singingSegments, duration]);

  // Check if currently inside an instrumental break or active singing
  const currentStatus = useMemo(() => {
    const activeSeg = singingSegments.find(
      (s) => currentMs >= s.startMs && currentMs <= s.endMs
    );
    if (activeSeg) {
      return {
        type: 'singing' as const,
        preview: activeSeg.preview,
        player: activeSeg.player,
      };
    }
    const currentBreak = instrumentalBreaks.find(
      (b) => currentMs >= b.startMs && currentMs <= b.endMs
    );
    if (currentBreak) {
      const secLeft = Math.max(0, Math.ceil((currentBreak.endMs - currentMs) / 1000));
      return {
        type: 'instrumental' as const,
        secondsLeft: secLeft,
      };
    }
    return { type: 'idle' as const };
  }, [singingSegments, instrumentalBreaks, currentMs]);

  // Compute seek target from mouse event
  const getMsFromEvent = useCallback(
    (e: React.MouseEvent | MouseEvent) => {
      const bar = barRef.current;
      if (!bar) return 0;
      const rect = bar.getBoundingClientRect();
      const fraction = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      return Math.round(fraction * duration);
    },
    [duration]
  );

  const handleMouseDown = (e: React.MouseEvent) => {
    setIsDragging(true);
    const targetMs = getMsFromEvent(e);
    onSeek(targetMs);

    const onMouseMove = (moveEvent: MouseEvent) => {
      const nextMs = getMsFromEvent(moveEvent);
      onSeek(nextMs);
    };

    const onMouseUp = () => {
      setIsDragging(false);
      window.removeEventListener('mousemove', onMouseMove);
      window.removeEventListener('mouseup', onMouseUp);
    };

    window.addEventListener('mousemove', onMouseMove);
    window.addEventListener('mouseup', onMouseUp);
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    const bar = barRef.current;
    if (!bar) return;
    const rect = bar.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const ms = getMsFromEvent(e);
    setHoverPosition({ x, ms });
  };

  const handleMouseLeave = () => {
    setIsHovered(false);
    setHoverPosition(null);
  };

  // Skip buttons
  const handleSkipRelative = (deltaMs: number) => {
    const nextMs = Math.max(0, Math.min(duration, currentMs + deltaMs));
    onSeek(nextMs);
  };

  // Jump to the next singing line
  const handleJumpToNextVocals = () => {
    const nextLine = singingSegments.find((s) => s.startMs > currentMs + 1000);
    if (nextLine) {
      // Seek 1.2s before the singing starts so player can prepare
      const target = Math.max(0, nextLine.startMs - 1200);
      onSeek(target);
    }
  };

  // Hover tooltip details
  const hoverTooltip = useMemo(() => {
    if (!hoverPosition) return null;
    const { ms } = hoverPosition;
    const seg = singingSegments.find((s) => ms >= s.startMs && ms <= s.endMs);
    if (seg) {
      return {
        time: formatTime(ms),
        label: seg.preview ? `"${seg.preview}"` : 'Singing Section',
        isSinging: true,
        player: seg.player,
      };
    }
    const ibreak = instrumentalBreaks.find((b) => ms >= b.startMs && ms <= b.endMs);
    if (ibreak) {
      return {
        time: formatTime(ms),
        label: `Instrumental Break (${ibreak.durationSec}s)`,
        isSinging: false,
      };
    }
    return {
      time: formatTime(ms),
      label: 'Instrumental',
      isSinging: false,
    };
  }, [hoverPosition, singingSegments, instrumentalBreaks]);

  return (
    <div
      className={`w-full max-w-6xl mx-auto px-6 py-2 select-none relative z-30 flex flex-col space-y-1.5 ${className}`}
    >
      {/* Top Row: Current Time, Interactive Timeline Bar, Total Time, and Action Controls */}
      <div className="flex items-center space-x-3 w-full">
        {/* Play/Pause Button */}
        {onTogglePlay && (
          <button
            type="button"
            onClick={onTogglePlay}
            className="w-8 h-8 rounded-full bg-white/10 hover:bg-white/20 active:scale-95 border border-white/15 flex items-center justify-center text-white transition-all shadow-sm flex-shrink-0"
            title={isPlaying ? 'Pause (Space)' : 'Play (Space)'}
          >
            {isPlaying ? (
              <Pause className="w-3.5 h-3.5 fill-current" />
            ) : (
              <Play className="w-3.5 h-3.5 fill-current ml-0.5 text-cyan-300" />
            )}
          </button>
        )}

        {/* Current Time Display */}
        <span className="text-xs font-mono font-bold text-white/90 min-w-[42px] text-right flex-shrink-0">
          {formatTime(currentMs)}
        </span>

        {/* Interactive Scrubbing Bar Container */}
        <div
          ref={barRef}
          onMouseEnter={() => setIsHovered(true)}
          onMouseMove={handleMouseMove}
          onMouseLeave={handleMouseLeave}
          onMouseDown={handleMouseDown}
          className="relative flex-1 h-6 flex items-center cursor-pointer group"
        >
          {/* Base Background Track (Represents entire song & instrumental areas) */}
          <div className="relative w-full h-3 rounded-full bg-slate-900/80 backdrop-blur-md border border-white/15 overflow-hidden transition-all duration-150 group-hover:h-4 group-hover:border-cyan-400/40 shadow-inner">
            {/* Instrumental Texture Indicator */}
            <div
              className="absolute inset-0 opacity-20 bg-[repeating-linear-gradient(45deg,transparent,transparent_4px,rgba(255,255,255,0.08)_4px,rgba(255,255,255,0.08)_8px)]"
              title="Instrumental sections"
            />

            {/* Singing Segments (Highlighted Blocks where vocals occur) */}
            {singingSegments.map((seg, idx) => {
              const left = (seg.startMs / duration) * 100;
              const width = Math.max(0.4, ((seg.endMs - seg.startMs) / duration) * 100);
              const isPast = seg.endMs <= currentMs;
              const isCurrent = currentMs >= seg.startMs && currentMs < seg.endMs;

              let colorClass = 'bg-cyan-500/70 border-cyan-400/60';
              if (seg.hasGolden) {
                colorClass = 'bg-amber-400/80 border-amber-300/80 shadow-[0_0_8px_rgba(251,191,36,0.5)]';
              } else if (song.is_duet && seg.player === 2) {
                colorClass = 'bg-pink-500/70 border-pink-400/60';
              }

              return (
                <div
                  key={`seg-${idx}`}
                  style={{ left: `${left}%`, width: `${width}%` }}
                  className={`absolute top-0 bottom-0 rounded-sm border-x transition-opacity duration-150 ${colorClass} ${
                    isCurrent
                      ? 'opacity-100 brightness-125 ring-1 ring-white/50'
                      : isPast
                      ? 'opacity-50'
                      : 'opacity-85'
                  }`}
                />
              );
            })}

            {/* Elapsed Playback Progress Fill */}
            <div
              style={{ width: `${progressPercent}%` }}
              className="absolute top-0 bottom-0 left-0 bg-gradient-to-r from-cyan-400/40 via-cyan-400/60 to-cyan-300/80 pointer-events-none transition-[width] duration-75"
            />

            {/* Hover ghost scrubber bar */}
            {hoverPosition && (
              <div
                style={{
                  left: `${(hoverPosition.ms / duration) * 100}%`,
                }}
                className="absolute top-0 bottom-0 w-0.5 bg-white/70 pointer-events-none"
              />
            )}
          </div>

          {/* Draggable Playhead Scrubber Thumb */}
          <div
            style={{ left: `${progressPercent}%` }}
            className={`absolute top-1/2 -translate-y-1/2 -translate-x-1/2 w-4 h-4 rounded-full bg-white border-2 border-cyan-400 shadow-[0_0_12px_rgba(6,182,212,0.8)] pointer-events-none transition-transform duration-100 ${
              isHovered || isDragging ? 'scale-125' : 'scale-100'
            }`}
          />

          {/* Floating Hover Tooltip */}
          {isHovered && hoverTooltip && hoverPosition && (
            <div
              style={{
                left: `${Math.max(10, Math.min(hoverPosition.x, (barRef.current?.clientWidth || 300) - 10))}%`,
              }}
              className="absolute bottom-7 -translate-x-1/2 px-2.5 py-1 rounded-lg bg-black/90 border border-white/20 backdrop-blur-md shadow-2xl pointer-events-none whitespace-nowrap z-50 flex flex-col items-center animate-in fade-in zoom-in-95 duration-100"
            >
              <div className="flex items-center space-x-1.5 text-[11px] font-bold text-white">
                <span className="font-mono text-cyan-300">{hoverTooltip.time}</span>
                <span className="text-white/40">•</span>
                {hoverTooltip.isSinging ? (
                  <span className="flex items-center text-cyan-200">
                    <Mic className="w-3 h-3 mr-1 text-cyan-400" />
                    <span className="truncate max-w-[180px]">{hoverTooltip.label}</span>
                  </span>
                ) : (
                  <span className="flex items-center text-slate-300">
                    <Music className="w-3 h-3 mr-1 text-slate-400" />
                    <span>{hoverTooltip.label}</span>
                  </span>
                )}
              </div>
              {/* Arrow */}
              <div className="w-2 h-2 bg-black/90 border-r border-b border-white/20 transform rotate-45 -mb-1 mt-0.5" />
            </div>
          )}
        </div>

        {/* Total Time Display */}
        <span className="text-xs font-mono font-bold text-white/60 min-w-[42px] flex-shrink-0">
          {formatTime(duration)}
        </span>

        {/* Quick Skip Buttons */}
        <div className="flex items-center space-x-1 flex-shrink-0">
          <button
            type="button"
            onClick={() => handleSkipRelative(-5000)}
            className="px-2 py-1 rounded-lg bg-white/5 hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-[11px] font-mono font-semibold flex items-center transition-colors border border-white/10"
            title="Skip back 5 seconds (Arrow Left)"
          >
            <SkipBack className="w-3 h-3 mr-1" />
            -5s
          </button>
          <button
            type="button"
            onClick={() => handleSkipRelative(5000)}
            className="px-2 py-1 rounded-lg bg-white/5 hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-[11px] font-mono font-semibold flex items-center transition-colors border border-white/10"
            title="Skip forward 5 seconds (Arrow Right)"
          >
            +5s
            <SkipForward className="w-3 h-3 ml-1" />
          </button>

          {/* Jump to Next Singing Line button (Handy during long instrumental solos) */}
          <button
            type="button"
            onClick={handleJumpToNextVocals}
            className="px-2 py-1 rounded-lg bg-cyan-500/20 hover:bg-cyan-500/30 active:scale-95 text-cyan-300 hover:text-cyan-100 text-[11px] font-semibold flex items-center transition-colors border border-cyan-500/30 shadow-sm"
            title="Skip instrumental break to next vocals"
          >
            <FastForward className="w-3 h-3 mr-1" />
            Next Vocals
          </button>
        </div>
      </div>

      {/* Bottom Sub-Bar: Legend & Active Status Badge */}
      <div className="flex items-center justify-between text-[10px] text-white/50 px-1 font-medium">
        {/* Left: Active section indicator */}
        <div className="flex items-center space-x-2">
          {currentStatus.type === 'singing' ? (
            <span className="flex items-center text-cyan-300 font-semibold bg-cyan-500/10 border border-cyan-500/20 px-2 py-0.5 rounded-full">
              <span className="w-1.5 h-1.5 rounded-full bg-cyan-400 animate-ping mr-1.5" />
              Singing Active
            </span>
          ) : currentStatus.type === 'instrumental' ? (
            <span className="flex items-center text-slate-300 font-semibold bg-white/5 border border-white/10 px-2 py-0.5 rounded-full">
              <Music className="w-3 h-3 mr-1 text-slate-400" />
              Instrumental ({currentStatus.secondsLeft}s left)
            </span>
          ) : (
            <span>Ready</span>
          )}
        </div>

        {/* Right: Legend */}
        <div className="flex items-center space-x-3">
          <span className="flex items-center">
            <span className="w-2.5 h-2 rounded-sm bg-cyan-500 mr-1 border border-cyan-400/50" />
            Vocals
          </span>
          {song.lines.some((l) => l.notes.some((n) => n.note_type === 'Golden')) && (
            <span className="flex items-center">
              <span className="w-2.5 h-2 rounded-sm bg-amber-400 mr-1 border border-amber-300/50" />
              Golden Notes
            </span>
          )}
          <span className="flex items-center">
            <span className="w-2.5 h-2 rounded-sm bg-slate-800 mr-1 border border-white/20" />
            Instrumental
          </span>
        </div>
      </div>
    </div>
  );
};
