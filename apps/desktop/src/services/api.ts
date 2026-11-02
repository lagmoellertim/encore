import { isTauri, convertFileSrc } from '@tauri-apps/api/core';
import { commands, events, unwrap } from '../ipc';
import {
  Song,
  SongSummary,
  AudioDeviceInfo,
  MicPitchEvent,
  PitchResult,
  PlayerPitchEvent,
  ChannelRoute,
  MediaSessionInfo,
  PlaybackState,
  RuntimeFlags,
} from '../types';

export { isTauri, convertFileSrc };

// Synchronous high-speed in-memory URL cache to avoid repeated transformations
const mediaUrlCache = new Map<string, string>();

export function getMediaUrlSync(filePath?: string | null): string | undefined {
  if (!filePath) return undefined;
  if (
    filePath.startsWith('http://') ||
    filePath.startsWith('https://') ||
    filePath.startsWith('data:') ||
    filePath.startsWith('blob:') ||
    filePath.startsWith('asset:')
  ) {
    return filePath;
  }

  const cached = mediaUrlCache.get(filePath);
  if (cached) return cached;

  if (isTauri()) {
    try {
      const converted = convertFileSrc(filePath);
      mediaUrlCache.set(filePath, converted);
      return converted;
    } catch (e) {
      console.warn('convertFileSrc error:', e);
    }
  }

  mediaUrlCache.set(filePath, filePath);
  return filePath;
}

export async function getMediaUrl(filePath?: string | null): Promise<string | undefined> {
  return getMediaUrlSync(filePath);
}

// Built-in mock songs as fallback (empty: songs must be supplied by user or test fixture)
const MOCK_SONGS: SongSummary[] = [];

export async function fetchSongLibrary(): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      const songs = await unwrap(commands.scanLibrary(null));
      if (songs && songs.length > 0) {
        return songs;
      }
    } catch (e) {
      console.warn('Failed to scan library via Tauri IPC, using fallback:', e);
    }
  }
  return MOCK_SONGS;
}

export async function openFolderDialog(): Promise<string | null> {
  if (isTauri()) {
    try {
      return await unwrap(commands.openFolderDialog());
    } catch (e) {
      console.warn('Failed to open native folder dialog:', e);
    }
  }
  return prompt('Enter full path to your existing UltraStar songs directory:');
}

export async function addLibraryFolder(folderPath: string): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.addLibraryFolder(folderPath));
    } catch (e) {
      console.error('Failed to add library folder:', e);
      throw e;
    }
  }
  return MOCK_SONGS;
}

export async function removeLibraryFolder(folderPath: string): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.removeLibraryFolder(folderPath));
    } catch (e) {
      console.error('Failed to remove library folder:', e);
      throw e;
    }
  }
  return MOCK_SONGS;
}

export async function getLibraryFolders(): Promise<string[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.getLibraryFolders());
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  }
  return ['songs'];
}

