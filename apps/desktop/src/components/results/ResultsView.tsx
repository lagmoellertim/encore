import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { roundEmojis } from '../../lib/emojis';
import { useAction } from '../../input';
import {
  Button,
  HintBar,
  Icon,
  MicTag,
  NamePicker,
  cardColor,
  cx,
  micColor,
  micColorName,
  theMic,
  type Hint,
} from '../../design-system/encore';
import { duetScore, headlineOf, titleOf, type ResultSlot, type ResultsViewProps } from './resultsModel';
import { ScoreChart, type ChartSeries } from './ScoreChart';
import { SongCard } from './SongCard';
import { easeInOut, raceOrder, sampleSeries, scaleTop, valueAt } from './scoreChartMath';

/** The most a singer can score: what the row's fill measures against. */
const MAX_SCORE = 10000;
/**
 * Past this many singers in a part the rows wouldn't fit the screen: they go on two lines (the best line moves into
 * the detail line), and a one-part song's rows stand in two columns, read top to bottom (1–6 left, 7–12 right).
 */
const CROWDED = 6;

/** The race: how long the chart's sweep runs, how long an order holds after a swap, and the lead that overtakes. */
const RACE_MS = 8000;
const HOLD_MS = 500;
const LEAD = 0.015;

/** The sweep from 0 to 1 over `ms` after `delay`, eased; 1 at once when it doesn't run or is skipped. */
function useSweep(run: boolean, delay: number, ms: number): [number, () => void] {
  const [p, setP] = useState(run ? 0 : 1);
  const [skipped, setSkipped] = useState(false);
  useEffect(() => {
    if (!run || skipped) {
      setP(1);
      return;
    }
    let raf = 0;
    const start = performance.now() + delay;
    const tick = (now: number) => {
      const x = Math.min(1, Math.max(0, (now - start) / ms));
      setP(easeInOut(x));
      if (x < 1) raf = requestAnimationFrame(tick);
    };
    setP(0);
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [run, delay, ms, skipped]);
  return [p, () => setSkipped(true)];
}

/**
 * Rows that change places slide there (FLIP): after the new order is laid out, each row starts where it was and
 * glides to its new place. The rows keep their place in the DOM and move by CSS `order`: a moved node would start
 * its rise-in animation again and blink. Returns the ref setter for each row by key.
 */
function useSlide(orderKey: string) {
  const els = useRef(new Map<number, HTMLElement>());
  const tops = useRef(new Map<number, { x: number; y: number }>());
  useLayoutEffect(() => {
    const next = new Map<number, { x: number; y: number }>();
    els.current.forEach((el, k) => {
      // Many singers stand in two columns, so a row can move sideways as well as up and down.
      const at = { x: el.offsetLeft, y: el.offsetTop };
      next.set(k, at);
      const before = tops.current.get(k);
      if (before === undefined || (before.x === at.x && before.y === at.y)) return;
      // The one moving up (to an earlier column, or higher in its own) slides over the one it overtakes.
      const up = at.x < before.x || (at.x === before.x && at.y < before.y);
      el.style.zIndex = up ? '3' : '1';
      el.style.transition = 'none';
      el.style.transform = `translate(${before.x - at.x}px, ${before.y - at.y}px)`;
      void el.offsetHeight;
      el.style.transition = '';
      el.style.transform = '';
      window.setTimeout(() => (el.style.zIndex = ''), 600);
    });
    tops.current = next;
  }, [orderKey]);
  return (k: number) => (el: HTMLElement | null) => {
    if (el) els.current.set(k, el);
    else els.current.delete(k);
  };
}
import './results.css';

/*
 * The Results View, in Encore's language. It draws from props and reports through callbacks.
 * The song stage again: the song card on the left in the song's colour (the cover is
 * back, so its colour means something again), each part's standings on the right, and the bench under them with
 * Back to library (the one ivory button) and Sing again. Results is a big moment: the rows rise in one after the
 * other and the scores count up; the winner's row is the one that stands out. An anonymous singer can be named
 * from the player list (the Encore name picker). `still` (a canvas frame, Reduce motion) shows the end state.
 */

interface Row {
  slot: ResultSlot;
  name: string;
  anonymous: boolean;
  scored: boolean;
  notes: number;
}

const DIFFICULTY: Record<string, string> = {
  easy: 'Easy',
  normal: 'Normal',
  medium: 'Normal',
  hard: 'Hard',
  strict: 'Hard',
};
const score = (n: number) => Math.round(n).toLocaleString('en-US');

function rowsOf(slots: ResultSlot[], named: Record<number, string>): Row[] {
  return slots.map((slot) => {
    const given = named[slot.mic_number];
    const anonymous = slot.singer.type === 'anonymous' && !given;
    // Nobody named: the mic's colour ("Blue"), which tells two unnamed singers apart.
    const name = given ?? (slot.singer.type === 'named' ? slot.singer.name : micColorName(slot.color));
    const t = slot.stats.notes_total;
    return { slot, name, anonymous, scored: slot.received_frames, notes: t > 0 ? slot.stats.notes_hit / t : 0 };
  });
}

/** Scored rows by rank, then the rest in mic order. */
function ranked(rows: Row[]): Row[] {
  return [...rows].sort((a, b) => {
    if (a.scored !== b.scored) return a.scored ? -1 : 1;
    if (a.scored) return (a.slot.rank ?? 99) - (b.slot.rank ?? 99) || a.slot.mic_number - b.slot.mic_number;
    return a.slot.mic_number - b.slot.mic_number;
  });
}

function keyLabel(shift: number): string {
  return shift === 0 ? 'Original' : `${shift > 0 ? '+' : '−'}${Math.abs(shift)}`;
}

/** Counts from 0 to `to` over `ms` after `delay`, easing out; shows `to` at once when still. */
function useCountUp(to: number, delay: number, still: boolean, ms = 1100): number {
  const [v, setV] = useState(still ? to : 0);
  useEffect(() => {
    if (still) {
      setV(to);
      return;
    }
    let raf = 0;
    const start = performance.now() + delay;
    const tick = (now: number) => {
      const t = Math.min(1, Math.max(0, (now - start) / ms));
      setV(to * (1 - Math.pow(1 - t, 3)));
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    // A hidden or throttled window may never run animation frames: the count still ends on its value.
    const end = window.setTimeout(() => setV(to), delay + ms + 50);
    return () => {
      cancelAnimationFrame(raf);
      window.clearTimeout(end);
    };
  }, [to, delay, still, ms]);
  return v;
}

function SingerRow({
  row,
  place,
  index,
  focused,
  still,
  live,
  rank,
  leader,
  winner,
  revealed,
  rowRef,
  onName,
  withLine,
  compact,
  emoji,
}: {
  /** The singer's emoji, in their mic's circle. */
  emoji?: string;
  row: Row;
  /** The row's place in its part (CSS order): the rows stay in mic order in the DOM. */
  place: number;
  index: number;
  focused: boolean;
  still: boolean;
  /** The score now, during the race (with the chart); absent, the row counts up on its own. */
  live?: number;
  /** The place shown now (the live one during the race, the final rank after). */
  rank: number | null;
  /** Ahead right now: the rank in ivory. */
  leader: boolean;
  /** Won once the race is over: the pop. */
  winner: boolean;
  /** The race is over: the title, % of notes, golden notes and the record flags show. */
  revealed: boolean;
  rowRef?: (el: HTMLElement | null) => void;
  onName: () => void;
  /** Shows the singer's best line left of the score (songs with one part, whose rows have the room). */
  withLine?: boolean;
  /** Many singers: a shorter row on two lines, the best line in the detail line instead of left of the score. */
  compact?: boolean;
}) {
  const { slot } = row;
  const delay = 250 + index * 140;
  const counted = useCountUp(row.scored && live === undefined ? slot.stats.score : 0, delay + 200, still);
  const shown = row.scored ? (live ?? counted) : 0;
  // The fill: the score against the 10,000 a singer can reach.
  const fill = row.scored ? Math.min(100, (shown / MAX_SCORE) * 100) : 0;
  const bestLine = withLine && row.scored && revealed ? slot.best_line : null;
  const bestText = bestLine?.text.trim();
  // The row's content, drawn twice: on the dark row, and in ink on the mic's colour, clipped to the fill, so the
  // text reads on both sides of the fill's edge.
  const content = (
    <>
      <span className="encr-rank">{row.scored ? rank : '–'}</span>
      <MicTag mic={slot.mic_number} color={slot.color} variant="dot" size={compact ? 34 : 48} emoji={emoji} />
      <div className="encr-who">
        <div className="encr-name-line">
          <span className="encr-name">{row.name}</span>
          {row.scored && revealed ? <span className="encr-honor encr-pop-in">{titleOf(slot.stats.rating)}</span> : null}
          {slot.highlight && revealed ? (
            <span className="encr-flag encr-appear">
              <Icon name="star" size={16} filled />
              {slot.highlight === 'record' ? 'New record' : 'Personal best'}
            </span>
          ) : null}
        </div>
        <div className="encr-line">
          <span>{DIFFICULTY[slot.difficulty] ?? slot.difficulty}</span>
          {!row.scored ? <span>Not scored</span> : null}
          {row.scored && revealed ? <span className="encr-appear">{Math.round(row.notes * 100)}% of notes</span> : null}
          {row.scored && revealed && slot.stats.golden_total > 0 ? (
            <span className="encr-golden encr-appear">
              <Icon name="star" size={15} filled />
              {slot.stats.golden_hits}/{slot.stats.golden_total}
            </span>
          ) : null}
          {compact && bestLine && bestText ? (
            <span className="encr-line-quote encr-appear">
              “{bestText}” {Math.round(bestLine.hit_ratio * 100)}%
            </span>
          ) : null}
        </div>
      </div>
      {!compact && bestLine && bestText ? (
        <figure className="encr-bestline encr-appear">
          <blockquote>“{bestText}”</blockquote>
          <figcaption className="encr-line">Best line · {Math.round(bestLine.hit_ratio * 100)}%</figcaption>
        </figure>
      ) : null}
      <span className="encr-score">{row.scored ? score(shown) : ''}</span>
    </>
  );
  return (
    <div
      ref={rowRef}
      className={cx(
        'encr-row',
        leader && 'is-leader',
        winner && 'is-winner',
        !row.scored && 'is-unscored',
        focused && 'is-focus'
      )}
      {...(focused ? { 'data-focus': '' } : {})}
      style={
        {
          '--mic': micColor(slot.color),
          '--fill': (fill / 100).toFixed(4),
          order: place,
          // The winner's pop: as the race ends, or (no race) once the score has counted up.
          animationDelay: winner ? `${delay}ms, ${live !== undefined ? 0 : 1500}ms` : `${delay}ms`,
        } as CSSProperties
      }
      onClick={row.anonymous && row.scored ? onName : undefined}
      aria-label={`${row.name}, ${theMic(slot.color)}${row.scored ? `, rank ${slot.rank}, ${score(slot.stats.score)} points` : ', not scored'}`}
    >
      <div className="encr-row-base" aria-hidden="true">
        {content}
      </div>
      {row.scored ? (
        <div className="encr-row-fill" aria-hidden="true">
          {content}
        </div>
      ) : null}
    </div>
  );
}

export function ResultsView({ props, still = false }: { props: ResultsViewProps; still?: boolean }) {
  const { song, slots } = props;
  const [named, setNamed] = useState<Record<number, string>>({});
  // The mics given a real name here (Guest shows the mic's colour but stays without a name).
  const [givenNames, setGivenNames] = useState<number[]>([]);
  const [picker, setPicker] = useState<number | null>(null);
  const rows = useMemo(() => rowsOf(slots, named), [slots, named]);
  // One emoji per round, as while singing (lib/emojis.ts); a guest's colour name has none.
  const emojis = useMemo(
    () =>
      roundEmojis(
        [...rows]
          .sort((a, b) => a.slot.mic_number - b.slot.mic_number)
          .map((r) => ({ mic: r.slot.mic_number, name: r.anonymous ? null : r.name })),
        props.emojis ?? {}
      ),
    [rows, props.emojis]
  );
  const partCount = Math.max(1, song.part_names.length);
  const parts = useMemo(
    () => Array.from({ length: partCount }, (_, p) => ranked(rows.filter((r) => r.slot.part_index === p))),
    [rows, partCount]
  );
  const together = duetScore(slots);
  // The chart: the scored singers' lines through the song, when the song was just sung (a result opened later has none).
  const progress = props.progress;
  const chart = useMemo<ChartSeries[]>(
    () =>
      progress && progress.duration_ms > 0
        ? rows
            .filter((r) => r.scored)
            .map((r) => ({
              key: r.slot.mic_number,
              color: r.slot.color,
              name: r.name,
              final: r.slot.stats.score,
              points: progress.by_mic[r.slot.mic_number] ?? [],
            }))
        : [],
    [progress, rows]
  );

  // The race (with the chart): one sweep runs the chart and the rows, so each row shows the score its line has
  // reached; the rows re-sort as the scores climb, and the details that give the result away wait for the end.
  const racing = chart.length > 0;
  const held = props.raceAt ?? null;
  const [swept, skipRace] = useSweep(racing && !still && held === null, 450 + rows.length * 140, RACE_MS);
  const p = held ?? swept;
  const done = p >= 1;
  const samples = useMemo(
    () => new Map(chart.map((c) => [c.key, sampleSeries(c.points, progress?.duration_ms ?? 0, c.final)])),
    [chart, progress]
  );
  const liveOf = (mic: number) => {
    const vals = samples.get(mic);
    return vals ? valueAt(vals, p) : 0;
  };
  const fillMax = scaleTop(Math.max(0, ...rows.filter((r) => r.scored).map((r) => r.slot.stats.score)));

  // The order shown: the final ranking, or during the race the live one, from mic order (nobody leads at the start).
  const finalOrder = useMemo(() => parts.map((list) => list.map((r) => r.slot.mic_number)), [parts]);
  const startOrder = useMemo(
    () =>
      parts.map((list) => [
        ...list
          .filter((r) => r.scored)
          .map((r) => r.slot.mic_number)
          .sort((a, b) => a - b),
        ...list.filter((r) => !r.scored).map((r) => r.slot.mic_number),
      ]),
    [parts]
  );
  const [liveOrder, setLiveOrder] = useState<number[][]>(() => (racing && !still ? startOrder : finalOrder));
  const lastSwap = useRef(0);
  useEffect(() => {
    if (!racing) return;
    if (done) {
      // The final ranking; singers who tie keep the order the race left them in, so nothing swaps at the finish.
      setLiveOrder((prev) =>
        parts.map((list, i) => {
          const pos = (k: number) => {
            const j = (prev[i] ?? []).indexOf(k);
            return j < 0 ? 99 : j;
          };
          return [...list]
            .sort((a, b) =>
              a.scored !== b.scored
                ? a.scored
                  ? -1
                  : 1
                : (a.slot.rank ?? 99) - (b.slot.rank ?? 99) || pos(a.slot.mic_number) - pos(b.slot.mic_number)
            )
            .map((r) => r.slot.mic_number);
        })
      );
      return;
    }
    const now = performance.now();
    if (now - lastSwap.current < HOLD_MS) return;
    const next = liveOrder.map((ord, i) => {
      const scored = parts[i].filter((r) => r.scored).map((r) => r.slot.mic_number);
      const unscored = ord.filter((k) => !scored.includes(k));
      return [...raceOrder(ord, scored, liveOf, fillMax * LEAD), ...unscored];
    });
    if (next.some((ord, i) => ord.join() !== liveOrder[i]?.join())) {
      lastSwap.current = now;
      setLiveOrder(next);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [p, done, racing]);
  const shownParts = parts.map((list, i) => {
    const ord = racing ? (liveOrder[i] ?? []) : finalOrder[i];
    return [...list].sort((a, b) => ord.indexOf(a.slot.mic_number) - ord.indexOf(b.slot.mic_number));
  });
  const slideRef = useSlide(shownParts.map((list) => list.map((r) => r.slot.mic_number).join()).join('|'));
  // Any part with more singers than fit: the chart gives up some of its height.
  const crowded = parts.some((list) => list.length > CROWDED);

  // Together (a duet): the parts' best scores, as they stand now.
  const togetherCounted = useCountUp(racing ? 0 : (together ?? 0), 400, still);
  const togetherLive = (() => {
    const bests = parts
      .map((list) => list.filter((r) => r.scored).map((r) => liveOf(r.slot.mic_number)))
      .filter((v) => v.length)
      .map((v) => Math.max(...v));
    return bests.length ? bests.reduce((x, y) => x + y, 0) / bests.length : 0;
  })();
  const togetherShown = racing ? (done ? (together ?? 0) : togetherLive) : togetherCounted;

  // Focus: anonymous scored rows (to name them), then Back to library, then Sing again. Starts on Back to library.
  // Singers without a name don't count for an event (until given one here).
  const nameless = parts
    .flat()
    .filter((r) => r.slot.singer.type === 'anonymous' && r.scored && !givenNames.includes(r.slot.mic_number));
  const nameable = parts
    .flat()
    .filter((r) => r.anonymous && r.scored)
    .map((r) => r.slot.mic_number);
  const order: (number | 'back' | 'again')[] = [...nameable, 'back', 'again'];
  const [focus, setFocus] = useState<number | 'back' | 'again'>('back');
  const current = order.includes(focus) ? focus : 'back';
  const back = () => props.onBackToLibrary?.();
  const again = () => props.onSingAgain?.();
  const open = picker === null;
  useAction(
    'move',
    (dir) => {
      const i = order.indexOf(current);
      setFocus(order[Math.min(order.length - 1, Math.max(0, i + (dir === 'up' || dir === 'left' ? -1 : 1)))]);
    },
    { enabled: open }
  );
  // During the race A skips to the end; after it, A does what the focus says.
  const inRace = racing && !done;
  useAction(
    'confirm',
    () => (inRace ? skipRace() : current === 'back' ? back() : current === 'again' ? again() : setPicker(current)),
    { enabled: open }
  );
  const headline = done ? headlineOf(slots, song.is_duet) : 'Results';
  useAction('back', back, { enabled: open });

  const hints: Hint[] = [
    { action: 'move', label: 'Move' },
    {
      action: 'confirm',
      label: inRace
        ? 'Skip'
        : current === 'back'
          ? 'Back to library'
          : current === 'again'
            ? 'Sing again'
            : 'Add a name',
    },
    { action: 'back', label: 'Library' },
  ];

  // Rows are counted across parts, so each rises after the one above it.
  let index = 0;
  const pickerRow = picker !== null ? rows.find((r) => r.slot.mic_number === picker) : null;

  return (
    <div
      className={cx('enc encr', still && 'is-still')}
      onClick={inRace ? skipRace : undefined}
      data-screen="results"
      style={{ '--song': song.screen_color ? cardColor(song.screen_color) : '#f4efe6' } as CSSProperties}
    >
      <div className="encr-main">
        <SongCard
          song={song}
          keyLabel={keyLabel(props.key_shift)}
          singers={rows.map((r) => ({ slot: r.slot, name: r.name }))}
          best={props.best}
          done={done}
          still={still}
        />
        <section className={cx('encr-standings', chart.length > 0 && 'has-chart', crowded && 'is-crowded')}>
          <header className="encr-head">
            <h1 key={headline} className={cx(done && racing && 'encr-pop-in')}>
              {headline}
            </h1>
            {props.event ? (
              <span className="encr-event">
                <span className="encr-event-dot" aria-hidden="true" />
                {nameless.length ? `Counts for ${props.event.name}, with a name` : `Counts for ${props.event.name}`}
              </span>
            ) : null}
            {together !== null ? (
              <div className="encr-together">
                <span className="encr-overline">Together</span>
                <b>{score(togetherShown)}</b>
              </div>
            ) : null}
          </header>
          <div className={cx('encr-parts', partCount > 1 && 'is-parts')}>
            {shownParts.map((list, part) => (
              <div key={part} className="encr-part">
                {partCount > 1 ? (
                  <span className="encr-overline">{song.part_names[part] ?? `Part ${part + 1}`}</span>
                ) : null}
                <div
                  className={cx(
                    'encr-rows',
                    list.length > 4 && 'is-dense',
                    list.length > CROWDED && 'is-compact',
                    partCount === 1 && list.length > CROWDED && 'is-split'
                  )}
                  style={
                    partCount === 1 && list.length > CROWDED
                      ? { gridTemplateRows: `repeat(${Math.ceil(list.length / 2)}, auto)` }
                      : undefined
                  }
                >
                  {[...list]
                    .sort((a, b) => a.slot.mic_number - b.slot.mic_number)
                    .map((row) => ({ row, place: list.indexOf(row) }))
                    .map(({ row, place }) => (
                      <SingerRow
                        key={row.slot.mic_number}
                        place={place}
                        row={row}
                        index={index++}
                        still={still}
                        live={racing ? (done ? row.slot.stats.score : liveOf(row.slot.mic_number)) : undefined}
                        rank={racing && !done ? place + 1 : row.slot.rank}
                        leader={
                          row.scored &&
                          (racing && !done ? place === 0 && liveOf(row.slot.mic_number) > 0 : row.slot.rank === 1)
                        }
                        winner={row.scored && row.slot.rank === 1 && done}
                        revealed={done}
                        rowRef={slideRef(row.slot.mic_number)}
                        withLine={partCount === 1}
                        compact={list.length > CROWDED}
                        emoji={emojis[row.slot.mic_number]}
                        focused={current === row.slot.mic_number}
                        onName={() => {
                          setFocus(row.slot.mic_number);
                          setPicker(row.slot.mic_number);
                        }}
                      />
                    ))}
                </div>
              </div>
            ))}
          </div>
          {chart.length ? (
            <ScoreChart series={chart} durationMs={progress?.duration_ms ?? 0} p={p} still={still} />
          ) : null}
          <div className="encr-bench">
            <Button variant="secondary" size="l" focused={current === 'again'} onClick={again}>
              Sing again
            </Button>
            <Button variant="primary" size="l" focused={current === 'back'} onClick={back}>
              Back to library
            </Button>
          </div>
        </section>
      </div>
      <HintBar hints={hints} />
      {pickerRow ? (
        <NamePicker
          mic={pickerRow.slot.mic_number}
          color={pickerRow.slot.color}
          names={props.players}
          onPick={(picked) => {
            const name = picked ?? micColorName(pickerRow.slot.color);
            setNamed((n) => ({ ...n, [pickerRow.slot.mic_number]: name }));
            if (picked) {
              props.onNamed?.(pickerRow.slot.mic_number, picked);
              setGivenNames((g) => [...g, pickerRow.slot.mic_number]);
            }
            setPicker(null);
            setFocus('back');
          }}
          onDeleteName={props.onNameDeleted}
          onClose={() => setPicker(null)}
        />
      ) : null}
    </div>
  );
}
