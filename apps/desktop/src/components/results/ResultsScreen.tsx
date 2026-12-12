import { useEffect, useMemo, useState } from 'react';
import { useNameEmojis } from '../../services/nameEmojis';
import { useShell } from '../../shell/ShellContext';
import { useSettings } from '../../hooks/useSettings';
import {
  eventActive,
  eventNameSinger,
  getLibrarySong,
  namesAdd,
  namesList,
  namesRemove,
  previewPlay,
  previewStop,
  resultGet,
} from '../../services/api';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import type { ResultsData } from '../../shell/types';
import type { MicColor, SingSessionResult, SongDetail } from '../../ipc/bindings';
import { ResultsView } from './ResultsView';
import { rankSlots, type ResultSlot, type ResultsViewProps } from './resultsModel';

/*
 * The Results container (Encore, 2026-11-15): loads the session result the song saved, adds each mic's colour and the
 * ranks, and renders the View. Back to library goes back; Sing again sings the same song with the same singers (or
 * opens Get Ready when the setup isn't known); a name given to an anonymous singer joins the name list.
 * Records and personal bests have no IPC yet, so none show.
 */

/** The music under Results starts once the screen has faded in. */
const RESULTS_MUSIC_DELAY_MS = 600;

export function ResultsScreen({ resultId, data }: { resultId: string; data: ResultsData }) {
  const { back, singAgain, openGetReady, configuredMics = [] } = useShell();
  const { settings } = useSettings();
  const [session, setSession] = useState<SingSessionResult | null>(null);
  const [players, setPlayers] = useState<string[]>([]);
  const nameEmojis = useNameEmojis();
  const [detail, setDetail] = useState<SongDetail | null>(null);
  // The event running now: the round counts for it (a made-up debug round doesn't).
  const [eventName, setEventName] = useState<string | null>(null);
  useEffect(() => {
    if (data.debug) return;
    eventActive()
      .then((e) => setEventName(e?.name ?? null))
      .catch(() => setEventName(null));
  }, [data.debug]);

  useEffect(() => {
    if (data.debug) setSession(data.debug.session);
    else
      resultGet(resultId)
        .then(setSession)
        .catch((err) => console.warn('[Results] Could not load the result:', err));
    namesList()
      .then((list) => setPlayers(list ?? []))
      .catch(() => setPlayers([]));
    // The song's best ever, for the card (the round just saved is in it).
    getLibrarySong(data.songId)
      .then(setDetail)
      .catch(() => setDetail(null));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [resultId, data.songId]);

  const props = useMemo<ResultsViewProps | null>(() => {
    if (!session) return null;
    const summary = data.summary;
    const best = detail?.best_score ?? null;
    const colorOf = (mic: number): MicColor =>
      data.debug?.colors[mic] ?? configuredMics.find((m) => m.number === mic)?.color ?? 'grey';
    const slots: ResultSlot[] = session.slots.map((s) => ({
      mic_number: s.mic_number,
      part_index: s.part_index,
      color: colorOf(s.mic_number),
      singer: s.singer,
      difficulty: s.difficulty,
      received_frames: s.received_frames,
      stats: s.stats,
      best_line: s.best_line,
      rank: null,
      highlight: null,
    }));
    return {
      song: {
        title: summary.title,
        artist: summary.artist,
        cover: summary.cover ? (getMediaUrlSync(summary.cover) ?? null) : null,
        screen_color: summary.screen_color ?? null,
        part_names: summary.is_duet ? [summary.p1_name ?? 'Part 1', summary.p2_name ?? 'Part 2'] : [''],
        is_duet: summary.is_duet,
        year: summary.year,
        genre: summary.genre,
        language: summary.language,
        edition: summary.edition,
        duration_ms: summary.duration_ms,
        note_count: summary.note_count,
        play_count: detail ? detail.play_count : null,
      },
      key_shift: session.key_shift,
      slots: rankSlots(slots),
      players,
      progress: data.progress ? { duration_ms: data.progress.durationMs, by_mic: data.progress.byMic } : null,
      // New: set in the last ten minutes by a score of this round.
      best: best
        ? {
            score: best.score,
            name: best.singer_name,
            isNew: Date.now() / 1000 - best.played_at < 600 && session.slots.some((s) => s.stats.score === best.score),
          }
        : null,
    };
  }, [session, data.summary, data.progress, data.debug, configuredMics, players, detail]);

  // The song plays on under Results from where the most happens (its preview start), at the level for choosing a
  // song (the preview bus), once the screen has come in; leaving Results stops it.
  useEffect(() => {
    const audio = data.summary.mp3;
    if (!audio || data.summary.broken_reason) return;
    const duration = data.summary.duration_ms || 0;
    const start = data.summary.preview_start_ms ?? (duration > 0 ? duration * 0.3 : 0);
    let started = false;
    const timer = window.setTimeout(() => {
      started = true;
      previewPlay(audio, null, null, start).catch((err) => console.warn('[results] music failed:', err));
    }, RESULTS_MUSIC_DELAY_MS);
    return () => {
      window.clearTimeout(timer);
      if (started) previewStop().catch(() => {});
    };
  }, [data.summary]);

  // data-result-id: the harness reads the saved result's id from the screen (test-score).
  if (!props) return <div className="enc" data-screen="results" data-result-id={resultId} />;

  return (
    <div data-result-id={resultId} style={{ display: 'contents' }}>
      <ResultsView
        still={settings.reduce_motion}
        props={{
          ...props,
          onBackToLibrary: back,
          onSingAgain: () => {
            if (data.song && data.singers) {
              singAgain({
                songId: data.songId,
                song: data.song,
                summary: data.summary,
                singers: data.singers,
                transposition: data.transposition,
                isMultiplayer: (data.singers?.length ?? 1) > 1,
              });
            } else {
              openGetReady(data.songId, data.summary, data.song);
            }
          },
          event: eventName ? { name: eventName } : null,
          onNamed: (mic, name) => {
            namesAdd(name).catch(console.warn);
            // A name given now counts the round for that singer in its event.
            if (!data.debug) eventNameSinger(resultId, mic, name).catch(console.warn);
          },
          emojis: nameEmojis,
          onNameDeleted: (name) => {
            setPlayers((list) => list.filter((n) => n !== name));
            namesRemove(name).catch(console.warn);
          },
        }}
      />
    </div>
  );
}
