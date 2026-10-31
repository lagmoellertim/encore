import React, { useState, useRef, useMemo, useCallback, useEffect } from 'react';
import { Play, Pause, SkipBack, SkipForward, FastForward, Mic, Music } from 'lucide-react';
import { Song } from '../types';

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
  const leaveTimerRef = useRef<number | null>(null);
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

  // Major instrumental breaks (> 5.0s of no singing)
  const instrumentalBreaks = useMemo<InstrumentalBreak[]>(() => {
    if (singingSegments.length === 0) {
      return [{ startMs: 0, endMs: duration, durationSec: Math.round(duration / 1000) }];
    }

    const breaks: InstrumentalBreak[] = [];
    if (singingSegments[0].startMs > 5000) {
      breaks.push({
        startMs: 0,
        endMs: singingSegments[0].startMs,
        durationSec: Math.round(singingSegments[0].startMs / 1000),
      });
    }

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

  // Seamless hover entry and exit with debounce
  const handleMouseEnter = () => {
    if (leaveTimerRef.current) {
      clearTimeout(leaveTimerRef.current);
      leaveTimerRef.current = null;
    }
    setIsHovered(true);
  };

  const handleMouseLeave = () => {
    if (leaveTimerRef.current) {
      clearTimeout(leaveTimerRef.current);
    }
    // 350ms grace period so moving mouse to floating toolbar never abruptly closes it
    leaveTimerRef.current = window.setTimeout(() => {
      setIsHovered(false);
      setHoverPosition(null);
    }, 350);
  };

  useEffect(() => {
    return () => {
      if (leaveTimerRef.current) {
        clearTimeout(leaveTimerRef.current);
      }
    };
  }, []);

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
    const x = Math.max(0, Math.min(rect.width, e.clientX - rect.left));
    const ms = getMsFromEvent(e);
    setHoverPosition({ x, ms });
  };

  const handleSkipRelative = (deltaMs: number) => {
    const nextMs = Math.max(0, Math.min(duration, currentMs + deltaMs));
    onSeek(nextMs);
  };

  const handleJumpToNextVocals = () => {
    const nextLine = singingSegments.find((s) => s.startMs > currentMs + 1000);
    if (nextLine) {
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

  const showControls = isHovered || isDragging;

  return (
    <div
      onMouseEnter={handleMouseEnter}
      onMouseLeave={handleMouseLeave}
      className={`w-full max-w-6xl mx-auto px-6 select-none relative z-30 group pt-10 pb-1 ${className}`}
    >
      {/* Floating Control Toolbar (Inside continuous hover area, smooth fade in) */}
      <div
        className={`absolute top-0 left-6 right-6 flex items-center justify-between transition-all duration-200 ${
          showControls
            ? 'opacity-100 translate-y-0 pointer-events-auto'
            : 'opacity-0 translate-y-2 pointer-events-none'
        }`}
      >
        {/* Left: Play/Pause & Timestamps */}
        <div className="flex items-center space-x-2.5 bg-black/85 backdrop-blur-md px-3.5 py-1.5 rounded-full border border-white/15 shadow-xl">
          {onTogglePlay && (
            <button
              type="button"
              onClick={onTogglePlay}
              className="text-white/80 hover:text-white transition-colors active:scale-95"
              title={isPlaying ? 'Pause (Space)' : 'Play (Space)'}
            >
              {isPlaying ? (
                <Pause className="w-3.5 h-3.5 fill-current" />
              ) : (
                <Play className="w-3.5 h-3.5 fill-current text-cyan-400 ml-0.5" />
              )}
            </button>
          )}
          <span className="text-xs font-mono font-bold text-white tracking-wide">
            {formatTime(currentMs)}
          </span>
          <span className="text-xs text-white/30">/</span>
          <span className="text-xs font-mono font-medium text-white/50">
            {formatTime(duration)}
          </span>
        </div>

        {/* Right: Quick Skip Buttons */}
        <div className="flex items-center space-x-1.5 bg-black/85 backdrop-blur-md px-3 py-1.5 rounded-full border border-white/15 shadow-xl">
          <button
            type="button"
            onClick={() => handleSkipRelative(-5000)}
            className="px-2.5 py-0.5 rounded-md hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-xs font-mono font-semibold flex items-center transition-all"
            title="Skip back 5s (Arrow Left)"
          >
            <SkipBack className="w-3 h-3 mr-1" />
            -5s
          </button>
          <button
            type="button"
            onClick={() => handleSkipRelative(5000)}
            className="px-2.5 py-0.5 rounded-md hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-xs font-mono font-semibold flex items-center transition-all"
            title="Skip forward 5s (Arrow Right)"
          >
            +5s
            <SkipForward className="w-3 h-3 ml-1" />
          </button>
          <button
            type="button"
            onClick={handleJumpToNextVocals}
            className="px-2.5 py-0.5 rounded-md bg-cyan-500/25 hover:bg-cyan-500/40 active:scale-95 text-cyan-300 hover:text-white text-xs font-semibold flex items-center transition-all border border-cyan-500/40 shadow-sm"
            title="Skip to next vocals"
          >
            <FastForward className="w-3.5 h-3.5 mr-1" />
            Next Vocals
          </button>
        </div>
      </div>

      {/* Interactive Scrubbing Bar (Hairline 3px at rest, expands to 6px on hover) */}
      <div
        ref={barRef}
        onMouseMove={handleMouseMove}
        onMouseDown={handleMouseDown}
        className="relative w-full h-5 flex items-center cursor-pointer"
      >
        {/* Track Line */}
        <div
          className={`relative w-full rounded-full bg-slate-900/90 border border-white/10 overflow-hidden transition-all duration-200 ${
            showControls ? 'h-2 border-white/25 shadow-inner' : 'h-[3px]'
          }`}
        >
          {/* Luminous Elapsed Progress Bar (Clean cyan gradient, NO muddy grey) */}
          <div
            style={{ width: `${progressPercent}%` }}
            className="absolute top-0 bottom-0 left-0 bg-gradient-to-r from-cyan-600/70 via-cyan-500 to-cyan-300 pointer-events-none transition-[width] duration-75 shadow-[0_0_8px_rgba(34,211,238,0.5)]"
          />

          {/* Singing Segments Heatmap */}
          {singingSegments.map((seg, idx) => {
            const left = (seg.startMs / duration) * 100;
            const width = Math.max(0.4, ((seg.endMs - seg.startMs) / duration) * 100);

            // Three clear visual states:
            // 1. Past (already sung): dimmed to 35% opacity
            // 2. Active (currently singing): bright glowing with ring
            // 3. Upcoming (future notes): full vibrant saturated color
            const isPast = seg.endMs <= currentMs;
            const isCurrent = currentMs >= seg.startMs && currentMs < seg.endMs;

            let baseColor = 'bg-cyan-400';
            if (seg.hasGolden) {
              baseColor = 'bg-amber-400';
            } else if (song.is_duet && seg.player === 2) {
              baseColor = 'bg-pink-400';
            }

            return (
              <div
                key={`seg-${idx}`}
                style={{ left: `${left}%`, width: `${width}%` }}
                className={`absolute top-0 bottom-0 rounded-full transition-all duration-150 ${baseColor} ${
                  isCurrent
                    ? 'opacity-100 brightness-150 ring-1 ring-white shadow-[0_0_8px_rgba(255,255,255,0.8)] z-10'
                    : isPast
                    ? 'opacity-30'
                    : 'opacity-90 shadow-sm'
                }`}
              />
            );
          })}

          {/* Hover Ghost Needle (Only shown while hovering) */}
          {hoverPosition && (
            <div
              style={{ left: `${(hoverPosition.ms / duration) * 100}%` }}
              className="absolute top-0 bottom-0 w-0.5 bg-white pointer-events-none shadow-[0_0_4px_white]"
            />
          )}
        </div>

        {/* Playhead Scrubber Thumb (Luminous glowing indicator) */}
        <div
          style={{ left: `${progressPercent}%` }}
          className={`absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rounded-full bg-white border-2 border-cyan-400 shadow-[0_0_12px_rgba(34,211,238,0.9)] pointer-events-none transition-all duration-150 z-20 ${
            showControls ? 'w-4 h-4 scale-100 opacity-100' : 'w-2 h-2 scale-90 opacity-90'
          }`}
        />

        {/* Floating Tooltip Directly Above Mouse Cursor */}
        {showControls && hoverTooltip && hoverPosition && (
          <div
            style={{
              left: `${hoverPosition.x}px`,
            }}
            className="absolute bottom-6 -translate-x-1/2 px-3 py-1.5 rounded-xl bg-black/95 border border-white/20 backdrop-blur-md shadow-2xl pointer-events-none whitespace-nowrap z-50 flex flex-col items-center animate-in fade-in zoom-in-95 duration-100"
          >
            <div className="flex items-center space-x-2 text-xs font-bold text-white">
              <span className="font-mono text-cyan-300">{hoverTooltip.time}</span>
              <span className="text-white/30">•</span>
              {hoverTooltip.isSinging ? (
                <span className="flex items-center text-cyan-200">
                  <Mic className="w-3.5 h-3.5 mr-1 text-cyan-400" />
                  <span className="truncate max-w-[220px]">{hoverTooltip.label}</span>
                </span>
              ) : (
                <span className="flex items-center text-slate-300">
                  <Music className="w-3.5 h-3.5 mr-1 text-slate-400" />
                  <span>{hoverTooltip.label}</span>
                </span>
              )}
            </div>
            {/* Downward triangle arrow pointing to cursor */}
            <div className="w-2.5 h-2.5 bg-black/95 border-r border-b border-white/20 transform rotate-45 -mb-1.5 mt-0.5" />
          </div>
        )}
      </div>
    </div>
  );
};
