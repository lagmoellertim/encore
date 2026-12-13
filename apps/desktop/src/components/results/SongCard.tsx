import { useEffect, useState, type ReactNode } from 'react';
import { Icon, cx } from '../../design-system/encore';
import type { ResultSlot, ResultsSong } from './resultsModel';

/*
 * Results' song card, in the song's colour: the cover (drifting slowly), the title, what the song file tells (year,
 * genre, language) and a few numbers that count up (length, times sung, notes, key). Once the race is over its
 * highlights come in: the best line with who sang it, the longest streak, the notes everyone hit, the golden notes
 * and the best ever on the song. Until then they wait under a shimmer, so the card gives nothing away.
 */

const thousands = (n: number) => Math.round(n).toLocaleString('en-US');
const clock = (ms: number) => {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};

/** Counts from 0 to `to` over `ms` after `delay`, easing out; `to` at once when still. */
function useCount(to: number, delay: number, still: boolean, ms = 900): number {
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

function Tile({ label, children, delay }: { label: string; children: ReactNode; delay: number }) {
  return (
    <div className="encr-tile" style={{ animationDelay: `${delay}ms` }}>
      <span className="encr-tile-label">{label}</span>
      <span className="encr-tile-value">{children}</span>
    </div>
  );
}

export interface SongCardProps {
  song: ResultsSong;
  keyLabel: string;
  /** The singers' results, with the names the rows show. */
  singers: { slot: ResultSlot; name: string }[];
  best: { score: number; name: string | null; isNew: boolean } | null | undefined;
  /** The race is over: the highlights come in. */
  done: boolean;
  still: boolean;
}

export function SongCard({ song, keyLabel, singers, best, done, still }: SongCardProps) {
  const plays = useCount(song.play_count ?? 0, 500, still);
  const notes = useCount(song.note_count ?? 0, 600, still);
  const length = useCount(song.duration_ms ?? 0, 400, still);

  const scored = singers.filter((s) => s.slot.received_frames);
  const notesHit = scored.reduce((n, s) => n + s.slot.stats.notes_hit, 0);
  const notesTotal = scored.reduce((n, s) => n + s.slot.stats.notes_total, 0);
  const goldenHit = scored.reduce((n, s) => n + s.slot.stats.golden_hits, 0);
  const goldenTotal = scored.reduce((n, s) => n + s.slot.stats.golden_total, 0);
  const bestLine = scored
    .filter((s) => s.slot.best_line?.text.trim())
    .sort((a, b) => (b.slot.best_line?.hit_ratio ?? 0) - (a.slot.best_line?.hit_ratio ?? 0))[0];
  const streak = scored.slice().sort((a, b) => b.slot.stats.max_combo - a.slot.stats.max_combo)[0];
  const chips = [song.year ? String(song.year) : null, song.genre, song.language, song.edition].filter(
    (c): c is string => !!c && !!c.trim()
  );

  return (
    <aside className={cx('encr-card', done && 'is-done')} aria-label="Song">
      <div className="encr-cover">
        {song.cover ? <img src={song.cover} alt="" /> : <span className="encr-cover-none" />}
      </div>
      <div className="encr-meta">
        <span className="encr-overline">{song.is_duet ? 'Duet' : 'Solo'}</span>
        <h2 className="encr-title">{song.title}</h2>
        <span className="encr-artist">{song.artist}</span>
      </div>
      {chips.length ? (
        <div className="encr-chips">
          {chips.map((c, i) => (
            <span key={c} className="encr-chip" style={{ animationDelay: `${300 + i * 80}ms` }}>
              {c}
            </span>
          ))}
        </div>
      ) : null}
      <div className="encr-tiles">
        {song.duration_ms ? (
          <Tile label="Length" delay={350}>
            {clock(length)}
          </Tile>
        ) : null}
        {song.play_count != null ? (
          <Tile label="Sung" delay={420}>
            {Math.round(plays)}×
          </Tile>
        ) : null}
        {song.note_count ? (
          <Tile label="Notes" delay={490}>
            {thousands(notes)}
          </Tile>
        ) : null}
        <Tile label="Key" delay={560}>
          {keyLabel}
        </Tile>
      </div>

      <div className={cx('encr-highlights', !done && 'is-waiting')}>
        {!done ? (
          <>
            <span className="encr-wait" />
            <span className="encr-wait is-short" />
          </>
        ) : (
          <>
            {bestLine?.slot.best_line ? (
              <figure className="encr-quote encr-appear">
                <blockquote>“{bestLine.slot.best_line.text.trim()}”</blockquote>
                <figcaption>
                  Best line · {bestLine.name} · {Math.round(bestLine.slot.best_line.hit_ratio * 100)}%
                </figcaption>
              </figure>
            ) : null}
            <dl className="encr-facts encr-appear">
              {streak && streak.slot.stats.max_combo > 1 ? (
                <div>
                  <dt>Longest streak</dt>
                  <dd>
                    <b>{streak.slot.stats.max_combo}</b> notes{scored.length > 1 ? ` · ${streak.name}` : ''}
                  </dd>
                </div>
              ) : null}
              {notesTotal > 0 ? (
                <div>
                  <dt>Notes together</dt>
                  <dd>
                    <b>{thousands(notesHit)}</b> of {thousands(notesTotal)}
                  </dd>
                </div>
              ) : null}
              {goldenTotal > 0 ? (
                <div>
                  <dt>Golden notes</dt>
                  <dd>
                    <span>
                      <Icon name="star" size={16} filled /> <b>{goldenHit}</b> of {goldenTotal}
                    </span>
                  </dd>
                </div>
              ) : null}
              {best ? (
                <div className="is-wide">
                  <dt>Best ever</dt>
                  <dd>
                    <b>{thousands(best.score)}</b>
                    {best.name ? <span>· {best.name}</span> : null}
                    {best.isNew ? <em className="encr-newbest encr-pop-in">New best!</em> : null}
                  </dd>
                </div>
              ) : null}
            </dl>
          </>
        )}
      </div>
    </aside>
  );
}
