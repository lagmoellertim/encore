import { useEffect, useRef, useState } from 'react';
import { Icon, Screen, cx, type Hint, type IconName } from '../../design-system/encore';
import symbol from '../../design-system/encore/assets/encore-symbol.svg';
import { ScopeProvider, useAction } from '../../input';
import './main-menu.css';

/*
 * The main menu: the screen the app opens on, and the root of the app. The brand is the statement and the choices
 * are few: Sing opens the Library, Settings opens Settings, Quit closes the app.
 * The background is a wall of the library's own covers, tilted as one in perspective and drifting slowly. Without covers
 * (an empty library) it is the plain stage with the spotlight.
 * A View: it draws from props and reports through callbacks, and never calls IPC, the shell or services.
 * Left/Right (or Up/Down) step through the buttons, Confirm opens, Back does nothing: it is the root.
 */

export type MainMenuEntry = 'sing' | 'events' | 'settings' | 'quit';

const ENTRIES: { id: MainMenuEntry; label: string; icon: IconName }[] = [
  { id: 'sing', label: 'Sing', icon: 'play' },
  { id: 'events', label: 'Event', icon: 'party' },
  { id: 'settings', label: 'Settings', icon: 'gear' },
  { id: 'quit', label: 'Quit', icon: 'close' },
];

export interface MainMenuViewProps {
  /** Cover image URLs of the library's songs for the background. Empty: no wall. They repeat when there are few. */
  covers: string[];
  appVersion: string;
  /** Nothing to sing yet: focus starts on Settings. Followed while the user has not moved focus (the library loads after the menu). */
  emptyLibrary?: boolean;
  /** The button focus starts on (kept by the container across screens). Overrides the empty-library start. */
  initialFocus?: MainMenuEntry;
  /** Holds the wall still (Reduce motion). */
  still?: boolean;
  /** Where the menu is in a move to or from another screen: `out` while it is being left, `in` while it arrives. */
  phase?: 'in' | 'out';
  onFocusChange?: (entry: MainMenuEntry) => void;
  onSing: () => void;
  /** Events: start one, see the running one, look back on the past ones. */
  onEvents: () => void;
  onSettings: () => void;
  onQuit: () => void;
}

const WALL_COLUMNS = 10;
const WALL_ROWS = 9;
/** Covers the wall can show without repeating one in view: one per tile of a column copy. */
export const MAIN_MENU_WALL_SLOTS = WALL_COLUMNS * WALL_ROWS;
/** How long Quit plays its fade to black before the app closes. */
const QUIT_MS = 320;

/** When the wall started drifting. A menu drawn again for a move starts its columns at this same moment, so the wall never jumps. */
const WALL_EPOCH = Date.now();

/**
 * A wall of covers that fills the stage, tilted as one. Each column holds three copies of its tiles and drifts by exactly one
 * copy between the first and second, up or down in turn at its own speed, so it loops without a seam and without ever showing
 * an empty tile above or below (the tilt shows plane beyond the screen's edge). A cover that fails to load is dropped, so a
 * broken file never leaves a hole.
 */
function CoverWall({ covers, still }: { covers: string[]; still: boolean }) {
  const [elapsed] = useState(() => (Date.now() - WALL_EPOCH) / 1000);
  const [failed, setFailed] = useState<ReadonlySet<string>>(() => new Set());
  const usable = covers.filter((c) => !failed.has(c));
  if (usable.length === 0) return null;
  return (
    <div className={cx('enm-wall', still && 'is-still')} aria-hidden="true">
      <div className="enm-tilt">
        {Array.from({ length: WALL_COLUMNS }, (_, col) => {
          const tiles = Array.from({ length: WALL_ROWS }, (_, row) => usable[(col * WALL_ROWS + row) % usable.length]);
          return (
            <div
              key={col}
              className={cx('enm-col', col % 2 ? 'is-down' : 'is-up')}
              style={{ animationDuration: `${110 + col * 9}s`, animationDelay: `${-elapsed}s` }}
            >
              {[...tiles, ...tiles, ...tiles].map((src, i) => (
                <img
                  key={i}
                  src={src}
                  alt=""
                  decoding="async"
                  draggable={false}
                  onError={() => setFailed((prev) => (prev.has(src) ? prev : new Set(prev).add(src)))}
                />
              ))}
            </div>
          );
        })}
      </div>
    </div>
  );
}

