import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { useAction } from '../../input';
import type { SingSongSummary } from './singModel';
import type { AutoPauseState } from './singSource';
import { cx, Hint } from '../../design-system/encore';

/*
 * The pause menu in Encore's language (2026-11-14). The items, confirmations, auto-pause dialogs and input are
 * the earlier menu's: Resume, Restart song, Key, Guide vocal (with a vocal track), End song, Quit to library. The look is
 * Encore's: the song dims under a warm veil, the menu is a column of pills, the focused one ivory, and Key and
 * Guide vocal are the − value + rows of Get Ready.
 */

type Mode = 'pause' | 'confirmRestart' | 'confirmQuit' | 'autoMic' | 'autoOut';

interface Item {
  label: string;
  primary?: boolean;
  /** A row that changes a value with ◀ ▶ instead of being picked. */
  value?: { text: ReactNode; sub?: string; dec: () => void; inc: () => void; canDec: boolean; canInc: boolean };
  onPick?: () => void;
}

export interface SingPauseProps {
  summary: SingSongSummary;
  autoPauseState: AutoPauseState;
  keyShift: number;
  initialVocalVolume: number;
  hasVocals: boolean;
  onResume: (key?: number) => void;
  onRestart: () => void;
  onEndSong: () => void;
  onQuit: () => void;
  onGuideVocalChange: (vol: number) => void;
}

const signed = (n: number) => (n > 0 ? `+${n}` : n < 0 ? `−${-n}` : '0');

