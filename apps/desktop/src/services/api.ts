import { invoke, isTauri, convertFileSrc } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import {
  Song,
  SongSummary,
  AudioDeviceInfo,
  MicPitchEvent,
  PluginManifest,
  SongSearchResult,
  PitchResult,
  PlayerPitchEvent,
  ChannelRoute,
  LrcLibLyrics,
  AutoSyncResult,
  AutoSyncProgress,
  MediaSessionInfo,
  PlaybackState,
  EchoCancellerConfig,
  EchoCalibrationResult,
  VocalFxConfig,
  DEFAULT_VOCAL_FX,
} from '../types';

export { isTauri, convertFileSrc };

// Synchronous high-speed in-memory URL cache to avoid repeated transformations
const mediaUrlCache = new Map<string, string>();

export function getMediaUrlSync(filePath?: string): string | undefined {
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
  } else {
    // When running in browser / Playwright with Tauri backend active:
    const bridgeUrl = `http://127.0.0.1:14201/api/media?path=${encodeURIComponent(filePath)}`;
    mediaUrlCache.set(filePath, bridgeUrl);
    return bridgeUrl;
  }

  mediaUrlCache.set(filePath, filePath);
  return filePath;
}

export async function getMediaUrl(filePath?: string): Promise<string | undefined> {
  return getMediaUrlSync(filePath);
}

// Built-in mock songs as guaranteed fallback
const MOCK_SONGS: SongSummary[] = [
  {
    id: "demo-queen",
    path: "songs/Queen - Bohemian Rhapsody/Queen - Bohemian Rhapsody.txt",
    title: "Bohemian Rhapsody",
    artist: "Queen",
    bpm: 72.0,
    duration_ms: 22000,
    genre: "Classic Rock",
    year: 1975,
    language: "English",
    note_count: 24,
    has_golden_notes: true,
    is_duet: false,
    mp3: "songs/Queen - Bohemian Rhapsody/audio.mp3",
    cover: "songs/Queen - Bohemian Rhapsody/cover.jpg",
  },
  {
    id: "demo-duet",
    path: "songs/Elton John & Kiki Dee - Don't Go Breaking My Heart/Elton John & Kiki Dee - Don't Go Breaking My Heart.txt",
    title: "Don't Go Breaking My Heart",
    artist: "Elton John & Kiki Dee",
    bpm: 131.0,
    duration_ms: 24000,
    genre: "Pop Duet",
    year: 1976,
    language: "English",
    note_count: 26,
    has_golden_notes: true,
    is_duet: true,
    p1_name: "Elton",
    p2_name: "Kiki",
    mp3: "songs/Elton John & Kiki Dee - Don't Go Breaking My Heart/audio.mp3",
    cover: "songs/Elton John & Kiki Dee - Don't Go Breaking My Heart/cover.jpg",
  },
  {
    id: "demo-rick",
    path: "songs/Rick Astley - Never Gonna Give You Up/Rick Astley - Never Gonna Give You Up.txt",
    title: "Never Gonna Give You Up",
    artist: "Rick Astley",
    bpm: 113.3,
    duration_ms: 25000,
    genre: "Dance Pop",
    year: 1987,
    language: "English",
    note_count: 32,
    has_golden_notes: true,
    is_duet: false,
    mp3: "songs/Rick Astley - Never Gonna Give You Up/audio.mp3",
    cover: "songs/Rick Astley - Never Gonna Give You Up/cover.jpg",
  },
  {
    id: "demo-aha",
    path: "songs/a-ha - Take On Me/a-ha - Take On Me.txt",
    title: "Take On Me",
    artist: "a-ha",
    bpm: 168.0,
    duration_ms: 26000,
    genre: "Synthpop",
    year: 1985,
    language: "English",
    note_count: 28,
    has_golden_notes: true,
    is_duet: false,
  }
];

