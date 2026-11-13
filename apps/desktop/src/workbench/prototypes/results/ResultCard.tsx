import { createContext, useContext, type CSSProperties, type ReactNode } from 'react';
import { Button, Icon, Tag } from '../../../design-system';
import { useFocusable } from '../../../focus';
import type { RatingGrade } from '../../../ipc/bindings';
import { ResultsIcon } from './icons';
import type { Entry } from './model';

/*
 * The Results rows, cards and hero. Drawn here for now (exploring allows it, doc-4). They move to the
 * design system when doc-28 is approved: ResultRow, ResultHero, RankBadge, RecordBadge, StatChip.
 */

export interface ResultsCtx {
  /** The arrival is running: the first press ends it and does nothing else. */
  running: boolean;
  /** Ends the arrival. Returns true when it was running. */
  endArrival(): boolean;
  /** Opens the name picker for an anonymous mic. */
  openPicker(mic: number): void;
}

export const ResultsContext = createContext<ResultsCtx | null>(null);

export function useResultsCtx(): ResultsCtx {
  const ctx = useContext(ResultsContext);
  if (!ctx) throw new Error('Results rows must sit inside ResultsScreen');
  return ctx;
}

/** Rating words and stars, per RatingGrade. The thresholds live in Rust; the words and stars stay as they are. */
export const RATING: Record<RatingGrade, { word: string; stars: number }> = {
  ToneDeaf: { word: 'Tone Deaf', stars: 0.5 },
  Amateur: { word: 'Amateur', stars: 1.5 },
  Wannabe: { word: 'Wannabe', stars: 2 },
  Hopeful: { word: 'Hopeful', stars: 3 },
  RisingStar: { word: 'Rising Star', stars: 3.5 },
  LeadSinger: { word: 'Lead Singer', stars: 4.5 },
  Superstar: { word: 'Superstar', stars: 5 },
};

export type RowSize = 'lead' | 'plead' | 'full' | 'sm' | 'compact';

/** Half stars: each star fills by its share of the value. Gold is reward only. */
export function Stars({ value }: { value: number }) {
  return (
    <span className="rs-stars" role="img" aria-label={`${value} of 5 stars`}>
      {[0, 1, 2, 3, 4].map((i) => {
        const fill = Math.min(1, Math.max(0, value - i));
        return (
          <i key={i}>
            <Icon name="star" size={22} filled className="rs-star-empty" />
            <b style={{ width: `${fill * 100}%` }}>
              <Icon name="star" size={22} filled className="rs-star-full" />
            </b>
          </i>
        );
      })}
    </span>
  );
}

/** The score as it counts up: the number, the stars and the rating word. */
function ScoreBlock({ e }: { e: Entry }) {
  if (!e.scored) {
    return (
      <div className="rs-sc">
        <span className="rs-num rs-d">—</span>
        <div className="rs-under">
          <span className="rs-rw" style={{ color: 'var(--ink-soft)' }}>
            Not scored
          </span>
        </div>
      </div>
    );
  }
  const rating = RATING[e.slot.stats.rating];
  const done = e.motion.done;
  return (
    <div className="rs-sc">
      <span className="rs-num rs-d">{e.shown.toLocaleString('en')}</span>
      <div className="rs-under">
        <Stars value={rating.stars * e.motion.k} />
        <span className={`rs-rw${e.lit ? ' is-gold' : ''}`} style={{ visibility: done ? 'visible' : 'hidden' }}>
          {rating.word}
        </span>
      </div>
    </div>
  );
}

/** A gold pill with an icon: "New song record" or "New personal best". Pops in, then shines. */
export function RecordBadge({ e }: { e: Entry }) {
  if (!e.highlight) return null;
  const record = e.highlight === 'record';
  const pop = e.motion.pop;
  return (
    <span className="rs-hl" data-hl={e.mic} style={{ transform: `scale(${pop})`, visibility: pop > 0 ? 'visible' : 'hidden' }}>
      <ResultsIcon name={record ? 'trophy' : 'up'} size={20} filled={false} />
      {record ? 'New song record' : 'New personal best'}
    </span>
  );
}

/** The rank in a circle. Rank 1 is gold, with a crown once its count has ended. */
export function RankBadge({ e }: { e: Entry }) {
  if (!e.scored) return <div />;
  const crown = e.lit && e.rank === 1;
  return (
    <div className={`rs-badge rs-d${e.lit ? ' first' : ''}`} data-badge={e.mic}>
      {crown ? (
        <span className="rs-crown">
          <ResultsIcon name="crown" size={40} filled />
        </span>
      ) : null}
      {e.rank}
    </div>
  );
}

/** One stat under the name: notes, golden notes, best line. */
function StatChip({ icon, value, label, gold }: { icon: 'target' | 'note' | 'star'; value: string; label: string; gold?: boolean }) {
  return (
    <span className={`rs-chip${gold ? ' g' : ''}`}>
      {icon === 'star' ? <Icon name="star" size={22} filled className="rs-gold-icon" /> : <ResultsIcon name={icon} size={22} />}
      {value} <span>{label}</span>
    </span>
  );
}

/** The stats of a scored row. `notes` is the short form: notes only. `two` leaves out the best line. */
function Chips({ e, mode }: { e: Entry; mode: 'all' | 'two' | 'notes' }) {
  const s = e.slot.stats;
  const notes = s.notes_total ? Math.round((s.notes_hit / s.notes_total) * 100) : 0;
  const best = e.slot.best_line ? Math.round(e.slot.best_line.hit_ratio * 100) : null;
  return (
    <div className="rs-chips">
      <StatChip icon="target" value={`${notes}%`} label="notes" />
      {mode !== 'notes' && s.golden_total > 0 ? <StatChip icon="star" value={`${s.golden_hits}/${s.golden_total}`} label="golden" gold /> : null}
      {mode === 'all' && best != null ? <StatChip icon="note" value={`${best}%`} label="best line" /> : null}
    </div>
  );
}

