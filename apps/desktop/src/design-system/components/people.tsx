import { memo, type CSSProperties } from 'react';
import { clamp, cx, initials, micColor, MIC_COLORS, type MicColor, type MicNumber, type Part } from '../lib';
import { IconButton } from './actions';
import { Icon } from './foundations';
import { InputGlyph } from './input';
import { useSettings } from '../../hooks/useSettings';

export interface AvatarProps {
  /** Player name; shown as neutral initials. Players have no color. */
  name?: string | null;
  /** Mic currently held: draws a ring in the MIC's color. */
  mic?: MicNumber | null;
  /** Mic color; when holding a mic, the ring takes this color. */
  color?: MicColor | null;
  size?: 's' | 'm' | 'l';
  /** Render as a "+N" overflow bubble. */
  more?: number;
  className?: string;
}

export function Avatar({ name, mic, color, size = 'm', more, className }: AvatarProps) {
  const ring = color ? `0 0 0 ${size === 's' ? 3 : 4}px ${micColor(color)}` : undefined;
  return (
    <span
      className={cx('ah-avatar', `ah-avatar-${size}`, !name && 'is-empty', more && 'is-more', className)}
      style={{ boxShadow: ring }}
      role={name ? 'img' : undefined}
      aria-label={name || undefined}
      aria-hidden={name ? undefined : 'true'}
    >
      {more ? `+${more}` : initials(name)}
    </span>
  );
}

export interface MicTagProps {
  mic: MicNumber;
  color?: MicColor;
  /** `label`: mic icon + "Mic N" in the mic color. `number`: filled disc with the number. */
  variant?: 'label' | 'number';
  status?: 'connected' | 'missing' | 'needs_identifying';
  label?: string;
  size?: number;
  className?: string;
}

export function MicTag({ mic, color, variant = 'label', status = 'connected', label, size, className }: MicTagProps) {
  const c = color ? micColor(color) : undefined;
  if (variant === 'number') {
    const isMissing = status === 'missing';
    const isIdent = status === 'needs_identifying';
    return (
      <span
        className={cx(
          'ah-micnum',
          isMissing && 'is-missing',
          isIdent && 'is-identifying',
          className
        )}
        style={{
          background: isMissing ? 'transparent' : c,
          width: size,
          height: size,
        }}
      >
        {mic}
      </span>
    );
  }
  return (
    <span className={cx('ah-mictag', className)} style={{ color: c }}>
      <Icon name="mic" size={22} strokeWidth={2.4} />
      {label || `Mic ${mic}`}
    </span>
  );
}

export interface MicCardProps {
  mic: MicNumber;
  color?: MicColor;
  /** Player holding this mic for the song, or null when it sits out. */
  player?: string | null;
  /** Duet only: shows the Part A/B toggle. */
  part?: Part;
  focused?: boolean;
  /** Use above 4 mics. */
  compact?: boolean;
  emptyText?: string;
  onSelect?: () => void;
  onPrev?: () => void;
  onNext?: () => void;
  onTogglePart?: () => void;
  className?: string;
}

/** One card per connected mic on "Who's singing". */
export function MicCard({ mic, color, player, part, focused, compact, emptyText, onSelect, onPrev, onNext, onTogglePart, className }: MicCardProps) {
  const c = color ? micColor(color) : undefined;
  const has = !!player;
  return (
    <div className={cx('ah-miccard', 'ah-int', !has && 'is-empty', compact && 'is-compact', focused && 'ah-focused', className)}>
      <span className="ah-miccard-strip" style={{ background: c }} aria-hidden="true" />
      <button type="button" className="ah-miccard-main" onClick={onSelect} aria-label={`Mic ${mic}${has ? `, held by ${player}` : ', nobody'}`}>
        <MicTag mic={mic} color={color} />
        <span className="ah-miccard-who">
          <Avatar name={has ? player : null} mic={has ? mic : null} color={has ? color : null} size={compact ? 'm' : 'l'} />
          {has
            ? <span className="ah-miccard-name">{player}</span>
            : <span className="ah-miccard-empty">{emptyText || (focused ? 'Pick a singer below' : 'Sits this one out')}</span>}
        </span>
      </button>
      <span className="ah-miccard-foot">
        {part ? (
          <button type="button" className="ah-part-btn ah-int" onClick={onTogglePart} aria-label={`Part ${part}, switch part`}>Part {part}</button>
        ) : null}
        <span style={{ flex: 1 }} />
        <IconButton icon="back" size="s" label="Previous singer" onClick={onPrev} />
        <IconButton icon="forward" size="s" label="Next singer" onClick={onNext} />
      </span>
    </div>
  );
}