export async function fetchSongLibrary(): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      const songs = await invoke<SongSummary[]>('scan_library');
      if (songs && songs.length > 0) {
        return songs;
      }
    } catch (e) {
      console.warn('Failed to scan library via Tauri IPC, using fallback:', e);
    }
  } else {
    // DevTools & Playwright automation mode: query running Tauri desktop backend
    try {
      const res = await fetch('http://127.0.0.1:14201/api/songs');
      if (res.ok) {
        const songs = (await res.json()) as SongSummary[];
        if (songs && songs.length > 0) {
          return songs;
        }
      }
    } catch {
      // Tauri backend not running, fallback to demo mock songs
    }
  }
  return MOCK_SONGS;
}

export async function openFolderDialog(): Promise<string | null> {
  if (isTauri()) {
    try {
      return await invoke<string | null>('open_folder_dialog');
    } catch (e) {
      console.warn('Failed to open native folder dialog:', e);
    }
  }
  return prompt('Enter full path to your existing UltraStar songs directory (e.g. /Users/username/Music/UltraStar):');
}

export async function addLibraryFolder(folderPath: string): Promise<SongSummary[]> {
  if (isTauri()) {
    try {
      return await invoke<SongSummary[]>('add_library_folder', { folderPath });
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
      return await invoke<SongSummary[]>('remove_library_folder', { folderPath });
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
      return await invoke<string[]>('get_library_folders');
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  }
  return ['songs'];
}

export async function loadSongDetails(filePath: string): Promise<Song> {
  if (isTauri()) {
    try {
      return await invoke<Song>('load_song_file', { filePath });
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
        bpm: 131,
        gap: 500,
        genre: "Pop Duet",
        year: 1976,
        language: "English",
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
      bpm: 72,
      gap: 1500,
      genre: "Classic Rock",
      year: 1975,
      language: "English",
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
      return await invoke<AudioDeviceInfo[]>('get_audio_devices');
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
      await invoke('start_mic_stream', {
        micId,
        deviceId: deviceId || null,
        channel: channel || 0,
        gain: gain !== undefined ? gain : null,
      });

      const unlisten = await listen<MicPitchEvent>('mic_pitch_detected', (event) => {
        if (event.payload.mic_id === micId && onPitch) {
          onPitch(event.payload.pitch);
        }
      });

      return () => {
        unlisten();
        invoke('stop_mic_stream', { micId }).catch(() => {});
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
    return await listen<MicPitchEvent>('mic_pitch_detected', (e) => {
      callback(e.payload);
    });
  }
  return () => {};
}

export async function startPlayerMic(
  player: number,
  deviceName?: string,
  channelRoute: ChannelRoute = 'All',
  onPitch?: (p: PitchResult) => void
): Promise<() => void> {
  if (isTauri()) {
    try {
      await invoke('start_player_mic', {
        player,
        deviceName: deviceName || null,
        channelRoute,
      });

      const unlisten = await listen<PlayerPitchEvent>('player_pitch_detected', (event) => {
        if (event.payload.player === player && onPitch) {
          onPitch(event.payload.pitch);
        }
      });

      return () => {
        unlisten();
        invoke('stop_player_mic', { player }).catch(() => {});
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
      await invoke('stop_all_mics');
    } catch (e) {
      console.warn('Failed to stop all mics:', e);
    }
  }
}

export async function startMicStream(deviceName?: string, onPitch?: (p: PitchResult) => void): Promise<() => void> {
  return startPlayerMic(1, deviceName, 'All', onPitch);
}

export async function fetchPlugins(): Promise<PluginManifest[]> {
  if (isTauri()) {
    try {
      return await invoke<PluginManifest[]>('list_available_plugins');
    } catch (e) {
      console.warn('Failed to fetch plugins via Tauri IPC:', e);
    }
  }
  return [
    {
      id: "usdb-downloader",
      name: "USDB & YouTube Downloader",
      version: "1.0.0",
      description: "UltraStar Song Database search & YouTube media downloader (yt-dlp)",
      entrypoint: "plugin.py",
      capabilities: ["song_search", "song_download"]
    }
  ];
}

export async function searchPluginSongs(pluginId: string, query: string): Promise<SongSearchResult[]> {
  if (isTauri()) {
    try {
      return await invoke<SongSearchResult[]>('search_plugin', { pluginId, query });
    } catch (e) {
      console.warn('Failed to search plugin via Tauri IPC:', e);
    }
  }
  return [
    { id: "usdb_101", title: "Bohemian Rhapsody", artist: "Queen", year: 1975, language: "English", genre: "Rock", has_video: true },
    { id: "usdb_102", title: "Don't Go Breaking My Heart", artist: "Elton John & Kiki Dee", year: 1976, language: "English", genre: "Pop", has_video: true },
    { id: "usdb_103", title: "Take On Me", artist: "a-ha", year: 1985, language: "English", genre: "Synthpop", has_video: true }
  ].filter(s => !query || s.title.toLowerCase().includes(query.toLowerCase()) || s.artist.toLowerCase().includes(query.toLowerCase()));
}

export async function downloadSongWithPlugin(pluginId: string, songId: string): Promise<{ success: boolean; message: string }> {
  if (isTauri()) {
    try {
      return await invoke<{ success: boolean; message: string }>('download_with_plugin', { pluginId, songId });
    } catch (e) {
      console.warn('Failed to download with plugin via Tauri IPC:', e);
    }
  }
  return {
    success: true,
    message: "Downloaded song successfully into library"
  };
}

export async function fetchLrcLibLyrics(title: string, artist: string, durationSecs?: number): Promise<LrcLibLyrics | null> {
  if (isTauri()) {
    try {
      const res = await invoke<LrcLibLyrics | null>('fetch_lrclib_lyrics', { title, artist, durationSecs });
      if (res) return res;
    } catch (e) {
      console.warn('Backend LRCLIB fetch failed, trying frontend fetch:', e);
    }
  }

  // Direct frontend fetch with CORS fallback
  try {
    const url = `https://lrclib.net/api/get?track_name=${encodeURIComponent(title)}&artist_name=${encodeURIComponent(artist)}${durationSecs ? `&duration=${durationSecs}` : ''}`;
    const resp = await fetch(url, {
      headers: {
        'User-Agent': 'AuraKaraoke/0.1.0 (https://github.com/aurakaraoke; karaoke@aura.local)'
      }
    });
    if (resp.ok) {
      return await resp.json();
    }
  } catch (e) {
    console.warn('Direct frontend LRCLIB fetch failed:', e);
  }

  return null;
}

export async function startAutoSync(
  songFolder: string,
  title: string,
  artist: string,
  customLyrics?: string,
  manualOffsetMs?: number,
  onProgress?: (p: AutoSyncProgress) => void
): Promise<AutoSyncResult> {
  let unlisten: (() => void) | undefined;

  if (isTauri() && onProgress) {
    unlisten = await listen<AutoSyncProgress>('auto_sync_progress', (event) => {
      onProgress(event.payload);
    });
  }

  try {
    if (isTauri()) {
      return await invoke<AutoSyncResult>('start_auto_sync', {
        songFolder,
        title,
        artist,
        customLyrics: customLyrics || null,
        manualOffsetMs: manualOffsetMs !== undefined ? manualOffsetMs : null,
      });
    }

    // Mock fallback for browser dev mode
    if (onProgress) {
      onProgress({ progress: 0.25, message: "Mock: Separating vocals and instrumental stems..." });
      await new Promise(r => setTimeout(r, 600));
      onProgress({ progress: 0.65, message: "Mock: Fetching reference lyrics from LRCLIB..." });
      await new Promise(r => setTimeout(r, 600));
      onProgress({ progress: 0.90, message: "Mock: Quantizing note bubbles with McLeod Pitch Method..." });
      await new Promise(r => setTimeout(r, 600));
      onProgress({ progress: 1.0, message: "Mock: Generation complete!" });
    }

    return {
      success: true,
      song_folder: songFolder,
      txt_file: `${songFolder}/${artist} - ${title}.txt`,
      title,
      artist,
      note_count: 32,
      line_count: 6,
      message: "Successfully generated 32 notes across 6 lines"
    };
  } finally {
    if (unlisten) {
      unlisten();
    }
  }
}

export async function startMediaPlayback(params: {
  backingPath: string;
  vocalsPath?: string;
  videoPathOrUrl?: string;
  videogapMs?: number;
  initialVocalVolume?: number;
  startMs?: number;
  initialMicVolume?: number;
  pitchShiftSemitones?: number;
}): Promise<MediaSessionInfo> {
  if (isTauri()) {
    return await invoke<MediaSessionInfo>('start_media_playback', {
      backingPath: params.backingPath,
      vocalsPath: params.vocalsPath,
      videoPathOrUrl: params.videoPathOrUrl,
      videogapMs: params.videogapMs,
      initialVocalVolume: params.initialVocalVolume,
      startMs: params.startMs,
      initialMicVolume: params.initialMicVolume,
      pitchShiftSemitones: params.pitchShiftSemitones,
    });
  }
  return { duration_ms: 30000 };
}

export async function pauseMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await invoke('pause_media_playback');
  }
}

export async function resumeMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await invoke('resume_media_playback');
  }
}

