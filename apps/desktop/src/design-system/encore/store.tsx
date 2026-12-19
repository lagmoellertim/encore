import { Children, forwardRef, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
import { cx, Glyph, Marquee } from './components';
import { Icon } from './icons';
import { cardColor, minutes } from './song';
import './store.css';

/*
 * Encore's parts for Get Songs:
 * StoreTile, StoreShelf, SeeAllTile, StoreCard, JobRow, Stars, StateBadge, NoCover.
 */

/**
 * Row cover with initial letter fallback if cover is missing or fails to load. A cover that failed is
 * remembered by its address, so the cached copy that comes after a source's web address still shows.
 */
export function RowCover({ cover, title, className }: { cover?: string | null; title: string; className?: string }) {
  const [failedCover, setFailedCover] = useState<string | null>(null);
  if (cover && failedCover !== cover) {
    return <img src={cover} alt="" onError={() => setFailedCover(cover)} className={className} />;
  }
  return <NoCover title={title} className={cx('encl-result-nocover', className)} />;
}

/** Five stars from a 0–1 rating. */
export interface StarsProps {
  rating: number;
  size?: number;
  className?: string;
}

export function Stars({ rating, size = 18, className }: StarsProps) {
  const n = Math.round(rating * 5);
  return (
    <span className={cx('enck-stars gs-stars', className)} role="img" aria-label={`Rated ${n} of 5`}>
      {[1, 2, 3, 4, 5].map((k) => (
        <Icon
          key={k}
          name="star"
          size={size}
          filled={k <= n}
          strokeWidth={2.2}
          className={k <= n ? 'is-on' : undefined}
        />
      ))}
    </span>
  );
}

/** A cover's place when the source gives none: the title's first letter on a quiet tile. */
export function NoCover({ title, className }: { title: string; className?: string }) {
  const initial = title.trim().charAt(0).toUpperCase();
  return (
    <span className={cx('enck-nocover gs-nocover', className)} aria-hidden="true">
      {initial}
    </span>
  );
}

export type StoreBadgeState =
  | 'idle'
  | 'get'
  | 'in_library'
  | 'sing'
  | 'waiting'
  | 'failed'
  | 'retry'
  | 'getting'
  | 'running'
  | { kind: 'idle' | 'get' }
  | { kind: 'in_library' | 'sing' }
  | { kind: 'waiting' }
  | { kind: 'failed' | 'retry'; message?: string }
  | { kind: 'getting' | 'running'; step?: string; fraction?: number };

/** State pill on a cover: In library, Waiting, or Failed. */
export function StateBadge({ state, className }: { state?: StoreBadgeState; className?: string }) {
  const kind = typeof state === 'object' && state !== null ? state.kind : state;
  if (kind === 'sing' || kind === 'in_library') {
    return (
      <span className={cx('enck-badge gs-badge is-in', className)}>
        <Icon name="check" size={16} strokeWidth={3} />
        In library
      </span>
    );
  }
  if (kind === 'waiting') {
    return <span className={cx('enck-badge gs-badge', className)}>Waiting</span>;
  }
  if (kind === 'retry' || kind === 'failed') {
    return (
      <span className={cx('enck-badge gs-badge is-failed', className)}>
        <Icon name="warning" size={16} strokeWidth={2.6} />
        Failed
      </span>
    );
  }
  return null;
}

export type StoreTileState = StoreBadgeState;

export interface StoreTileProps {
  title?: string;
  artist?: string;
  cover?: string | null;
  color?: string;
  source?: string;
  state?: StoreTileState;
  progress?: number;
  step?: string;
  loading?: boolean;
  selected?: boolean;
  on?: boolean;
  focused?: boolean;
  onClick?: () => void;
  onHover?: () => void;
  className?: string;
  style?: CSSProperties;
  song?: {
    id?: string;
    title: string;
    artist: string;
    cover?: string | null;
    color?: string;
    sourceName?: string;
    sourceId?: string;
    inLibrary?: boolean;
  } | null;
}

/** Cover tile on Discover or See all: cover, state badge, progress foot, or letter fallback. */
export function StoreTile(props: StoreTileProps) {
  const song = props.song;
  const isLoading = props.loading || (!props.title && !song);

  if (isLoading) {
    return (
      <span className={cx('encl-tile is-loading enck-tile gs-tile', props.className)} aria-hidden="true">
        <span className="encl-art" />
        <span className="enck-skel gs-skel" />
      </span>
    );
  }

  const title = props.title ?? song?.title ?? '';
  const artist = props.artist ?? song?.artist ?? '';
  const cover = props.cover !== undefined ? props.cover : song?.cover;
  const color = props.color ?? song?.color;
  const source = props.source ?? song?.sourceName ?? song?.sourceId;
  const isSelected = props.selected ?? props.on ?? false;

  const rawState = props.state ?? (song?.inLibrary ? 'in_library' : undefined);
  const kind = typeof rawState === 'object' && rawState !== null ? rawState.kind : rawState;
  const fraction =
    typeof rawState === 'object' && rawState !== null && 'fraction' in rawState ? rawState.fraction : props.progress;
  const stepName = typeof rawState === 'object' && rawState !== null && 'step' in rawState ? rawState.step : props.step;

  const isGetting =
    kind === 'getting' || kind === 'running' || (props.progress !== undefined && props.progress > 0 && !kind);
  const progressPct = Math.round((fraction ?? 0) * 100);

  return (
    <button
      type="button"
      className={cx('enc-btn encl-tile enck-tile gs-tile', isSelected && 'is-on', props.className)}
      style={{ '--song': color ? cardColor(color) : undefined, ...props.style } as CSSProperties}
      {...(props.focused ? { 'data-focus': '' } : {})}
      aria-label={`${title} by ${artist}`}
      onClick={props.onClick}
      onMouseEnter={props.onHover}
    >
      <span className="enck-art-wrap gs-art-wrap">
        {cover ? <img className="encl-art" src={cover} alt="" /> : <NoCover title={title} className="encl-art" />}
        <StateBadge state={rawState} />
        {isGetting ? (
          <span
            className="enck-tile-progress gs-tile-progress"
            aria-label={stepName ? `${stepName} ${progressPct}%` : `${progressPct}%`}
          >
            <i style={{ width: `${Math.max(4, (fraction ?? 0) * 100)}%` }} />
          </span>
        ) : null}
      </span>
      <span className="encl-tile-text">
        <span className="encl-tile-title">
          <Marquee active={isSelected}>{title}</Marquee>
        </span>
        <span className="encl-tile-artist">
          <Marquee active={isSelected}>{source ? `${artist} · ${source}` : artist}</Marquee>
        </span>
      </span>
    </button>
  );
}

export interface SeeAllTileProps {
  label?: string;
  sub?: string;
  total?: number;
  selected?: boolean;
  on?: boolean;
  focused?: boolean;
  onClick?: () => void;
  onHover?: () => void;
  className?: string;
  style?: CSSProperties;
}

/** Dashed tile at the end of a shelf row that opens See all. */
export function SeeAllTile({
  label = 'See all',
  sub,
  total,
  selected,
  on,
  focused,
  onClick,
  onHover,
  className,
  style,
}: SeeAllTileProps) {
  const isSelected = selected ?? on ?? false;
  const subtitle = sub ?? (total != null ? `${total.toLocaleString('en')} songs` : 'More songs');
  return (
    <button
      type="button"
      className={cx('enc-btn encl-tile enck-tile enck-seeall gs-tile gs-seeall', isSelected && 'is-on', className)}
      style={style}
      {...(focused ? { 'data-focus': '' } : {})}
      onClick={onClick}
      onMouseEnter={onHover}
    >
      <span className="encl-art enck-seeall-art gs-seeall-art">
        <Icon name="forward" size={40} strokeWidth={2.4} />
        <span>{label}</span>
      </span>
      <span className="encl-tile-text">
        <span className="encl-tile-title">{subtitle}</span>
      </span>
    </button>
  );
}

export interface StoreShelfProps {
  title: string;
  why?: string;
  sources?: string[];
  total?: number;
  loading?: boolean;
  empty?: boolean;
  emptyMessage?: string;
  current?: boolean;
  cols?: number;
  focusedIndex?: number;
  showSeeAll?: boolean;
  seeAllLabel?: string;
  seeAllTotal?: string;
  onSeeAll?: () => void;
  onHoverSeeAll?: () => void;
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  still?: boolean;
}

/** One shelf on Discover: heading line, sideways scrolling row of covers ending in a See all tile. */
export const StoreShelf = forwardRef<HTMLDivElement, StoreShelfProps>(function StoreShelf(
  {
    title,
    why,
    sources,
    total,
    loading,
    empty,
    emptyMessage,
    current,
    cols = 7,
    focusedIndex,
    showSeeAll = true,
    seeAllLabel,
    seeAllTotal,
    onSeeAll,
    onHoverSeeAll,
    children,
    className,
    style,
    still,
  },
  ref
) {
  const trackRef = useRef<HTMLDivElement | null>(null);

  useLayoutEffect(() => {
    if (focusedIndex == null || focusedIndex < 0) return;
    const track = trackRef.current;
    if (!track) return;
    const tile = track.children[focusedIndex] as HTMLElement | undefined;
    if (!tile) return;
    const left = tile.offsetLeft - track.offsetLeft;
    const right = left + tile.offsetWidth;
    const w = track.clientWidth;
    const pitch = tile.offsetWidth + 20;
    const behavior: ScrollBehavior = still ? 'instant' : 'smooth';
    if (right > track.scrollLeft + w - pitch * 0.5) {
      track.scrollTo({ left: right - w + pitch * 0.5, behavior });
    } else if (left < track.scrollLeft + pitch * 0.5) {
      track.scrollTo({ left: Math.max(0, left - pitch * 0.5), behavior });
    }
  }, [focusedIndex, still]);

  const multiSources = sources && sources.length > 1;
  const childrenCount = Children.count(children);
  const isSeeAllFocused = current && focusedIndex != null && focusedIndex === childrenCount;

  return (
    <div
      ref={ref}
      className={cx('enck-shelf gs-row', current && 'is-current', className)}
      style={{ '--enck-cols': cols, ...style } as CSSProperties}
    >
      <div className="enck-shelf-head gs-row-head">
        <h3>{title}</h3>
        {why ? <span className="enck-shelf-why gs-row-why">{why}</span> : null}
        {multiSources && !why
          ? sources.map((s) => (
              <span key={s} className="enck-shelf-source gs-row-source">
                {s}
              </span>
            ))
          : null}
        <span style={{ flex: 1 }} />
        {loading || total == null ? null : (
          <span className="enck-shelf-count gs-row-count">{total.toLocaleString('en')} songs</span>
        )}
      </div>

      {!loading && empty ? (
        <div className="enck-shelf-error gs-row-error">
          {emptyMessage ?? 'Nothing here right now. The sources are asked again when you come back.'}
        </div>
      ) : (
        <div className="enck-shelf-track gs-row-track" ref={trackRef}>
          {children}
          {!loading && showSeeAll && onSeeAll ? (
            <SeeAllTile
              label={seeAllLabel}
              sub={seeAllTotal}
              total={total}
              selected={isSeeAllFocused}
              focused={isSeeAllFocused}
              onClick={onSeeAll}
              onHover={onHoverSeeAll}
            />
          ) : null}
        </div>
      )}
    </div>
  );
});

export type StoreCardPrimaryState =
  | 'get'
  | 'sing'
  | 'waiting'
  | 'retry'
  | 'running'
  | 'getting'
  | { kind: 'get' }
  | { kind: 'sing' }
  | { kind: 'waiting' }
  | { kind: 'running' | 'getting'; step: string; fraction: number }
  | { kind: 'retry'; message?: string };

export interface StoreCardProps {
  title?: string;
  artist?: string;
  cover?: string | null;
  color?: string;
  sourceName?: string;
  genre?: string;
  year?: number;
  durationMs?: number;
  languages?: string[];
  edition?: string;
  goldenNotes?: boolean;
  duet?: boolean;
  hasVideo?: boolean;
  rating?: number;
  views?: number;
  creator?: string;
  versions?: number;
  previewing?: boolean;
  still?: boolean;
  primary?: StoreCardPrimaryState;
  primaryStep?: string;
  primaryFraction?: number;
  errorMessage?: string;
  onPrimary?: () => void;
  onVersions?: () => void;
  onArtist?: () => void;
  className?: string;
  style?: CSSProperties;
  song?: {
    id?: string;
    title: string;
    artist: string;
    cover?: string | null;
    color?: string;
    sourceName?: string;
    sourceId?: string;
    genre?: string;
    year?: number;
    durationMs?: number;
    languages?: string[];
    edition?: string;
    goldenNotes?: boolean;
    duet?: boolean;
    hasVideo?: boolean;
    rating?: number;
    views?: number;
    creator?: string;
    versions?: number;
    inLibrary?: boolean;
  } | null;
}

const PRIMARY_LABEL: Record<string, string> = {
  get: 'Get',
  sing: 'Sing',
  waiting: 'Waiting',
  running: 'Getting',
  getting: 'Getting',
  retry: 'Retry',
};

function factsOf(data: {
  rating?: number;
  views?: number;
  creator?: string;
  versions?: number;
}): { label: string; value: ReactNode }[] {
  const out: { label: string; value: ReactNode }[] = [];
  if (data.rating != null) out.push({ label: 'Rating', value: <Stars rating={data.rating} /> });
  if (data.views != null) out.push({ label: 'Views', value: data.views.toLocaleString('en') });
  if (data.creator)
    out.push({ label: 'Charted by', value: <span className="enck-fact-text gs-fact-text">{data.creator}</span> });
  if ((data.versions ?? 1) > 1) out.push({ label: 'Versions', value: data.versions });
  return out.slice(0, 3);
}

/** The focused song card on Get Songs, built from the fields a song has. */
export function StoreCard(props: StoreCardProps) {
  const song = props.song;
  const title = props.title ?? song?.title ?? '';
  const artist = props.artist ?? song?.artist ?? '';
  const cover = props.cover !== undefined ? props.cover : song?.cover;
  const color = props.color ?? song?.color ?? '#211D1A';
  const sourceName = props.sourceName ?? song?.sourceName ?? song?.sourceId;
  const genre = props.genre ?? song?.genre;
  const year = props.year ?? song?.year;
  const durationMs = props.durationMs ?? song?.durationMs;
  const languages = props.languages ?? song?.languages;
  const edition = props.edition ?? song?.edition;
  const goldenNotes = props.goldenNotes ?? song?.goldenNotes;
  const duet = props.duet ?? song?.duet;
  const hasVideo = props.hasVideo ?? song?.hasVideo;
  const rating = props.rating ?? song?.rating;
  const views = props.views ?? song?.views;
  const creator = props.creator ?? song?.creator;
  const versions = props.versions ?? song?.versions ?? 1;
  const previewing = props.previewing ?? false;

  const rawPrimary = props.primary ?? (song?.inLibrary ? 'sing' : 'get');
  const primaryKind = typeof rawPrimary === 'object' && rawPrimary !== null ? rawPrimary.kind : rawPrimary;
  const step =
    typeof rawPrimary === 'object' && rawPrimary !== null && 'step' in rawPrimary
      ? rawPrimary.step
      : (props.primaryStep ?? 'Getting');
  const fraction =
    typeof rawPrimary === 'object' && rawPrimary !== null && 'fraction' in rawPrimary
      ? rawPrimary.fraction
      : (props.primaryFraction ?? 0);
  const errorMsg =
    typeof rawPrimary === 'object' && rawPrimary !== null && 'message' in rawPrimary
      ? rawPrimary.message
      : props.errorMessage;

  const meta = [genre, year, durationMs ? minutes(durationMs) : null].filter(Boolean);
  const chips = [
    ...(languages ?? []),
    edition,
    goldenNotes ? 'Golden notes' : null,
    duet === true ? 'Duet' : duet === false ? 'Solo' : null,
    hasVideo ? 'Video' : null,
  ].filter((c): c is string => !!c);

  const facts = factsOf({ rating, views, creator, versions });

  const later = durationMs == null && duet == null && primaryKind !== 'sing';
  const isRunning = primaryKind === 'running' || primaryKind === 'getting';
  const isWaiting = primaryKind === 'waiting';

  const [failedCover, setFailedCover] = useState<string | null>(null);
  const showCover = Boolean(cover && failedCover !== cover);
  const still = props.still ?? false;

  return (
    <aside
      className={cx('encl-card enck-card gs-card', props.className)}
      style={{ '--song': cardColor(color), ...props.style } as CSSProperties}
      aria-label="Selected song"
    >
      <div className="encl-cover enck-cover gs-cover">
        {showCover ? (
          <img src={cover!} alt="" onError={() => setFailedCover(cover!)} />
        ) : (
          <NoCover title={title} className="encl-cover-none" />
        )}
        {sourceName ? <span className="enck-source-tag gs-source-tag">{sourceName}</span> : null}
        {previewing ? (
          <div className="encl-previewing">
            <span className="encl-eq" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
            Previewing
          </div>
        ) : null}
      </div>

      <div className="encl-meta">
        {meta.length ? (
          <div className="encl-meta-line">
            {meta.map((m, i) => (
              <span key={i}>
                {i > 0 ? <span aria-hidden="true">·&nbsp;&nbsp;</span> : null}
                {m}
              </span>
            ))}
          </div>
        ) : null}
        <h1 className="encl-title" data-card-title>
          <Marquee key={title} active={!still}>
            {title}
          </Marquee>
        </h1>
        {props.onArtist ? (
          <button
            type="button"
            className="enc-btn encl-artist gs-artist"
            onClick={props.onArtist}
            aria-label={`Explore ${artist}`}
          >
            <Marquee key={artist} active={!still}>
              {artist}
            </Marquee>
          </button>
        ) : (
          <div className="encl-artist">
            <Marquee key={artist} active={!still}>
              {artist}
            </Marquee>
          </div>
        )}
      </div>

      {chips.length ? (
        <div className="enck-card-chips gs-chips">
          {chips.map((f) => (
            <span key={f}>{f}</span>
          ))}
        </div>
      ) : null}

      {facts.length ? (
        <dl className="encl-facts">
          {facts.map((f) => (
            <div key={f.label}>
              <dt>{f.label}</dt>
              <dd>{f.value}</dd>
            </div>
          ))}
        </dl>
      ) : null}

      {later ? (
        <p className="enck-card-later gs-card-later">Length and duet parts show once the song is in your library.</p>
      ) : null}
      {primaryKind === 'retry' && errorMsg ? <div className="enck-card-error gs-card-error">{errorMsg}</div> : null}

      <div className="encl-actions">
        <button
          type="button"
          className={cx('enc-btn encl-sing enck-primary gs-primary', `is-${primaryKind}`)}
          onClick={props.onPrimary}
        >
          {isRunning ? (
            <i
              className="enck-primary-fill gs-primary-fill"
              style={{ width: `${fraction * 100}%` }}
              aria-hidden="true"
            />
          ) : null}
          {isRunning || isWaiting ? (
            <span className="enck-primary-spin gs-primary-spin" aria-hidden="true">
              <Icon name="download" size={22} strokeWidth={2.6} />
            </span>
          ) : (
            <Glyph action="confirm" className="encl-sing-badge" />
          )}
          {/* While the song waits or comes in, the button cancels; the step beside it says where it is */}
          <span className="enck-primary-label gs-primary-label">
            {isRunning || isWaiting ? 'Cancel' : (PRIMARY_LABEL[primaryKind] ?? 'Get')}
          </span>
          {isRunning ? (
            <span className="enck-primary-pct gs-primary-pct">
              {step} {Math.round(fraction * 100)}%
            </span>
          ) : isWaiting ? (
            <span className="enck-primary-pct gs-primary-pct">Waiting</span>
          ) : null}
        </button>
        {versions > 1 ? (
          <button
            type="button"
            className="enc-btn encl-fav"
            onClick={props.onVersions}
            aria-label={`${versions} versions`}
          >
            <Glyph action="secondary" onSong />
            Versions
          </button>
        ) : null}
      </div>
    </aside>
  );
}

export interface JobRowProps {
  title?: string;
  artist?: string;
  source?: string;
  cover?: string | null;
  color?: string;
  state?: 'waiting' | 'running' | 'done' | 'failed';
  step?: string;
  fraction?: number;
  message?: string;
  warnings?: string[];
  focused?: boolean;
  selected?: boolean;
  on?: boolean;
  onClick?: () => void;
  onHover?: () => void;
  className?: string;
  style?: CSSProperties;
  job?: {
    resultId?: string;
    state: 'waiting' | 'running' | 'done' | 'failed';
    step: string;
    fraction?: number;
    message?: string;
    warnings?: string[];
  };
  song?: {
    id?: string;
    title: string;
    artist: string;
    cover?: string | null;
    color?: string;
    sourceName?: string;
    sourceId?: string;
  };
}

/** "Step: message" on one line, without the step twice when the message already starts with it. */
export function failureText(step: string | undefined, message: string | undefined): string {
  const one = (message ?? 'failed').replace(/\s+/g, ' ').trim();
  if (!step) return one;
  const stepLower = step.toLowerCase();
  let rest = one;
  while (rest.toLowerCase().startsWith(`${stepLower}: `)) rest = rest.slice(step.length + 2);
  return `${step}: ${rest}`;
}

/** One 80 px row in the Downloads queue with step, progress bar, or finished/failed status. */
export function JobRow(props: JobRowProps) {
  const title = props.title ?? props.song?.title ?? '';
  const artist = props.artist ?? props.song?.artist ?? '';
  const source = props.source ?? props.song?.sourceName ?? props.song?.sourceId;
  const cover = props.cover !== undefined ? props.cover : props.song?.cover;
  const color = props.color ?? props.song?.color;
  const state = props.state ?? props.job?.state ?? 'waiting';
  const step = props.step ?? props.job?.step ?? '';
  const fraction = props.fraction ?? props.job?.fraction;
  const message = props.message ?? props.job?.message;
  const warnings = props.warnings ?? props.job?.warnings;
  const isSelected = props.selected ?? props.on ?? false;

  return (
    <button
      type="button"
      className={cx('enc-btn encl-result enck-job gs-job', isSelected && 'is-on', `is-${state}`, props.className)}
      style={{ '--song-of-row': color ? cardColor(color) : undefined, ...props.style } as CSSProperties}
      {...(props.focused ? { 'data-focus': '' } : {})}
      onClick={props.onClick}
      onMouseEnter={props.onHover}
    >
      <RowCover cover={cover} title={title} />
      <span className="encl-result-text">
        <span className="encl-result-title">{title}</span>
        <span className="encl-result-sub">{source ? `${artist} · ${source}` : artist}</span>
      </span>
      <span className="enck-job-state gs-job-state">
        {state === 'running' ? (
          <>
            <span className="enck-job-step gs-job-step">
              {step} <b>{Math.round((fraction ?? 0) * 100)}%</b>
            </span>
            <span className="enck-job-bar gs-job-bar">
              <i style={{ width: `${Math.max(3, (fraction ?? 0) * 100)}%` }} />
            </span>
          </>
        ) : state === 'waiting' ? (
          <span className="enck-job-step gs-job-step">Waiting for a free slot</span>
        ) : state === 'failed' ? (
          <span className="enck-job-step gs-job-step is-failed" title={failureText(step, message)}>
            <Icon name="warning" size={18} />
            <span className="enck-job-msg">{failureText(step, message)}</span>
          </span>
        ) : (
          <span className="enck-job-step gs-job-step is-done">
            <Icon name="check" size={18} strokeWidth={3} />
            In library{warnings?.length ? ` · ${warnings.join(', ')}` : ''}
          </span>
        )}
      </span>
    </button>
  );
}