/** Add a name: on a scored anonymous row. Confirm opens the name picker. */
export function AddNameButton({ e }: { e: Entry }) {
  const ctx = useResultsCtx();
  const { ref, focused, focusProps } = useFocusable<HTMLDivElement>({
    id: `add-${e.mic}`,
    onConfirm: () => {
      if (ctx.endArrival()) return;
      ctx.openPicker(e.mic);
    },
  });
  return (
    <div ref={ref} {...focusProps} className="rs-addwrap">
      <Button variant="secondary" size="m" focused={focused}>
        Add a name to keep this score
      </Button>
    </div>
  );
}

function rowStyle(e: Entry, extra: CSSProperties = {}): CSSProperties {
  const appear = e.motion.appear;
  return {
    ['--mc' as string]: e.color,
    opacity: appear * (e.scored ? 1 : 0.5),
    transform: `translateY(${(1 - appear) * 40}px)`,
    ...extra,
  };
}

function Bar({ e, vertical }: { e: Entry; vertical?: boolean }) {
  const pct = e.slot.stats.score / 100 * e.motion.k;
  return vertical ? <div className="rs-bar" style={{ height: `${pct}%` }} /> : <div className="rs-bar" style={{ width: `${pct}%` }} />;
}

/** A ranked row: the leader, a part's leader, full, small and compact forms. */
export function ResultRow({ e, size, narrow, threeParts, nobody }: { e: Entry; size: RowSize; narrow: boolean; threeParts: boolean; nobody: boolean }) {
  const big = size === 'lead' || size === 'plead' || size === 'full';
  const lit = e.lit && (size === 'lead' || size === 'plead');
  const canAdd = e.canAdd;
  const hl = e.highlight && e.scored ? <RecordBadge e={e} /> : null;
  let line2: ReactNode = null;
  if (!e.scored) {
    line2 = <div className="rs-dimtxt">{nobody ? 'No singing heard' : 'Mic lost for the whole song'}</div>;
  } else if (canAdd) {
    line2 = size === 'compact' ? null : (
      <div className="rs-line1">
        <AddNameButton e={e} />
      </div>
    );
  } else if (size === 'compact') {
    line2 = null;
  } else if (big && !narrow) {
    line2 = <Chips e={e} mode="all" />;
  } else {
    line2 = (
      <div className="rs-line1">
        {hl ?? <Chips e={e} mode={threeParts || !big ? 'notes' : 'two'} />}
      </div>
    );
  }
  return (
    <div
      className={`rs-row ${size}${lit ? ' lit' : ''}`}
      style={rowStyle(e)}
      title={e.scored && e.slot.best_line ? `Best line: ${e.slot.best_line.text}` : undefined}
    >
      <div className="rs-clip">
        <div className="rs-track">
          <Bar e={e} />
        </div>
        <div className="rs-edge" />
      </div>
      <RankBadge e={e} />
      <div className="rs-who">
        <div className="rs-line1">
          <span className="rs-mt">{e.mic}</span>
          <span className={`rs-nm${e.anonymous ? ' anon' : ''}`}>{e.name}</span>
          <Tag>{cap(e.slot.difficulty)}</Tag>
          {big && !narrow ? hl : null}
          {canAdd && size === 'compact' ? <AddNameButton e={e} /> : null}
        </div>
        {line2}
      </div>
      <ScoreBlock e={e} />
    </div>
  );
}

/** One card of the card row: its bar fills from the bottom. */
export function ResultCard({ e, compact }: { e: Entry; compact: boolean }) {
  const lit = e.lit;
  return (
    <div className={`rs-card${e.rank === 1 ? ' lead' : ''}${lit ? ' lit' : ''}${compact ? ' compact' : ''}`} style={rowStyle(e)}>
      <div className="rs-clip">
        <Bar e={e} vertical />
      </div>
      <RankBadge e={e} />
      <span className="rs-mt">{e.mic}</span>
      <span className={`rs-nm${e.anonymous ? ' anon' : ''}`}>{e.name}</span>
      <Tag>{cap(e.slot.difficulty)}</Tag>
      <RecordBadge e={e} />
      {e.canAdd ? <AddNameButton e={e} /> : e.scored ? <Chips e={e} mode={compact ? 'notes' : 'all'} /> : <div className="rs-dimtxt">Mic lost for the whole song</div>}
      <ScoreBlock e={e} />
    </div>
  );
}

/** One singer, centered or on the left of the winner layout: a tall card with the bar filling from the bottom. */
export function ResultHero({ e }: { e: Entry }) {
  return (
    <div className={`rs-hero${e.lit ? ' lit' : ''}`} style={rowStyle(e)}>
      <div className="rs-clip">
        <Bar e={e} vertical />
      </div>
      <RankBadge e={e} />
      <div className="rs-line1">
        <span className="rs-mt">{e.mic}</span>
        <span className={`rs-nm${e.anonymous ? ' anon' : ''}`}>{e.name}</span>
        <Tag>{cap(e.slot.difficulty)}</Tag>
      </div>
      <div className="rs-line1">
        <RecordBadge e={e} />
        {e.canAdd ? <AddNameButton e={e} /> : null}
      </div>
      <Chips e={e} mode="all" />
      <ScoreBlock e={e} />
    </div>
  );
}

function cap(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}
