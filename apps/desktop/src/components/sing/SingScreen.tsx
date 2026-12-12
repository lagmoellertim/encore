import { useMemo } from 'react';
import type { SingSetup } from '../../shell/types';
import { useSettings } from '../../hooks/useSettings';
import { setMediaVocalVolume } from '../../services/api';
import { useSingSession } from './useSingSession';
import { useNameEmojis } from '../../services/nameEmojis';
import { roundEmojis } from '../../lib/emojis';
import type { LayoutPart, LayoutSinger } from './singLayout';
import { SingView } from './SingView';

/**
 * The Sing container: runs the session, reads the settings, maps the setup into
 * the View's props, and saves what the pause menu changes. The View draws and reports actions.
 */

export interface SingScreenProps {
  setup: SingSetup;
}

export function SingScreen({ setup }: SingScreenProps) {
  const { settings, updateSettings } = useSettings();

  const session = useSingSession(setup);

  const nameEmojis = useNameEmojis();
  const layoutSingers: LayoutSinger[] = useMemo(() => {
    const numSongParts = setup.song.parts?.length || 1;
    if (setup.slots) {
      // Each singer's emoji: one per round, the first singer who has it keeps it (lib/emojis.ts).
      const emojis = roundEmojis(
        setup.slots.map((s) => ({ mic: s.mic_number, name: s.singer.type === 'named' ? s.singer.name : null })),
        nameEmojis
      );
      return setup.slots.map((s) => {
        const matchingSinger = setup.singers?.find((si) => {
          const micNum = si.mic?.id?.match(/\d+/) ? parseInt(si.mic.id.match(/\d+/)![0], 10) : undefined;
          return micNum === s.mic_number;
        });
        const partIndex = Math.min(Math.max(0, s.part_index), numSongParts - 1);
        const name = s.singer.type === 'named' ? s.singer.name : 'Guest';
        const color = matchingSinger?.player?.color || matchingSinger?.mic?.color || 'cyan';
        return {
          micNumber: s.mic_number,
          partIndex,
          name,
          color,
          emoji: emojis[s.mic_number],
        };
      });
    }
    return setup.singers.map((s, idx) => {
      const micNum = s.mic?.id?.match(/\d+/) ? parseInt(s.mic.id.match(/\d+/)![0], 10) : idx + 1;
      const rawPart = s.trackNumber > 0 ? s.trackNumber - 1 : 0;
      const partIndex = Math.min(Math.max(0, rawPart), numSongParts - 1);
      return {
        micNumber: micNum,
        partIndex,
        name: s.player?.name || `Player ${idx + 1}`,
        color: s.player?.color || s.mic?.color || 'cyan',
      };
    });
  }, [setup.slots, setup.singers, setup.song.parts, nameEmojis]);

  const layoutParts: LayoutPart[] = useMemo(() => {
    if (setup.song.parts && setup.song.parts.length > 0) {
      return setup.song.parts.map((p, idx) => ({
        index: idx,
        name: p.name || `Part ${String.fromCharCode(65 + idx)}`,
      }));
    }
    return [{ index: 0, name: 'Part A' }];
  }, [setup.song.parts]);

  // The guide vocal level is one saved level for all songs: the pause menu saves it and the song uses it.
  const saveGuideVocal = (vol: number) => {
    setMediaVocalVolume(vol).catch(() => {});
    updateSettings({ guide_vocal_volume: vol }).catch(() => {});
  };

  const saveSingersVolume = (vol: number) => {
    updateSettings({ voice_volume: vol }).catch(console.warn);
  };

  return (
    <SingView
      summary={setup.summary}
      song={setup.song}
      timeline={session.timeline}
      parts={layoutParts}
      singers={layoutSingers}
      laneMode={settings.lane_mode || 'part'}
      source={session.source}
      missingMics={session.missingMics}
      videoStreamUrl={session.videoStreamUrl}
      videoPending={session.videoPending}
      videoEnabled={settings.video_default !== false}
      reduceMotion={Boolean(settings.reduce_motion)}
      showRatings={settings.line_ratings !== false}
      keyShift={session.keyShift}
      isPaused={session.isPaused}
      waitingForSplit={session.waitingForSplit}
      autoPauseState={session.autoPauseState}
      countUntilMs={session.countUntilMs}
      hasVocals={session.guideVocal}
      guideVocalVolume={session.vocalVolume}
      singersVolume={settings.voice_volume ?? 0}
      onPause={() => {
        void session.pause();
      }}
      onResume={() => {
        void session.resume();
      }}
      onSeek={(ms) => {
        void session.seek(ms);
      }}
      onFinish={() => {
        void session.finish();
      }}
      onRestart={() => {
        void session.restart();
      }}
      onQuit={() => {
        void session.exit();
      }}
      onGuideVocalChange={saveGuideVocal}
      onSingersVolumeChange={saveSingersVolume}
    />
  );
}