export function MainMenuView({
  covers,
  appVersion,
  emptyLibrary,
  initialFocus,
  still,
  phase,
  onFocusChange,
  onSing,
  onEvents,
  onSettings,
  onQuit,
}: MainMenuViewProps) {
  const scope = 'main-menu';
  const startAt = () =>
    Math.max(
      0,
      ENTRIES.findIndex((e) => e.id === (initialFocus ?? (emptyLibrary ? 'settings' : 'sing')))
    );
  const [at, setAt] = useState(startAt);
  // Until the user moves focus (or it was kept from before), the start follows the library: it is still loading when the menu
  // first draws, and a scan can fill an empty one.
  const moved = useRef(initialFocus !== undefined);
  useEffect(() => {
    if (!moved.current) setAt(startAt());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [emptyLibrary]);

  const focusAt = (i: number) => {
    const next = Math.max(0, Math.min(ENTRIES.length - 1, i));
    if (next === at) return;
    moved.current = true;
    setAt(next);
    onFocusChange?.(ENTRIES[next].id);
  };
  // Sing and Settings move on at once: the move to the next screen is the shell's (RouteTransition). Quit has no next screen, so
  // it plays its own fade to black, then closes. Input is ignored meanwhile. With Reduce motion it goes straight away.
  const [quitting, setQuitting] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const open = (id: MainMenuEntry) => {
    if (quitting || phase) return;
    if (id === 'sing') return onSing();
    if (id === 'events') return onEvents();
    if (id === 'settings') return onSettings();
    if (still) return onQuit();
    setQuitting(true);
    timer.current = setTimeout(() => {
      onQuit();
      // The window may stay open (Quit failed): bring the menu back.
      setQuitting(false);
    }, QUIT_MS);
  };
  const idle = !quitting && !phase;

  useAction(
    'move',
    (dir) => {
      if (dir === 'left' || dir === 'up') focusAt(at - 1);
      else if (dir === 'right' || dir === 'down') focusAt(at + 1);
    },
    { scope, enabled: idle }
  );
  useAction('confirm', () => open(ENTRIES[at].id), { scope, enabled: idle });

  const hints: Hint[] = [
    { action: 'move', label: 'Choose' },
    { action: 'confirm', label: ENTRIES[at].id === 'quit' ? 'Quit' : 'Open' },
  ];

  return (
    <ScopeProvider name={scope}>
      <div className={cx('enc enm', quitting && 'is-quitting', phase && `is-${phase}`)} data-screen="main-menu">
        <Screen variant="reduced" hints={hints} hintEnd={<span className="enc-hint">Encore {appVersion}</span>}>
          <div className="enm-stage">
            <CoverWall covers={covers} still={!!still} />
            <div className="enm-veil" aria-hidden="true" />
            <div className="enm-grain" aria-hidden="true" />
            <div className="enm-beam" aria-hidden="true" />
            <div className="enm-logo">
              <img src={symbol} alt="" />
              <h1 className="enm-word">Encore</h1>
            </div>
            <nav className="enm-row" aria-label="Main menu">
              {ENTRIES.map((e, i) => (
                <button
                  key={e.id}
                  type="button"
                  className={cx('enc-btn enm-btn', e.id === 'sing' ? 'is-main' : 'is-side', i === at && 'is-focus')}
                  onMouseEnter={() => focusAt(i)}
                  onClick={() => open(e.id)}
                >
                  <Icon name={e.icon} size={e.id === 'sing' ? 44 : 32} />
                  {e.label}
                </button>
              ))}
            </nav>
          </div>
        </Screen>
      </div>
    </ScopeProvider>
  );
}
