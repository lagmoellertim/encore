import { useEffect } from 'react';
import { isTauri, convertFileSrc } from '@tauri-apps/api/core';
import { commands, events, unwrap } from '../ipc';
import type {
  AboutInfo,
  Credits,
  DownloadJob,
  DownloadsChangedEvent,
  EventDetail,
  EventRecord,
  InspectZipResult,
  Licences,
  OptionsError,
  PickerListing,
  PickerPlace,
  PluginInfo,
  PluginsChangedEvent,
  RemoveGeneratedResult,
  SongAddedEvent,
  SongStemsState,
  SourceInfo,
  StemsOverview,
  StemsSongChangedEvent,
  StoreCoversEvent,
  StoreFilters,
  StoreSearchResult,
  StoreShelfData,
  StoreSourcesChangedEvent,
  UpdateStatus,
  Value as PluginValue,
} from '../ipc';
import {
  Song,
  SongSummary,
  LibraryQueryArgs,
  LibraryQueryResult,
  ShelfInfo,
  SongDetail,
  BestScoreInfo,
  SearchMatchField,
  LibraryScanProgressEvent,
  LibrarySection,
  LibrarySectionArgs,
  LibraryPositionArgs,
  AudioDeviceInfo,
  AudioOutputStateEvent,
  AudioOutputStatus,
  Mic,
  MicColor,
  MicStatus,
  MicLevelsEvent,
  MicPitchEvent,
  MicsChangedEvent,
  MicListenRequest,
  FreeInputTarget,
  FirstVoiceResult,
  PitchResult,
  ChannelRoute,
  MediaSessionInfo,
  PlaybackState,
  RuntimeFlags,
  SingSlotConfig,
  SingFrameEvent,
  SingScoreEvent,
  SingLineEndEvent,
  SingSessionResult,
  SingTimeline,
  LibraryFolderInfo,
  DeviceCalibrationResult,
  LatencyCalibrationClickPlayedEvent,
  LatencyCalibrationClickEvent,
  LatencyCalibrationResultEvent,
  GetReadyPart,
  GetReadySetup,
  GetReadySlot,
  VoiceLabel,
} from '../types';

export type {
  GetReadyPart,
  GetReadySetup,
  GetReadySlot,
  VoiceLabel,
  Song,
  SongSummary,
  LibraryFolderInfo,
  LibraryQueryArgs,
  LibraryQueryResult,
  ShelfInfo,
  SongDetail,
  BestScoreInfo,
  SearchMatchField,
  LibraryScanProgressEvent,
  LibrarySection,
  LibrarySectionArgs,
  LibraryPositionArgs,
  AudioOutputStateEvent,
  AudioOutputStatus,
  DeviceCalibrationResult,
  LatencyCalibrationClickEvent,
  LatencyCalibrationResultEvent,
  AudioDeviceInfo,
  Mic,
  MicColor,
  MicStatus,
  FreeInputTarget,
};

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

  const cleanPath = filePath.startsWith('file://') ? filePath.slice(7) : filePath;
  const cached = mediaUrlCache.get(cleanPath);
  if (cached) return cached;

  if (isTauri()) {
    try {
      const converted = convertFileSrc(cleanPath);
      mediaUrlCache.set(cleanPath, converted);
      return converted;
    } catch (e) {
      console.warn('convertFileSrc error:', e);
    }
  }

  mediaUrlCache.set(cleanPath, cleanPath);
  return cleanPath;
}

export function getMediaUrl(filePath?: string | null): Promise<string | undefined> {
  return Promise.resolve(getMediaUrlSync(filePath));
}

// Built-in mock songs as fallback (empty: songs must be supplied by user or test fixture)
const MOCK_SONGS: SongSummary[] = [];

export async function fetchSongLibrary(): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      const res = await unwrap(
        commands.libraryQuery({
          shelf: 'all',
          sort: 'title',
          text: null,
          offset: 0,
          limit: 10000,
        })
      );
      if (res && res.songs) {
        return res.songs;
      }
    } catch (e) {
      console.warn('Failed to query library via Tauri IPC, using fallback:', e);
    }
  }
  return MOCK_SONGS;
}

export async function queryLibrary(args: LibraryQueryArgs): Promise<LibraryQueryResult> {
  if (isTauri()) {
    return await unwrap(commands.libraryQuery(args));
  }
  return { songs: MOCK_SONGS, total: 0 };
}

export async function getLibraryShelves(): Promise<ShelfInfo[]> {
  if (isTauri()) {
    return await unwrap(commands.libraryShelves());
  }
  return [];
}