export interface PlayerChipProps {
  name?: string;
  /** Mic held this song; the chip border and meta take the mic's color. */
  mic?: MicNumber | null;
  /** Mic color; when holding a mic, the chip border and meta take this color. */
  color?: MicColor | null;
  part?: Part;
  /** Songs sung tonight. 0 shows the highlighted "Hasn't sung yet". */
  turns?: number;
  meta?: string;
  focused?: boolean;
  /** Render as an add button with this label, e.g. "Guest" or "New player". */
  add?: string;
  onClick?: () => void;
  ariaLabel?: string;
  className?: string;
}

/** A person in the party roster. Memoized for large rosters. */
export const PlayerChip = memo(function PlayerChip({ name, mic, color, part, turns, meta, focused, add, onClick, ariaLabel, className }: PlayerChipProps) {
  if (add) {
    return (
      <button type="button" className={cx('ah-chip', 'ah-int', 'is-add', focused && 'ah-focused', className)} onClick={onClick}>
        <Icon name="plus" size={22} strokeWidth={2.4} />
        {add}
      </button>
    );
  }
  const holds = !!mic;
  const c = holds && color ? micColor(color) : undefined;
  const metaText = meta || (holds
    ? `Mic ${mic}${part ? ` · Part ${part}` : ''}`
    : turns === 0 ? 'Hasn’t sung yet' : turns ? `Sang ${turns}× this session` : '');
  return (
    <button
      type="button"
      className={cx('ah-chip', 'ah-int', holds && 'is-holding', focused && 'ah-focused', className)}
      style={holds && c ? { borderColor: c } : undefined}
      onClick={onClick}
      aria-label={ariaLabel || name}
    >
      <Avatar name={name} mic={mic} color={color} size="m" />
      <span className="ah-chip-text">
        <span className="ah-chip-name">{name}</span>
        {metaText ? (
          <span className={cx('ah-chip-meta', !holds && turns === 0 && 'is-fresh')} style={holds && c ? { color: c } : undefined}>{metaText}</span>
        ) : null}
      </span>
    </button>
  );
});

export interface MicLevelProps {
  mic: MicNumber;
  color?: MicColor;
  label?: string;
  /** 0–1 */
  level?: number;
  live?: boolean;
  /** Animation offset in seconds (for idle demos). */
  delay?: number;
  className?: string;
}

/** Horizontal level meter for one mic (mic checks, settings side panel). */
export function MicLevel({ mic, color, label, level, live, delay, className }: MicLevelProps) {
  const lvl = level != null ? clamp(level, 0, 1) : 1;
  const isLive = live !== false && lvl > 0;
  const c = color ? micColor(color) : undefined;
  return (
    <div className={cx('ah-level', className)}>
      <MicTag mic={mic} color={color} variant="number" />
      {label ? <span className="ah-level-label">{label}</span> : null}
      <div className="ah-level-track" role="meter" aria-label={`Mic ${mic} level`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(lvl * 100)}>
        <div className={cx('ah-level-fill', isLive && 'is-live')} style={{ width: `${lvl * 100}%`, background: c, animationDelay: `${delay || 0}s` }} />
      </div>
    </div>
  );
}

export interface PartyStatusProps {
  /** Every player in tonight's party, any length. */
  players: string[];
  /** one level 0–1 per connected mic */
  mics: number[];
  /** Mic colors for the connected mics */
  colors?: MicColor[];
  onParty?: () => void;
  className?: string;
}

/** Header status: avatar stack + player count, and a level bar per connected mic. */
export function PartyStatus({ players, mics, colors, onParty, className }: PartyStatusProps) {
  const shown = players.slice(0, 3);
  const more = players.length - shown.length;
  return (
    <div className={cx('ah-status', className)}>
      <button type="button" className="ah-status-chip ah-int" onClick={onParty} aria-label={`Party: ${players.length} players. Manage players`}>
        <span className="ah-stack">
          {shown.map((n, i) => <Avatar key={i} name={n} size="s" />)}
          {more > 0 ? <Avatar name="+" more={more} size="s" /> : null}
        </span>
        <span className="ah-status-text">
          <span className="ah-status-title">Party</span>
          <span className="ah-status-sub">{players.length + (players.length === 1 ? ' player' : ' players')}</span>
        </span>
      </button>
      <div className="ah-status-chip is-mics" role="status" aria-label={`${mics.length} microphones connected`}>
        <Icon name="mic" size={24} style={{ color: 'var(--ink-soft)' }} />
        <span className="ah-micbars" aria-hidden="true">
          {mics.map((lvl, i) => {
            const c = colors?.[i] ? micColor(colors[i]) : undefined;
            return <span key={i} style={{ height: Math.round(8 + clamp(lvl, 0, 1) * 20), background: c }} />;
          })}
        </span>
        <span className="ah-status-title">{mics.length + (mics.length === 1 ? ' mic' : ' mics')}</span>
      </div>
    </div>
  );
}

