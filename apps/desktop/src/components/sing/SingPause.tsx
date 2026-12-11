import { useCallback, useEffect, useMemo, useState } from 'react';
import { useAction } from '../../input';
import type { SingSongSummary } from './singModel';
import type { AutoPauseState } from './singSource';
import {
  SettingRow,
  Stepper,
  Slider,
  Hint,
  type Hint as HintItem,
  useValueEdit,
  adjustHints,
  isMicColor,
  micColorName,
  theMic,
} from '../../design-system/encore';

/*
 * The pause menu in Encore's language.
 * The items, confirmations, auto-pause dialogs and input are:
 * Resume, Restart song, Key, Guide vocal (with a vocal track), Singers (when offered), End song, Quit to library.
 * Key, Guide vocal and Singers use the kit's Stepper and Slider with edit mode.
 * SettingRow rows with ring focus under the title and song line.
 */

type Mode = 'pause' | 'confirmRestart' | 'confirmQuit' | 'autoMic' | 'autoOut';

type PauseItem =
  | { kind: 'action'; id: string; label: string; primary?: boolean; onPick: () => void }
  | { kind: 'value'; id: 'key' | 'vocal' | 'singers'; label: string };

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
  /** How loud the mics play through the speakers, 0 to 1; 0 is off. */
  initialSingersVolume: number;
  /** Changes how loud the mics play through the speakers. */
  onSingersVolumeChange: (vol: number) => void;
}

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
  initialSingersVolume,
  onSingersVolumeChange,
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
  const [singersVol, setSingersVol] = useState(Math.round(initialSingersVolume * 100));
  const { adjusting, begin, finish, cancel } = useValueEdit<number>();

  useEffect(() => {
    setFocus(0);
    finish();
  }, [mode, finish]);

  const changeVol = useCallback(
    (pct: number) => {
      const v = Math.max(0, Math.min(100, pct));
      setVol(v);
      onGuideVocalChange(v / 100);
    },
    [onGuideVocalChange]
  );

  const changeSingers = useCallback(
    (pct: number) => {
      const v = Math.max(0, Math.min(100, pct));
      setSingersVol(v);
      onSingersVolumeChange(v / 100);
    },
    [onSingersVolumeChange]
  );

  const resume = useCallback(() => {
    onResume(key);
  }, [onResume, key]);

  const back = useCallback(() => {
    if (adjusting) {
      const id = adjusting.id;
      const was = cancel();
      if (was !== undefined) {
        if (id === 'key') setKey(was);
        else if (id === 'vocal') changeVol(was);
        else if (id === 'singers') changeSingers(was);
      }
      return;
    }
    if (mode === 'confirmRestart' || mode === 'confirmQuit') {
      setMode('pause');
    } else {
      resume();
    }
  }, [adjusting, cancel, mode, resume, changeVol, changeSingers]);

  const { title, subtitle, items } = useMemo((): { title: string; subtitle: string | null; items: PauseItem[] } => {
    if (mode === 'confirmQuit')
      return {
        title: 'Quit without saving scores?',
        subtitle: null,
        items: [
          { kind: 'action', id: 'keep', label: 'Keep singing', primary: true, onPick: () => setMode('pause') },
          { kind: 'action', id: 'quit', label: 'Quit to library', onPick: onQuit },
        ],
      };
    if (mode === 'confirmRestart')
      return {
        title: 'Restart the song?',
        subtitle: 'Scores so far are lost.',
        items: [
          { kind: 'action', id: 'keep', label: 'Keep singing', primary: true, onPick: () => setMode('pause') },
          { kind: 'action', id: 'restart', label: 'Restart song', onPick: onRestart },
        ],
      };
    if (mode === 'autoMic') {
      const isBack = autoPauseState?.type === 'mic' && autoPauseState.isBack;
      // The mic by its colour, as on Get Ready: "Blue mic disconnected".
      const color = autoPauseState?.type === 'mic' ? autoPauseState.micColor : undefined;
      const Mic = isMicColor(color) ? `${micColorName(color)} mic` : 'A mic';
      return {
        title: isBack ? `${Mic} is back` : `${Mic} disconnected`,
        subtitle: isBack ? `Scoring continues on ${theMic(color)}.` : 'Plug it back in or continue without it.',
        items: [
          {
            kind: 'action',
            id: 'continue',
            label: isBack ? 'Continue' : `Continue without ${theMic(color)}`,
            primary: true,
            onPick: resume,
          },
          { kind: 'action', id: 'end', label: 'End song', onPick: onEndSong },
        ],
      };
    }
    if (mode === 'autoOut')
      return {
        title: 'No sound output',
        subtitle: 'The speakers or TV stopped responding. Check the connection, then try again.',
        items: [
          { kind: 'action', id: 'tryAgain', label: 'Try again', primary: true, onPick: resume },
          { kind: 'action', id: 'end', label: 'End song', onPick: onEndSong },
        ],
      };
    const list: PauseItem[] = [
      { kind: 'action', id: 'resume', label: 'Resume', primary: true, onPick: resume },
      { kind: 'action', id: 'restart', label: 'Restart song', onPick: () => setMode('confirmRestart') },
      { kind: 'value', id: 'key', label: 'Key' },
    ];
    if (hasVocals) {
      list.push({ kind: 'value', id: 'vocal', label: 'Guide vocal' });
    }
    list.push({ kind: 'value', id: 'singers', label: 'Singers' });
    list.push(
      { kind: 'action', id: 'end', label: 'End song', onPick: onEndSong },
      { kind: 'action', id: 'quit', label: 'Quit to library', onPick: () => setMode('confirmQuit') }
    );
    return { title: 'Paused', subtitle: `${summary.title} · ${summary.artist}`, items: list };
  }, [mode, autoPauseState, hasVocals, summary, resume, onRestart, onEndSong, onQuit]);

  const scope = 'sing-pause';
  useAction(
    'move',
    (dir) => {
      if (adjusting) {
        if (dir === 'left' || dir === 'right') {
          const delta = dir === 'left' ? -1 : 1;
          if (adjusting.id === 'key') {
            setKey((k) => Math.max(-6, Math.min(6, k + delta)));
          } else if (adjusting.id === 'vocal') {
            changeVol(vol + delta * 10);
          } else if (adjusting.id === 'singers') {
            changeSingers(singersVol + delta * 10);
          }
        }
        return;
      }
      if (dir === 'up') setFocus((f) => Math.max(0, f - 1));
      else if (dir === 'down') setFocus((f) => Math.min(items.length - 1, f + 1));
    },
    { scope }
  );

  useAction(
    'confirm',
    () => {
      const item = items[focus];
      if (!item) return;
      if (item.kind === 'value') {
        if (adjusting) {
          finish();
        } else {
          begin(item.id, item.id === 'key' ? key : item.id === 'singers' ? singersVol : vol);
        }
        return;
      }
      item.onPick();
    },
    { scope }
  );

  useAction('back', back, { scope });

  useAction(
    'menu',
    () => {
      if (mode === 'pause') {
        if (adjusting) {
          finish();
        }
        resume();
      }
    },
    { scope }
  );

  // Space and P resume from the pause menu, taken before the router maps Space to confirm (as in the game).
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (mode === 'pause' && (e.key === ' ' || e.key === 'p' || e.key === 'P')) {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (adjusting) {
          finish();
        }
        resume();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [mode, resume, adjusting, finish]);

  const currentItem = items[focus];
  const hints: HintItem[] = useMemo(() => {
    if (adjusting) {
      return adjustHints();
    }
    const confirming = mode === 'confirmRestart' || mode === 'confirmQuit';
    const backLabel = confirming ? 'Cancel' : 'Resume';
    if (currentItem?.kind === 'value') {
      return [
        { action: 'confirm', label: 'Adjust' },
        { action: 'back', label: backLabel },
      ];
    }
    const confirmLabel =
      mode === 'autoMic' || mode === 'autoOut' ? (currentItem?.primary ? 'Continue' : 'Select') : 'Select';
    if (mode === 'autoMic' || mode === 'autoOut') {
      return [{ action: 'confirm', label: confirmLabel, main: true }];
    }
    return [
      { action: 'confirm', label: confirmLabel, main: true },
      { action: 'back', label: backLabel },
    ];
  }, [adjusting, currentItem, mode]);

  return (
    <div
      className="encs-pause"
      role="dialog"
      aria-modal="true"
      aria-label={title}
      onClick={(e) => e.target === e.currentTarget && back()}
    >
      <div className="encs-pause-menu">
        <header>
          <h2>{title}</h2>
          {subtitle ? <p>{subtitle}</p> : null}
        </header>
        <div className="encs-pause-rows">
          {items.map((it, i) => {
            const focused = i === focus;
            const isAdjusting = adjusting?.id === it.id;
            if (it.kind === 'value') {
              if (it.id === 'key') {
                return (
                  <SettingRow
                    key="key"
                    label="Key"
                    focused={focused}
                    adjusting={isAdjusting}
                    className="encs-pause-item"
                    onPointerEnter={() => !adjusting && setFocus(i)}
                    onClick={() => {
                      if (adjusting) finish();
                      else begin('key', key);
                    }}
                  >
                    <Stepper
                      label="Key"
                      value={key}
                      min={-6}
                      max={6}
                      step={1}
                      sub={key !== keyShift ? 'on resume' : undefined}
                      adjusting={isAdjusting}
                      onChange={(k) => setKey(k)}
                    />
                  </SettingRow>
                );
              }
              if (it.id === 'singers') {
                return (
                  <SettingRow
                    key="singers"
                    label="Singers"
                    focused={focused}
                    adjusting={isAdjusting}
                    className="encs-pause-item"
                    onPointerEnter={() => !adjusting && setFocus(i)}
                    onClick={() => {
                      if (adjusting) finish();
                      else begin('singers', singersVol);
                    }}
                  >
                    <Slider
                      label="Singers"
                      value={singersVol}
                      min={0}
                      max={100}
                      step={10}
                      format={(v) => (v === 0 ? 'Off' : `${v}%`)}
                      adjusting={isAdjusting}
                      onChange={(v) => changeSingers(v)}
                    />
                  </SettingRow>
                );
              }
              return (
                <SettingRow
                  key="vocal"
                  label="Guide vocal"
                  focused={focused}
                  adjusting={isAdjusting}
                  className="encs-pause-item"
                  onPointerEnter={() => !adjusting && setFocus(i)}
                  onClick={() => {
                    if (adjusting) finish();
                    else begin('vocal', vol);
                  }}
                >
                  <Slider
                    label="Guide vocal"
                    value={vol}
                    min={0}
                    max={100}
                    step={10}
                    format={(v) => `${v}%`}
                    adjusting={isAdjusting}
                    onChange={(v) => changeVol(v)}
                  />
                </SettingRow>
              );
            }
            return (
              <SettingRow
                key={it.label}
                label={it.label}
                action
                focused={focused}
                className="encs-pause-item"
                onPointerEnter={() => !adjusting && setFocus(i)}
                onClick={it.onPick}
              />
            );
          })}
        </div>
      </div>
      <footer className="enc-hints encs-pause-hints">
        <div />
        <div>
          {hints.map((h, i) => (
            <Hint key={i} action={h.action ?? 'confirm'} label={h.label} />
          ))}
        </div>
      </footer>
    </div>
  );
}