export async function getLibraryLetters(shelf: string, sort: string): Promise<string[]> {
  if (isTauri()) {
    return await unwrap(commands.libraryLetters(shelf, sort));
  }
  return [];
}

export async function getLibrarySections(args: LibrarySectionArgs): Promise<LibrarySection[]> {
  if (isTauri()) {
    return await unwrap(commands.librarySections(args));
  }
  return [];
}

export async function getLibrarySongPosition(args: LibraryPositionArgs): Promise<number | null> {
  if (isTauri()) {
    return await unwrap(commands.librarySongPosition(args));
  }
  return null;
}

export async function getLibraryRandomSong(shelf: string, currentSongId: string | null): Promise<string | null> {
  if (isTauri()) {
    return await unwrap(commands.libraryRandomSong(shelf, currentSongId));
  }
  return null;
}

export async function getLibrarySong(id: string): Promise<SongDetail | null> {
  if (isTauri()) {
    return await unwrap(commands.librarySong(id));
  }
  return null;
}

export async function setFavorite(songId: string, on: boolean): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.favoriteSet(songId, on));
  }
}

/** Deletes a song: its files go to the system Trash and it leaves the library. */
export async function deleteSong(songId: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.songDelete(songId));
  }
}

/** The file picker's side list: Home, Music, Downloads, then the drives, system drive first (doc-39). */
export async function pickerPlaces(): Promise<PickerPlace[]> {
  return unwrap(commands.pickerPlaces());
}

/** One folder's entries for the file picker, or why it can't be read (doc-39). */
export async function pickerList(path: string): Promise<PickerListing> {
  return unwrap(commands.pickerList(path));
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

export async function getLibraryFolders(): Promise<LibraryFolderInfo[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.getLibraryFolders());
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  }
  return [{ path: 'songs', song_count: 0, is_default: false }];
}

export async function scanLibrary(libraryDir: string | null = null): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.scanLibrary(libraryDir));
    } catch (e) {
      console.error('Failed to scan library:', e);
      throw e;
    }
  }
  return MOCK_SONGS;
}

