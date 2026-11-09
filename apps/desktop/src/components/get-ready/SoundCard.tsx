import React, { useMemo } from 'react';
import {
  SoundRow,
  Stepper,
  Slider,
  Button,
  SongArt,
  cx,
} from '../../design-system';
import type { Song, SongSummary } from '../../types';
import { getMediaUrlSync } from '../../services/api';

export interface SoundCardProps {
  song?: Song | null;
  summary?: SongSummary | null;
  partsCount: number;
  currentKey: number;
  lastKey: number | null;
  focusedId: string;
  onKeyChange: (newKey: number) => void;
  onStart: () => void;
  onFocus: (id: string) => void;
  previewPlaying?: boolean;
  onTogglePreview?: () => void;
  guideVocalPct?: number;
  onGuideVocalChange?: (newPct: number) => void;
  hasVocalTrack?: boolean;
}

function formatDuration(ms?: number): string {
  if (!ms || ms <= 0) return '0:00';
  const totalSecs = Math.round(ms / 1000);
  const mins = Math.floor(totalSecs / 60);
  const secs = totalSecs % 60;
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}

export function SoundCard({
  song,
  summary,
  partsCount,
  currentKey,
  lastKey,
  focusedId,
  onKeyChange,
  onStart,
  onFocus,
  previewPlaying = false,
  onTogglePreview,
  guideVocalPct = 50,
  onGuideVocalChange,
  hasVocalTrack = false,
}: SoundCardProps) {
  const title = song?.header?.title || summary?.title || 'Unknown Title';
  const artist = song?.header?.artist || summary?.artist || 'Unknown Artist';
  const durationMs = song?.total_duration_ms || summary?.duration_ms || 0;

  const partsWord = partsCount === 2 ? 'Duet' : partsCount >= 3 ? `${partsCount} parts` : null;
  const durationText = formatDuration(durationMs);
  const metaText = [artist, partsWord, durationText].filter(Boolean).join(' · ');

  const coverPath = summary?.cover || (song as any)?.cover_path;
  const coverUrl = coverPath ? getMediaUrlSync(coverPath) : null;

  const lastKeyDiffers = lastKey !== null && lastKey !== currentKey;
  const lastKeySub = lastKeyDiffers
    ? `Last time ${lastKey === 0 ? '0' : lastKey > 0 ? `+${lastKey}` : `−${Math.abs(lastKey)}`}`
    : undefined;

  return (
    <div className="w-[464px] shrink-0 flex flex-col justify-between">
      {/* Top Sound Card Panel */}
      <div
        className="rounded-[32px] p-[28px] flex flex-col gap-6"
        style={{
          background: 'var(--card-veil, rgba(13, 11, 20, 0.56))',
          border: '2px solid rgba(255, 255, 255, 0.16)',
        }}
      >
        {/* The song */}
        <div className="flex items-center gap-5">
          <div
            style={{
              width: 112,
              height: 112,
              borderRadius: 16,
              overflow: 'hidden',
              flexShrink: 0,
              background: 'var(--surface) center / cover no-repeat',
              backgroundImage: coverUrl ? `url("${coverUrl}")` : undefined,
            }}
          >
            {!coverUrl && (
              <SongArt
                size={112}
                radius={16}
                artistLabel={artist}
                art={(song as any)?.art || (summary as any)?.art}
              />
            )}
          </div>
          <div className="flex-1 min-w-0">
            <h2
              className="text-white truncate font-extrabold"
              style={{
                fontFamily: 'var(--font-display)',
                fontSize: 34,
                lineHeight: '38px',
              }}
            >
              {title}
            </h2>
            <div className="text-white/80 text-[18px] font-semibold mt-1 truncate">
              {metaText}
            </div>
          </div>
        </div>

        {/* Rows: Preview, Key, Guide vocal */}
        <div className="flex flex-col gap-3">
          {/* Preview row */}
          <div
            data-focus-id="preview"
            onMouseEnter={() => onFocus('preview')}
          >
            <SoundRow
              variant="transport"
              label={previewPlaying ? 'Stop preview' : 'Preview'}
              playing={previewPlaying}
              focused={focusedId === 'preview'}
              onFocus={() => onFocus('preview')}
              onClick={onTogglePreview}
              onTogglePlay={onTogglePreview}
            />
          </div>

          {/* Key row */}
          <div
            data-focus-id="key"
            onMouseEnter={() => onFocus('key')}
          >
            <SoundRow
              variant="value"
              label="Key"
              sub={lastKeySub}
              focused={focusedId === 'key'}
              onFocus={() => onFocus('key')}
              onClick={() => onFocus('key')}
            >
              <Stepper
                value={currentKey}
                min={-6}
                max={6}
                onChange={onKeyChange}
                format={(v) =>
                  v === 0 ? 'Original key' : v > 0 ? `+${v}` : `−${Math.abs(v)}`
                }
                focused={focusedId === 'key'}
              />
            </SoundRow>
          </div>

          {/* Guide vocal row */}
          {hasVocalTrack ? (
            <div
              data-focus-id="guide"
              onMouseEnter={() => onFocus('guide')}
            >
              <SoundRow
                variant="value"
                label="Guide vocal"
                sub={guideVocalPct === 0 ? 'Off' : `${guideVocalPct}%`}
                focused={focusedId === 'guide'}
                onFocus={() => onFocus('guide')}
                onClick={() => onFocus('guide')}
              >
                <Slider
                  value={guideVocalPct}
                  min={0}
                  max={100}
                  step={10}
                  onChange={onGuideVocalChange}
                  label="Guide vocal"
                  focused={focusedId === 'guide'}
                />
              </SoundRow>
            </div>
          ) : null}
        </div>
      </div>

      {/* Start Button under the card */}
      <div
        className="mt-6"
        data-focus-id="start"
        onMouseEnter={() => onFocus('start')}
      >
        <Button
          variant="primary"
          size="xl"
          action="confirm"
          focused={focusedId === 'start'}
          onClick={onStart}
          className="w-full !h-[80px] !rounded-[24px] !text-[28px] !font-extrabold flex items-center justify-center gap-3"
        >
          Start
        </Button>
      </div>
    </div>
  );
}
