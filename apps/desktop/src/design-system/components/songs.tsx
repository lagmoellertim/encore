import { memo, type AnchorHTMLAttributes, type ButtonHTMLAttributes, type HTMLAttributes, type ReactNode } from 'react';
import { clamp, cx, micColor, type MicColor, type MicNumber, type Song, type SongArtSpec } from '../lib';
import { Icon, type IconProps } from './foundations';
import type { SongSummary, SongDetail, BestScoreInfo } from '../../types';
import { getMediaUrlSync } from '../../services/api';

export interface SongArtProps {
  art?: SongArtSpec;
  size?: number | string;
  radius?: number;
  /** Artist in small caps on the art. */
  artistLabel?: string;
  /** Accessible name; without it the art is decorative. */
  alt?: string;
  children?: ReactNode;
  className?: string;
}

/** Generative stand-in cover (field, disc, band) from a song's own two colors. Use real art when licensed. */
export function SongArt({ art, size = '100%', radius, artistLabel, alt, children, className }: SongArtProps) {
  const a: Partial<SongArtSpec> = art || {};
  // Fallback colors from the reference implementation, used only when a song has no art spec.
  const bg = a.bg || '#2B2D7A';
  const fg = a.fg || '#FF8A5B';
  return (
    <div
      className={cx('ah-art', className)}
      style={{ width: size, height: typeof size === 'number' ? size : undefined, aspectRatio: '1', background: bg, borderRadius: radius }}
      role={alt ? 'img' : undefined}
      aria-label={alt}
      aria-hidden={alt ? undefined : 'true'}
    >
      <span className="ah-art-disc" style={{ left: `${a.cx ?? 50}%`, top: `${a.cy ?? 45}%`, width: `${a.cs ?? 56}%`, background: fg }} />
      <span className="ah-art-band" style={{ top: `${a.band ?? 74}%`, background: fg }} />
      {artistLabel ? <span className="ah-art-artist" style={{ color: fg }}>{artistLabel}</span> : null}
      {children}
    </div>
  );
}

export interface SongTileProps extends HTMLAttributes<HTMLDivElement> {
  song: Song | SongSummary;
  focused?: boolean;
  /** Defaults to !focused: unfocused tiles in a browse grid dim. */
  dimmed?: boolean;
  favorite?: boolean;
  duet?: boolean;
  /** 0–1 while downloading */
  downloading?: number;
  coverUrl?: string | null;
  onToggleFavorite?: (e: React.MouseEvent) => void;
  width?: number;
}

/** Grid tile for browsing. Memoized: moving focus re-renders only the two tiles that change. */
export const SongTile = memo(function SongTile({
  song,
  focused,
  dimmed,
  favorite,
  duet,
  downloading,
  coverUrl,
  onToggleFavorite,
  width,
  className,
  style,
  ...rest
}: SongTileProps) {
  const dim = dimmed ?? !focused;
  const isDuet = duet ?? (song as any).is_duet;
  const isFav = favorite ?? (song as any).is_favorite;
  const resolvedCover = coverUrl || getMediaUrlSync((song as any).cover);

  return (
    <div
      role="button"
      tabIndex={focused ? 0 : -1}
      {...rest}
      className={cx('ah-tile', dim && 'is-dim', focused && 'ah-focused', className)}
      style={{ width: width ?? undefined, ...style }}
      aria-label={`${song.title} by ${song.artist}${isDuet ? ', duet' : ''}${isFav ? ', favorite' : ''}`}
    >
      <div className="ah-tile-cover-wrap" style={{ width: width ?? '100%', height: width ?? '100%' }}>
        {resolvedCover ? (
          <div
            className="ah-tile-cover"
            style={{ backgroundImage: `url("${resolvedCover}")` }}
          />
        ) : (
          <div className="ah-tile-cover">
            <SongArt art={(song as any).art} artistLabel={song.artist} radius={14} />
          </div>
        )}
        {isDuet ? <span className="ah-tile-badge">DUET</span> : null}
        <button
          type="button"
          tabIndex={-1}
          className={cx('ah-tile-heart', isFav && 'is-fav')}
          onClick={(e) => {
            e.stopPropagation();
            onToggleFavorite?.(e);
          }}
          aria-label={isFav ? 'Remove favorite' : 'Add favorite'}
        >
          <Icon name="heart" size={21} filled={isFav} strokeWidth={2.2} />
        </button>
      </div>
      <span className="ah-tile-title">{song.title}</span>
      <span className="ah-tile-artist">{song.artist}</span>
    </div>
  );
});