export async function listenLibraryScanProgress(
  callback: (event: LibraryScanProgressEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return await events.libraryScanProgress.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

/** The song's difficulty, 1–5, rated in Rust from its notes; 0 when unknown (no Tauri, or the file will not parse). */
export async function getSongDifficulty(filePath: string): Promise<number> {
  if (!isTauri()) return 0;
  try {
    return await unwrap(commands.songDifficulty(filePath));
  } catch (e) {
    console.warn('Failed to rate song difficulty:', e);
    return 0;
  }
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
        version: null,
        title: "Don't Go Breaking My Heart",
        artist: 'Elton John & Kiki Dee',
        mp3: 'audio.mp3',
        vocals: null,
        instrumental: null,
        bpm: 131,
        gap: 500,
        cover: null,
        background: null,
        video: null,
        videogap: null,
        genre: 'Pop Duet',
        year: 1976,
        language: 'English',
        edition: null,
        creator: null,
        start: null,
        end: null,
        preview: null,
        medley_start_beat: null,
        medley_end_beat: null,
        relative: false,
        bpm_changes: [],
        p1_name: 'Elton',
        p2_name: 'Kiki',
        p3_name: null,
      },
      parts: [
        {
          name: 'Elton',
          lines: [
            {
              notes: [
                {
                  note_type: 'Regular',
                  start_beat: 0,
                  duration_beats: 4,
                  pitch: 62,
                  lyric: "Don't ",
                  start_ms: 500,
                  duration_ms: 458,
                  end_ms: 958,
                },
                {
                  note_type: 'Regular',
                  start_beat: 4,
                  duration_beats: 4,
                  pitch: 64,
                  lyric: 'go ',
                  start_ms: 958,
                  duration_ms: 458,
                  end_ms: 1416,
                },
                {
                  note_type: 'Regular',
                  start_beat: 8,
                  duration_beats: 4,
                  pitch: 67,
                  lyric: 'break-',
                  start_ms: 1416,
                  duration_ms: 458,
                  end_ms: 1874,
                },
                {
                  note_type: 'Regular',
                  start_beat: 12,
                  duration_beats: 4,
                  pitch: 64,
                  lyric: 'ing ',
                  start_ms: 1874,
                  duration_ms: 458,
                  end_ms: 2332,
                },
                {
                  note_type: 'Regular',
                  start_beat: 16,
                  duration_beats: 6,
                  pitch: 62,
                  lyric: 'my ',
                  start_ms: 2332,
                  duration_ms: 687,
                  end_ms: 3019,
                },
                {
                  note_type: 'Regular',
                  start_beat: 22,
                  duration_beats: 8,
                  pitch: 60,
                  lyric: 'heart',
                  start_ms: 3019,
                  duration_ms: 916,
                  end_ms: 3935,
                },
              ],
              start_beat: 0,
              end_beat: 30,
              start_ms: 500,
              end_ms: 3935,
            },
          ],
        },
        {
          name: 'Kiki',
          lines: [
            {
              notes: [
                {
                  note_type: 'Regular',
                  start_beat: 34,
                  duration_beats: 4,
                  pitch: 67,
                  lyric: 'I ',
                  start_ms: 4393,
                  duration_ms: 458,
                  end_ms: 4851,
                },
                {
                  note_type: 'Regular',
                  start_beat: 38,
                  duration_beats: 4,
                  pitch: 69,
                  lyric: 'could-',
                  start_ms: 4851,
                  duration_ms: 458,
                  end_ms: 5309,
                },
                {
                  note_type: 'Regular',
                  start_beat: 42,
                  duration_beats: 4,
                  pitch: 72,
                  lyric: "n't ",
                  start_ms: 5309,
                  duration_ms: 458,
                  end_ms: 5767,
                },
                {
                  note_type: 'Regular',
                  start_beat: 46,
                  duration_beats: 4,
                  pitch: 69,
                  lyric: 'if ',
                  start_ms: 5767,
                  duration_ms: 458,
                  end_ms: 6225,
                },
                {
                  note_type: 'Regular',
                  start_beat: 50,
                  duration_beats: 6,
                  pitch: 67,
                  lyric: 'I ',
                  start_ms: 6225,
                  duration_ms: 687,
                  end_ms: 6912,
                },
                {
                  note_type: 'Regular',
                  start_beat: 56,
                  duration_beats: 8,
                  pitch: 64,
                  lyric: 'tried',
                  start_ms: 6912,
                  duration_ms: 916,
                  end_ms: 7828,
                },
              ],
              start_beat: 34,
              end_beat: 64,
              start_ms: 4393,
              end_ms: 7828,
            },
          ],
        },
      ],
      total_duration_ms: 24000,
      min_pitch: 60,
      max_pitch: 72,
      is_duet: true,
      warnings: [],
    };
  }

  // Built-in mock Bohemian Rhapsody
  return {
    header: {
      version: null,
      title: 'Bohemian Rhapsody',
      artist: 'Queen',
      mp3: 'audio.mp3',
      vocals: null,
      instrumental: null,
      bpm: 72,
      gap: 1500,
      cover: null,
      background: null,
      video: null,
      videogap: null,
      genre: 'Classic Rock',
      year: 1975,
      language: 'English',
      edition: null,
      creator: null,
      start: null,
      end: null,
      preview: null,
      medley_start_beat: null,
      medley_end_beat: null,
      relative: false,
      bpm_changes: [],
      p1_name: null,
      p2_name: null,
      p3_name: null,
    },
    parts: [
      {
        name: 'Lead',
        lines: [
          {
            notes: [
              {
                note_type: 'Regular',
                start_beat: 0,
                duration_beats: 4,
                pitch: 60,
                lyric: 'Is ',
                start_ms: 1500,
                duration_ms: 833,
                end_ms: 2333,
              },
              {
                note_type: 'Regular',
                start_beat: 4,
                duration_beats: 4,
                pitch: 62,
                lyric: 'this ',
                start_ms: 2333,
                duration_ms: 833,
                end_ms: 3166,
              },
              {
                note_type: 'Regular',
                start_beat: 8,
                duration_beats: 8,
                pitch: 64,
                lyric: 'the ',
                start_ms: 3166,
                duration_ms: 1666,
                end_ms: 4833,
              },
              {
                note_type: 'Regular',
                start_beat: 16,
                duration_beats: 8,
                pitch: 65,
                lyric: 'real ',
                start_ms: 4833,
                duration_ms: 1666,
                end_ms: 6500,
              },
              {
                note_type: 'Regular',
                start_beat: 24,
                duration_beats: 12,
                pitch: 64,
                lyric: 'life?',
                start_ms: 6500,
                duration_ms: 2500,
                end_ms: 9000,
              },
            ],
            start_beat: 0,
            end_beat: 36,
            start_ms: 1500,
            end_ms: 9000,
          },
          {
            notes: [
              {
                note_type: 'Regular',
                start_beat: 42,
                duration_beats: 4,
                pitch: 60,
                lyric: 'Is ',
                start_ms: 10250,
                duration_ms: 833,
                end_ms: 11083,
              },
              {
                note_type: 'Regular',
                start_beat: 46,
                duration_beats: 4,
                pitch: 62,
                lyric: 'this ',
                start_ms: 11083,
                duration_ms: 833,
                end_ms: 11916,
              },
              {
                note_type: 'Regular',
                start_beat: 50,
                duration_beats: 8,
                pitch: 64,
                lyric: 'just ',
                start_ms: 11916,
                duration_ms: 1666,
                end_ms: 13583,
              },
              {
                note_type: 'Regular',
                start_beat: 58,
                duration_beats: 12,
                pitch: 65,
                lyric: 'fan-',
                start_ms: 13583,
                duration_ms: 2500,
                end_ms: 16083,
              },
              {
                note_type: 'Golden',
                start_beat: 70,
                duration_beats: 8,
                pitch: 67,
                lyric: 'ta-',
                start_ms: 16083,
                duration_ms: 1666,
                end_ms: 17750,
              },
              {
                note_type: 'Regular',
                start_beat: 78,
                duration_beats: 8,
                pitch: 65,
                lyric: 'sy?',
                start_ms: 17750,
                duration_ms: 1666,
                end_ms: 19416,
              },
            ],
            start_beat: 42,
            end_beat: 86,
            start_ms: 10250,
            end_ms: 19416,
          },
        ],
      },
    ],
    total_duration_ms: 22000,
    min_pitch: 60,
    max_pitch: 67,
    is_duet: false,
    warnings: [],
  };
}

