import type { ReactNode } from 'react';
import type { SongSummary } from '../viewTypes';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import { Glyph, HeartIcon, Marquee } from '../../design-system/encore';
import type { EncoreSongInfo } from './songInfo';

/** The focused song, in its own colour: cover with the chorus preview, title, preview lane, facts, Sing and Favorite. */
export function SongCard({
  song,
  info,
  favorite,
  previewing,
  primaryLabel,
  onPrimary,
  onToggleFavorite,
  lane,
}: {
  song: SongSummary;
  info: EncoreSongInfo;
  favorite: boolean;
  /** The chorus preview is playing. */
  previewing: boolean;
  primaryLabel: string;
  onPrimary: () => void;
  onToggleFavorite: () => void;
  /** The preview lane (PreviewLane). */
  lane: ReactNode;
}) {
  return (
    <aside className="encl-card" aria-label="Selected song">
      <div className="encl-cover">
        {song.cover ? (
          <img src={getMediaUrlSync(song.cover) ?? song.cover} alt={`Cover of ${song.title}`} />
        ) : (
          <span className="encl-cover-none" aria-hidden="true" />
        )}
        {previewing ? (
          <div className="encl-previewing">
            <span className="encl-eq" aria-hidden="true">
              <span />
              <span />
              <span />
            </span>
            Previewing chorus
          </div>
        ) : null}
      </div>

      <div className="encl-meta">
        <div className="encl-meta-line">
          {[song.genre, song.year, info.length]
            .filter((part) => part !== null && part !== undefined && part !== '' && part !== 0)
            .flatMap((part, i) => [
              ...(i > 0
                ? [
                    <span key={`dot-${i}`} aria-hidden="true">
                      ·
                    </span>,
                  ]
                : []),
              <span key={`part-${i}`}>{part}</span>,
            ])}
        </div>
        <h1 className="encl-title" data-card-title>
          <Marquee key={song.id}>{song.title}</Marquee>
        </h1>
        <div className="encl-artist">
          <Marquee key={song.id}>{song.artist}</Marquee>
        </div>
      </div>

      {lane}

      <dl className="encl-facts">
        <div>
          <dt>Difficulty</dt>
          <dd className="encl-dots" role="img" aria-label={`Difficulty ${info.difficulty} of 5`}>
            {[1, 2, 3, 4, 5].map((n) => (
              <span key={n} className={n <= info.difficulty ? 'is-on' : undefined} />
            ))}
          </dd>
        </div>
        <div>
          <dt>Sing as</dt>
          <dd>{info.modes}</dd>
        </div>
        <div>
          <dt>Your best</dt>
          <dd>
            {info.best ?? 'Not sung yet'}
            {info.best ? <span className="encl-medal">{info.medal}</span> : null}
          </dd>
        </div>
      </dl>

      <div className="encl-actions">
        <button type="button" className="enc-btn encl-sing" onClick={onPrimary}>
          <Glyph action="confirm" className="encl-sing-badge" />
          <span>{primaryLabel}</span>
        </button>
        <button
          type="button"
          className="enc-btn encl-fav"
          onClick={onToggleFavorite}
          aria-label={favorite ? 'Remove from favorites' : 'Add to favorites'}
          aria-pressed={favorite}
        >
          <Glyph action="secondary" onSong />
          <HeartIcon filled={favorite} color="#14110F" size={30} />
        </button>
      </div>
    </aside>
  );
}
