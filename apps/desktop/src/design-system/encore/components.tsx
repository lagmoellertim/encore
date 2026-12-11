import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { getGlyph, type GlyphAction } from '../lib';
import { useInputDevice } from '../../input';

/*
 * Encore's shared components (2026-11-14): glyphs, hints, icons, the marquee and the tab track. Glyphs take their
 * button names from the app's input mapping (getGlyph), so they follow the keyboard and every controller family.
 */

export function cx(...names: (string | false | null | undefined)[]): string {
  return names.filter(Boolean).join(' ');
}

type GlyphKind = 'ring' | 'filled' | 'small-box';

/** Face buttons draw as a ring; bumpers, triggers, system buttons and every key as a rounded box. */
const FACE = new Set(['A', 'B', 'X', 'Y', 'Cross', 'Circle', 'Square', 'Triangle']);

const LINES = <path d="M6 8h12M6 12h12M6 16h12" />;
/** Encore's own legends for the buttons that have no letter, on a 24 px grid like its other icons. */
const SYMBOLS: Record<string, ReactNode> = {
  Cross: <path d="M7 7l10 10M17 7 7 17" />,
  Circle: <circle cx="12" cy="12" r="6" />,
  Square: <rect x="6.5" y="6.5" width="11" height="11" rx="1" />,
  Triangle: <path d="M12 5.5 18.5 17h-13Z" />,
  Menu: LINES,
  Options: LINES,
  View: (
    <>
      <rect x="4.5" y="4.5" width="10" height="10" rx="2" />
      <rect x="9.5" y="9.5" width="10" height="10" rx="2" />
    </>
  ),
  Create: <path d="M12 15V5M8.5 8.5 12 5l3.5 3.5M6 12.5V18h12v-5.5" />,
  Plus: <path d="M12 6v12M6 12h12" />,
  Minus: <path d="M6 12h12" />,
};

/** The button names for these actions on the pad or keyboard used last, and that pad's family. */
export function useGlyphLabels(actions: GlyphAction[]): { labels: string[]; isKey: boolean } {
  const { glyphDevice, padFamily } = useInputDevice();
  return { labels: actions.map((a) => getGlyph(a, glyphDevice, padFamily)), isKey: glyphDevice === 'key' };
}

/**
 * A controller button for an action, as the pad or keyboard used last names it: a ring with the letter or shape for
 * face buttons, filled for the main action; a box for bumpers, triggers, system buttons and keys. Two actions (LB RB)
 * share one box.
 */
export function Glyph({
  action,
  kind = 'ring',
  onSong,
  className,
}: {
  action: GlyphAction | GlyphAction[];
  kind?: GlyphKind;
  onSong?: boolean;
  className?: string;
}) {
  const { labels, isKey } = useGlyphLabels(Array.isArray(action) ? action : [action]);
  const single = labels.length === 1 ? labels[0] : null;
  const face = !isKey && single !== null && FACE.has(single);
  const symbol = !isKey && single !== null ? SYMBOLS[single] : undefined;
  return (
    <span
      className={cx(
        'enc-glyph',
        face ? kind === 'filled' && 'is-filled' : kind === 'small-box' ? 'is-small-box' : 'is-box',
        !face && kind === 'filled' && 'is-filled',
        onSong && 'on-song',
        className
      )}
      data-glyph={labels.join(' ')}
      data-device={isKey ? 'key' : 'pad'}
      aria-hidden="true"
    >
      {symbol ? (
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.4"
          strokeLinecap="round"
          strokeLinejoin="round"
        >
          {symbol}
        </svg>
      ) : (
        labels.join(' ')
      )}
    </span>
  );
}

/** One entry of a hint bar (HintBar): a label and the action, or actions, it names. */
export interface Hint {
  label: string;
  action?: GlyphAction;
  /** Several glyphs for one hint, e.g. jumpPrev and jumpNext. */
  actions?: GlyphAction[];
  onClick?: () => void;
}

export function Hint({ action, label, main }: { action: GlyphAction | GlyphAction[]; label: string; main?: boolean }) {
  return (
    <span className={cx('enc-hint', main && 'is-main')}>
      <Glyph action={action} kind={main ? 'filled' : 'ring'} />
      {label}
    </span>
  );
}

export function SearchIcon({ size = 20, color = 'currentColor' }: { size?: number; color?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      aria-hidden="true"
      fill="none"
      stroke={color}
      strokeWidth="2.4"
      strokeLinecap="round"
    >
      <circle cx="10.5" cy="10.5" r="6.5" />
      <path d="m15.5 15.5 5 5" />
    </svg>
  );
}

export function SortIcon() {
  return (
    <svg
      width="14"
      height="12"
      viewBox="0 0 14 12"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <path d="M1 1h12M1 6h12M1 11h12" />
    </svg>
  );
}

export function HeartIcon({ filled, color, size = 22 }: { filled: boolean; color: string; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      aria-hidden="true"
      style={{ fill: filled ? color : 'none', stroke: color }}
    >
      {/* A 2 px line at any size, like the glyph rings and button outlines beside it */}
      <path
        d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z"
        strokeWidth={(2 * 24) / size}
        strokeLinejoin="round"
        strokeLinecap="round"
      />
    </svg>
  );
}

/** Scrolling speed for text too long to fit, in px per second at 1920×1080. */
const MARQUEE_SPEED = 45;
const MARQUEE_HOLD_START = 2000;
const MARQUEE_HOLD_END = 1500;

/**
 * Text that is too long for its line: it rests at the start, slowly scrolls until the end shows, rests, scrolls back,
 * and repeats, as a music player does with long titles. Text that fits stays put. When `active` is false, or the
 * screen is held still (Reduce motion, a canvas frame), long text ends in an ellipsis instead.
 */