export async function loadSongDetails(filePath: string): Promise<Song> {
  if (isTauri()) {
    try {
      return await unwrap(commands.loadSongFile(filePath));
    } catch (e) {
      console.warn('Failed to load song file via Tauri IPC:', e);
    }
  }

  // Check if it's the duet mock song
  if (filePath.includes("Don't Go Breaking My Heart")) {
    return {
      header: {
        title: "Don't Go Breaking My Heart",
        artist: "Elton John & Kiki Dee",
        mp3: "audio.mp3",
        vocals: null,
        bpm: 131,
        gap: 500,
        cover: null,
        background: null,
        video: null,
        videogap: null,
        genre: "Pop Duet",
        year: 1976,
        language: "English",
        edition: null,
        creator: null,
        start: null,
        end: null,
        relative: false,
        bpm_changes: [],
        p1_name: "Elton",
        p2_name: "Kiki",
      },
      lines: [
        {
          player: 1,
          notes: [
            { player: 1, note_type: 'Regular', start_beat: 0, duration_beats: 4, pitch: 62, lyric: "Don't ", start_ms: 500, duration_ms: 458, end_ms: 958 },
            { player: 1, note_type: 'Regular', start_beat: 4, duration_beats: 4, pitch: 64, lyric: "go ", start_ms: 958, duration_ms: 458, end_ms: 1416 },
            { player: 1, note_type: 'Regular', start_beat: 8, duration_beats: 4, pitch: 67, lyric: "break-", start_ms: 1416, duration_ms: 458, end_ms: 1874 },
            { player: 1, note_type: 'Regular', start_beat: 12, duration_beats: 4, pitch: 64, lyric: "ing ", start_ms: 1874, duration_ms: 458, end_ms: 2332 },
            { player: 1, note_type: 'Regular', start_beat: 16, duration_beats: 6, pitch: 62, lyric: "my ", start_ms: 2332, duration_ms: 687, end_ms: 3019 },
            { player: 1, note_type: 'Regular', start_beat: 22, duration_beats: 8, pitch: 60, lyric: "heart", start_ms: 3019, duration_ms: 916, end_ms: 3935 },
          ],
          start_beat: 0,
          end_beat: 30,
          start_ms: 500,
          end_ms: 3935,
        },
        {
          player: 2,
          notes: [
            { player: 2, note_type: 'Regular', start_beat: 34, duration_beats: 4, pitch: 67, lyric: "I ", start_ms: 4393, duration_ms: 458, end_ms: 4851 },
            { player: 2, note_type: 'Regular', start_beat: 38, duration_beats: 4, pitch: 69, lyric: "could-", start_ms: 4851, duration_ms: 458, end_ms: 5309 },
            { player: 2, note_type: 'Regular', start_beat: 42, duration_beats: 4, pitch: 72, lyric: "n't ", start_ms: 5309, duration_ms: 458, end_ms: 5767 },
            { player: 2, note_type: 'Regular', start_beat: 46, duration_beats: 4, pitch: 69, lyric: "if ", start_ms: 5767, duration_ms: 458, end_ms: 6225 },
            { player: 2, note_type: 'Regular', start_beat: 50, duration_beats: 6, pitch: 67, lyric: "I ", start_ms: 6225, duration_ms: 687, end_ms: 6912 },
            { player: 2, note_type: 'Regular', start_beat: 56, duration_beats: 8, pitch: 64, lyric: "tried", start_ms: 6912, duration_ms: 916, end_ms: 7828 },
          ],
          start_beat: 34,
          end_beat: 64,
          start_ms: 4393,
          end_ms: 7828,
        },
      ],
      total_duration_ms: 24000,
      min_pitch: 60,
      max_pitch: 72,
      is_duet: true,
    };
  }

  // Built-in mock Bohemian Rhapsody
  return {
    header: {
      title: "Bohemian Rhapsody",
      artist: "Queen",
      mp3: "audio.mp3",
      vocals: null,
      bpm: 72,
      gap: 1500,
      cover: null,
      background: null,
      video: null,
      videogap: null,
      genre: "Classic Rock",
      year: 1975,
      language: "English",
      edition: null,
      creator: null,
      start: null,
      end: null,
      relative: false,
      bpm_changes: [],
      p1_name: null,
      p2_name: null,
    },
    lines: [
      {
        player: 1,
        notes: [
          { player: 1, note_type: 'Regular', start_beat: 0, duration_beats: 4, pitch: 60, lyric: "Is ", start_ms: 1500, duration_ms: 833, end_ms: 2333 },
          { player: 1, note_type: 'Regular', start_beat: 4, duration_beats: 4, pitch: 62, lyric: "this ", start_ms: 2333, duration_ms: 833, end_ms: 3166 },
          { player: 1, note_type: 'Regular', start_beat: 8, duration_beats: 8, pitch: 64, lyric: "the ", start_ms: 3166, duration_ms: 1666, end_ms: 4833 },
          { player: 1, note_type: 'Regular', start_beat: 16, duration_beats: 8, pitch: 65, lyric: "real ", start_ms: 4833, duration_ms: 1666, end_ms: 6500 },
          { player: 1, note_type: 'Regular', start_beat: 24, duration_beats: 12, pitch: 64, lyric: "life?", start_ms: 6500, duration_ms: 2500, end_ms: 9000 },
        ],
        start_beat: 0,
        end_beat: 36,
        start_ms: 1500,
        end_ms: 9000,
      },
      {
        player: 1,
        notes: [
          { player: 1, note_type: 'Regular', start_beat: 42, duration_beats: 4, pitch: 60, lyric: "Is ", start_ms: 10250, duration_ms: 833, end_ms: 11083 },
          { player: 1, note_type: 'Regular', start_beat: 46, duration_beats: 4, pitch: 62, lyric: "this ", start_ms: 11083, duration_ms: 833, end_ms: 11916 },
          { player: 1, note_type: 'Regular', start_beat: 50, duration_beats: 8, pitch: 64, lyric: "just ", start_ms: 11916, duration_ms: 1666, end_ms: 13583 },
          { player: 1, note_type: 'Regular', start_beat: 58, duration_beats: 12, pitch: 65, lyric: "fan-", start_ms: 13583, duration_ms: 2500, end_ms: 16083 },
          { player: 1, note_type: 'Golden', start_beat: 70, duration_beats: 8, pitch: 67, lyric: "ta-", start_ms: 16083, duration_ms: 1666, end_ms: 17750 },
          { player: 1, note_type: 'Regular', start_beat: 78, duration_beats: 8, pitch: 65, lyric: "sy?", start_ms: 17750, duration_ms: 1666, end_ms: 19416 },
        ],
        start_beat: 42,
        end_beat: 86,
        start_ms: 10250,
        end_ms: 19416,
      }
    ],
    total_duration_ms: 22000,
    min_pitch: 60,
    max_pitch: 67,
    is_duet: false,
  };
}

