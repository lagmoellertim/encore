import { useEffect, useMemo, useState } from 'react';
import { useShell } from '../../shell/ShellContext';
import { useSettings } from '../../hooks/useSettings';
import { namesAdd, namesList, namesRemove, resultGet } from '../../services/api';
import { getMediaUrlSync } from '../../lib/mediaUrl';
import type { ResultsData } from '../../shell/types';
import type { MicColor, SingSessionResult } from '../../ipc/bindings';
import { ResultsView } from './ResultsView';
import { rankSlots, type ResultSlot, type ResultsViewProps } from './resultsModel';

/*
 * The Results container (Encore, 2026-11-15): loads the session result the song saved, adds each mic's colour and the
 * ranks, and renders the View. Back to library goes back; Sing again sings the same song with the same singers (or
 * opens Get Ready when the setup isn't known); a name given to an anonymous singer joins the name list.
 * Records and personal bests have no IPC yet, so none show.
 */

export function ResultsScreen({ resultId, data }: { resultId: string; data: ResultsData }) {
  const { back, singAgain, openGetReady, configuredMics = [] } = useShell();
  const { settings } = useSettings();
  const [session, setSession] = useState<SingSessionResult | null>(null);
  const [players, setPlayers] = useState<string[]>([]);

  useEffect(() => {
    resultGet(resultId)
      .then(setSession)
      .catch((err) => console.warn('[Results] Could not load the result:', err));
    namesList()
      .then((list) => setPlayers(list ?? []))
      .catch(() => setPlayers([]));
  }, [resultId]);

  const props = useMemo<ResultsViewProps | null>(() => {
    if (!session) return null;
    const summary = data.summary;
    const colorOf = (mic: number): MicColor => configuredMics.find((m) => m.number === mic)?.color ?? 'grey';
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
      },
      key_shift: session.key_shift,
      slots: rankSlots(slots),
      players,
    };
  }, [session, data.summary, configuredMics, players]);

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
          onNamed: (_mic, name) => {
            namesAdd(name).catch(console.warn);
          },
          onNameDeleted: (name) => {
            setPlayers((list) => list.filter((n) => n !== name));
            namesRemove(name).catch(console.warn);
          },
        }}
      />
    </div>
  );
}