export function Marquee({
  children,
  active = true,
  className,
}: {
  children: string;
  active?: boolean;
  className?: string;
}) {
  const box = useRef<HTMLSpanElement | null>(null);
  const text = useRef<HTMLSpanElement | null>(null);

  useLayoutEffect(() => {
    const el = box.current;
    const inner = text.current;
    if (!el || !inner) return;
    let anim: Animation | null = null;
    const still = () =>
      typeof document !== 'undefined' &&
      (document.getElementById('capture-no-motion') != null ||
        document.body?.classList.contains('is-still') ||
        document.documentElement?.classList.contains('is-still') ||
        el.closest('.is-still, .enc-reduce-motion') != null ||
        (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false));
    const run = () => {
      anim?.cancel();
      anim = null;
      el.classList.remove('is-moving');
      if (!active || still()) return;
      el.classList.add('is-moving');
      // Layout px, not screen px: the screen may be scaled to fit the window.
      const dist = inner.offsetWidth - el.clientWidth;
      if (dist <= 1) {
        el.classList.remove('is-moving');
        return;
      }
      const move = (dist / MARQUEE_SPEED) * 1000;
      const total = MARQUEE_HOLD_START + move + MARQUEE_HOLD_END + move;
      const at = (ms: number) => ms / total;
      const end = `translateX(${-dist}px)`;
      anim = inner.animate(
        [
          { transform: 'translateX(0)', offset: 0 },
          { transform: 'translateX(0)', offset: at(MARQUEE_HOLD_START), easing: 'ease-in-out' },
          { transform: end, offset: at(MARQUEE_HOLD_START + move) },
          { transform: end, offset: at(MARQUEE_HOLD_START + move + MARQUEE_HOLD_END), easing: 'ease-in-out' },
          { transform: 'translateX(0)', offset: 1 },
        ],
        { duration: total, iterations: Infinity }
      );
    };
    run();
    const ro = new ResizeObserver(run);
    ro.observe(el);
    return () => {
      ro.disconnect();
      anim?.cancel();
    };
  }, [children, active]);

  return (
    <span ref={box} className={cx('enc-marquee', className)}>
      <span ref={text} className="enc-marquee-text">
        {children}
      </span>
    </span>
  );
}

/**
 * A row of tabs on a dark pill track. The chosen tab sits on an ivory pill that slides to a newly chosen tab. The
 * pill is an ivory copy of the whole row in dark text, shown only inside the pill's shape, so while it slides each
 * label is dark exactly where the pill covers it: half a word can be dark and half light. `active` null shows no pill
 * (nothing on the track is chosen, as while searching).
 */
export interface TabTrackLead {
  /** Its key in `active` and `onPick`; keep it apart from the tab names. */
  key: string;
  /** What it shows (an icon); drawn again in the pill, so it should take `currentColor`. */
  content: ReactNode;
  label: string;
}

/**
 * A row of tabs and the ivory pill under the chosen one, sliding between them. `lead` puts a first tab before the
 * names (the Library's search), so the pill slides there too rather than a second highlight fading in.
 */
export function TabTrack({
  tabs,
  active,
  onPick,
  lead,
}: {
  tabs: string[];
  active: string | null;
  onPick: (tab: string) => void;
  lead?: TabTrackLead;
}) {
  const track = useRef<HTMLDivElement | null>(null);
  const pill = useRef<HTMLDivElement | null>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());

  useLayoutEffect(() => {
    const el = track.current;
    const p = pill.current;
    if (!el || !p) return;
    const place = () => {
      const b = active ? buttons.current.get(active) : undefined;
      if (!b) {
        p.style.opacity = '0';
        return;
      }
      const right = el.clientWidth - (b.offsetLeft + b.offsetWidth);
      p.style.opacity = '1';
      p.style.clipPath = `inset(${b.offsetTop}px ${right}px ${el.clientHeight - b.offsetTop - b.offsetHeight}px ${b.offsetLeft}px round ${b.offsetHeight / 2}px)`;
    };
    place();
    // Slide only after the first placement, so the pill doesn't fly in when the screen opens.
    const ready = requestAnimationFrame(() => p.classList.add('is-ready'));
    const ro = new ResizeObserver(place);
    ro.observe(el);
    void document.fonts?.ready.then(place);
    return () => {
      cancelAnimationFrame(ready);
      ro.disconnect();
    };
  }, [active, tabs, lead?.key]);

  return (
    <div ref={track} className="enc-track">
      {lead ? (
        <button
          ref={(b) => {
            if (b) buttons.current.set(lead.key, b);
            else buttons.current.delete(lead.key);
          }}
          type="button"
          className="enc-btn enc-tab is-lead"
          aria-label={lead.label}
          aria-current={lead.key === active ? 'true' : undefined}
          onClick={() => onPick(lead.key)}
        >
          {lead.content}
        </button>
      ) : null}
      {tabs.map((t) => (
        <button
          key={t}
          ref={(b) => {
            if (b) buttons.current.set(t, b);
            else buttons.current.delete(t);
          }}
          type="button"
          className="enc-btn enc-tab"
          aria-current={t === active ? 'true' : undefined}
          onClick={() => onPick(t)}
        >
          {t}
        </button>
      ))}
      <div ref={pill} className="enc-track-pill" aria-hidden="true">
        {lead ? <span className="enc-tab is-lead">{lead.content}</span> : null}
        {tabs.map((t) => (
          <span key={t} className="enc-tab">
            {t}
          </span>
        ))}
      </div>
    </div>
  );
}