// --- Mic Registry API ---

const activeLeases = new Set<string>();

export async function micsList(): Promise<Mic[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.micsList());
    } catch (e) {
      console.warn('Failed to list mics:', e);
    }
  }
  return [];
}

export async function micAdd(deviceId: string, channel: number, color?: MicColor | null): Promise<number> {
  if (isTauri()) {
    return await unwrap(commands.micAdd(deviceId, channel, color || null));
  }
  return 1;
}

export async function micRemove(number: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.micRemove(number));
  }
}

export async function micSetGain(number: number, gain: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.micSetGain(number, gain));
  }
}

export async function micSetInput(number: number, deviceId: string, channel: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.micSetInput(number, deviceId, channel));
  }
}

export async function micSetColor(number: number, color: MicColor): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.micSetColor(number, color));
  }
}

export async function deviceSetLatency(deviceId: string, ms: number, calibrated?: boolean | null): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.deviceSetLatency(deviceId, ms, calibrated ?? null));
  }
}

export async function deviceGetLatency(deviceId: string): Promise<number> {
  if (isTauri()) {
    return await unwrap(commands.deviceGetLatency(deviceId));
  }
  return 0;
}

export async function micSwap(a: number, b: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.micSwap(a, b));
  }
}

export async function inputDevicesList(): Promise<AudioDeviceInfo[]> {
  if (isTauri()) {
    try {
      return await unwrap(commands.inputDevicesList());
    } catch (e) {
      console.warn('Failed to list input devices:', e);
    }
  }
  return [];
}

/** The input devices the app already knows. Answers at once: it never asks the hardware. */
export async function inputDevicesCurrent(): Promise<AudioDeviceInfo[]> {
  if (isTauri()) {
    return await commands.inputDevicesCurrent();
  }
  return [];
}

/** Calls back with the whole list whenever an input device is plugged in, unplugged or changes. */
export async function listenInputDevicesChanged(callback: (devices: AudioDeviceInfo[]) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.inputDevicesChanged.listen((e) => {
      callback(e.payload.devices);
    });
  }
  return () => {};
}

export async function fetchAudioDevices(): Promise<AudioDeviceInfo[]> {
  return inputDevicesList();
}

export async function micsListen(request: MicListenRequest): Promise<string> {
  if (isTauri()) {
    const leaseId = await unwrap(commands.micsListen(request));
    activeLeases.add(leaseId);
    return leaseId;
  }
  return 'mock-lease';
}

export async function micsRelease(leaseId: string): Promise<void> {
  activeLeases.delete(leaseId);
  if (isTauri()) {
    try {
      await unwrap(commands.micsRelease(leaseId));
    } catch (e) {
      console.warn('Failed to release mic lease:', e);
    }
  }
}

export async function micFirstVoice(
  leaseId: string,
  timeoutMs: number = 5000,
  exclude: number[] = []
): Promise<FirstVoiceResult> {
  if (isTauri()) {
    return await unwrap(commands.micFirstVoice(leaseId, timeoutMs, exclude));
  }
  throw new Error('micFirstVoice not supported outside Tauri');
}