export function SingPause({
  summary,
  autoPauseState,
  keyShift,
  initialVocalVolume,
  hasVocals,
  onResume,
  onRestart,
  onEndSong,
  onQuit,
  onGuideVocalChange,
}: SingPauseProps) {
  const [mode, setMode] = useState<Mode>(() =>
    autoPauseState?.type === 'mic' ? 'autoMic' : autoPauseState?.type === 'output' ? 'autoOut' : 'pause'
  );
  useEffect(() => {
    if (autoPauseState?.type === 'mic') setMode('autoMic');
    else if (autoPauseState?.type === 'output') setMode('autoOut');
  }, [autoPauseState]);

  const [focus, setFocus] = useState(0);
  const [key, setKey] = useState(keyShift);
  const [vol, setVol] = useState(Math.round(initialVocalVolume * 100));
  useEffect(() => setFocus(0), [mode]);

  const changeVol = useCallback(
    (pct: number) => {
      const v = Math.max(0, Math.min(100, pct));
      setVol(v);
      onGuideVocalChange(v / 100);
    },
    [onGuideVocalChange]
  );
  const resume = useCallback(() => onResume(key), [onResume, key]);
  const back = useCallback(() => (mode === 'confirmRestart' || mode === 'confirmQuit' ? setMode('pause') : resume()), [mode, resume]);

  const { title, subtitle, items } = useMemo((): { title: string; subtitle: string | null; items: Item[] } => {
    if (mode === 'confirmQuit')
      return {
        title: 'Quit without saving scores?',
        subtitle: null,
        items: [{ label: 'Keep singing', primary: true, onPick: () => setMode('pause') }, { label: 'Quit to library', onPick: onQuit }],
      };
    if (mode === 'confirmRestart')
      return {
        title: 'Restart the song?',
        subtitle: 'Scores so far are lost.',
        items: [{ label: 'Keep singing', primary: true, onPick: () => setMode('pause') }, { label: 'Restart song', onPick: onRestart }],
      };
    if (mode === 'autoMic') {
      const isBack = autoPauseState?.type === 'mic' && autoPauseState.isBack;
      const mic = autoPauseState?.type === 'mic' ? autoPauseState.micNumber : 1;
      return {
        title: isBack ? `Mic ${mic} is back` : `Mic ${mic} disconnected`,
        subtitle: isBack ? `Scoring continues on Mic ${mic}.` : 'Plug it back in or continue without it.',
        items: [{ label: isBack ? 'Continue' : `Continue without Mic ${mic}`, primary: true, onPick: resume }, { label: 'End song', onPick: onEndSong }],
      };
    }
    if (mode === 'autoOut')
      return {
        title: 'No sound output',
        subtitle: 'The speakers or TV stopped responding. Check the connection, then try again.',
        items: [{ label: 'Try again', primary: true, onPick: resume }, { label: 'End song', onPick: onEndSong }],
      };
    const list: Item[] = [
      { label: 'Resume', primary: true, onPick: resume },
      { label: 'Restart song', onPick: () => setMode('confirmRestart') },
      {
        label: 'Key',
        value: {
          text: signed(key),
          sub: key === keyShift ? undefined : 'on resume',
          dec: () => setKey((k) => Math.max(-6, k - 1)),
          inc: () => setKey((k) => Math.min(6, k + 1)),
          canDec: key > -6,
          canInc: key < 6,
        },
      },
    ];
    if (hasVocals)
      list.push({
        label: 'Guide vocal',
        value: {
          text: `${vol}%`,
          dec: () => changeVol(vol - 10),
          inc: () => changeVol(vol + 10),
          canDec: vol > 0,
          canInc: vol < 100,
        },
      });
    list.push({ label: 'End song', onPick: onEndSong }, { label: 'Quit to library', onPick: () => setMode('confirmQuit') });
    return { title: 'Paused', subtitle: `${summary.title} · ${summary.artist}`, items: list };
  }, [mode, autoPauseState, key, keyShift, vol, hasVocals, summary, resume, changeVol, onRestart, onEndSong, onQuit]);

  const scope = 'sing-pause';
  useAction(
    'move',
    (dir) => {
      const item = items[focus];
      if (dir === 'up') setFocus((f) => Math.max(0, f - 1));
      else if (dir === 'down') setFocus((f) => Math.min(items.length - 1, f + 1));
      else if (dir === 'left') item?.value?.dec();
      else if (dir === 'right') item?.value?.inc();
    },
    { scope }
  );
  useAction('confirm', () => items[focus]?.onPick?.(), { scope });
  useAction('back', back, { scope });
  useAction('menu', () => mode === 'pause' && resume(), { scope });

  // Space and P resume from the pause menu, taken before the router maps Space to confirm (as in the game).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (mode === 'pause' && (e.key === ' ' || e.key === 'p' || e.key === 'P')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        resume();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [mode, resume]);

  const onValue = Boolean(items[focus]?.value);
  const confirming = mode === 'confirmRestart' || mode === 'confirmQuit';

  return (
    <div className="encs-pause" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.target === e.currentTarget && back()}>
      <div className="encs-pause-menu">
        <header>
          <h2>{title}</h2>
          {subtitle ? <p>{subtitle}</p> : null}
        </header>
        <ul>
          {items.map((it, i) => (
            <li key={it.label}>
              {it.value ? (
                <div className={cx('encs-pause-item is-value', i === focus && 'is-focus')} {...(i === focus ? { 'data-focus': '' } : {})} onPointerEnter={() => setFocus(i)}>
                  <span className="encs-pause-label">{it.label}</span>
                  <button type="button" className="enc-btn encs-pause-step" aria-label={`Lower ${it.label}`} disabled={!it.value.canDec} onClick={it.value.dec}>
                    −
                  </button>
                  <span className="encs-pause-value">
                    <b>{it.value.text}</b>
                    {it.value.sub ? <small>{it.value.sub}</small> : null}
                  </span>
                  <button type="button" className="enc-btn encs-pause-step" aria-label={`Raise ${it.label}`} disabled={!it.value.canInc} onClick={it.value.inc}>
                    +
                  </button>
                </div>
              ) : (
                <button
                  type="button"
                  className={cx('enc-btn encs-pause-item', it.primary && 'is-primary', i === focus && 'is-focus')}
                  {...(i === focus ? { 'data-focus': '' } : {})}
                  onPointerEnter={() => setFocus(i)}
                  onClick={it.onPick}
                >
                  {it.label}
                </button>
              )}
            </li>
          ))}
        </ul>
      </div>
      <footer className="enc-hints encs-pause-hints">
        <div />
        <div>
          {onValue ? <Hint action="move" label="Change" /> : <Hint action="confirm" label="Select" main />}
          {mode === 'autoMic' || mode === 'autoOut' ? null : <Hint action="back" label={confirming ? 'Cancel' : 'Resume'} />}
        </div>
      </footer>
    </div>
  );
}
