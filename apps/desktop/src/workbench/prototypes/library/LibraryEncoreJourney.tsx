import { useEffect, useState } from 'react';
import type { GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { GetReadyPart, SongSummary } from '../../../ipc/bindings';
import { SongStage, type SongScreenStage } from '../../../components/song-stage/SongStage';
import { DEFAULT_NAMES, defaultSlots } from '../../mock/getReady';
import { useFramePaused } from '../../paused';
import type { IdeaProps } from '../../registry';
import { mics } from '../../scenarios';
import { EncoreGetReadyContainer } from '../get-ready/GetReadyEncore';
import { LibraryApproved, type LibraryScenarioProps } from './LibraryApproved';


/*
 * Encore, Library into Get Ready (2026-11-14): both Encore screens as one song screen. Sing moves the card from the
 * right to the left while the covers give way to the singers; Back on Get Ready moves it back. Get Ready is built
 * for the song sung: its parts from the song (two for a duet), three connected mics with a singer each, and the
 * mock's name list.
 */

const MIC_COUNT = 3;

function getReadyFor(song: SongSummary): GetReadyData {
  const parts: GetReadyPart[] = song.is_duet
    ? [
        { part_index: 0, name_from_file: song.p1_name ?? 'Part 1', voice_label: 'higher' },
        { part_index: 1, name_from_file: song.p2_name ?? 'Part 2', voice_label: 'lower' },
      ]
    : [{ part_index: 0, name_from_file: null, voice_label: null }];
  const micList = mics(MIC_COUNT).map((m) => ({ ...m, connected: true, status: 'connected' as const }));
  const slots = defaultSlots(micList, parts.length).map((s, i) => ({ ...s, singer: DEFAULT_NAMES[i] ?? null }));
  return {
    screenColor: song.screen_color ?? '#14110F',
    song: null,
    summary: song,
    coverUrl: song.cover ?? null,
    parts,
    slots,
    mics: micList,
    names: DEFAULT_NAMES,
    currentKey: 0,
    lastKey: null,
    guideVocalPct: 50,
    // The mock songs carry no vocal file; treat every song as having one so the Vocals control can be tried.
    hasVocalTrack: true,
    previewPlaying: false,
  };
}

/** How long the move takes (song-screen.css --encf-move), plus a little: Get Ready unmounts once it has faded out. */
const MOVE_MS = 680;

export function LibraryEncoreJourney({ knobs: _knobs, ...props }: IdeaProps<LibraryScenarioProps>) {
  const paused = useFramePaused();
  const [stage, setStage] = useState<SongScreenStage>('library');
  // The song on Get Ready; kept until Get Ready has faded out after Back.
  const [song, setSong] = useState<SongSummary | null>(null);
  useEffect(() => {
    if (stage !== 'library' || !song) return;
    const t = setTimeout(() => setSong(null), MOVE_MS);
    return () => clearTimeout(t);
  }, [stage, song]);

  return (
    <SongStage stage={stage} still={paused}>
      {(frame) => (
        <>
          <LibraryApproved
            {...props}
            frame={frame.library}
            active={stage === 'library'}
            onSing={(s) => {
              setSong(s);
              setStage('get-ready');
            }}
          />
          {song ? (
            <EncoreGetReadyContainer
              key={song.id}
              data={getReadyFor(song)}
              frame={frame.getReady}
              active={stage === 'get-ready'}
              onBack={() => setStage('library')}
            />
          ) : null}
        </>
      )}
    </SongStage>
  );
}
