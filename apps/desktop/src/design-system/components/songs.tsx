import { memo, type AnchorHTMLAttributes, type ButtonHTMLAttributes, type ReactNode } from 'react';
import { clamp, cx, micColor, type MicColor, type MicNumber, type Song, type SongArtSpec } from '../lib';
import { Icon, type IconProps } from './foundations';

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

export interface SongTileProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  song: Song;
  focused?: boolean;
  /** Defaults to !focused: unfocused tiles in a browse grid dim. */
  dimmed?: boolean;
  favorite?: boolean;
  duet?: boolean;
  /** 0–1 while downloading */
  downloading?: number;
}

/** Grid tile for browsing. Memoized: moving focus re-renders only the two tiles that change. */
export const SongTile = memo(function SongTile({ song, focused, dimmed, favorite, duet, downloading, className, ...rest }: SongTileProps) {
  const dim = dimmed ?? !focused;
  return (
    <button
      type="button"
      {...rest}
      className={cx('ah-tile', 'ah-int', dim && 'is-dim', focused && 'ah-focused', className)}
      aria-label={`${song.title} by ${song.artist}${duet ? ', duet' : ''}${favorite ? ', favorite' : ''}`}
    >
      <SongArt art={song.art} artistLabel={song.artist}>
        {duet ? <span className="ah-art-badge">DUET</span> : null}
        {favorite ? <span className="ah-art-fav"><Icon name="heart" size={20} filled /></span> : null}
        {downloading != null ? (
          <span className="ah-art-loading">
            <Icon name="download" size={40} />
            <span className="ah-art-loading-bar"><span style={{ width: `${Math.round(clamp(downloading, 0, 1) * 100)}%` }} /></span>
          </span>
        ) : null}
      </SongArt>
      <span className="ah-tile-text">
        <span className="ah-tile-title">{song.title}</span>
        <span className="ah-tile-sub">{song.artist + (song.year ? ` · ${song.year}` : '')}</span>
      </span>
    </button>
  );
});

function highlight(text: string, q?: string): ReactNode {
  if (!q) return text;
  const i = text.toLowerCase().indexOf(q.toLowerCase());
  if (i < 0) return text;
  return [text.slice(0, i), <mark key="m" className="ah-hit">{text.slice(i, i + q.length)}</mark>, text.slice(i + q.length)];
}

export interface SongRowProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  song: Song;
  /** Highlights the matched text (search results). */
  query?: string;
  focused?: boolean;
  href?: string;
}

/** List row for search results and recents. */
export const SongRow = memo(function SongRow({ song, query, focused, href, className, ...rest }: SongRowProps) {
  const cls = cx('ah-row-song', 'ah-int', focused && 'ah-focused', className);
  const kids = (
    <>
      <SongArt art={song.art} size={96} radius={16} />
      <span className="ah-row-song-text">
        <span className="ah-row-song-title">{highlight(song.title || '', query)}</span>
        <span className="ah-row-song-sub">{highlight(song.artist || '', query)}{song.year ? ` · ${song.year}` : ''}</span>
      </span>
      {song.duration ? <span className="ah-row-song-dur">{song.duration}</span> : null}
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
      {label || 'Previewing'}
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