export async function listenMicPitch(callback: (event: MicPitchEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.micPitch.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export async function listenMicLevels(callback: (event: MicLevelsEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.micLevels.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export async function listenMicsChanged(callback: (event: MicsChangedEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.micsChanged.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export async function listenAudioOutputState(callback: (event: AudioOutputStateEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.audioOutputState.listen((e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export function useMicListening(request: MicListenRequest | null) {
  useEffect(() => {
    if (!request) return;
    let leaseId: string | null = null;
    let mounted = true;

    micsListen(request)
      .then((id) => {
        if (!mounted) {
          micsRelease(id).catch(() => {});
        } else {
          leaseId = id;
        }
      })
      .catch((e) => console.warn('useMicListening failed:', e));

    return () => {
      mounted = false;
      if (leaseId) {
        micsRelease(leaseId).catch(() => {});
      }
    };
  }, [JSON.stringify(request)]);
}

// --- Legacy Compatibility Adapters ---

export async function startIndividualMic(
  micId: string,
  _deviceId?: string,
  _channel: number = 0,
  onPitch?: (p: PitchResult) => void,
  _gain?: number
): Promise<() => void> {
  if (isTauri()) {
    try {
      const numMatch = micId.match(/\d+/);
      const micNum = numMatch ? parseInt(numMatch[0], 10) : 1;

      const leaseId = await micsListen({
        mics: [micNum],
        mode: 'pitch',
      });

      const unlisten = await events.micPitch.listen((event) => {
        if (event.payload.number === micNum && onPitch) {
          onPitch(event.payload.pitch);
        }
      });

      return () => {
        unlisten();
        micsRelease(leaseId).catch(() => {});
      };
    } catch (e) {
      console.warn(`Failed to start mic stream for ${micId}:`, e);
    }
  }
  return () => {};
}

export async function listenAllMicPitches(callback: (event: MicPitchEvent) => void): Promise<() => void> {
  return listenMicPitch(callback);
}

export async function startPlayerMic(
  player: number,
  deviceId?: string,
  channelRoute: ChannelRoute = 'All',
  onPitch?: (p: PitchResult) => void
): Promise<() => void> {
  return startIndividualMic(`mic-${player}`, deviceId, channelRoute === 'Right' ? 2 : 1, onPitch);
}

export async function stopAllMics(): Promise<void> {
  const leases = Array.from(activeLeases);
  activeLeases.clear();
  await Promise.all(
    leases.map((id) => (isTauri() ? unwrap(commands.micsRelease(id)).catch(() => {}) : Promise.resolve()))
  );
}

export async function startMicStream(deviceId?: string, onPitch?: (p: PitchResult) => void): Promise<() => void> {
  return startPlayerMic(1, deviceId, 'All', onPitch);
}

export async function startMediaPlayback(params: {
  backingPath: string;
  vocalsPath?: string | null;
  instrumentalPath?: string | null;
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
        params.instrumentalPath || null,
        params.videoPathOrUrl || null,
        params.videogapMs !== undefined ? params.videogapMs : null,
        params.initialVocalVolume !== undefined ? params.initialVocalVolume : null,
        params.startMs !== undefined ? params.startMs : null,
        params.pitchShiftSemitones !== undefined ? params.pitchShiftSemitones : null
      )
    );
  }
  return { duration_ms: 30000, video_stream_url: null, guide_vocal: false };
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

export async function singSessionStart(
  songId: string,
  song: Song,
  keyShift: number,
  slots: SingSlotConfig[]
): Promise<SingTimeline> {
  if (isTauri()) {
    return await unwrap(commands.singSessionStart(songId, song, keyShift, slots));
  }
  return { gaps: [] };
}

export async function singSessionSeek(positionMs: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.singSessionSeek(positionMs));
  }
}

export async function singSessionSetKey(keyShift: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.singSessionSetKey(keyShift));
  }
}

export async function singSessionFinish(): Promise<string> {
  if (isTauri()) {
    return await unwrap(commands.singSessionFinish());
  }
  return `mock-result-${Date.now()}`;
}

export async function singSessionStop(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.singSessionStop());
  }
}

export async function singSessionRestart(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.singSessionRestart());
  }
}

export async function resultGet(id: string): Promise<SingSessionResult> {
  if (isTauri()) {
    return await unwrap(commands.resultGet(id));
  }
  throw new Error('Not running in Tauri');
}

export async function listenSingFrame(callback: (event: SingFrameEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.singFrame.listen((event) => {
      callback(event.payload);
    });
  }
  return () => {};
}

export async function listenSingScore(callback: (event: SingScoreEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.singScore.listen((event) => {
      callback(event.payload);
    });
  }
  return () => {};
}

export async function listenSingLineEnd(callback: (event: SingLineEndEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.singLineEnd.listen((event) => {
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

export async function simulateOutputLoss(lost: boolean): Promise<void> {
  if (isTauri() && import.meta.env.DEV) {
    const { debugCommands } = await import('../ipc/debug_bindings');
    await unwrap(debugCommands.debugSimulateOutputLoss(lost));
  }
}

export async function previewPlay(
  audioPath: string,
  vocalsPath?: string | null,
  instrumentalPath?: string | null,
  startMs?: number | null,
  keyShift?: number | null,
  vocalVolume?: number | null
): Promise<void> {
  if (isTauri()) {
    await unwrap(
      commands.previewPlay(
        audioPath,
        vocalsPath || null,
        instrumentalPath || null,
        startMs !== undefined ? startMs : null,
        keyShift !== undefined ? keyShift : null,
        vocalVolume !== undefined ? vocalVolume : null
      )
    );
  }
}

/** Whether the song has split stems (a vocal stem and an instrumental), so the guide vocal level can change. */
export async function songHasGuideVocal(
  audioPath: string,
  vocalsPath?: string | null,
  instrumentalPath?: string | null
): Promise<boolean> {
  if (isTauri()) {
    return await commands.songHasGuideVocal(audioPath, vocalsPath || null, instrumentalPath || null);
  }
  return false;
}

export async function previewSetKey(keyShift: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.previewSetKey(keyShift));
  }
}

export async function previewSetVocalVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.previewSetVocalVolume(volume));
  }
}