export function highlight(text: string, q?: string): ReactNode {
  if (!q) return text;
  const i = text.toLowerCase().indexOf(q.toLowerCase());
  if (i < 0) return text;
  return [text.slice(0, i), <mark key="m" className="ah-hit">{text.slice(i, i + q.length)}</mark>, text.slice(i + q.length)];
}

export function highlightRanges(text: string, ranges?: [number, number][]): ReactNode {
  if (!ranges || ranges.length === 0) return text;
  const sorted = ranges.slice().sort((a, b) => a[0] - b[0]);
  const nodes: ReactNode[] = [];
  let at = 0;
  sorted.forEach(([start, end], idx) => {
    if (end <= at) return;
    const s = Math.max(start, at);
    if (s > at) {
      nodes.push(text.slice(at, s));
    }
    nodes.push(
      <mark key={`hit-${idx}-${s}`} className="ah-hit">
        {text.slice(s, end)}
      </mark>
    );
    at = end;
  });
  if (at < text.length) {
    nodes.push(text.slice(at));
  }
  return nodes;
}

export interface SongRowProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'title'> {
  song: Song;
  /** Match ranges [start, end] for highlighting title. */
  titleRanges?: [number, number][];
  /** Match ranges [start, end] for highlighting artist. */
  artistRanges?: [number, number][];
  /** Unified match ranges object. */
  matchRanges?: { title?: [number, number][]; artist?: [number, number][] };
  /** Fallback: query string highlight (substring). */
  query?: string;
  focused?: boolean;
  favorite?: boolean;
  onToggleFavorite?: (e: React.MouseEvent<HTMLButtonElement>) => void;
  playing?: boolean;
  broken?: boolean;
  coverUrl?: string | null;
  href?: string;
}

/** List row for search results and recents. */
export const SongRow = memo(function SongRow({
  song,
  titleRanges,
  artistRanges,
  matchRanges,
  query,
  focused,
  favorite,
  onToggleFavorite,
  playing,
  broken,
  coverUrl,
  href,
  className,
  ...rest
}: SongRowProps) {
  const isFav = favorite ?? !!song.favorite;
  const isBroken = broken ?? !!song.broken;
  const cls = cx(
    'ah-row-song',
    'ah-int',
    focused && 'ah-focused',
    isBroken && 'is-broken',
    className
  );

  const tRanges = titleRanges ?? matchRanges?.title;
  const aRanges = artistRanges ?? matchRanges?.artist;

  const titleNode = tRanges ? highlightRanges(song.title || '', tRanges) : highlight(song.title || '', query);
  const artistNode = aRanges ? highlightRanges(song.artist || '', aRanges) : highlight(song.artist || '', query);

  const resolvedCover = coverUrl || (song as any).coverUrl || getMediaUrlSync((song as any).cover);

  const kids = (
    <>
      <span className="ah-row-song-art">
        {resolvedCover ? (
          <div
            className="w-[96px] h-[96px] rounded-[16px] bg-[#17141F] bg-cover bg-center flex-shrink-0"
            style={{ backgroundImage: `url("${resolvedCover}")` }}
          />
        ) : (
          <SongArt art={song.art} size={96} radius={16} />
        )}
      </span>
      <span className="ah-row-song-text">
        <span className="ah-row-song-title">{titleNode}</span>
        <span className="ah-row-song-sub">
          {artistNode}
          {song.year ? ` · ${song.year}` : ''}
        </span>
      </span>
      <button
        type="button"
        className={cx('ah-row-song-heart', isFav && 'is-on')}
        aria-label={isFav ? 'Remove favorite' : 'Add favorite'}
        onClick={(e) => {
          e.stopPropagation();
          onToggleFavorite?.(e);
        }}
      >
        <Icon name="heart" size={28} filled={isFav} strokeWidth={2.2} />
      </button>
      <span className="ah-row-song-dur">
        {playing ? (
          <PreviewIndicator label="" playing={true} />
        ) : (
          song.duration || null
        )}
      </span>
    </>
  );

  if (href) return <a {...(rest as AnchorHTMLAttributes<HTMLAnchorElement>)} href={href} className={cls}>{kids}</a>;
  return <button type="button" {...rest} className={cls}>{kids}</button>;
});

