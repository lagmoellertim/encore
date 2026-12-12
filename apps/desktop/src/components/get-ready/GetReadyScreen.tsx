import { useState, useEffect, useRef, useCallback, useLayoutEffect, useMemo } from 'react';
import { useShell } from '../../shell/ShellContext';
import type { Song, SongSummary, ActiveSinger, SingSlotConfig } from '../../types';
import {
  getReadySetup,
  setupSave,
  micsList,
  micsListen,
  micsRelease,
  getLibrarySong,
  loadSongDetails,
  namesList,
  namesAdd,
  namesRemove,
  getMediaUrlSync,
  songHasGuideVocal,
  stemsSplitSong,
  stemsSongState,
  listenStemsSongChanged,
  eventActive,
} from '../../services/api';
import { events, type GetReadyPart, type GetReadySlot, type Mic, type SongStemsState } from '../../ipc/bindings';
import { useSettings } from '../../hooks/useSettings';
import { setNameEmoji, useNameEmojis } from '../../services/nameEmojis';
import { createSource } from '../../lib/source';
import { getPartLabel } from './partLabel';
import { useGetReadyPreview } from './useGetReadyPreview';
import { GetReadyView, type GetReadyViewHandle, type VocalSplitState } from './GetReadyView';
import type { ScreenSlots } from '../../design-system/encore';
import { meterLevel } from '../../design-system/lib';
import { gameSound } from '../../audio/gameAudio';

function toVocalSplit(state: SongStemsState): VocalSplitState | undefined {
  if (state.state === 'waiting') {
    return { state: 'waiting', readyInS: state.ready_in_s };
  }
  if (state.state === 'not_queued') {
    return { state: 'not-queued' };
  }
  return undefined;
}

export interface GetReadyScreenProps {
  songId: string;
  summary?: SongSummary;
  song?: Song;
  from?: 'library' | 'search';
  /** From the song stage: draw into its frame, and take input only while Get Ready is the stage's screen. */
  frame?: ScreenSlots;
  active?: boolean;
}