export async function previewStop(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.previewStop());
  }
}

/** Where the playing preview is in its song, as heard now, in ms; null when none plays or outside the app. */
export async function previewPosition(): Promise<number | null> {
  if (!isTauri()) return null;
  return commands.previewPosition();
}

export async function playUiSound(kind: 'navigate' | 'confirm' | 'cancel' | 'tab' | 'toggle' | 'start'): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.uiSound(kind));
  }
}

export async function latencyCalibrateStart(deviceIds: string[]): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.latencyCalibrateStart(deviceIds));
  }
}

export async function latencyCalibrateCancel(): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.latencyCalibrateCancel());
  }
}

export function listenLatencyCalibrationClickPlayed(
  handler: (event: LatencyCalibrationClickPlayedEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return events.latencyCalibrationClickPlayed.listen((e) => handler(e.payload));
  }
  return Promise.resolve(() => {});
}

export function listenLatencyCalibrationClick(
  handler: (event: LatencyCalibrationClickEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return events.latencyCalibrationClick.listen((e) => handler(e.payload));
  }
  return Promise.resolve(() => {});
}

export function listenLatencyCalibrationResult(
  handler: (event: LatencyCalibrationResultEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return events.latencyCalibrationResult.listen((e) => handler(e.payload));
  }
  return Promise.resolve(() => {});
}

export async function getReadySetup(songId: string): Promise<GetReadySetup> {
  if (!isTauri()) {
    return {
      slots: [],
      key: 0,
      last_key: null,
      parts: [],
    };
  }
  return unwrap(commands.getReadySetup(songId));
}

export async function setupSave(slots: GetReadySlot[]): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.setupSave(slots));
  }
}

export async function namesList(): Promise<string[]> {
  if (!isTauri()) return [];
  return unwrap(commands.namesList());
}

export async function namesAdd(name: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.namesAdd(name));
  }
}

/** Takes a name off the name list. Scores keep the name they were sung under. */
export async function namesRemove(name: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.namesRemove(name));
  }
}

/** Every name that has an emoji, with it. */
export async function namesEmojis(): Promise<Record<string, string>> {
  if (!isTauri()) return {};
  const map = await unwrap(commands.namesEmojis());
  const out: Record<string, string> = {};
  for (const [name, emoji] of Object.entries(map)) if (emoji) out[name] = emoji;
  return out;
}

/** Gives a name its emoji, or takes it away (null). */
export async function namesSetEmoji(name: string, emoji: string | null): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.namesSetEmoji(name, emoji));
  }
}

export async function namesImport(names: string[]): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.namesImport(names));
  }
}

export { getSettings, updateSettings, useSettings } from '../hooks/useSettings';

// --- Plugins ---

export async function pluginsList(): Promise<PluginInfo[]> {
  if (!isTauri()) return [];
  return await unwrap(commands.pluginsList());
}

export async function pluginsRescan(): Promise<PluginInfo[]> {
  if (!isTauri()) return [];
  return await unwrap(commands.pluginsRescan());
}

export async function pluginsInspectZip(path: string): Promise<InspectZipResult> {
  return await unwrap(commands.pluginsInspectZip(path));
}

