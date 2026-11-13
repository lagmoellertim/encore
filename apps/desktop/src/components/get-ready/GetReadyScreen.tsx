import React, {
  useState,
  useEffect,
  useRef,
  useCallback,
  useMemo,
  createContext,
  useContext,
} from 'react';
import { Screen, ScreenColor } from '../../design-system';
import { ScopeProvider } from '../../input';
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
} from '../../services/api';
import { events, type GetReadyPart, type GetReadySlot, type Difficulty, type Mic } from '../../ipc/bindings';
import { useSettings } from '../../hooks/useSettings';
import { importLegacyNames } from './legacyNames';
import { PartsArea, getPartLabel } from './PartsArea';
import { SoundCard } from './SoundCard';
import { GetReadyOverlays } from './GetReadyOverlays';
import { useGetReadyFocus } from './useGetReadyFocus';
import { useGetReadyPreview } from './useGetReadyPreview';
import { useSlotMoves } from './useSlotMoves';
import { gameSound } from '../../audio/gameAudio';

export interface GetReadyContextValue {
  openPicker: (slot: GetReadySlot) => void;
  openAddList: (part: number) => void;
  stopPreview: () => void;
  setFocus: (id: string) => void;
}

export const GetReadyContext = createContext<GetReadyContextValue | null>(null);

export function useGetReady() {
  const ctx = useContext(GetReadyContext);
  if (!ctx) {
    throw new Error('useGetReady must be used within a GetReadyScreen');
  }
  return ctx;
}

export interface GetReadyScreenProps {
  songId: string;
  summary?: SongSummary;
  song?: Song;
  from?: 'library' | 'search';
}

