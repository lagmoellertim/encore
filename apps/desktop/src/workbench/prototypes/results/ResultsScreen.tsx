import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Button, Notice, Screen, ScreenColor, Tag, micHex, type Hint } from '../../../design-system';
import { FocusRegion, useFocusable, useFocusManager } from '../../../focus';
import { useAction } from '../../../input';
import type { KnobValues } from '../../registry';
import { tokenHex } from './colors';
import { RATING, ResultsContext, Stars } from './ResultCard';
import { NamePicker } from './NamePicker';
import { ratingOf } from './scenarios';
import { applyKnobs, buildModel, readKnobs, type ResultsModel } from './model';
import type { ResultsViewProps } from './props';
import { duetProgress, useArrival } from './timing';
import { useSparkField } from './sparks';

/*
 * The Results screen: the reduced header, the summary line, one layout (an idea), the actions and the
 * name picker. It draws from props and reports through callbacks; the knobs only change how it is shown
 * or what the result is in this frame.
 */

export type ResultsLayout = (m: ResultsModel) => ReactNode;

const HINTS: Hint[] = [
  { label: 'Select', action: 'confirm' },
  { label: 'Mic check', action: 'menu' },
  { label: 'Back to library', action: 'back' },
];

const LIBRARY_STAND_IN = 'Library stand-in: focus is on the song just sung, with the shelf and sort it had.';
const MIC_CHECK_STAND_IN = 'Mic check overlay stand-in. Closing it returns focus to where it was.';
const GET_READY_STAND_IN = 'Get Ready stand-in: same mics, parts, difficulties and key, and the names given on Results.';

const signed = (n: number) => `${n < 0 ? '−' : '+'}${Math.abs(n)}`;

function ActionButton({
  id,
  primary,
  label,
  autoFocus,
  onConfirm,
}: {
  id: string;
  primary?: boolean;
  label: string;
  autoFocus?: boolean;
  onConfirm(): void;
}) {
  const { ref, focused, focusProps } = useFocusable<HTMLDivElement>({ id, autoFocus, onConfirm });
  return (
    <div ref={ref} {...focusProps} className="rs-actionwrap">
      <Button variant={primary ? 'primary' : 'secondary'} size="l" focused={focused}>
        {label}
      </Button>
    </div>
  );
}