export async function pluginsInstall(path: string): Promise<PluginInfo> {
  return await unwrap(commands.pluginsInstall(path));
}

export async function pluginsSetEnabled(id: string, on: boolean): Promise<PluginInfo> {
  return await unwrap(commands.pluginsSetEnabled(id, on));
}

export async function pluginsOptionsGet(id: string): Promise<Record<string, PluginValue>> {
  if (!isTauri()) return {};
  return await unwrap(commands.pluginsOptionsGet(id));
}

export async function pluginsOptionsSet(id: string, values: Record<string, PluginValue>): Promise<OptionsError | null> {
  return await unwrap(commands.pluginsOptionsSet(id, values));
}

export async function pluginsRemove(id: string): Promise<void> {
  await unwrap(commands.pluginsRemove(id));
}

export async function pluginsOpenFolder(): Promise<void> {
  if (!isTauri()) return;
  await unwrap(commands.pluginsOpenFolder());
}

export async function listenPluginsChanged(callback: (event: PluginsChangedEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.pluginsChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}

export async function storeSources(): Promise<SourceInfo[]> {
  if (!isTauri()) return [];
  return await unwrap(commands.storeSources());
}

export async function storeShelf(
  sort: string,
  cursor?: string | null,
  filters?: StoreFilters
): Promise<StoreShelfData> {
  return await unwrap(commands.storeShelf(sort, cursor ?? null, filters ?? null));
}

export async function storeSearch(
  query: string,
  cursor?: string | null,
  excludeInLibrary = false,
  filters?: StoreFilters
): Promise<StoreSearchResult> {
  return await unwrap(commands.storeSearch(query, cursor ?? null, excludeInLibrary, filters ?? null));
}

export async function storePreviewPlay(sourceId: string, resultId: string): Promise<void> {
  if (!isTauri()) return;
  await unwrap(commands.storePreviewPlay(sourceId, resultId));
}

export async function downloadsStart(sourceId: string, resultId: string): Promise<string> {
  return await unwrap(commands.downloadsStart(sourceId, resultId));
}

export async function downloadsCancel(id: string): Promise<boolean> {
  return await unwrap(commands.downloadsCancel(id));
}

export async function downloadsRetry(id: string): Promise<boolean> {
  return await unwrap(commands.downloadsRetry(id));
}

export async function downloadsRemove(id: string): Promise<boolean> {
  return await unwrap(commands.downloadsRemove(id));
}

export async function downloadsClearFinished(): Promise<void> {
  await unwrap(commands.downloadsClearFinished());
}

export async function downloadsList(): Promise<DownloadJob[]> {
  if (!isTauri()) return [];
  return await unwrap(commands.downloadsList());
}

export async function listenStoreSourcesChanged(
  callback: (event: StoreSourcesChangedEvent) => void
): Promise<() => void> {
  if (isTauri()) {
    return await events.storeSourcesChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}

export async function listenStoreCovers(callback: (event: StoreCoversEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.storeCovers.listen((e) => callback(e.payload));
  }
  return () => {};
}

export async function listenDownloadsChanged(callback: (event: DownloadsChangedEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.downloadsChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}

export async function listenSongAdded(callback: (event: SongAddedEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.songAdded.listen((e) => callback(e.payload));
  }
  return () => {};
}

// --- Vocal splitting ---

export async function stemsOverview(): Promise<StemsOverview> {
  if (!isTauri()) {
    return {
      models: [],
      settings: {
        model: null,
        mode: 'Picked and new songs',
        live: false,
        pauseOnBattery: true,
        runOn: 'Best',
        speed: 'Balanced',
      },
      hardware: {
        battery: false,
        options: ['Best', 'Processor'],
        notWithModel: [],
      },
      now: null,
      waiting: 0,
      library: { ready: 0, total: 0 },
      paused: null,
      generated: { songs: 0, mb: 0 },
      busy: null,
      testResult: null,
    };
  }
  return await unwrap(commands.stemsOverview());
}

export async function stemsDownloadModel(id: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stemsDownloadModel(id));
  }
}

/** Choose a model: Rust downloads it if needed, then speed-tests it, so leaving the page does not stop it. */
export async function stemsChooseModel(id: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stemsChooseModel(id));
  }
}

export async function stemsCancelModel(id: string): Promise<boolean> {
  if (isTauri()) {
    return await unwrap(commands.stemsCancelModel(id));
  }
  return false;
}

export async function stemsRemoveModel(id: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stemsRemoveModel(id));
  }
}

export async function stemsUseModel(id: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stemsUseModel(id));
  }
}

