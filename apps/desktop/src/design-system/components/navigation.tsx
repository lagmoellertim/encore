import { useDevice, useInputDevice } from '../InputDevice';
import { cx, getGlyph, glyphs, type Device, type PadFamily } from '../lib';
import { Icon, type IconProps } from './foundations';
import { InputGlyph } from './input';

export interface TabBarProps {
  tabs: (string | { label: string })[];
  value?: number;
  onChange?: (index: number) => void;
  device?: Device;
  /** Controller family when device === 'pad'. */
  family?: PadFamily;
  /** Show the LB/RB (Q/E) glyphs at the ends. Hidden automatically for mouse. */
  showGlyphs?: boolean;
  focusedIndex?: number;
  label?: string;
  className?: string;
}

/** Category tabs. Switched from anywhere with prev/next (LB/RB, Q/E). */
export function TabBar({ tabs, value = 0, onChange, device: explicit, family: explicitFamily, showGlyphs, focusedIndex, label, className }: TabBarProps) {
  const { device: currentDevice, padFamily } = useInputDevice();
  const device = explicit ?? currentDevice;
  const family = explicitFamily ?? (padFamily === 'steam' ? 'xbox' : padFamily);
  const glyphsOn = showGlyphs !== false && device !== 'mouse';
  return (
    <div className={cx('ah-tabs', className)} role="tablist" aria-label={label || 'Categories'}>
      {glyphsOn ? <InputGlyph label={getGlyph('prev', device, family)} device={device} family={family} decorative /> : null}
      {tabs.map((t, i) => (
        <button
          key={i}
          type="button"
          role="tab"
          className={cx('ah-tab', 'ah-int', focusedIndex === i && 'ah-focused')}
          aria-selected={i === value}
          onClick={() => onChange?.(i)}
        >
          {typeof t === 'string' ? t : t.label}
        </button>
      ))}
      {glyphsOn ? <InputGlyph label={getGlyph('next', device, family)} device={device} family={family} decorative /> : null}
    </div>
  );
}

export interface ShelfBarProps {
  shelves: string[];
  activeShelf: string;
  onSelectShelf?: (shelf: string) => void;
  focusedShelf?: string | null;
  className?: string;
}

/** Top-line shelf bar for Library screen. Switched with LB/RB, Q/E or click. */
export function ShelfBar({
  shelves,
  activeShelf,
  onSelectShelf,
  focusedShelf,
  className,
}: ShelfBarProps) {
  const { device, padFamily } = useInputDevice();
  const family = padFamily === 'steam' ? 'xbox' : padFamily;
  const showGlyphs = device !== 'mouse';

  return (
    <div className={cx('ah-shelfbar', className)} role="tablist" aria-label="Shelves">
      {showGlyphs ? (
        <span className="ah-shelfbar-glyph" style={{ marginRight: 8 }}>
          <InputGlyph label={getGlyph('prev', device, family)} device={device} family={family} decorative />
        </span>
      ) : null}
      <div className="ah-shelfbar-items" style={{ display: 'flex', alignItems: 'center', gap: 2 }}>
        {shelves.map((shelf) => {
          const isSelected = shelf === activeShelf;
          const isFocused = shelf === focusedShelf;
          return (
            <button
              key={shelf}
              type="button"
              role="tab"
              aria-selected={isSelected}
              className={cx(
                'ah-shelf',
                'ah-int',
                isSelected && 'is-selected',
                isFocused && 'ah-focused'
              )}
              onClick={() => onSelectShelf?.(shelf)}
            >
              {shelf}
            </button>
          );
        })}
      </div>
      {showGlyphs ? (
        <span className="ah-shelfbar-glyph" style={{ marginLeft: 8 }}>
          <InputGlyph label={getGlyph('next', device, family)} device={device} family={family} decorative />
        </span>
      ) : null}
    </div>
  );
}

const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('');

export interface LetterRailProps {
  /** Letters that have songs; others render disabled. */
  available?: string;
  active?: string;
  onJump?: (letter: string) => void;
  height?: number;
  className?: string;
}

/** A–Z jump rail (LT/RT, PgUp/PgDn, or click a letter). */
export function LetterRail({ available, active, onJump, height, className }: LetterRailProps) {
  const avail = (available || ALPHABET.join('')).toUpperCase();
  return (
    <nav className={cx('ah-rail', className)} aria-label="Jump to letter" style={height ? { height, justifyContent: 'space-between' } : undefined}>
      {ALPHABET.map((L) => {
        const has = avail.includes(L);
        const on = (active || '').toUpperCase() === L;
        return (
          <button
            key={L}
            type="button"
            className={cx('ah-rail-btn', 'ah-int', !has && 'is-empty', on && 'is-active')}
            aria-label={`Jump to ${L}`}
            aria-current={on ? 'true' : undefined}
            disabled={!has}
            onClick={() => { if (has) onJump?.(L); }}
          >
            {L}
          </button>
        );
      })}
    </nav>
  );
}

export interface SideNavProps {
  items: { label: string; icon?: IconProps['name'] }[];
  value?: number;
  onChange?: (index: number) => void;
  focusedIndex?: number;
  width?: number;
  label?: string;
  className?: string;
}

/** Vertical section list, e.g. settings categories. Navigated with Left/Right/Up/Down; LB/RB always switch tabs. */
export function SideNav({ items, value = 0, onChange, focusedIndex, width, label, className }: SideNavProps) {
  return (
    <nav className={cx('ah-nav', className)} aria-label={label || 'Sections'} style={width ? { width } : undefined}>
      {items.map((it, i) => (
        <button
          key={i}
          type="button"
          className={cx('ah-nav-item', 'ah-int', focusedIndex === i && 'ah-focused')}
          aria-current={i === value ? 'page' : undefined}
          onClick={() => onChange?.(i)}
        >
          {it.icon ? <span className="ah-nav-icon"><Icon name={it.icon} size={26} strokeWidth={2} /></span> : null}
          <span>{it.label}</span>
        </button>
      ))}
    </nav>
  );
}