export async function seekMediaPlayback(positionMs: number): Promise<void> {
  if (isTauri()) {
    await invoke('seek_media_playback', { positionMs });
  }
}

export async function stopMediaPlayback(): Promise<void> {
  if (isTauri()) {
    await invoke('stop_media_playback');
  }
}

export async function setMediaVocalVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await invoke('set_media_vocal_volume', { volume });
  }
}

export async function setMediaMicVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await invoke('set_media_mic_volume', { volume });
  }
}

export async function getMicPlaybackVolume(): Promise<number> {
  if (isTauri()) {
    return await invoke<number>('get_mic_playback_volume');
  }
  return 0.8;
}

export async function setMicPlaybackVolume(volume: number): Promise<void> {
  if (isTauri()) {
    await invoke('set_mic_playback_volume', { volume });
  }
}

export async function getMediaPlaybackState(): Promise<PlaybackState | null> {
  if (isTauri()) {
    return await invoke<PlaybackState | null>('get_media_playback_state');
  }
  return null;
}

export async function listenPlaybackTick(callback: (state: PlaybackState) => void): Promise<() => void> {
  if (isTauri()) {
    return await listen<PlaybackState>('playback-tick', (event) => {
      callback(event.payload);
    });
  }
  return () => {};
}

export async function getEchoCancellationSettings(): Promise<EchoCancellerConfig> {
  if (isTauri()) {
    return await invoke<EchoCancellerConfig>('get_echo_cancellation_settings');
  }
  return {
    enabled: true,
    aggressiveness: 1.0,
    dynamic_gate_coupling: 0.35,
  };
}

