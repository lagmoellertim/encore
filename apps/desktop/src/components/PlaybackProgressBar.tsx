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
  getCurrentMs?: () => number;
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
  getCurrentMs,
}) => {
  const barRef = useRef<HTMLDivElement | null>(null);
  const needleRef = useRef<HTMLDivElement | null>(null);
  const blackoutRef = useRef<HTMLDivElement | null>(null);
  const timeTextRef = useRef<HTMLSpanElement | null>(null);
  const leaveTimerRef = useRef<number | null>(null);
  const [isHovered, setIsHovered] = useState(false);
  const [isDragging, setIsDragging] = useState(false);
  const isDraggingRef = useRef(false);
  isDraggingRef.current = isDragging;
  const [isHoveringControls, setIsHoveringControls] = useState(false);
  const [hoverPosition, setHoverPosition] = useState<{ x: number; ms: number } | null>(null);

  const duration = Math.max(totalDurationMs, 1000);
  const progressRatio = Math.min(1, Math.max(0, currentMs / duration));
  const progressPercent = progressRatio * 100;

  // Real-time animation frame loop to guarantee 60/120 FPS progress bar movement without React render starvation
  useEffect(() => {
    let animId: number;
    const updateTick = () => {
      if (!isDraggingRef.current) {
        const ms = getCurrentMs ? getCurrentMs() : currentMs;
        const dur = Math.max(totalDurationMs, 1000);
        const ratio = Math.min(1, Math.max(0, ms / dur));
        const pct = `${(ratio * 100).toFixed(3)}%`;

        if (needleRef.current) {
          needleRef.current.style.left = pct;
        }
        if (blackoutRef.current) {
          blackoutRef.current.style.width = pct;
        }
        if (timeTextRef.current) {
          timeTextRef.current.textContent = formatTime(ms);
        }
      }
      animId = requestAnimationFrame(updateTick);
    };

    animId = requestAnimationFrame(updateTick);
    return () => cancelAnimationFrame(animId);
  }, [getCurrentMs, currentMs, totalDurationMs]);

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
    leaveTimerRef.current = window.setTimeout(() => {
      setIsHovered(false);
      setIsHoveringControls(false);
      setHoverPosition(null);
    }, 300);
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

    const dur = Math.max(totalDurationMs, 1000);
    const ratio = Math.min(1, Math.max(0, targetMs / dur));
    const pct = `${(ratio * 100).toFixed(3)}%`;
    if (needleRef.current) needleRef.current.style.left = pct;
    if (blackoutRef.current) blackoutRef.current.style.width = pct;
    if (timeTextRef.current) timeTextRef.current.textContent = formatTime(targetMs);

    const onMouseMove = (moveEvent: MouseEvent) => {
      const nextMs = getMsFromEvent(moveEvent);
      onSeek(nextMs);
      const nextRatio = Math.min(1, Math.max(0, nextMs / dur));
      const nextPct = `${(nextRatio * 100).toFixed(3)}%`;
      if (needleRef.current) needleRef.current.style.left = nextPct;
      if (blackoutRef.current) blackoutRef.current.style.width = nextPct;
      if (timeTextRef.current) timeTextRef.current.textContent = formatTime(nextMs);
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
      className={`w-full max-w-6xl mx-auto select-none relative z-30 group ${className}`}
    >
      {/* Floating Control Toolbar (Fade in above bar on hover, high z-index so buttons are directly clickable) */}
      <div
        onMouseEnter={() => setIsHoveringControls(true)}
        onMouseLeave={() => setIsHoveringControls(false)}
        className={`absolute -top-11 left-0 right-0 flex items-center justify-between transition-all duration-200 z-40 ${
          showControls
            ? 'opacity-100 translate-y-0 pointer-events-auto'
            : 'opacity-0 translate-y-2 pointer-events-none'
        }`}
      >
        {/* Left: Play/Pause & Timestamps */}
        <div className="flex items-center space-x-2.5 bg-black/90 backdrop-blur-md px-3.5 py-1.5 rounded-full border border-white/20 shadow-2xl">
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
          <span ref={timeTextRef} className="text-xs font-mono font-bold text-white tracking-wide">
            {formatTime(currentMs)}
          </span>
          <span className="text-xs text-white/30">/</span>
          <span className="text-xs font-mono font-medium text-white/50">
            {formatTime(duration)}
          </span>
        </div>

        {/* Right: Quick Skip Buttons */}
        <div className="flex items-center space-x-1.5 bg-black/90 backdrop-blur-md px-3 py-1.5 rounded-full border border-white/20 shadow-2xl">
          <button
            type="button"
            onClick={() => handleSkipRelative(-5000)}
            className="px-2.5 py-0.5 rounded-md hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-xs font-mono font-semibold flex items-center transition-all cursor-pointer"
            title="Skip back 5s (Arrow Left)"
          >
            <SkipBack className="w-3 h-3 mr-1" />
            -5s
          </button>
          <button
            type="button"
            onClick={() => handleSkipRelative(5000)}
            className="px-2.5 py-0.5 rounded-md hover:bg-white/15 active:scale-95 text-white/80 hover:text-white text-xs font-mono font-semibold flex items-center transition-all cursor-pointer"
            title="Skip forward 5s (Arrow Right)"
          >
            +5s
            <SkipForward className="w-3 h-3 ml-1" />
          </button>
          <button
            type="button"
            onClick={handleJumpToNextVocals}
            className="px-2.5 py-0.5 rounded-md bg-cyan-500/25 hover:bg-cyan-500/40 active:scale-95 text-cyan-300 hover:text-white text-xs font-semibold flex items-center transition-all border border-cyan-500/40 shadow-sm cursor-pointer"
            title="Skip to next vocals"
          >
            <FastForward className="w-3.5 h-3.5 mr-1" />
            Next Vocals
          </button>
        </div>
      </div>

      {/* Interactive Scrubbing Bar (Hairline 4px at rest, expands to 8px on hover) */}
      <div
        ref={barRef}
        onMouseMove={handleMouseMove}
        onMouseDown={handleMouseDown}
        className="relative w-full h-5 flex items-center cursor-pointer"
      >
        {/* Track Line Container */}
        <div
          className={`relative w-full rounded-full bg-slate-800/80 border border-white/20 overflow-hidden transition-all duration-200 ${
            showControls ? 'h-2 border-white/35 shadow-inner' : 'h-[4px]'
          }`}
        >
          {/* Base Layer: Singing Segments (Vocals heatmap in vibrant full color) */}
          {singingSegments.map((seg, idx) => {
            const left = (seg.startMs / duration) * 100;
            const width = Math.max(0.4, ((seg.endMs - seg.startMs) / duration) * 100);

            let baseColor = 'bg-cyan-400';
            if (seg.hasGolden) {
              baseColor = 'bg-amber-400 shadow-[0_0_6px_rgba(251,191,36,0.6)]';
            } else if (song.is_duet && seg.player === 2) {
              baseColor = 'bg-pink-400';
            }

            return (
              <div
                key={`seg-${idx}`}
                style={{ left: `${left}%`, width: `${width}%` }}
                className={`absolute top-0 bottom-0 rounded-full opacity-90 ${baseColor}`}
              />
            );
          })}

          {/* Linear Past Blackout: Strongly greys/blacks out everything before the current playhead linearly with time */}
          <div
            ref={blackoutRef}
            style={{ width: `${progressPercent}%` }}
            className="absolute top-0 bottom-0 left-0 bg-black/80 backdrop-grayscale pointer-events-none z-10 border-r border-cyan-300"
          />

          {/* Hover Ghost Needle (Only shown while hovering on track) */}
          {hoverPosition && !isHoveringControls && (
            <div
              style={{ left: `${(hoverPosition.ms / duration) * 100}%` }}
              className="absolute top-0 bottom-0 w-0.5 bg-white pointer-events-none shadow-[0_0_4px_white] z-20"
            />
          )}
        </div>

        {/* Playhead Needle Cursor (Clean 1.5px glowing vertical indicator, NO circular bubble) */}
        <div
          ref={needleRef}
          style={{ left: `${progressPercent}%` }}
          className={`absolute top-1/2 -translate-y-1/2 -translate-x-1/2 rounded-full pointer-events-none z-20 transition-[height,box-shadow] duration-150 ${
            showControls
              ? 'w-1.5 h-4 bg-white shadow-[0_0_8px_#22d3ee] ring-1 ring-cyan-400'
              : 'w-1 h-3 bg-cyan-300 shadow-[0_0_6px_#22d3ee]'
          }`}
        />

        {/* Floating Tooltip Directly Above Mouse Cursor (ONLY shown when hovering on the track itself, NEVER covering the buttons!) */}
        {showControls && !isHoveringControls && hoverTooltip && hoverPosition && (
          <div
            style={{
              left: `${hoverPosition.x}px`,
            }}
            className="absolute bottom-6 -translate-x-1/2 px-2.5 py-1 rounded-lg bg-black/95 border border-white/20 backdrop-blur-md shadow-2xl pointer-events-none whitespace-nowrap z-30 flex flex-col items-center animate-in fade-in zoom-in-95 duration-100"
          >
            <div className="flex items-center space-x-1.5 text-xs font-bold text-white">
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
            <div className="w-2 h-2 bg-black/95 border-r border-b border-white/20 transform rotate-45 -mb-1 mt-0.5" />
          </div>
        )}
      </div>
    </div>
  );
};