export interface TagProps {
  tone?: 'default' | 'outline' | 'light' | 'overlay';
  icon?: IconProps['name'];
  /** mic dots to show, e.g. [1,2] for a duet */
  mics?: MicNumber[];
  colors?: MicColor[];
  children?: ReactNode;
  className?: string;
}

/** Meta chip: year, genre, length, Duet. */
export function Tag({ tone = 'default', icon, mics, colors, children, className }: TagProps) {
  const dots = colors || (mics ? (mics.map(() => undefined) as Array<MicColor | undefined>) : null);
  return (
    <span className={cx('ah-tag', tone !== 'default' && `ah-tag-${tone}`, className)}>
      {dots ? dots.map((col, i) => (
        <span key={i} className="ah-tag-dot" style={{ background: col ? micColor(col) : undefined }} />
      )) : null}
      {icon ? <Icon name={icon} size={20} /> : null}
      {children}
    </span>
  );
}

const DIFF = ['', 'Easy', 'Easy', 'Medium', 'Hard', 'Expert'];

export interface DifficultyMeterProps { level: 0 | 1 | 2 | 3 | 4 | 5; label?: string; showLabel?: boolean; className?: string }

export function DifficultyMeter({ level, label, showLabel, className }: DifficultyMeterProps) {
  const lvl = clamp(level || 0, 0, 5);
  return (
    <span className={cx('ah-diff', className)} role="img" aria-label={`Difficulty ${lvl} of 5, ${DIFF[lvl] || ''}`}>
      <span className="ah-diff-bars" aria-hidden="true">
        {[1, 2, 3, 4, 5].map((n) => <span key={n} className={cx('ah-diff-bar', n <= lvl && 'is-on')} />)}
      </span>
      {showLabel === false ? null : <span className="ah-diff-label" aria-hidden="true">{label || DIFF[lvl]}</span>}
    </span>
  );
}

export interface StarRatingProps { value: number; size?: number; className?: string }

/** 0–5 gold stars. Gold means reward only. */
export function StarRating({ value, size = 20, className }: StarRatingProps) {
  const v = clamp(value || 0, 0, 5);
  return (
    <span className={cx('ah-stars', className)} role="img" aria-label={`${v} of 5 stars`}>
      {[1, 2, 3, 4, 5].map((n) => <Icon key={n} name="star" size={size} filled className={n <= v ? 'is-on' : ''} />)}
    </span>
  );
}

export interface StatTileProps { label: string; value?: ReactNode; children?: ReactNode; className?: string }

export function StatTile({ label, value, children, className }: StatTileProps) {
  return (
    <div className={cx('ah-stat', className)}>
      <span className="ah-overline">{label}</span>
      <div className="ah-stat-value">{value != null ? <span>{value}</span> : null}{children}</div>
    </div>
  );
}

export interface PreviewIndicatorProps { label?: string; playing?: boolean; className?: string }

/** Equalizer badge while the chorus preview plays. */
export function PreviewIndicator({ label, playing, className }: PreviewIndicatorProps) {
  return (
    <span className={cx('ah-preview-ind', className)}>
      <span className={cx('ah-eq', playing === false && 'is-paused')} aria-hidden="true">
        {[0, 220, 440, 120].map((d, i) => <span key={i} className="ah-eq-bar" style={{ animationDelay: `${d}ms` }} />)}
      </span>
      {label === '' ? null : (label || 'Previewing')}
    </span>
  );
}

