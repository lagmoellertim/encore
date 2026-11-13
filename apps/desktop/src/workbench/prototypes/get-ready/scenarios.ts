import type { Difficulty, GetReadyPart, GetReadySlot, Mic, SongSummary } from '../../../ipc/bindings';
import type { GetReadyData } from '../../../components/get-ready/GetReadyView';
import type { Scenario } from '../../registry';
import { SONGS, mics } from '../../scenarios';

/*
 * Get Ready scenarios (bd-p2.30.4): mocked View props built from workbench/scenarios. The mics, songs and
 * levels are the shared mocks; the singers, parts and mic states are what each scenario names.
 */

/** The name list the singer picker shows. */
const NAMES = ['Ana', 'Ben', 'Cleo', 'Dev', 'Eli', 'Fay', 'Gus', 'Hana'];

/** Exactly 24 characters: the longest name a singer can type. */
const LONG_NAME = 'Esperanza Marisol Ortega';

const DIFFICULTIES: Difficulty[] = ['normal', 'easy', 'hard', 'normal'];

const SOLO: GetReadyPart[] = [{ part_index: 0, name_from_file: null, voice_label: null }];

const DUET: GetReadyPart[] = [
  { part_index: 0, name_from_file: 'Mara', voice_label: 'higher' },
  { part_index: 1, name_from_file: 'Leo', voice_label: 'lower' },
];

/** Every mic connected, so no scenario shows a notice it does not name. */
function connectedMics(count: number): Mic[] {
  return mics(count).map((m) => ({ ...m, connected: true, status: 'connected' as const }));
}

/** One slot per mic, in mic order. `singers[i]` is null for a guest; `partOf` places each slot in a part. */
function slotsFor(micList: Mic[], singers: (string | null)[], partOf: (i: number) => number = () => 0): GetReadySlot[] {
  return micList.map((m, i) => ({
    mic_number: m.number,
    part_index: partOf(i),
    singer: singers[i] ?? null,
    difficulty: DIFFICULTIES[i % DIFFICULTIES.length],
  }));
}

function screenFor(song: SongSummary, micList: Mic[], slots: GetReadySlot[], parts: GetReadyPart[], extras: Partial<GetReadyData> = {}): GetReadyData {
  return {
    screenColor: song.screen_color ?? '#7A3BD9',
    song: null,
    summary: song,
    coverUrl: song.cover ?? null,
    parts,
    slots,
    mics: micList,
    names: NAMES,
    currentKey: 0,
    lastKey: -2,
    guideVocalPct: 50,
    hasVocalTrack: false,
    previewPlaying: false,
    reduceMotion: false,
    ...extras,
  };
}

const WITH_VIDEO = SONGS[0];
const WITHOUT_VIDEO = SONGS.find((s) => !s.has_video) ?? SONGS[1];

function scenarios(): Scenario<GetReadyData>[] {
  const solo1 = connectedMics(1);
  const solo2 = connectedMics(2);
  const solo4 = connectedMics(4);
  const solo8 = connectedMics(8);

  const duetMics = connectedMics(2);
  const missing = connectedMics(3).map((m) => (m.number === 2 ? { ...m, connected: false, status: 'missing' as const } : m));
  const identify = connectedMics(3).map((m) => (m.number === 3 ? { ...m, status: 'needs_identifying' as const } : m));
  const guestMics = connectedMics(2);

  return [
    {
      id: 'solo-1',
      label: 'Solo, 1 mic',
      props: screenFor(WITH_VIDEO, solo1, slotsFor(solo1, ['Ana']), SOLO),
    },
    {
      id: 'solo-2',
      label: 'Solo, 2 mics',
      props: screenFor(WITH_VIDEO, solo2, slotsFor(solo2, ['Ana', 'Ben']), SOLO),
    },
    {
      id: 'solo-4',
      label: 'Solo, 4 mics',
      props: screenFor(WITH_VIDEO, solo4, slotsFor(solo4, ['Ana', 'Ben', null, 'Dev']), SOLO),
    },
    {
      id: 'solo-8',
      label: 'Solo, 8 mics',
      props: screenFor(WITH_VIDEO, solo8, slotsFor(solo8, ['Ana', 'Ben', 'Cleo', 'Dev', 'Eli', 'Fay', 'Gus', null]), SOLO),
    },
    {
      id: 'duet',
      label: 'Duet, two parts',
      props: screenFor(
        WITH_VIDEO,
        duetMics,
        slotsFor(duetMics, ['Ana', 'Ben'], (i) => i),
        DUET,
        { hasVocalTrack: true }
      ),
    },
    {
      id: 'mic-missing',
      label: 'Mic 2 missing',
      props: screenFor(WITH_VIDEO, missing, slotsFor(missing, ['Ana', 'Ben', 'Cleo']), SOLO),
    },
    {
      id: 'mic-identify',
      label: 'Mic 3 needs identifying',
      props: screenFor(WITH_VIDEO, identify, slotsFor(identify, ['Ana', 'Ben', null]), SOLO),
    },
    {
      id: 'guest-and-long-name',
      label: 'Guest, and a 24-character name',
      props: screenFor(WITH_VIDEO, guestMics, slotsFor(guestMics, [LONG_NAME, null]), SOLO),
    },
    {
      id: 'no-video',
      label: 'Song with no video',
      props: screenFor(WITHOUT_VIDEO, solo2, slotsFor(solo2, ['Ana', 'Ben']), SOLO),
    },
  ];
}

export const GET_READY_SCENARIOS: Scenario<GetReadyData>[] = scenarios();