export async function setEchoCancellationSettings(config: EchoCancellerConfig): Promise<void> {
  if (isTauri()) {
    await invoke('set_echo_cancellation_settings', { config });
  }
}

export async function getVocalFxSettings(): Promise<VocalFxConfig> {
  if (isTauri()) {
    return await invoke<VocalFxConfig>('get_vocal_fx_settings');
  }
  return DEFAULT_VOCAL_FX;
}

export async function setVocalFxSettings(config: VocalFxConfig): Promise<void> {
  if (isTauri()) {
    await invoke('set_vocal_fx_settings', { config });
  }
}

export async function runRoomEchoCalibration(micId?: string): Promise<EchoCalibrationResult> {
  if (isTauri()) {
    return await invoke<EchoCalibrationResult>('run_room_echo_calibration', { micId });
  }
  return {
    delay_ms: 28.5,
    delay_samples: 1257,
    coupling_ratio: 0.32,
    correlation_score: 0.88,
    description: 'Simulated acoustic calibration: 28.5ms latency, 32% coupling',
  };
}

export async function recordVoiceDebugSample(durationSeconds: number = 5.0): Promise<string> {
  if (isTauri()) {
    return await invoke<string>('record_voice_debug_sample', { durationSeconds });
  }
  return 'debug_singing.wav';
}

export async function savePitchDebugTrace(traceJson: string): Promise<string> {
  if (isTauri()) {
    return await invoke<string>('save_pitch_debug_trace', { traceJson });
  }
  return 'debug_pitch_trace.json';
}