export async function fetchAudioDevices(): Promise<AudioDeviceInfo[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.getAudioDevices());
    } catch (e) {
      console.warn('Failed to fetch audio devices via Tauri IPC:', e);
    }
  }
  return [
    { id: "default_mic", name: "Default System Microphone", display_name: "Default System Microphone", default: true, max_channels: 2 },
    { id: "usb_mic_1", name: "USB Audio Device", display_name: "USB Audio Device (1)", default: false, max_channels: 2 },
    { id: "usb_mic_2", name: "USB Audio Device", display_name: "USB Audio Device (2)", default: false, max_channels: 8 }
  ];
}

export async function startIndividualMic(
  micId: string,
  deviceId?: string,
  channel: number = 0,
  onPitch?: (p: PitchResult) => void,
  gain?: number
): Promise<() => void> {
  if (isTauri()) {
    try {
      // The token ties this cleanup to the stream it opened: a late cleanup from a screen
      // that is leaving must not stop the stream the next screen opened for the same mic.
      const token = await unwrap(
        commands.startMicStream(
          micId,
          deviceId || null,
          channel || 0,
          gain !== undefined ? gain : null
        )
      );

      const unlisten = await events.micPitchDetected.listen((event) => {
        if (event.payload.mic_id === micId && onPitch) {
          onPitch(event.payload.pitch);
        }
      });

      return () => {
        unlisten();
        commands.stopMicStream(micId, token).catch(() => {});
      };
    } catch (e) {
      console.warn(`Failed to start mic stream for ${micId}:`, e);
    }
  }
  return () => {};
}