export interface ProgressBarProps { value: number; start?: string; end?: string; size?: 's' | 'm'; label?: string; className?: string }

export function ProgressBar({ value, start, end, size, label, className }: ProgressBarProps) {
  const v = clamp(value || 0, 0, 1);
  return (
    <div className={cx('ah-progress', size === 's' && 'is-s', className)} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(v * 100)} aria-label={label || 'Progress'}>
      <div className="ah-progress-track"><div className="ah-progress-fill" style={{ width: `${(v * 100).toFixed(1)}%` }} /></div>
      {start || end ? <div className="ah-progress-times"><span>{start}</span><span>{end}</span></div> : null}
    </div>
  );
}

export interface SectionLabelProps {
  label: string;
  top: number;
  width?: number;
  className?: string;
  style?: React.CSSProperties;
}

export function SectionLabel({ label, top, width = 122, className, style }: SectionLabelProps) {
  const sz = label.length <= 2 ? 56 : label.length <= 5 ? 38 : 30;
  return (
    <div
      className={cx('ah-section-label', className)}
      style={{
        position: 'absolute',
        left: 0,
        top,
        width,
        fontFamily: 'var(--font-display)',
        fontSize: sz,
        fontWeight: 800,
        lineHeight: 1.02,
        color: 'var(--ink)',
        ...style,
      }}
    >
      {label}
    </div>
  );
}

export interface SectionDividerProps {
  top: number;
  width: number;
  className?: string;
  style?: React.CSSProperties;
}

export function SectionDivider({ top, width, className, style }: SectionDividerProps) {
  return (
    <hr
      className={cx('ah-section-divider', className)}
      style={{
        position: 'absolute',
        left: 0,
        top,
        width,
        height: 2,
        border: 'none',
        background: 'rgba(255, 255, 255, 0.28)',
        margin: 0,
        padding: 0,
        ...style,
      }}
    />
  );
}

export interface SongDetailCardProps {
  song: SongSummary | null;
  detail?: SongDetail | null;
  bestScore?: BestScoreInfo | null;
  previewProgress?: number;
  isPlayingPreview?: boolean;
  className?: string;
  style?: React.CSSProperties;
}

