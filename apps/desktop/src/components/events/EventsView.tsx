import { useEffect, useMemo, useRef, useState } from 'react';
import { useAction } from '../../input';
import { Button, ConfirmDialog, Icon, Screen, TextPrompt, cx, type Hint } from '../../design-system/encore';
import type { EventDetail, EventRecord, EventRound } from '../viewTypes';
import {
  SORT_LABELS,
  countedRounds,
  highlights,
  joinNames,
  numbers,
  spanLabel,
  standings,
  suggestName,
  type EventSort,
  type Highlight,
} from './eventsModel';
import './events.css';

/*
 * Events (Encore, 2026-12-11): a get-together whose rounds are collected while it runs. The hub starts one, shows
 * the running one with its leaders and lists the past ones; an event's summary shows its podium, the leaderboard
 * (by total, average or best round), its highlights, its numbers and every song sung. Singers without a name
 * count nowhere (eventsModel).
 */

const thousands = (n: number) => Math.round(n).toLocaleString('en-US');
const clockOf = (sec: number) =>
  new Date(sec * 1000).toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
const dayOf = (sec: number) =>
  new Date(sec * 1000).toLocaleDateString('en-US', {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
    year: 'numeric',
  });

/* ---- The hub ---- */

export interface EventsHubViewProps {
  active: EventRecord | null;
  /** The running event's rounds, for its leaders; null while loading. */
  activeDetail: EventDetail | null;
  past: EventRecord[];
  nowSec: number;
  still: boolean;
  onStart: (name: string) => void;
  onOpen: (id: string) => void;
  onEnd: (id: string) => void;
  onDelete: (id: string) => void;
  onBack: () => void;
}

type HubFocus = 'start' | 'scores' | 'end' | { past: string };