export async function listenAllMicPitches(
  callback: (event: MicPitchEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return await events.micPitchDetected.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export async function startPlayerMic(
  player: number,
  deviceId?: string,
  channelRoute: ChannelRoute = 'All',
  onPitch?: (p: PitchResult) => void
): Promise<() => void> {
  if (isTauri()) {
    try {
      await unwrap(
        commands.startPlayerMic(
          player,
          deviceId || null,
          null,
          channelRoute
        )
      );

      const unlisten = await events.playerPitchDetected.listen((event) => {
        if (event.payload.player === player && onPitch) {
          onPitch(event.payload.pitch);
        }
      });

      return () => {
        unlisten();
        commands.stopPlayerMic(player).catch(() => {});
      };
    } catch (e) {
      console.warn(`Failed to start mic for player ${player}:`, e);
    }
  }

  return () => {};
}

export async function stopAllMics(): Promise<void> {
  if (isTauri()) {
    try {
      await unwrap(commands.stopAllMics());
    } catch (e) {
      console.warn('Failed to stop all mics:', e);
    }
  }
}

export async function startMicStream(deviceId?: string, onPitch?: (p: PitchResult) => void): Promise<() => void> {
  return startPlayerMic(1, deviceId, 'All', onPitch);
}

export async function startMediaPlayback(params: {
  backingPath: string;
  vocalsPath?: string | null;
  videoPathOrUrl?: string | null;
  videogapMs?: number | null;
  initialVocalVolume?: number | null;
  startMs?: number | null;
  pitchShiftSemitones?: number | null;
}): Promise<MediaSessionInfo> {
  if (isTauri()) {
    return await unwrap(
      commands.startMediaPlayback(
        params.backingPath,
        params.vocalsPath || null,
        params.videoPathOrUrl || null,
        params.videogapMs !== undefined ? params.videogapMs : null,
        params.initialVocalVolume !== undefined ? params.initialVocalVolume : null,
        params.startMs !== undefined ? params.startMs : null,
        params.pitchShiftSemitones !== undefined ? params.pitchShiftSemitones : null
      )
    );
  }
  return { duration_ms: 30000, video_stream_url: null };
}

export async function pauseMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.pauseMediaPlayback());
  }
}

export async function resumeMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.resumeMediaPlayback());
  }
}

export async function seekMediaPlayback(positionMs: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.seekMediaPlayback(positionMs));
  }
}

export async function stopMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stopMediaPlayback());
  }
}

export async function setMediaVocalVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.setMediaVocalVolume(volume));
  }
}

let cachedRuntimeFlags: RuntimeFlags | null = null;

export async function getRuntimeFlags(): Promise<RuntimeFlags> {
  if (cachedRuntimeFlags) return cachedRuntimeFlags;
  if (!isTauri()) {
    return { headless: false, muted: false };
  }
  try {
    cachedRuntimeFlags = await commands.getRuntimeFlags();
    return cachedRuntimeFlags;
  } catch (e) {
    console.warn('Failed to get runtime flags:', e);
    return { headless: false, muted: false };
  }
}

export async function setMediaMasterVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.setMediaMasterVolume(volume));
  }
}

export async function getMediaPlaybackState(): Promise<PlaybackState | null> {
  if (isTauri()) {
    return await unwrap(commands.getMediaPlaybackState());
  }
  return null;
}

export async function listenPlaybackTick(callback: (state: PlaybackState) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.playbackTick.listen((event) => {
      callback(event.payload);
    });
  }
  return () => {};
}

export async function recordVoiceDebugSample(durationSeconds: number = 5.0): Promise<string> {
  if (isTauri() && import.meta.env.DEV) {
    const { debugCommands } = await import('../ipc/debug_bindings');
    return await unwrap(debugCommands.recordVoiceDebugSample(durationSeconds));
  }
  return 'debug_singing.wav';
}

export async function savePitchDebugTrace(traceJson: string): Promise<string> {
  if (isTauri() && import.meta.env.DEV) {
    const { debugCommands } = await import('../ipc/debug_bindings');
    return await unwrap(debugCommands.savePitchDebugTrace(traceJson));
  }
  return 'debug_pitch_trace.json';
}

export async function previewPlay(
  audioPath: string,
  vocalsPath?: string | null,
  startMs?: number | null
): Promise<void> {
  if (isTauri()) {
    await unwrap(
      commands.previewPlay(
        audioPath,
        vocalsPath || null,
        startMs !== undefined ? startMs : null
      )
    );
  }
}

export async function previewStop(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.previewStop());
  }
}

export async function playUiSound(
  kind: 'navigate' | 'confirm' | 'cancel' | 'tab' | 'toggle' | 'start'
): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.uiSound(kind));
  }
}

export async function setUiSoundConfig(
  volume?: number,
  muted?: boolean
): Promise<void> {
  if (isTauri()) {
    await unwrap(
      commands.uiSoundConfig(
        volume !== undefined ? volume : null,
        muted !== undefined ? muted : null
      )
    );
  }
}