export interface MicStripItem {
  number: number;
  color?: MicColor;
  status: 'connected' | 'missing' | 'needs_identifying';
  level?: number;
}

export interface MicStripProps {
  /** One entry per configured mic */
  mics?: MicStripItem[];
  /** Live mic levels mapped by mic number (0-1) */
  levels?: Record<number, number>;
  /** Callback triggered on clicking the strip */
  onOpenMicCheck?: () => void;
  className?: string;
}

/**
 * MicStrip: One dot per configured mic, in mic-number order, in the mic's chosen color with its number on it.
 * Replaces the avatar stack in PartyStatus. Whole strip is one click target opening Mic check.
 */
export function MicStrip({ mics = [], levels = {}, onOpenMicCheck, className }: MicStripProps) {
  const count = mics.length;

  if (count === 0) {
    return (
      <div className={cx('ah-micstrip', className)}>
        <button
          type="button"
          tabIndex={-1}
          className="ah-micstrip-chip"
          onClick={onOpenMicCheck}
          aria-label="Set up mics"
        >
          <InputGlyph action="menu" size="s" decorative />
          <span>Set up mics</span>
        </button>
      </div>
    );
  }

  // Sizing rules from shell.md:
  // Up to 8 dots: full size 40 px.
  // 9 to 12 dots: shrink to fit 420 px (down to 28 px at 12 mics).
  // Beyond 12: size stays 28 px, strip grows left.
  const dotSize = count <= 8 ? 40 : count >= 12 ? 28 : Math.round(40 - ((count - 8) / 4) * 12);
  const fontSize = dotSize >= 36 ? 18 : dotSize >= 32 ? 16 : 14;
  const isOverflowing = count > 12;

  // Sort by mic number ascending
  const sorted = [...mics].sort((a, b) => a.number - b.number);

  return (
    <button
      type="button"
      tabIndex={-1}
      className={cx('ah-micstrip', isOverflowing && 'ah-micstrip-grow', className)}
      onClick={onOpenMicCheck}
      aria-label={`${count} microphone${count === 1 ? '' : 's'} configured. Open Mic check`}
      title="Mic check"
    >
      {sorted.map((m) => {
        const c = m.color ? micColor(m.color) : undefined;
        const level = m.level ?? levels[m.number];
        const hasLevel = typeof level === 'number' && level > 0 && m.status === 'connected';

        const ariaStatus =
          m.status === 'connected'
            ? `Mic ${m.number}, connected`
            : m.status === 'needs_identifying'
            ? `Mic ${m.number} needs identifying`
            : `Mic ${m.number} isn't connected`;

        return (
          <div key={m.number} className="ah-micdot-container">
            <span
              className={cx(
                'ah-micdot',
                m.status === 'connected' && 'ah-micdot-connected',
                m.status === 'missing' && 'ah-micdot-missing',
                m.status === 'needs_identifying' && 'ah-micdot-identifying'
              )}
              style={{
                width: dotSize,
                height: dotSize,
                fontSize,
                background: m.status !== 'missing' ? c : undefined,
                borderColor: m.status === 'missing' ? 'rgba(255, 255, 255, 0.4)' : undefined,
              }}
              aria-label={ariaStatus}
              role="img"
            >
              {m.number}
              {m.status === 'missing' && (
                <span className="ah-micdot-missing-cross" aria-hidden="true">
                  ✕
                </span>
              )}
            </span>
            {hasLevel && (
              <div className="ah-micdot-level-track" style={{ width: dotSize }}>
                <div
                  className="ah-micdot-level-fill"
                  style={{
                    width: `${Math.min(100, Math.max(0, level * 100))}%`,
                    background: c,
                  }}
                />
              </div>
            )}
          </div>
        );
      })}
    </button>
  );
}

export interface MicSlotProps {
  /** 'slot' (default) or 'add' variant */
  variant?: 'slot' | 'add';
  mic?: MicNumber;
  color?: MicColor;
  singer?: string | null;
  difficulty?: 'Easy' | 'Normal' | 'Hard' | string;
  level?: number;
  status?: 'connected' | 'missing' | 'needs_identifying';
  lifted?: boolean;
  dragging?: boolean;
  focused?: boolean;
  reduceMotion?: boolean;
  onSelect?: () => void;
  onRemove?: () => void;
  addTitle?: string;
  addSub?: string;
  className?: string;
  style?: CSSProperties;
}