export function SongDetailCard({
  song,
  detail,
  bestScore,
  previewProgress,
  isPlayingPreview,
  className,
  style,
}: SongDetailCardProps) {
  if (!song) return null;

  const coverUrl = getMediaUrlSync(song.cover);
  const durationMs = song.duration_ms || detail?.song.duration_ms || 0;
  const minutes = Math.floor(durationMs / 60000);
  const seconds = Math.floor((durationMs % 60000) / 1000);
  const durationStr = `${minutes}:${seconds.toString().padStart(2, '0')}`;

  const defaultStartMs = song.preview_start_ms ?? (durationMs > 0 ? durationMs * 0.3 : 0);
  const defaultProgress = durationMs > 0 ? defaultStartMs / durationMs : 0.3;
  const currentProgress = previewProgress !== undefined ? previewProgress : defaultProgress;
  const progressPercent = Math.max(0, Math.min(100, currentProgress * 100));

  const bestScoreVal = bestScore?.score || detail?.best_score?.score;
  const bestScoreHolder = bestScore?.singer_name || detail?.best_score?.singer_name;
  const playCount = detail?.play_count ?? 0;

  return (
    <div
      id="card"
      className={cx('ah-song-detail-card', className)}
      style={{
        position: 'absolute',
        right: 0,
        top: 0,
        width: 464,
        boxSizing: 'border-box',
        background: 'var(--card-veil, rgba(13, 11, 20, 0.56))',
        border: '2px solid rgba(255, 255, 255, 0.16)',
        borderRadius: 32,
        padding: 32,
        ...style,
      }}
    >
      {/* 1. 176px cover; beside it preview indicator on top, preview bar & length */}
      <div style={{ display: 'flex', gap: 20 }}>
        <div
          style={{
            width: 176,
            height: 176,
            borderRadius: 18,
            overflow: 'hidden',
            flexShrink: 0,
            background: 'var(--surface) center / cover no-repeat',
            backgroundImage: coverUrl ? `url("${coverUrl}")` : undefined,
          }}
        >
          {!coverUrl && (
            <SongArt
              art={(song as any).art}
              artistLabel={song.artist}
              size={176}
              radius={18}
            />
          )}
        </div>
        <div
          style={{
            flex: 1,
            minWidth: 0,
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
          }}
        >
          <div
            style={{
              display: 'flex',
              gap: 10,
              alignItems: 'center',
              fontSize: 21,
              fontWeight: 800,
              fontFamily: 'var(--font-sans)',
              color: 'var(--ink)',
            }}
          >
            <span
              className={cx('ah-eq', !isPlayingPreview && 'is-paused')}
              style={{ display: 'inline-flex', gap: 4, alignItems: 'flex-end', height: 24 }}
              aria-hidden="true"
            >
              <span className="ah-eq-bar" style={{ width: 6, height: 24, background: 'var(--ink)', borderRadius: 3, animationDelay: '0ms' }} />
              <span className="ah-eq-bar" style={{ width: 6, height: 24, background: 'var(--ink)', borderRadius: 3, animationDelay: '220ms' }} />
              <span className="ah-eq-bar" style={{ width: 6, height: 24, background: 'var(--ink)', borderRadius: 3, animationDelay: '440ms' }} />
              <span className="ah-eq-bar" style={{ width: 6, height: 24, background: 'var(--ink)', borderRadius: 3, animationDelay: '120ms' }} />
            </span>
            <span>Preview</span>
          </div>
          <div>
            <div
              style={{
                height: 6,
                borderRadius: 3,
                background: 'rgba(245, 242, 250, 0.2)',
                overflow: 'hidden',
              }}
              role="progressbar"
              aria-label="Preview position"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(progressPercent)}
            >
              <div
                style={{
                  height: '100%',
                  width: `${progressPercent.toFixed(1)}%`,
                  background: 'var(--ink)',
                  borderRadius: 3,
                  transition: isPlayingPreview ? 'none' : 'width 150ms ease-out',
                }}
              />
            </div>
            <div
              style={{
                fontSize: 20,
                color: 'var(--ink-soft, rgba(255, 255, 255, 0.82))',
                marginTop: 10,
                textAlign: 'right',
                fontVariantNumeric: 'tabular-nums',
              }}
            >
              {durationStr}
            </div>
          </div>
        </div>
      </div>

      {/* 2. Title: 44px display type, up to 2 lines */}
      <div
        className="ah-detail-card-title"
        data-card-title
        style={{
          fontFamily: 'var(--font-display)',
          fontSize: 44,
          fontWeight: 800,
          lineHeight: 1.06,
          marginTop: 24,
          maxHeight: 94,
          overflow: 'hidden',
          textOverflow: 'ellipsis',
          display: '-webkit-box',
          WebkitLineClamp: 2,
          WebkitBoxOrient: 'vertical',
          color: 'var(--ink)',
        }}
      >
        {song.title}
      </div>

      {/* 3. Artist: 28px, one line */}
      <div
        style={{
          fontSize: 28,
          fontWeight: 600,
          color: 'var(--ink-soft, rgba(255, 255, 255, 0.82))',
          marginTop: 8,
          whiteSpace: 'nowrap',
          overflow: 'hidden',
          textOverflow: 'ellipsis',
        }}
      >
        {song.artist}
      </div>

      {/* 4. Tags: year, genre, Duet when applicable */}
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginTop: 20 }}>
        {song.year ? (
          <span
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              height: 40,
              padding: '0 16px',
              borderRadius: 'var(--radius-pill, 9999px)',
              background: 'rgba(255, 255, 255, 0.14)',
              fontSize: 19,
              fontWeight: 700,
              color: 'var(--ink)',
            }}
          >
            {song.year}
          </span>
        ) : null}
        {song.genre ? (
          <span
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              height: 40,
              padding: '0 16px',
              borderRadius: 'var(--radius-pill, 9999px)',
              background: 'rgba(255, 255, 255, 0.14)',
              fontSize: 19,
              fontWeight: 700,
              color: 'var(--ink)',
              maxWidth: 190,
              whiteSpace: 'nowrap',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
            }}
          >
            {song.genre}
          </span>
        ) : null}
        {song.is_duet ? (
          <span
            style={{
              display: 'inline-flex',
              alignItems: 'center',
              height: 40,
              padding: '0 16px',
              borderRadius: 'var(--radius-pill, 9999px)',
              background: 'rgba(255, 255, 255, 0.14)',
              fontSize: 19,
              fontWeight: 700,
              color: 'var(--ink)',
            }}
          >
            Duet
          </span>
        ) : null}
      </div>

      {/* 5. Stat tiles: Best score, Sung */}
      <div style={{ display: 'flex', gap: 12, marginTop: 24 }}>
        <div
          style={{
            flex: 1,
            background: 'rgba(13, 11, 20, 0.5)',
            borderRadius: 18,
            padding: '18px 20px',
            minWidth: 0,
          }}
        >
          <u
            style={{
              display: 'block',
              textDecoration: 'none',
              fontSize: 16,
              fontWeight: 800,
              letterSpacing: '0.1em',
              color: 'rgba(255, 255, 255, 0.76)',
            }}
          >
            BEST SCORE
          </u>
          <b
            style={{
              display: 'block',
              marginTop: 8,
              fontSize: 30,
              fontFamily: 'var(--font-display)',
              fontWeight: 800,
              color: bestScoreVal ? 'var(--gold, #FFC94D)' : 'rgba(255, 255, 255, 0.62)',
            }}
          >
            {bestScoreVal ? bestScoreVal.toLocaleString('en-US') : 'None yet'}
          </b>
          <i
            style={{
              display: 'block',
              fontStyle: 'normal',
              fontSize: 20,
              color: 'var(--ink-soft, #C9C3D6)',
              marginTop: 2,
              whiteSpace: 'nowrap',
              overflow: 'hidden',
              textOverflow: 'ellipsis',
            }}
          >
            {bestScoreHolder || '\u00A0'}
          </i>
        </div>
        <div
          style={{
            flex: 1,
            background: 'rgba(13, 11, 20, 0.5)',
            borderRadius: 18,
            padding: '18px 20px',
            minWidth: 0,
          }}
        >
          <u
            style={{
              display: 'block',
              textDecoration: 'none',
              fontSize: 16,
              fontWeight: 800,
              letterSpacing: '0.1em',
              color: 'rgba(255, 255, 255, 0.76)',
            }}
          >
            SUNG
          </u>
          <b
            style={{
              display: 'block',
              marginTop: 8,
              fontSize: 30,
              fontFamily: 'var(--font-display)',
              fontWeight: 800,
              color: playCount > 0 ? 'var(--ink, #F5F2FA)' : 'rgba(255, 255, 255, 0.62)',
            }}
          >
            {playCount > 0 ? `${playCount}×` : 'Never'}
          </b>
          <i
            style={{
              display: 'block',
              fontStyle: 'normal',
              fontSize: 20,
              color: 'var(--ink-soft, #C9C3D6)',
              marginTop: 2,
            }}
          >
            {'\u00A0'}
          </i>
        </div>
      </div>
    </div>
  );
}

export interface JumpFlashProps {
  label: string | null;
  className?: string;
}

export function JumpFlash({ label, className }: JumpFlashProps) {
  if (!label) return null;
  const isLarge = label.length <= 3;
  return (
    <div
      className={cx('ah-jump-flash', className)}
      style={{
        position: 'absolute',
        left: 720,
        top: 540,
        transform: 'translate(-50%, -50%)',
        minWidth: 220,
        height: 220,
        padding: '0 30px',
        boxSizing: 'border-box',
        borderRadius: 40,
        background: 'rgba(13, 11, 20, 0.88)',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        fontSize: isLarge ? 110 : 64,
        fontFamily: 'var(--font-display)',
        fontWeight: 800,
        color: 'var(--ink, #F5F2FA)',
        zIndex: 50,
        pointerEvents: 'none',
      }}
      aria-hidden="true"
    >
      {label}
    </div>
  );
}