export async function stemsTestSpeed(id: string): Promise<void> {
  if (isTauri()) {
    await unwrap(commands.stemsTestSpeed(id));
  }
}

export async function stemsSplitSong(songId: string): Promise<SongStemsState> {
  if (isTauri()) {
    return await unwrap(commands.stemsSplitSong(songId));
  }
  return { state: 'none' };
}

export async function stemsSongState(songId: string): Promise<SongStemsState> {
  if (isTauri()) {
    return await unwrap(commands.stemsSongState(songId));
  }
  return { state: 'none' };
}

export async function stemsResplit(): Promise<number> {
  if (isTauri()) {
    return await unwrap(commands.stemsResplit());
  }
  return 0;
}

export async function stemsRemoveGenerated(): Promise<RemoveGeneratedResult> {
  if (isTauri()) {
    return await unwrap(commands.stemsRemoveGenerated());
  }
  return { songsRemoved: 0, bytesFreed: 0, modeChangedToPickedAndNew: false };
}

export async function listenStemsChanged(callback: (overview: StemsOverview) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.stemsChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}

export async function listenStemsSongChanged(callback: (event: StemsSongChangedEvent) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.stemsSongChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}

/** Quits the app: closes the main window, which Rust turns into its orderly shutdown (stems worker, plugins). */
export async function quitApp(): Promise<void> {
  if (isTauri()) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().close();
    return;
  }
  window.close();
}

/* ---- Events: a get-together whose rounds are collected, ended and looked back on ---- */

export async function eventStart(name: string): Promise<EventRecord> {
  return unwrap(commands.eventStart(name));
}

/** The event running now, or null. */
export async function eventActive(): Promise<EventRecord | null> {
  if (!isTauri()) return null;
  return unwrap(commands.eventActive());
}

export async function eventList(): Promise<EventRecord[]> {
  if (!isTauri()) return [];
  return unwrap(commands.eventList());
}

export async function eventDetail(id: string): Promise<EventDetail> {
  return unwrap(commands.eventDetail(id));
}

export async function eventEnd(id: string): Promise<void> {
  await unwrap(commands.eventEnd(id));
}

export async function eventRename(id: string, name: string): Promise<void> {
  await unwrap(commands.eventRename(id, name));
}

export async function eventDelete(id: string): Promise<void> {
  await unwrap(commands.eventDelete(id));
}

/** A name given on Results: the round then counts for that singer in its event. */
export async function eventNameSinger(roundId: string, micNumber: number, name: string): Promise<boolean> {
  if (!isTauri()) return false;
  return unwrap(commands.eventNameSinger(roundId, micNumber, name));
}

// ---- App updates (Settings › About; Rust decides how this copy was installed) ----

/** How this copy updates and where its updater is. Outside Tauri: a development copy. */
export async function updatesStatus(): Promise<UpdateStatus> {
  if (!isTauri())
    return { install: { kind: 'development' }, current_version: '0.0.0', state: { state: 'idle' }, notes: [] };
  return commands.updatesStatus();
}

/** Asks GitHub for the latest release now. */
export async function updatesCheck(): Promise<UpdateStatus> {
  return unwrap(commands.updatesCheck());
}

/** Downloads and installs the update found; progress arrives as update status events. */
export async function updatesInstall(): Promise<UpdateStatus> {
  return unwrap(commands.updatesInstall());
}

/** Restarts into the installed update. */
export async function updatesRestart(): Promise<void> {
  await unwrap(commands.updatesRestart());
}

/** Opens the release page of the new version in the browser (copies that can't update themselves). */
export async function updatesOpenReleasePage(): Promise<void> {
  await unwrap(commands.updatesOpenReleasePage());
}

// ---- Settings › About: What's new, Licences and Credits ----

/** The version, the version Encore was just updated from (if it was), and every release's notes. */
export async function aboutInfo(): Promise<AboutInfo> {
  if (!isTauri()) return { version: '0.0.0', updated_from: null, releases: [] };
  return commands.aboutInfo();
}

/** Every component Encore is built from, by licence, with the texts. Large: read when Licences opens. */
export async function aboutLicences(): Promise<Licences> {
  if (!isTauri()) return { own_licence: 'MIT', own_copyright: '', groups: [] };
  return commands.aboutLicences();
}

export async function aboutCredits(): Promise<Credits> {
  if (!isTauri()) return { made_by: [], contributors: [], typefaces: [], thanks: [] };
  return commands.aboutCredits();
}

export async function listenUpdateStatus(callback: (status: UpdateStatus) => void): Promise<() => void> {
  if (isTauri()) {
    return await events.updateStatusChanged.listen((e) => callback(e.payload));
  }
  return () => {};
}