/**
 * Get Ready mic slot. Shows mic color strip, MicTag, singer name ("Guest" for no name)
 * with chevron-down, difficulty and level meter. Shown on hover and focus: close button.
 * States: lifted, dragging, missing, needs-identifying, and variant="add".
 */
export function MicSlot({
  variant = 'slot',
  mic = 1,
  color,
  singer,
  difficulty = 'Normal',
  level = 0,
  status = 'connected',
  lifted,
  dragging,
  focused,
  reduceMotion,
  onSelect,
  onRemove,
  addTitle,
  addSub,
  className,
  style,
}: MicSlotProps) {
  if (variant === 'add') {
    return (
      <div
        className={cx(
          'ah-micslot',
          'is-add',
          'ah-int',
          focused && 'ah-focused',
          className,
        )}
        style={style}
        role="button"
        tabIndex={0}
        onClick={onSelect}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onSelect?.();
          }
        }}
      >
        <span className="ah-micslot-add-plus">
          <Icon name="plus" size={28} strokeWidth={2.6} />
        </span>
        <span className="ah-micslot-add-text">
          <b className="ah-micslot-add-title">{addTitle || 'Add a mic'}</b>
          <span className="ah-micslot-add-sub">
            {addSub || 'Pick it from the list; singing shows which one'}
          </span>
        </span>
      </div>
    );
  }

  const { settings } = useSettings();
  const prefersReduced =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const isReducedMotion = reduceMotion ?? (settings?.reduce_motion || prefersReduced);

  const c = color ? micColor(color) : mic ? micColor(MIC_COLORS[(mic - 1) % MIC_COLORS.length]) : undefined;
  const isMissing = status === 'missing';
  const isIdent = status === 'needs_identifying';
  const hasIssue = isMissing || isIdent;
  const singerDisplayName = singer && singer.trim() ? singer.trim() : 'Guest';
  const isGuest = !singer || !singer.trim();
  const lvl = clamp(level ?? 0, 0, 1);
  const diff = difficulty || 'Normal';

  return (
    <div
      className={cx(
        'ah-micslot',
        'ah-int',
        focused && 'ah-focused',
        lifted && 'is-lifted',
        dragging && 'is-dragging',
        isMissing && 'is-missing',
        isIdent && 'is-identifying',
        className,
      )}
      style={{
        '--mc': c,
        ...(lifted && isReducedMotion ? { transform: 'none' } : {}),
        ...style,
      } as CSSProperties}
      onClick={onSelect}
      role="button"
      tabIndex={0}
      aria-label={`Mic ${mic}, ${singerDisplayName}, ${diff}${hasIssue ? (isMissing ? ', not connected' : ', needs identifying') : ''}`}
    >
      <span className="ah-micslot-strip" aria-hidden="true" />
      {mic != null ? (
        <MicTag
          mic={mic}
          color={color}
          variant="number"
          status={status}
          size={56}
        />
      ) : null}
      <div className="ah-micslot-body">
        <div className="ah-micslot-name-row">
          <span className={cx('ah-micslot-name', isGuest && 'is-guest')}>
            {singerDisplayName}
          </span>
          <Icon name="down" size={26} />
        </div>
        <div className="ah-micslot-line">
          <span className="ah-micslot-diff">{diff}</span>
          {hasIssue ? (
            <div className="ah-micslot-notice" role="alert">
              <Icon name="warning" size={22} />
              <span>
                {isMissing
                  ? `Mic ${mic} isn’t connected — it won’t be scored`
                  : `Mic ${mic} needs identifying — it won’t be scored`}
              </span>
            </div>
          ) : (
            <div
              className="ah-micslot-level"
              role="meter"
              aria-label={`Mic ${mic} level`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(lvl * 100)}
            >
              <b
                className="ah-micslot-level-fill"
                style={{ width: `${Math.round(lvl * 100)}%` }}
              />
            </div>
          )}
        </div>
      </div>
      {!lifted && onRemove ? (
        <button
          type="button"
          className="ah-micslot-remove"
          onClick={(e) => {
            e.stopPropagation();
            onRemove();
          }}
          aria-label={`Remove Mic ${mic}`}
          title="Remove"
        >
          <Icon name="close" size={26} strokeWidth={2.4} />
        </button>
      ) : null}
    </div>
  );
}

