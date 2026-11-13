import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';

/** Keeps focus and pointer on the bar, so the arrow keys and the pad keep driving the frame. */
export const noFocus = {
  tabIndex: -1,
  onMouseDown: (e: React.MouseEvent) => e.preventDefault(),
};

/** How long a popover takes to open and to close. None under reduced motion. */
const MENU_MS = 120;

export interface MenuState {
  /** The id of the menu that is open, if any. One menu at a time. */
  openId: string | null;
  setOpenId: (id: string | null) => void;
  reduceMotion: boolean;
}

export const MenuContext = createContext<MenuState>({ openId: null, setOpenId: () => {}, reduceMotion: false });

/**
 * Holds which menu is open for the whole workbench, so the bar's menus and the menus a mode puts into the bar
 * (the flow's, through a portal) share it. A menu closes when `resetKey` changes, e.g. on a change of mode.
 */
export function MenuProvider({ reduceMotion, resetKey, children }: { reduceMotion: boolean; resetKey: string; children: ReactNode }) {
  const [openId, setOpenId] = useState<string | null>(null);
  useEffect(() => setOpenId(null), [resetKey]);
  const value = useMemo<MenuState>(() => ({ openId, setOpenId, reduceMotion }), [openId, reduceMotion]);
  return <MenuContext.Provider value={value}>{children}</MenuContext.Provider>;
}

export interface TopMenuProps {
  id: string;
  label: string;
  /** The current value, shown after the label as "Label: value". */
  value?: string;
  /** The value differs from its default: a small lime dot. */
  changed?: boolean;
  disabled?: boolean;
  /** Wide popover, for the knobs. */
  wide?: boolean;
  /** Opens to the left of its button, for menus at the right edge of the bar. */
  end?: boolean;
  /** The popover's content. A function gets a close callback, which items call after a pick. */
  children: ReactNode | ((close: () => void) => ReactNode);
}

/**
 * One menu of the top bar: a text button with a chevron, and a popover below it. Esc or a click outside closes it.
 * Every menu of the bar is one of these, so they all look and behave the same.
 */
export function TopMenu({ id, label, value, changed, disabled, wide, end, children }: TopMenuProps) {
  const { openId, setOpenId, reduceMotion } = useContext(MenuContext);
  const open = openId === id && !disabled;
  // A closing popover stays mounted for MENU_MS, so it animates out.
  const [mounted, setMounted] = useState(false);
  useEffect(() => {
    if (open) {
      setMounted(true);
      return;
    }
    if (reduceMotion) {
      setMounted(false);
      return;
    }
    const timer = window.setTimeout(() => setMounted(false), MENU_MS);
    return () => window.clearTimeout(timer);
  }, [open, reduceMotion]);

  // Esc and a pointer press outside the menu close it. Esc is caught here, so the frame never sees it while a menu is open.
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const root = document.getElementById(`wb-menu-${id}`);
      if (!root?.contains(e.target as Node)) setOpenId(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopImmediatePropagation();
      setOpenId(null);
    };
    window.addEventListener('pointerdown', onDown, true);
    window.addEventListener('keydown', onKey, true);
    return () => {
      window.removeEventListener('pointerdown', onDown, true);
      window.removeEventListener('keydown', onKey, true);
    };
  }, [open, id, setOpenId]);

  const close = () => setOpenId(null);
  const popClass = ['wb-top-pop', open ? '' : 'is-closing', wide ? 'is-wide' : '', end ? 'is-end' : ''].filter(Boolean).join(' ');
  return (
    <div id={`wb-menu-${id}`} className="wb-top-item">
      <button
        type="button"
        {...noFocus}
        className={open ? 'wb-top-btn on' : 'wb-top-btn'}
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => setOpenId(open ? null : id)}
      >
        <span>
          {label}
          {value !== undefined ? (
            <>
              : <span className="wb-top-value">{value}</span>
            </>
          ) : null}
        </span>
        {changed ? <span className="wb-top-dot" role="img" aria-label="Changed from the default" /> : null}
        <span className="wb-top-chev" aria-hidden="true">▾</span>
      </button>
      {mounted ? (
        <div className={popClass} role="dialog" aria-label={label}>
          {typeof children === 'function' ? children(close) : children}
        </div>
      ) : null}
    </div>
  );
}

export function MenuSection({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="wb-top-section">
      <h3>{title}</h3>
      {children}
    </section>
  );
}

/** One option of a list: a check on the chosen one, and an optional short description under it. */
export function MenuOption({
  selected,
  description,
  onPick,
  children,
}: {
  selected: boolean;
  description?: string;
  onPick: () => void;
  children: ReactNode;
}) {
  return (
    <button type="button" {...noFocus} role="menuitemradio" aria-checked={selected} className={selected ? 'wb-top-opt is-on' : 'wb-top-opt'} onClick={onPick}>
      <span className="wb-top-opt-main">
        <span>{children}</span>
        {selected ? <span className="wb-top-check" aria-hidden="true">✓</span> : null}
      </span>
      {description ? <span className="wb-top-desc">{description}</span> : null}
    </button>
  );
}

/** A row of 2 to 5 values, one chosen. */
export function Segmented<T extends string>({
  options,
  value,
  onPick,
}: {
  options: { id: T; label: string }[];
  value: string;
  onPick: (id: T) => void;
}) {
  return (
    <div className="wb-seg" role="radiogroup">
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          {...noFocus}
          role="radio"
          aria-checked={o.id === value}
          className={o.id === value ? 'on' : undefined}
          onClick={() => onPick(o.id)}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