export function EventsHubView(props: EventsHubViewProps) {
  const { active, activeDetail, past, nowSec } = props;
  const ended = past.filter((e) => e.ended_at !== null);
  const order: HubFocus[] = [
    ...(active ? (['scores', 'end'] as const) : (['start'] as const)),
    ...ended.map((e) => ({ past: e.id })),
  ];
  const [at, setAt] = useState(0);
  const focus = order[Math.min(at, order.length - 1)];
  const [naming, setNaming] = useState(false);
  const [confirm, setConfirm] = useState<{ kind: 'end' | 'delete'; id: string; name: string } | null>(null);
  const open = !naming && !confirm;

  const act = (f: HubFocus) => {
    if (f === 'start') setNaming(true);
    else if (f === 'scores' && active) props.onOpen(active.id);
    else if (f === 'end' && active) setConfirm({ kind: 'end', id: active.id, name: active.name });
    else if (typeof f === 'object') props.onOpen(f.past);
  };
  useAction(
    'move',
    (dir) => setAt((i) => Math.max(0, Math.min(order.length - 1, i + (dir === 'up' || dir === 'left' ? -1 : 1)))),
    { enabled: open }
  );
  useAction('confirm', () => focus && act(focus), { enabled: open });
  // Back is the shell's (Shell.tsx): the hub goes to the main menu, a summary to the hub.
  const focusedPast = typeof focus === 'object' ? ended.find((e) => e.id === focus.past) : undefined;
  useAction(
    'secondary',
    () => focusedPast && setConfirm({ kind: 'delete', id: focusedPast.id, name: focusedPast.name }),
    {
      enabled: open && !!focusedPast,
    }
  );

  const leaders = useMemo(() => (activeDetail ? standings(activeDetail.rounds).slice(0, 3) : []), [activeDetail]);
  const isFocus = (f: HubFocus) =>
    typeof f === 'object' ? typeof focus === 'object' && focus.past === f.past : focus === f;

  const hints: Hint[] = [
    { action: 'move', label: 'Move' },
    {
      action: 'confirm',
      label: focus === 'start' ? 'Start an event' : focus === 'end' ? 'End event' : 'Show scores',
    },
    ...(focusedPast ? [{ action: 'secondary' as const, label: 'Delete' }] : []),
    { action: 'back', label: 'Back' },
  ];

  return (
    <Screen variant="reduced" title="Events" onBack={props.onBack} hints={open ? hints : []}>
      <div className={cx('ence-hub', props.still && 'is-still')}>
        <section className={cx('ence-now', active && 'is-live')}>
          {active ? (
            <>
              <span className="ence-live">
                <span className="ence-live-dot" aria-hidden="true" />
                Running
              </span>
              <h2 className="ence-now-name">{active.name}</h2>
              <p className="ence-now-meta">
                Since {clockOf(active.started_at)} · {spanLabel(nowSec - active.started_at)} · {active.rounds}{' '}
                {active.rounds === 1 ? 'song' : 'songs'} · {active.singers}{' '}
                {active.singers === 1 ? 'singer' : 'singers'}
              </p>
              {leaders.length ? (
                <ol className="ence-leaders">
                  {leaders.map((s) => (
                    <li key={s.name} className={cx(s.rank === 1 && 'is-first')}>
                      <span className="ence-leaders-rank">{s.rank}</span>
                      <span className="ence-leaders-name">{s.name}</span>
                      <b>{thousands(s.total)}</b>
                    </li>
                  ))}
                </ol>
              ) : (
                <p className="ence-now-empty">
                  Every song sung with a name counts from now on. Singers without a name don&rsquo;t count.
                </p>
              )}
              <div className="ence-now-actions">
                <Button
                  variant="primary"
                  size="l"
                  icon="star"
                  focused={isFocus('scores')}
                  onClick={() => props.onOpen(active.id)}
                >
                  Show scores
                </Button>
                <Button
                  variant="secondary"
                  size="l"
                  focused={isFocus('end')}
                  onClick={() => setConfirm({ kind: 'end', id: active.id, name: active.name })}
                >
                  End event
                </Button>
              </div>
            </>
          ) : (
            <>
              <Icon name="party" size={64} />
              <h2 className="ence-now-name">Start an event</h2>
              <p className="ence-now-meta">
                For a party or a get-together: every song sung with a name counts until you end it. Then see who won,
                the highlights and every song.
              </p>
              <div className="ence-now-actions">
                <Button
                  variant="primary"
                  size="l"
                  icon="plus"
                  focused={isFocus('start')}
                  onClick={() => setNaming(true)}
                >
                  Start an event
                </Button>
              </div>
            </>
          )}
        </section>

        <section className="ence-past">
          <h2 className="ence-overline">Past events</h2>
          {ended.length ? (
            <ul className="ence-past-list">
              {ended.map((e) => (
                <li key={e.id}>
                  <button
                    type="button"
                    className={cx('enc-btn ence-past-row', isFocus({ past: e.id }) && 'is-focus')}
                    onClick={() => props.onOpen(e.id)}
                  >
                    <span className="ence-past-name">{e.name}</span>
                    <span className="ence-past-meta">
                      {dayOf(e.started_at)} · {e.rounds} {e.rounds === 1 ? 'song' : 'songs'} · {e.singers}{' '}
                      {e.singers === 1 ? 'singer' : 'singers'}
                    </span>
                    <Icon name="forward" size={22} />
                  </button>
                </li>
              ))}
            </ul>
          ) : (
            <p className="ence-past-empty">Ended events show here, with their scores.</p>
          )}
        </section>
      </div>

      {naming ? (
        <TextPrompt
          title="Name the event"
          placeholder="Event name"
          initial={suggestName(new Date(nowSec * 1000))}
          onDone={(name) => {
            setNaming(false);
            setAt(0);
            props.onStart(name);
          }}
          onClose={() => setNaming(false)}
        />
      ) : null}
      {confirm ? (
        <ConfirmDialog
          title={confirm.kind === 'end' ? 'End the event?' : 'Delete the event?'}
          message={
            confirm.kind === 'end'
              ? `${confirm.name} ends now: songs sung later won't count for it.`
              : `${confirm.name} and its scores are deleted for good.`
          }
          confirmLabel={confirm.kind === 'end' ? 'End event' : 'Delete'}
          onCancel={() => setConfirm(null)}
          onConfirm={() => {
            const c = confirm;
            setConfirm(null);
            setAt(0);
            if (c.kind === 'end') props.onEnd(c.id);
            else props.onDelete(c.id);
          }}
        />
      ) : null}
    </Screen>
  );
}

/* ---- An event's summary ---- */

export interface EventSummaryViewProps {
  detail: EventDetail;
  /** Cover URLs by round id, for the rounds whose song is still in the library. */
  covers: Record<string, string | null>;
  nowSec: number;
  still: boolean;
  /** Just ended: the podium rises and the winner is announced. */
  celebrate: boolean;
  onEnd: () => void;
  onDelete: () => void;
  onBack: () => void;
}

const SORTS: EventSort[] = ['total', 'average', 'best'];
const HIGHLIGHT_ICONS: Record<Highlight['id'], Parameters<typeof Icon>[0]['name']> = {
  'best-round': 'star',
  'most-songs': 'mic',
  golden: 'star',
  streak: 'gauge',
  'best-line': 'speaker',
  duet: 'swap',
  closest: 'split',
  'top-song': 'heart',
};