export function GetReadyScreen({ songId, summary: propSummary, song: propSong, frame, active }: GetReadyScreenProps) {
  const { startSinging, back, addToast, configuredMics = [], micLevels: contextMicLevels = {} } = useShell();

  // The event running now, for the note by Start.
  const [eventName, setEventName] = useState<string | null>(null);
  useEffect(() => {
    eventActive()
      .then((e) => setEventName(e?.name ?? null))
      .catch(() => setEventName(null));
  }, [songId]);

  const [summary, setSummary] = useState<SongSummary | null>(propSummary ?? null);
  const [song, setSong] = useState<Song | null>(propSong ?? null);

  const [parts, setParts] = useState<GetReadyPart[]>([]);
  const [slots, setSlots] = useState<GetReadySlot[]>([]);
  const [currentKey, setCurrentKey] = useState<number>(0);
  const [lastKey, setLastKey] = useState<number | null>(null);

  const [localMics, setLocalMics] = useState<Mic[]>([]);
  const [localLevels, setLocalLevels] = useState<Record<number, number>>({});

  const [names, setNames] = useState<string[]>([]);
  const nameEmojis = useNameEmojis();

  const mics = configuredMics.length > 0 ? configuredMics : localMics;
  const levels = Object.keys(contextMicLevels).length > 0 ? contextMicLevels : localLevels;

  // The View reads mic levels and voiced mics as sources (lib/source.ts). This container feeds them.
  const [levelsSource] = useState(() => createSource<Record<number, number>>(levels));
  const [voicedSource] = useState(() => createSource<number[]>([]));
  useLayoutEffect(() => {
    levelsSource.set(levels);
  }, [levels, levelsSource]);

  const refreshNames = useCallback(() => {
    namesList()
      .then((list) => {
        // No saved names yet: the name picker starts empty, and a name typed there is saved.
        setNames(list ?? []);
      })
      .catch((err) => {
        console.warn('namesList error:', err);
        setNames([]);
      });
  }, []);

  // 1. Initial name list load
  useEffect(() => {
    refreshNames();
  }, [refreshNames]);

  useEffect(() => {
    setSummary(propSummary ?? null);
    setSong(propSong ?? null);
    setSlots([]);
  }, [songId, propSummary, propSong]);

  // Settings for guide vocal volume and stems mode
  const { settings, updateSettings } = useSettings();
  const guideVocalVolume = settings.guide_vocal_volume ?? 0.5;
  const guideVocalPct = Math.round(guideVocalVolume * 100);

  const [hasVocalTrackOverride, setHasVocalTrackOverride] = useState<boolean | null>(null);
  const [baseHasVocalTrack, setBaseHasVocalTrack] = useState(false);
  const effectiveHasVocalTrack = hasVocalTrackOverride ?? baseHasVocalTrack;

  // Vocal splitting state for the Vocals row while a song has no guide vocal yet
  const [vocalSplit, setVocalSplit] = useState<VocalSplitState | undefined>(undefined);
  const [vocalSplitOverride, setVocalSplitOverride] = useState<VocalSplitState | null | undefined>(undefined);
  // Rust re-estimates the wait only when a chunk is split (every few seconds), so the pill counts
  // down to a ready time in between. A later estimate moves that time; a small move later is
  // ignored so the pill doesn't jump back up. Once the time is up and the song still isn't
  // ready, the pill turns into a spinner (readyInS 0) until it is.
  const splitReadyAtRef = useRef(0);
  const splitReadyAt = useMemo(() => {
    if (vocalSplit?.state !== 'waiting') {
      splitReadyAtRef.current = 0;
      return 0;
    }
    const proposed = Date.now() + vocalSplit.readyInS * 1000;
    const current = splitReadyAtRef.current;
    // The pill only counts down. A later estimate that is sooner moves the time; one that is
    // later is ignored unless it's a big change (at least 15 s and at least half the new wait,
    // e.g. the song now waits behind another split). Running out first shows the spinner.
    const later = proposed - current;
    const keep = current > 0 && later > 0 && (later < 15000 || later < (proposed - Date.now()) / 2);
    splitReadyAtRef.current = keep ? current : proposed;
    return splitReadyAtRef.current;
  }, [vocalSplit]);
  const [splitNow, setSplitNow] = useState(() => Date.now());
  useEffect(() => {
    if (!splitReadyAt) return;
    setSplitNow(Date.now());
    const id = window.setInterval(() => setSplitNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [splitReadyAt]);
  const countedVocalSplit: VocalSplitState | undefined =
    vocalSplit?.state === 'waiting'
      ? {
          state: 'waiting',
          readyInS: Math.max(0, Math.ceil((splitReadyAt - Math.max(splitNow, Date.now() - 1000)) / 1000)),
        }
      : vocalSplit;
  const effectiveVocalSplit = vocalSplitOverride !== undefined ? (vocalSplitOverride ?? undefined) : countedVocalSplit;

  // 2. Load song details helper
  const reloadSong = useCallback(
    async (targetSongId: string = songId) => {
      try {
        const detail = await getLibrarySong(targetSongId);
        if (!detail) return;
        const s = detail.song;
        const sum: SongSummary = {
          id: s.id,
          path: s.txt_path,
          title: s.title,
          artist: s.artist,
          bpm: 120,
          duration_ms: s.duration_ms,
          cover: s.cover_path,
          video: s.video_path,
          mp3: s.audio_path,
          vocals: null,
          preview_mp3: null,
          preview_start_ms: s.preview_start_ms,
          genre: s.genre,
          year: s.year,
          language: s.language,
          edition: s.edition,
          has_video: s.has_video,
          note_count: 0,
          has_golden_notes: s.has_golden,
          is_duet: s.is_duet,
          p1_name: s.p1_name,
          p2_name: s.p2_name,
          is_favorite: detail.is_favorite,
          broken_reason: s.broken_reason,
          screen_color: s.screen_color,
        };
        setSummary(sum);
        if (s.stems_by) {
          setBaseHasVocalTrack(true);
        }
        const fullSong = await loadSongDetails(s.txt_path).catch(() => null);
        if (fullSong) {
          setSong(fullSong);
          if (fullSong.header?.vocals) {
            setSummary((prev) => (prev ? { ...prev, vocals: fullSong.header.vocals } : prev));
          }
          if (fullSong.header?.vocals && fullSong.header?.instrumental) {
            const has = await songHasGuideVocal(s.audio_path, fullSong.header.vocals, fullSong.header.instrumental);
            setBaseHasVocalTrack(has);
          } else if (s.stems_by) {
            setBaseHasVocalTrack(true);
          }
        }
      } catch (err) {
        console.warn('reloadSong error:', err);
      }
    },
    [songId]
  );

  useEffect(() => {
    if (!song || !summary || summary.id !== songId) {
      void reloadSong(songId);
    }
  }, [songId, reloadSong]);

  // Vocal splitting state & queue integration
  const stemsMode = settings.stems_mode ?? 'picked_and_new';
  useEffect(() => {
    let active = true;

    if (stemsMode === 'off') {
      // Split automatically is Off: opening a song doesn't queue it. A song already queued by hand
      // (Split vocals) goes first, though, as the song on Get Ready.
      stemsSongState(songId)
        .then((state) => (state.state === 'waiting' ? stemsSplitSong(songId) : state))
        .then((state) => {
          if (!active) return;
          if (state.state === 'ready') {
            setBaseHasVocalTrack(true);
            setVocalSplit(undefined);
            void reloadSong(songId);
          } else {
            setVocalSplit(toVocalSplit(state));
          }
        })
        .catch(console.warn);
    } else {
      stemsSplitSong(songId)
        .then((state) => {
          if (!active) return;
          if (state.state === 'ready') {
            setBaseHasVocalTrack(true);
            setVocalSplit(undefined);
            void reloadSong(songId);
          } else {
            setVocalSplit(toVocalSplit(state));
          }
        })
        .catch(console.warn);
    }

    const unlistenPromise = listenStemsSongChanged((ev) => {
      if (!active || ev.songId !== songId) return;
      if (ev.state.state === 'ready') {
        setBaseHasVocalTrack(true);
        setVocalSplit(undefined);
        void reloadSong(songId);
      } else {
        setVocalSplit(toVocalSplit(ev.state));
      }
    });

    return () => {
      active = false;
      void unlistenPromise.then((fn) => fn()).catch(console.warn);
    };
  }, [songId, stemsMode, reloadSong]);

  const handleSplitVocals = useCallback(() => {
    stemsSplitSong(songId)
      .then((state) => {
        if (state.state === 'ready') {
          setBaseHasVocalTrack(true);
          setVocalSplit(undefined);
          void reloadSong(songId);
        } else {
          setVocalSplit(toVocalSplit(state));
        }
      })
      .catch(console.warn);
  }, [songId, reloadSong]);

  const isCustomizedRef = useRef(false);

  // 3. Load Get Ready setup from Rust
  useEffect(() => {
    let active = true;
    isCustomizedRef.current = false;
    getReadySetup(songId)
      .then((setup) => {
        if (!active) return;
        setParts(setup.parts);
        setCurrentKey(setup.key);
        setLastKey(setup.last_key);

        if (setup.slots.length > 0) {
          setSlots(setup.slots);
          isCustomizedRef.current = true;
        } else if (mics.length > 0 && !isCustomizedRef.current) {
          const partCount = setup.parts.length > 0 ? setup.parts.length : 1;
          const connected = mics.filter((m) => m.connected && m.status === 'connected');
          const defaultSlots: GetReadySlot[] = connected.map((m, idx) => ({
            mic_number: m.number,
            part_index: partCount > 1 ? idx % partCount : 0,
            singer: null,
            difficulty: 'normal',
          }));
          setSlots(defaultSlots);
        } else {
          setSlots([]);
        }
      })
      .catch(console.warn);
    return () => {
      active = false;
    };
  }, [songId]);

  // Sync default slots if mics arrive after getReadySetup resolves with empty slots
  useEffect(() => {
    if (slots.length === 0 && mics.length > 0 && !isCustomizedRef.current) {
      const partCount = parts.length > 0 ? parts.length : 1;
      const connected = mics.filter((m) => m.connected && m.status === 'connected');
      if (connected.length > 0) {
        const defaultSlots: GetReadySlot[] = connected.map((m, idx) => ({
          mic_number: m.number,
          part_index: partCount > 1 ? idx % partCount : 0,
          singer: null,
          difficulty: 'normal',
        }));
        setSlots(defaultSlots);
      }
    }
  }, [mics, parts, slots.length]);

  // 4. Mics registry list & change subscription
  useEffect(() => {
    let active = true;
    micsList()
      .then((list) => {
        if (active) setLocalMics(list);
      })
      .catch(console.warn);

    const unlistenPromise = events.micsChanged.listen((e) => {
      if (active) {
        setLocalMics(e.payload.mics);
      }
    });

    return () => {
      active = false;
      void unlistenPromise.then((fn) => fn()).catch(console.warn);
    };
  }, []);

  // 5. Live levels lease and meter subscription. Voiced mics go to the add-mic list as a source.
  useEffect(() => {
    let leaseId: string | null = null;
    let unlistenLevels: (() => void) | null = null;

    micsListen({ mics: 'all', mode: 'level', voice: true })
      .then((id) => {
        leaseId = id;
      })
      .catch(console.warn);

    events.micLevels
      .listen((e) => {
        const nextLevels: Record<number, number> = {};
        for (const item of e.payload) {
          if (item.number !== null) {
            nextLevels[item.number] = meterLevel(item.rms);
          }
        }
        setLocalLevels(nextLevels);
        // Set only when the voiced mics change, so Which mic? re-renders on a new voice, not on every level.
        const voiced = e.payload
          .filter((item) => item.number !== null && item.voiced)
          .map((item) => item.number as number);
        const was = voicedSource.get();
        if (voiced.length !== was.length || voiced.some((n, i) => n !== was[i])) voicedSource.set(voiced);
      })
      .then((fn) => {
        unlistenLevels = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlistenLevels) unlistenLevels();
      // Delay lease release so Sing's session can acquire its own lease without dropping streams
      if (leaseId) {
        const idToRelease = leaseId;
        setTimeout(() => {
          micsRelease(idToRelease).catch(console.warn);
        }, 1200);
      }
    };
  }, []);

  // Slot operations: `updateSlots` saves; the View's in-flight moves go through setSlots only.
  const updateSlots = useCallback((newSlots: GetReadySlot[]) => {
    isCustomizedRef.current = true;
    setSlots(newSlots);
    setupSave(newSlots).catch(console.warn);
  }, []);

  const handleGuideVocalChange = useCallback(
    (nextPct: number) => {
      const vol = Math.max(0, Math.min(1, nextPct / 100));
      updateSettings({ guide_vocal_volume: vol }).catch(console.warn);
    },
    [updateSettings]
  );

  const singersPct = Math.round((settings.voice_volume ?? 0) * 100);

  const handleSingersChange = useCallback(
    (nextPct: number) => {
      const vol = Math.max(0, Math.min(1, nextPct / 100));
      updateSettings({ voice_volume: vol }).catch(console.warn);
    },
    [updateSettings]
  );

  // 7. Audio preview hook
  const audioPath = summary?.mp3 || song?.header?.mp3;
  // The song's own stem names, as Sing passes them: the library summary's `vocals` is the full mix.
  const vocalsPath = song?.header?.vocals ?? null;
  const instrumentalPath = song?.header?.instrumental ?? null;

  // The Vocals setting shows only for a song with split stems (a vocal stem and an instrumental):
  // with the full mix alone the guide vocal can't change. Rust decides, by the same rule as Sing.
  useEffect(() => {
    setBaseHasVocalTrack(false);
    setVocalSplit(undefined);
  }, [songId]);

  useEffect(() => {
    if (!audioPath || !vocalsPath) return;
    let active = true;
    songHasGuideVocal(audioPath, vocalsPath, instrumentalPath)
      .then((has) => {
        if (active) setBaseHasVocalTrack(has);
      })
      .catch(console.warn);
    return () => {
      active = false;
    };
  }, [audioPath, vocalsPath, instrumentalPath]);
  // The library's stored start (where the most happens); else the song's #PREVIEW, which is in seconds.
  const previewStartMs =
    summary?.preview_start_ms ?? (song?.header?.preview != null ? song.header.preview * 1000 : undefined);
  const durationMs = summary?.duration_ms || song?.total_duration_ms;

  const {
    isPlaying: isPreviewPlaying,
    stop: stopPreview,
    toggle: togglePreview,
  } = useGetReadyPreview({
    audioPath,
    vocalsPath,
    instrumentalPath,
    previewStartMs,
    durationMs,
    brokenReason: summary?.broken_reason,
    currentKey,
    guideVocalVolume,
    onError: () => {
      addToast("Couldn't play a preview", { type: 'error' });
    },
  });

  const [previewPlayingOverride, setPreviewPlayingOverride] = useState<boolean | null>(null);
  const effectivePreviewPlaying = previewPlayingOverride ?? isPreviewPlaying;

  // A mic was picked from the add list: the View opens the singer picker for it.
  const handleAddMic = useCallback(
    (micNumber: number, partIndex: number) => {
      stopPreview();
      gameSound.playConfirm();
      const newSlot: GetReadySlot = {
        mic_number: micNumber,
        part_index: partIndex,
        singer: null,
        difficulty: 'normal',
      };
      const newSlots = [...slots, newSlot].sort((a, b) => a.mic_number - b.mic_number);
      updateSlots(newSlots);
    },
    [stopPreview, slots, updateSlots]
  );

  const handleNameUsed = useCallback(
    (name: string) => {
      namesAdd(name).then(refreshNames).catch(console.warn);
    },
    [refreshNames]
  );

  const handleNameDeleted = useCallback(
    (name: string) => {
      // Off the list at once; the saved list follows.
      setNames((list) => list.filter((n) => n !== name));
      namesRemove(name).then(refreshNames).catch(console.warn);
    },
    [refreshNames]
  );

  // Start singing handler
  const handleStart = useCallback(() => {
    stopPreview();

    const singSlots: SingSlotConfig[] = slots.map((s) => ({
      mic_number: s.mic_number,
      part_index: s.part_index,
      difficulty: s.difficulty,
      singer: s.singer
        ? {
            type: 'named',
            name: s.singer,
            profile_id: null,
            is_guest: false,
          }
        : { type: 'anonymous' },
    }));

    const activeSingers: ActiveSinger[] = slots.map((s) => {
      const m = mics.find((x) => x.number === s.mic_number);
      return {
        player: {
          id: `p-${s.mic_number}`,
          name: s.singer || 'Guest',
          color: m?.color || 'cyan',
        },
        mic: {
          id: `mic-${s.mic_number}`,
          number: s.mic_number,
          name: m?.device_name || `Mic ${s.mic_number}`,
          deviceId: m?.device_id || '',
          deviceName: m?.device_name || '',
          channel: m?.channel || 1,
          color: m?.color || 'cyan',
        } as unknown as ActiveSinger['mic'],
        trackNumber: s.part_index + 1,
      };
    });

    const songTitle = song?.header?.title || summary?.title || 'Unknown Title';
    const songArtist = song?.header?.artist || summary?.artist || 'Unknown Artist';

    const songData: Song = song || {
      header: {
        version: null,
        title: songTitle,
        artist: songArtist,
        mp3: summary?.mp3 || '',
        vocals: summary?.vocals || null,
        instrumental: null,
        bpm: summary?.bpm || 120,
        gap: 0,
        cover: summary?.cover || null,
        background: null,
        video: summary?.video || null,
        videogap: null,
        genre: summary?.genre || null,
        edition: summary?.edition || null,
        language: summary?.language || null,
        year: summary?.year || null,
        creator: null,
        start: null,
        end: null,
        preview: summary?.preview_start_ms || null,
        medley_start_beat: null,
        medley_end_beat: null,
        relative: false,
        bpm_changes: [],
        p1_name: summary?.p1_name || null,
        p2_name: summary?.p2_name || null,
        p3_name: null,
      },
      parts: parts.map((p, idx) => ({
        name: getPartLabel(idx, p.name_from_file),
        lines: [],
      })),
      total_duration_ms: summary?.duration_ms || 0,
      min_pitch: 40,
      max_pitch: 80,
      is_duet: parts.length > 1,
      warnings: [],
    };

    const songSummary: SongSummary = summary || {
      id: songId,
      path: '',
      title: songTitle,
      artist: songArtist,
      bpm: songData.header.bpm,
      duration_ms: songData.total_duration_ms,
      cover: songData.header.cover,
      video: songData.header.video,
      mp3: songData.header.mp3,
      vocals: songData.header.vocals,
      preview_mp3: null,
      preview_start_ms: songData.header.preview,
      genre: songData.header.genre,
      year: songData.header.year,
      language: songData.header.language,
      edition: songData.header.edition,
      has_video: Boolean(songData.header.video),
      note_count: 0,
      has_golden_notes: false,
      is_duet: songData.is_duet,
      p1_name: songData.header.p1_name,
      p2_name: songData.header.p2_name,
      is_favorite: false,
      broken_reason: null,
      screen_color: null,
    };

    startSinging({
      songId,
      song: songData,
      summary: songSummary,
      singers: activeSingers,
      transposition: currentKey,
      isMultiplayer: slots.length > 1,
      slots: singSlots,
    });
  }, [stopPreview, slots, mics, song, songId, summary, parts, currentKey, startSinging]);

  const handleBack = useCallback(() => {
    stopPreview();
    back();
  }, [stopPreview, back]);

  const slotsRef = useRef(slots);
  slotsRef.current = slots;

  // Test and capture helpers: they drive the View through its handle
  const viewRef = useRef<GetReadyViewHandle>(null);
  useEffect(() => {
    const view = () => viewRef.current;
    window.__getReady = {
      openPicker: (micNumber: number, afterAdd = false) => view()?.openPicker(micNumber, afterAdd),
      openChangeMic: (micNumber: number) => view()?.openChangeMic(micNumber),
      openAddList: (partIndex: number) => view()?.openAddList(partIndex),
      addMic: (micNumber: number, partIndex: number) => view()?.addMic(micNumber, partIndex),
      closeOverlays: () => view()?.closeOverlays(),
      pickUpSlot: (micNumber: number) => view()?.pickUpSlot(micNumber),
      placeSlot: () => view()?.placeSlot(),
      putBackSlot: () => view()?.putBackSlot(),
      moveLiftedSlot: (dir: 'left' | 'right' | 'up' | 'down') => view()?.moveLiftedSlot(dir),
      removeSlot: (micNumber: number) => view()?.removeSlot(micNumber),
      updateSlots: (newSlots: GetReadySlot[]) => {
        updateSlots(newSlots);
      },
      getSlots: () => slotsRef.current,
      getFocusedId: () => view()?.getFocusedId() ?? '',
      setPreviewPlaying: (val: boolean | null) => {
        setPreviewPlayingOverride(val);
      },
      setHasVocalTrack: (val: boolean | null) => {
        setHasVocalTrackOverride(val);
      },
      setVocalSplit: (val: VocalSplitState | null | undefined) => {
        setVocalSplitOverride(val);
      },
      setFocus: (id: string) => view()?.setFocus(id),
      setParts: (p: GetReadyPart[]) => {
        setParts(p);
      },
    };
    return () => {
      delete window.__getReady;
    };
  }, [updateSlots]);

  const screenColor = summary?.screen_color || '#7A3BD9';
  const coverPath = summary?.cover || song?.header?.cover;
  const coverUrl = coverPath ? (getMediaUrlSync(coverPath) ?? null) : null;

  return (
    <GetReadyView
      ref={viewRef}
      eventName={eventName}
      screenColor={screenColor}
      song={song}
      summary={summary}
      coverUrl={coverUrl}
      parts={parts}
      slots={slots}
      mics={mics}
      names={names}
      currentKey={currentKey}
      lastKey={lastKey}
      guideVocalPct={guideVocalPct}
      singersPct={singersPct}
      hasVocalTrack={effectiveHasVocalTrack}
      vocalSplit={effectiveVocalSplit}
      previewPlaying={effectivePreviewPlaying}
      reduceMotion={settings.reduce_motion}
      levels={levelsSource}
      voiced={voicedSource}
      onBack={handleBack}
      onStart={handleStart}
      onKeyChange={setCurrentKey}
      onGuideVocalChange={handleGuideVocalChange}
      onSplitVocals={handleSplitVocals}
      onSingersChange={handleSingersChange}
      onTogglePreview={togglePreview}
      onStopPreview={stopPreview}
      onSlotsPreview={setSlots}
      onSlotsCommit={updateSlots}
      onAddMic={handleAddMic}
      onNameUsed={handleNameUsed}
      onNameDeleted={handleNameDeleted}
      emojis={nameEmojis}
      onEmojiPick={(name, emoji) => void setNameEmoji(name, emoji)}
      onNotify={addToast}
      frame={frame}
      active={active}
    />
  );
}
