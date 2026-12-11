import { useEffect, useMemo, useState, type CSSProperties } from 'react';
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
import { duetScore, type ResultSlot, type ResultsViewProps } from './resultsModel';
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
    return () => cancelAnimationFrame(raf);
  }, [to, delay, still, ms]);
  return v;
}

function SingerRow({
  row,
  index,
  focused,
  still,
  onName,
}: {
  row: Row;
  index: number;
  focused: boolean;
  still: boolean;
  onName: () => void;
}) {
  const { slot } = row;
  const leader = row.scored && slot.rank === 1;
  const delay = 250 + index * 140;
  const shown = useCountUp(row.scored ? slot.stats.score : 0, delay + 200, still);
  return (
    <div
      className={cx('encr-row', leader && 'is-leader', !row.scored && 'is-unscored', focused && 'is-focus')}
      {...(focused ? { 'data-focus': '' } : {})}
      style={{ '--mic': micColor(slot.color), animationDelay: `${delay}ms` } as CSSProperties}
      onClick={row.anonymous && row.scored ? onName : undefined}
      aria-label={`${row.name}, ${theMic(slot.color)}${row.scored ? `, rank ${slot.rank}, ${score(slot.stats.score)} points` : ', not scored'}`}
    >
      <span className="encr-rank" aria-hidden="true">
        {row.scored ? slot.rank : '–'}
      </span>
      <MicTag mic={slot.mic_number} color={slot.color} variant="dot" size={48} />
      <div className="encr-who">
        <div className="encr-name-line">
          <span className={cx('encr-name', row.anonymous && 'is-anon')}>{row.name}</span>
          {row.anonymous && row.scored ? <span className="encr-add">Add a name</span> : null}
          {slot.highlight ? (
            <span className="encr-flag">
              <Icon name="star" size={16} filled />
              {slot.highlight === 'record' ? 'New record' : 'Personal best'}
            </span>
          ) : null}
        </div>
        <div className="encr-line">
          <span>{DIFFICULTY[slot.difficulty] ?? slot.difficulty}</span>
          {row.scored ? <span>{Math.round(row.notes * 100)}% of notes</span> : <span>Not scored</span>}
          {row.scored && slot.stats.golden_total > 0 ? (
            <span className="encr-golden">
              <Icon name="star" size={15} filled />
              {slot.stats.golden_hits}/{slot.stats.golden_total}
            </span>
          ) : null}
        </div>
        {row.scored ? (
          <span className="encr-bar" aria-hidden="true">
            <span style={{ width: `${Math.min(100, (shown / 10000) * 100)}%` }} />
          </span>
        ) : null}
      </div>
      <span className="encr-score">{row.scored ? score(shown) : ''}</span>
    </div>
  );
}

export function ResultsView({ props, still = false }: { props: ResultsViewProps; still?: boolean }) {
  const { song, slots } = props;
  const [named, setNamed] = useState<Record<number, string>>({});
  const [picker, setPicker] = useState<number | null>(null);
  const rows = useMemo(() => rowsOf(slots, named), [slots, named]);
  const partCount = Math.max(1, song.part_names.length);
  const parts = useMemo(
    () => Array.from({ length: partCount }, (_, p) => ranked(rows.filter((r) => r.slot.part_index === p))),
    [rows, partCount]
  );
  const together = duetScore(slots);
  const togetherShown = useCountUp(together ?? 0, 400, still);

  // Focus: anonymous scored rows (to name them), then Back to library, then Sing again. Starts on Back to library.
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
  useAction('confirm', () => (current === 'back' ? back() : current === 'again' ? again() : setPicker(current)), {
    enabled: open,
  });
  useAction('back', back, { enabled: open });

  const hints: Hint[] = [
    { action: 'move', label: 'Move' },
    {
      action: 'confirm',
      label: current === 'back' ? 'Back to library' : current === 'again' ? 'Sing again' : 'Add a name',
    },
    { action: 'back', label: 'Library' },
  ];

  // Rows are counted across parts, so each rises after the one above it.
  let index = 0;
  const pickerRow = picker !== null ? rows.find((r) => r.slot.mic_number === picker) : null;

  return (
    <div
      className={cx('enc encr', still && 'is-still')}
      data-screen="results"
      style={{ '--song': song.screen_color ? cardColor(song.screen_color) : '#f4efe6' } as CSSProperties}
    >
      <div className="encr-main">
        <aside className="encr-card" aria-label="Song">
          {song.cover ? <img src={song.cover} alt="" /> : <span className="encr-cover-none" />}
          <div className="encr-meta">
            <span className="encr-overline">
              {song.is_duet ? 'Duet' : 'Solo'} · Key {keyLabel(props.key_shift)}
            </span>
            <h2 className="encr-title">{song.title}</h2>
            <span className="encr-artist">{song.artist}</span>
          </div>
          {together !== null ? (
            <div className="encr-together">
              <span className="encr-overline">Together</span>
              <b>{score(togetherShown)}</b>
            </div>
          ) : null}
        </aside>
        <section className="encr-standings">
          <header className="encr-head">
            <h1>Results</h1>
          </header>
          <div className={cx('encr-parts', partCount > 1 && 'is-parts')}>
            {parts.map((list, p) => (
              <div key={p} className="encr-part">
                {partCount > 1 ? <span className="encr-overline">{song.part_names[p] ?? `Part ${p + 1}`}</span> : null}
                <div className={cx('encr-rows', list.length > 4 && 'is-dense')}>
                  {list.map((row) => (
                    <SingerRow
                      key={row.slot.mic_number}
                      row={row}
                      index={index++}
                      still={still}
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
            if (picked) props.onNamed?.(pickerRow.slot.mic_number, picked);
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