export function EventSummaryView(props: EventSummaryViewProps) {
  const { detail, nowSec, still } = props;
  const { event, rounds } = detail;
  const live = event.ended_at === null;
  const [sort, setSort] = useState<EventSort>('total');
  const [confirm, setConfirm] = useState<'end' | 'delete' | null>(null);
  const scroller = useRef<HTMLDivElement | null>(null);
  const open = !confirm;

  const table = useMemo(() => standings(rounds, sort), [rounds, sort]);
  const podium = useMemo(() => standings(rounds, 'total').slice(0, 3), [rounds]);
  const lights = useMemo(() => highlights(rounds), [rounds]);
  const counted = useMemo(() => countedRounds(rounds), [rounds]);
  const n = numbers(event, rounds, nowSec);

  const turn = (step: number) => setSort((s) => SORTS[(SORTS.indexOf(s) + step + SORTS.length) % SORTS.length]);
  useAction('prev', () => turn(-1), { enabled: open });
  useAction('next', () => turn(1), { enabled: open });
  useAction(
    'move',
    (dir) => {
      if (dir === 'left') turn(-1);
      else if (dir === 'right') turn(1);
      else scroller.current?.scrollBy({ top: dir === 'up' ? -240 : 240, behavior: still ? 'auto' : 'smooth' });
    },
    { enabled: open }
  );
  useAction('menu', () => (live ? setConfirm('end') : setConfirm('delete')), { enabled: open });

  // The first place is told once the podium is up.
  const [told, setTold] = useState(!props.celebrate || still);
  useEffect(() => {
    if (told) return;
    const t = window.setTimeout(() => setTold(true), 1400);
    return () => window.clearTimeout(t);
  }, [told]);

  // Everyone level on first place wins together.
  const winners = joinNames(podium.filter((s) => s.rank === 1).map((s) => s.name));
  const winner = podium[0];
  const headline = !counted.length
    ? live
      ? 'No songs with a name yet'
      : 'No songs with a name'
    : props.celebrate && winner
      ? told
        ? `${winners} ${podium.filter((s) => s.rank === 1).length > 1 ? 'win' : 'wins'}!`
        : `${event.name} is over`
      : live
        ? 'The scores so far'
        : winner
          ? `${winners} won`
          : 'The scores';

  const hints: Hint[] = [
    { action: 'move', label: 'Scroll' },
    { action: 'next', label: `Sort: ${SORT_LABELS[sort]}` },
    { action: 'menu', label: live ? 'End event' : 'Delete' },
    { action: 'back', label: 'Back' },
  ];

  return (
    <Screen
      variant="reduced"
      title={event.name}
      onBack={props.onBack}
      hints={open ? hints : []}
      status={
        <div className="ence-status">
          {live ? (
            <span className="ence-live">
              <span className="ence-live-dot" aria-hidden="true" />
              Running
            </span>
          ) : (
            <span className="ence-date">{dayOf(event.started_at)}</span>
          )}
          <Button variant="ghost" size="m" onClick={() => setConfirm(live ? 'end' : 'delete')}>
            {live ? 'End event' : 'Delete event'}
          </Button>
        </div>
      }
    >
      <div className={cx('ence-sum', props.celebrate && 'is-celebrating', still && 'is-still')} ref={scroller}>
        <h2 key={headline} className={cx('ence-headline', props.celebrate && told && 'ence-pop')}>
          {headline}
        </h2>

        {counted.length ? (
          <>
            <div className="ence-top">
              <Podium standings={podium} />
              <section className="ence-board" aria-label="Leaderboard">
                <div className="ence-sorts" role="tablist">
                  {SORTS.map((s) => (
                    <button
                      key={s}
                      type="button"
                      role="tab"
                      aria-selected={s === sort}
                      className={cx('enc-btn ence-sort', s === sort && 'is-on')}
                      onClick={() => setSort(s)}
                    >
                      {SORT_LABELS[s]}
                    </button>
                  ))}
                </div>
                <table className="ence-table">
                  <thead>
                    <tr>
                      <th />
                      <th className="is-name">Singer</th>
                      <th className={cx(sort === 'total' && 'is-on')}>Total</th>
                      <th>Songs</th>
                      <th className={cx(sort === 'average' && 'is-on')}>Average</th>
                      <th className={cx(sort === 'best' && 'is-on')}>Best</th>
                    </tr>
                  </thead>
                  <tbody>
                    {table.map((s, i) => (
                      <tr key={s.name} style={{ animationDelay: `${120 + i * 50}ms` }}>
                        <td className="is-rank">{s.rank}</td>
                        <td className="is-name">{s.name}</td>
                        <td className={cx(sort === 'total' && 'is-on')}>{thousands(s.total)}</td>
                        <td>{s.rounds}</td>
                        <td className={cx(sort === 'average' && 'is-on')}>{thousands(s.average)}</td>
                        <td className={cx(sort === 'best' && 'is-on')}>{thousands(s.best)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </section>
            </div>

            <section className="ence-numbers" aria-label="The event in numbers">
              <Num
                label="Songs"
                value={String(n.songs)}
                sub={n.distinctSongs !== n.songs ? `${n.distinctSongs} different` : undefined}
              />
              <Num label="Singers" value={String(n.singers)} />
              <Num label="Sung for" value={spanLabel(n.sungMs / 1000)} />
              <Num label="Notes hit" value={thousands(n.notesHit)} />
              <Num label="Golden notes" value={thousands(n.goldenHit)} />
              <Num label={live ? 'Running for' : 'Lasted'} value={spanLabel(n.lengthSec)} />
            </section>

            {lights.length ? (
              <section className="ence-lights" aria-label="Highlights">
                <h3 className="ence-overline">Highlights</h3>
                <div className="ence-lights-grid">
                  {lights.map((h, i) => (
                    <article
                      key={h.id}
                      className={cx('ence-light', `is-${h.id}`)}
                      style={{ animationDelay: `${200 + i * 70}ms` }}
                    >
                      <span className="ence-light-label">
                        <Icon
                          name={HIGHLIGHT_ICONS[h.id]}
                          size={18}
                          filled={h.id === 'golden' || h.id === 'best-round'}
                        />
                        {h.label}
                      </span>
                      <b className="ence-light-who">{h.who}</b>
                      <span className="ence-light-value">{h.value}</span>
                      {h.quote ? <q className="ence-light-quote">{h.quote}</q> : null}
                      {h.detail ? <span className="ence-light-detail">{h.detail}</span> : null}
                    </article>
                  ))}
                </div>
              </section>
            ) : null}

            <section className="ence-songs" aria-label="Every song">
              <h3 className="ence-overline">Every song</h3>
              <ol className="ence-timeline">
                {counted.map((r) => (
                  <TimelineRow key={r.id} round={r} cover={props.covers[r.id] ?? null} />
                ))}
              </ol>
            </section>
          </>
        ) : (
          <p className="ence-sum-empty">
            {live
              ? 'Sing a song with a name and it shows here. Singers without a name don’t count.'
              : 'Nobody with a name sang while this event ran.'}
          </p>
        )}
      </div>

      {confirm ? (
        <ConfirmDialog
          title={confirm === 'end' ? 'End the event?' : 'Delete the event?'}
          message={
            confirm === 'end'
              ? `${event.name} ends now: songs sung later won't count for it.`
              : `${event.name} and its scores are deleted for good.`
          }
          confirmLabel={confirm === 'end' ? 'End event' : 'Delete'}
          onCancel={() => setConfirm(null)}
          onConfirm={() => {
            const c = confirm;
            setConfirm(null);
            if (c === 'end') props.onEnd();
            else props.onDelete();
          }}
        />
      ) : null}
    </Screen>
  );
}

function Podium({ standings: top }: { standings: ReturnType<typeof standings> }) {
  // Second, first, third, left to right.
  const places = [top[1], top[0], top[2]];
  return (
    <section className="ence-podium" aria-label="Podium">
      {places.map((s, i) =>
        s ? (
          <div key={s.name} className={cx('ence-step', `is-${[2, 1, 3][i]}`, `is-rank-${Math.min(3, s.rank)}`)}>
            <span className="ence-step-name">{s.name}</span>
            <span className="ence-step-total">{thousands(s.total)}</span>
            <div className="ence-step-block">
              <span className="ence-step-place">{s.rank}</span>
            </div>
          </div>
        ) : (
          <div key={`empty-${i}`} className={cx('ence-step is-empty', `is-${[2, 1, 3][i]}`)} />
        )
      )}
    </section>
  );
}

function Num({ label, value, sub }: { label: string; value: string; sub?: string }) {
  return (
    <div className="ence-num">
      <span className="ence-num-label">{label}</span>
      <b>{value}</b>
      {sub ? <span className="ence-num-sub">{sub}</span> : null}
    </div>
  );
}

function TimelineRow({ round, cover }: { round: EventRound; cover: string | null }) {
  const singers = round.scores
    .filter((s) => s.singer_name)
    .slice()
    .sort((a, b) => b.score - a.score);
  return (
    <li className="ence-round">
      <span className="ence-round-time">{clockOf(round.played_at)}</span>
      {cover ? <img className="ence-round-cover" src={cover} alt="" /> : <span className="ence-round-cover" />}
      <span className="ence-round-song">
        <b>{round.title}</b>
        <span>{round.artist}</span>
      </span>
      <span className="ence-round-singers">
        {singers.map((s, i) => (
          <span key={s.mic_number} className={cx('ence-round-singer', i === 0 && singers.length > 1 && 'is-top')}>
            {s.singer_name} <b>{thousands(s.score)}</b>
          </span>
        ))}
      </span>
    </li>
  );
}