export function ResultsScreen({ props, knobs, layout }: { props: ResultsViewProps; knobs: KnobValues; layout: ResultsLayout }) {
  const k = readKnobs(knobs);
  const [named, setNamed] = useState<Record<number, string>>({});
  const [players, setPlayers] = useState<string[]>(props.players);
  const [picker, setPicker] = useState<number | null>(null);
  const [away, setAway] = useState<string | null>(null);
  const pendingFocus = useRef<string | null>(null);
  const focusManager = useFocusManager();
  const rootRef = useRef<HTMLDivElement | null>(null);
  const { canvasRef, api: sparks } = useSparkField();
  const fired = useRef(new Set<string>());

  const slots = useMemo(() => applyKnobs(props.slots, k), [props.slots, k.tie, k.nobody]);
  const isDuet = new Set(slots.map((s) => s.part_index)).size > 1;
  const { elapsed, finish } = useArrival(slots.length, isDuet, k.arrival, k.replay, k.reduce);
  const model = buildModel(props, slots, named, elapsed, k.key);
  const running = Number.isFinite(elapsed);
  const endArrival = useCallback((): boolean => {
    if (!Number.isFinite(elapsed)) return false;
    finish();
    return true;
  }, [elapsed, finish]);

  // Sparks fire once per highlight and per leader badge, as the count passes its mark. Frozen and reduced arrivals have none.
  useEffect(() => {
    fired.current.clear();
    sparks.clear();
  }, [k.replay, k.reduce, sparks]);

  useEffect(() => {
    if (!running || k.arrival > 0 || k.reduce) return;
    const root = rootRef.current;
    for (const e of model.ordered) {
      if (e.motion.tp < 0) continue;
      if (e.highlight && !fired.current.has(`h${e.mic}`)) {
        fired.current.add(`h${e.mic}`);
        const colors = e.highlight === 'record' ? [tokenHex('gold'), tokenHex('gold-shine'), tokenHex('ink'), e.color] : [tokenHex('gold'), e.color];
        sparks.burst(root?.querySelector(`[data-hl="${e.mic}"]`) ?? null, colors, e.highlight === 'record' ? 90 : 40);
      }
      if (e.scored && e.rank === 1 && !fired.current.has(`b${e.mic}`)) {
        fired.current.add(`b${e.mic}`);
        sparks.burst(root?.querySelector(`[data-badge="${e.mic}"]`) ?? null, [tokenHex('gold'), tokenHex('gold-shine')], 36);
      }
    }
  }, [elapsed, running, k.arrival, k.reduce, model, sparks]);

  // After naming, focus moves to the next anonymous row's button, or to Back to library.
  useEffect(() => {
    if (picker === null && pendingFocus.current) {
      focusManager.setFocus(pendingFocus.current);
      pendingFocus.current = null;
    }
  }, [picker, focusManager]);

  const leaveAway = () => setAway(null);
  const back = () => {
    if (away) return leaveAway();
    if (endArrival()) return;
    if (props.onBackToLibrary) props.onBackToLibrary();
    else setAway(LIBRARY_STAND_IN);
  };
  const singAgain = () => {
    if (props.onSingAgain) props.onSingAgain();
    else setAway(GET_READY_STAND_IN);
  };

  // Keyboard and pad: Back and Mic check. The first press during the arrival ends it and does nothing else.
  useAction('back', () => back(), { enabled: picker === null });
  useAction('menu', () => {
    if (away) return leaveAway();
    if (endArrival()) return;
    setAway(MIC_CHECK_STAND_IN);
  }, { enabled: picker === null });

  const ctx = {
    running,
    endArrival,
    openPicker: (mic: number) => setPicker(mic),
  };

  const pickedSlot = picker === null ? null : slots.find((s) => s.mic_number === picker) ?? null;
  const duetShown = model.duet == null ? 0 : model.duetShown;
  const duetRating = model.duet == null ? null : RATING[ratingOf(model.duet)];

  const onPick = (name: string) => {
    if (picker === null) return;
    const mic = picker;
    setNamed((n) => ({ ...n, [mic]: name }));
    props.onNamed?.(mic, name);
    if (!players.includes(name)) setPlayers((p) => [...p, name]);
    setPicker(null);
    const next = model.addables.find((e) => e.mic !== mic);
    pendingFocus.current = next ? `add-${next.mic}` : 'act-back';
  };

  const pickerTaken = model.ordered.filter((e) => !e.anonymous && e.mic !== picker).map((e) => e.name);

  return (
    <ResultsContext.Provider value={ctx}>
      <div ref={rootRef} className={`rs-root${k.reduce ? ' rs-reduce' : ''}`} style={{ position: 'absolute', inset: 0, overflow: 'hidden' }}>
        <ScreenColor color={props.song.screen_color ?? undefined} reduceMotion={k.reduce} />
        <div className="rs-beams" aria-hidden="true" />
        <Screen
          variant="reduced"
          title={props.song.title}
          artist={props.song.artist}
          onBack={back}
          status={
            <div className="rs-strip">
              {slots.map((s) => (
                <span key={s.mic_number} className="rs-dot" style={{ background: micHex(s.color) }}>
                  {s.mic_number}
                </span>
              ))}
            </div>
          }
          hints={HINTS}
        >
          {away ? (
            <div className="rs-away">
              {away}
              <br />
              <br />
              Press any key or click to return to Results.
            </div>
          ) : (
            <FocusRegion type="grid" className="rs-body">
              <div className="rs-summary">
                {k.key !== 0 ? <Tag>{`Key ${signed(k.key)}`}</Tag> : null}
                {model.duet != null && duetRating ? (
                  <span className="rs-duet">
                    <span className="rs-lbl">Duet score</span>
                    <b className="rs-d">{duetShown.toLocaleString('en')}</b>
                    <Stars value={duetRating.stars * duetProgress(elapsed, slots.length)} />
                    <span className="rs-rw" style={{ visibility: model.duetDone ? 'visible' : 'hidden' }}>
                      {duetRating.word}
                    </span>
                  </span>
                ) : null}
              </div>
              <div className="rs-rows">{layout(model)}</div>
              {model.nobody ? (
                <div className="rs-notice">
                  <Notice tone="warn">No mic heard any singing, so nothing was saved.</Notice>
                </div>
              ) : null}
              <div className="rs-actions">
                <ActionButton id="act-back" primary autoFocus label="Back to library" onConfirm={back} />
                <ActionButton id="act-again" label="Sing again" onConfirm={singAgain} />
              </div>
            </FocusRegion>
          )}
        </Screen>
        <canvas ref={canvasRef} width={1920} height={1080} className="rs-fx" />
        {pickedSlot ? (
          <NamePicker
            mic={pickedSlot.mic_number}
            color={pickedSlot.color}
            players={players}
            taken={pickerTaken}
            onPick={onPick}
            onClose={() => setPicker(null)}
          />
        ) : null}
      </div>
    </ResultsContext.Provider>
  );
}