export function GetReadyScreen({
  songId,
  summary: propSummary,
  song: propSong,
  from,
}: GetReadyScreenProps) {
  const { startSinging, back, addToast, configuredMics = [], micLevels: contextMicLevels = {} } = useShell();

  const [summary, setSummary] = useState<SongSummary | null>(propSummary ?? null);
  const [song, setSong] = useState<Song | null>(propSong ?? null);

  const [parts, setParts] = useState<GetReadyPart[]>([]);
  const [slots, setSlots] = useState<GetReadySlot[]>([]);
  const [currentKey, setCurrentKey] = useState<number>(0);
  const [lastKey, setLastKey] = useState<number | null>(null);

  const [localMics, setLocalMics] = useState<Mic[]>([]);
  const [localLevels, setLocalLevels] = useState<Record<number, number>>({});

  const mics = configuredMics.length > 0 ? configuredMics : localMics;
  const levels = Object.keys(contextMicLevels).length > 0 ? contextMicLevels : localLevels;

  // 1. One-time import of legacy names
  useEffect(() => {
    importLegacyNames().catch(console.warn);
  }, []);

  useEffect(() => {
    setSummary(propSummary ?? null);
    setSong(propSong ?? null);
    setSlots([]);
  }, [songId, propSummary, propSong]);

  // 2. Load song details if needed
  useEffect(() => {
    let active = true;
    if (!song || !summary || summary.id !== songId) {
      getLibrarySong(songId)
        .then(async (detail) => {
          if (!active || !detail) return;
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
          const fullSong = await loadSongDetails(s.txt_path).catch(() => null);
          if (active && fullSong) {
            setSong(fullSong);
            if (fullSong.header?.vocals) {
              setSummary((prev) => (prev ? { ...prev, vocals: fullSong.header.vocals } : prev));
            }
          }
        })
        .catch(console.warn);
    }
    return () => {
      active = false;
    };
  }, [songId]);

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
            difficulty: 'normal' as Difficulty,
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
          difficulty: 'normal' as Difficulty,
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
      unlistenPromise.then((fn) => fn()).catch(console.warn);
    };
  }, []);

  // 5. Live levels lease and meter subscription
  useEffect(() => {
    let leaseId: string | null = null;
    let unlistenLevels: (() => void) | null = null;

    micsListen({ mics: 'all', mode: 'level' })
      .then((id) => {
        leaseId = id;
      })
      .catch(console.warn);

    events.micLevels
      .listen((e) => {
        const nextLevels: Record<number, number> = {};
        for (const item of e.payload) {
          if (item.number !== null) {
            nextLevels[item.number] = Math.max(0, Math.min(1, item.rms));
          }
        }
        setLocalLevels(nextLevels);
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

  // Free configured mics
  const assignedMicNumbers = useMemo(() => new Set(slots.map((s) => s.mic_number)), [slots]);
  const hasFreeMics = useMemo(() => {
    return mics.some((m) => !assignedMicNumbers.has(m.number));
  }, [mics, assignedMicNumbers]);

  const connectedMicNumbers = useMemo(() => {
    const s = new Set<number>();
    for (const m of mics) {
      if (m.connected && m.status === 'connected') s.add(m.number);
    }
    return s;
  }, [mics]);

  // Slot operations
  const updateSlots = useCallback((newSlots: GetReadySlot[]) => {
    isCustomizedRef.current = true;
    setSlots(newSlots);
    setupSave(newSlots).catch(console.warn);
  }, []);

  // Overlays state
  const [pickerSlotMicNumber, setPickerSlotMicNumber] = useState<number | null>(null);
  const [pickerAfterAdd, setPickerAfterAdd] = useState<boolean>(false);
  const [addListPartIndex, setAddListPartIndex] = useState<number | null>(null);

  const setFocusedIdRef = useRef<(id: string) => void>(() => {});

  const handleRemoveSlot = useCallback(
    (micNumber: number) => {
      const target = slots.find((s) => s.mic_number === micNumber);
      if (!target) return;
      const partIdx = target.part_index;
      const col = slots.filter((s) => s.part_index === partIdx);
      const i = col.findIndex((s) => s.mic_number === micNumber);
      const nextSlot = col[i + 1] || col[i - 1];

      const newSlots = slots.filter((s) => s.mic_number !== micNumber);
      updateSlots(newSlots);

      const singerName = target.singer ? ` (${target.singer})` : '';
      addToast(`Mic ${micNumber}${singerName} removed from this song.`, { type: 'info' });

      // Focus to the next slot in the column, or + Add a mic
      if (nextSlot) {
        setFocusedIdRef.current(`slot:${nextSlot.mic_number}`);
      } else {
        const willHaveFreeMics = mics.some((m) => !newSlots.some((s) => s.mic_number === m.number));
        if (willHaveFreeMics) {
          setFocusedIdRef.current(`add:${partIdx}`);
        } else {
          setFocusedIdRef.current('start');
        }
      }
    },
    [slots, updateSlots, addToast, mics]
  );

  // 6. Settings for guide vocal volume
  const { settings, updateSettings } = useSettings();
  const guideVocalVolume = settings.guide_vocal_volume ?? 0.5;
  const guideVocalPct = Math.round(guideVocalVolume * 100);

  const handleGuideVocalChange = useCallback(
    (nextPct: number) => {
      const vol = Math.max(0, Math.min(1, nextPct / 100));
      updateSettings({ guide_vocal_volume: vol }).catch(console.warn);
    },
    [updateSettings]
  );

  const [hasVocalTrackOverride, setHasVocalTrackOverride] = useState<boolean | null>(null);
  const baseHasVocalTrack = Boolean(
    (song?.header?.vocals && song.header.vocals.trim().length > 0) ||
    (summary?.vocals && summary.vocals.trim().length > 0)
  );
  const effectiveHasVocalTrack = hasVocalTrackOverride ?? baseHasVocalTrack;

  // 7. Audio preview hook
  const audioPath = summary?.mp3 || (song as any)?.audio_path || song?.header?.mp3;
  const vocalsPath = summary?.vocals || song?.header?.vocals;
  const previewAudioPath = summary?.preview_mp3;
  const previewStartMs = summary?.preview_start_ms ?? song?.header?.preview;
  const durationMs = summary?.duration_ms || song?.total_duration_ms;

  const {
    isPlaying: isPreviewPlaying,
    stop: stopPreview,
    toggle: togglePreview,
  } = useGetReadyPreview({
    audioPath,
    vocalsPath,
    previewAudioPath,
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

  const liftedSlotMicNumberRef = useRef<number | null>(null);

  const handleSelectSlot = useCallback(
    (micNumber: number) => {
      if (liftedSlotMicNumberRef.current !== null) return;
      stopPreview();
      setPickerSlotMicNumber(micNumber);
      setPickerAfterAdd(false);
      setAddListPartIndex(null);
    },
    [stopPreview]
  );

  const handleSelectAdd = useCallback(
    (partIndex: number) => {
      if (liftedSlotMicNumberRef.current !== null) return;
      stopPreview();
      setAddListPartIndex(partIndex);
      setPickerSlotMicNumber(null);
      setPickerAfterAdd(false);
    },
    [stopPreview]
  );

  const handleAddMicToPart = useCallback(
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
      setAddListPartIndex(null);
      setPickerSlotMicNumber(micNumber);
      setPickerAfterAdd(true);
    },
    [stopPreview, slots, updateSlots]
  );

  const handleCloseOverlay = useCallback(() => {
    setPickerSlotMicNumber(null);
    setPickerAfterAdd(false);
    setAddListPartIndex(null);
  }, []);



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
        } as any,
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

  const isOverlayOpen = pickerSlotMicNumber !== null || addListPartIndex !== null;
  const overlayType = pickerSlotMicNumber !== null ? 'picker' : addListPartIndex !== null ? 'add-list' : null;

  const focusedIdRef = useRef<string>('start');

  const {
    liftedSlotMicNumber,
    isDragging,
    pickUp,
    place,
    putBack,
    moveLifted,
    handleSlotMouseDown,
    swallowClickRef,
  } = useSlotMoves({
    slots,
    setSlots,
    parts,
    onUpdateSlots: updateSlots,
    focusedId: focusedIdRef.current,
    setFocusedId: (id) => setFocusedIdRef.current(id),
    stopPreview,
    addToast,
    isOverlayOpen,
  });

  liftedSlotMicNumberRef.current = liftedSlotMicNumber;

  // Focus management
  const { focusedId, setFocusedId, hints } = useGetReadyFocus({
    slots,
    partsCount: parts.length > 0 ? parts.length : 1,
    hasFreeMics,
    connectedMicNumbers,
    currentKey,
    onKeyChange: setCurrentKey,
    guideVocalPct,
    onGuideVocalChange: handleGuideVocalChange,
    hasVocalTrack: effectiveHasVocalTrack,
    isPreviewPlaying: effectivePreviewPlaying,
    onTogglePreview: togglePreview,
    onStart: handleStart,
    onSelectSlot: handleSelectSlot,
    onSelectAdd: handleSelectAdd,
    onBack: handleBack,
    isOverlayOpen,
    overlayType,
    liftedSlotMicNumber,
    onPickUp: pickUp,
    onPlace: place,
    onPutBack: putBack,
    onMoveLifted: moveLifted,
    onRemoveSlot: handleRemoveSlot,
  });

  const slotsRef = useRef(slots);
  slotsRef.current = slots;
  focusedIdRef.current = focusedId;
  setFocusedIdRef.current = setFocusedId;

  // Test and capture helpers
  useEffect(() => {
    (window as any).__getReady = {
      openPicker: (micNumber: number, afterAdd = false) => {
        stopPreview();
        setPickerSlotMicNumber(micNumber);
        setPickerAfterAdd(afterAdd);
        setAddListPartIndex(null);
      },
      openAddList: (partIndex: number) => {
        stopPreview();
        setAddListPartIndex(partIndex);
        setPickerSlotMicNumber(null);
        setPickerAfterAdd(false);
      },
      addMic: (micNumber: number, partIndex: number) => {
        handleAddMicToPart(micNumber, partIndex);
      },
      closeOverlays: () => {
        setPickerSlotMicNumber(null);
        setPickerAfterAdd(false);
        setAddListPartIndex(null);
      },
      pickUpSlot: (micNumber: number) => {
        pickUp(micNumber);
      },
      placeSlot: () => {
        place();
      },
      putBackSlot: () => {
        putBack();
      },
      moveLiftedSlot: (dir: any) => {
        moveLifted(dir);
      },
      removeSlot: (micNumber: number) => {
        handleRemoveSlot(micNumber);
      },
      updateSlots: (newSlots: any) => {
        updateSlots(newSlots);
      },
      getSlots: () => slotsRef.current,
      getFocusedId: () => focusedIdRef.current,
      setPreviewPlaying: (val: boolean | null) => {
        setPreviewPlayingOverride(val);
      },
      setHasVocalTrack: (val: boolean | null) => {
        setHasVocalTrackOverride(val);
      },
      setFocus: (id: string) => {
        setFocusedId(id);
      },
      setParts: (p: any) => {
        setParts(p);
      },
    };
    return () => {
      delete (window as any).__getReady;
    };
  }, [stopPreview, handleAddMicToPart, pickUp, place, putBack, moveLifted, handleRemoveSlot, updateSlots, setFocusedId]);

  const contextValue: GetReadyContextValue = useMemo(
    () => ({
      openPicker: (slot) => handleSelectSlot(slot.mic_number),
      openAddList: (part) => handleSelectAdd(part),
      stopPreview,
      setFocus: setFocusedId,
    }),
    [handleSelectSlot, handleSelectAdd, stopPreview, setFocusedId]
  );

  const screenColor = summary?.screen_color || '#7A3BD9';

  return (
    <ScopeProvider name="get-ready">
      <GetReadyContext.Provider value={contextValue}>
        <div className="w-full h-full relative" data-screen="get-ready">
          <ScreenColor color={screenColor} />

          <Screen
            variant="reduced"
            title="Who's singing?"
            onBack={handleBack}
            hints={hints}
          >
            <div className="flex gap-12 w-full h-full pb-6 pt-8">
              <PartsArea
                parts={parts}
                slots={slots}
                mics={mics}
                levels={levels}
                hasFreeMics={hasFreeMics}
                focusedId={isOverlayOpen ? '' : focusedId}
                liftedSlotMicNumber={liftedSlotMicNumber}
                isDragging={isDragging}
                reduceMotion={settings.reduce_motion}
                onFocus={setFocusedId}
                onSelectSlot={handleSelectSlot}
                onRemoveSlot={handleRemoveSlot}
                onSelectAdd={handleSelectAdd}
                onSlotMouseDown={handleSlotMouseDown}
                swallowClickRef={swallowClickRef}
              />

              <SoundCard
                song={song}
                summary={summary}
                partsCount={parts.length > 0 ? parts.length : 1}
                currentKey={currentKey}
                lastKey={lastKey}
                focusedId={isOverlayOpen ? '' : focusedId}
                onKeyChange={setCurrentKey}
                onStart={handleStart}
                onFocus={setFocusedId}
                previewPlaying={effectivePreviewPlaying}
                onTogglePreview={togglePreview}
                guideVocalPct={guideVocalPct}
                onGuideVocalChange={handleGuideVocalChange}
                hasVocalTrack={effectiveHasVocalTrack}
              />
            </div>

            <GetReadyOverlays
              pickerSlotMicNumber={pickerSlotMicNumber}
              pickerAfterAdd={pickerAfterAdd}
              addListPartIndex={addListPartIndex}
              slots={slots}
              parts={parts}
              mics={mics}
              levels={levels}
              onUpdateSlots={updateSlots}
              onRemoveSlot={handleRemoveSlot}
              onAddMicToPart={handleAddMicToPart}
              onClose={handleCloseOverlay}
            />
          </Screen>
        </div>
      </GetReadyContext.Provider>
    </ScopeProvider>
  );
}
