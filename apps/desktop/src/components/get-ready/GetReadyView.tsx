import React, {
  forwardRef,
  useCallback,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
  createContext,
  useContext,
} from 'react';
import { Screen, ScreenColor, type Hint } from '../../design-system';
import { ScopeProvider } from '../../input';
import type { Direction } from '../../input/types';
import { useSource, type Source } from '../../lib/source';
import type { GetReadyPart, GetReadySlot, Mic, Song, SongSummary } from '../viewTypes';
import { PartsArea } from './PartsArea';
import { SoundCard } from './SoundCard';
import { GetReadyOverlays } from './GetReadyOverlays';
import { useGetReadyFocus } from './useGetReadyFocus';
import { useSlotMoves } from './useSlotMoves';

/*
 * Get Ready, as a View (doc-4): it draws from props and reports through callbacks. It never calls IPC,
 * services, the shell, settings or audio. Mic levels and voiced mics come in as sources (lib/source.ts).
 * The container (GetReadyScreen.tsx) loads the data, saves, plays sounds and navigates.
 */

export type NotifyOptions = { type?: 'info' | 'error' | 'success' };

/** What the screen shows. A scenario in the workbench is this, with no sources or callbacks. */
export interface GetReadyData {
  /** The song's screen color, or the default. */
  screenColor: string;
  song: Song | null;
  summary: SongSummary | null;
  /** The cover's playable URL, or null for the placeholder art. */
  coverUrl: string | null;
  parts: GetReadyPart[];
  slots: GetReadySlot[];
  mics: Mic[];
  /** The name list, most recently used first. */
  names: string[];
  currentKey: number;
  lastKey: number | null;
  guideVocalPct: number;
  hasVocalTrack: boolean;
  previewPlaying: boolean;
  reduceMotion?: boolean;
}

/** One callback per thing the player does. */
export interface GetReadyCallbacks {
  onBack: () => void;
  onStart: () => void;
  onKeyChange: (key: number) => void;
  onGuideVocalChange: (pct: number) => void;
  onTogglePreview: () => void;
  onStopPreview: () => void;
  /** Slot changes while a slot is lifted or dragged: shown, not saved. */
  onSlotsPreview: (slots: GetReadySlot[]) => void;
  /** A finished change to the slots: saved. */
  onSlotsCommit: (slots: GetReadySlot[]) => void;
  /** A mic was picked from the add list. The View then opens its singer picker. */
  onAddMic: (micNumber: number, partIndex: number) => void;
  onNameUsed: (name: string) => void;
  onNotify: (message: string, opts?: NotifyOptions) => void;
}

export interface GetReadyViewProps extends GetReadyData, GetReadyCallbacks {
  /** Meter values by mic number, 0 to 1. */
  levels: Source<Record<number, number>>;
  /** Mic numbers that are voiced now. Used by the add-mic list only. */
  voiced: Source<number[]>;
}

/** Imperative handle the container uses for its test and capture helpers. */
export interface GetReadyViewHandle {
  openPicker: (micNumber: number, afterAdd?: boolean) => void;
  openAddList: (partIndex: number) => void;
  addMic: (micNumber: number, partIndex: number) => void;
  closeOverlays: () => void;
  pickUpSlot: (micNumber: number) => void;
  placeSlot: () => void;
  putBackSlot: () => void;
  moveLiftedSlot: (dir: Direction) => void;
  removeSlot: (micNumber: number) => void;
  setFocus: (id: string) => void;
  getFocusedId: () => string;
}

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

export const GetReadyView = forwardRef<GetReadyViewHandle, GetReadyViewProps>(function GetReadyView(
  props,
  ref
) {
  const {
    screenColor,
    song,
    summary,
    coverUrl,
    parts,
    slots,
    mics,
    names,
    currentKey,
    lastKey,
    guideVocalPct,
    hasVocalTrack,
    previewPlaying,
    reduceMotion,
    levels: levelsSource,
    voiced,
    onBack,
    onStart,
    onKeyChange,
    onGuideVocalChange,
    onTogglePreview,
    onStopPreview,
    onSlotsPreview,
    onSlotsCommit,
    onAddMic,
    onNameUsed,
    onNotify,
  } = props;

  const levels = useSource(levelsSource);

  // Overlay state (UI only)
  const [pickerSlotMicNumber, setPickerSlotMicNumber] = useState<number | null>(null);
  const [pickerAfterAdd, setPickerAfterAdd] = useState<boolean>(false);
  const [addListPartIndex, setAddListPartIndex] = useState<number | null>(null);

  const isOverlayOpen = pickerSlotMicNumber !== null || addListPartIndex !== null;
  const overlayType = pickerSlotMicNumber !== null ? 'picker' : addListPartIndex !== null ? 'add-list' : null;

  const hasFreeMics = useMemo(() => {
    return mics.some((m) => !slots.some((s) => s.mic_number === m.number));
  }, [mics, slots]);

  const connectedMicNumbers = useMemo(() => {
    const s = new Set<number>();
    for (const m of mics) {
      if (m.connected && m.status === 'connected') s.add(m.number);
    }
    return s;
  }, [mics]);

  const setFocusedIdRef = useRef<(id: string) => void>(() => {});
  const focusedIdRef = useRef<string>('start');
  const liftedSlotMicNumberRef = useRef<number | null>(null);

  const handleRemoveSlot = useCallback(
    (micNumber: number) => {
      const target = slots.find((s) => s.mic_number === micNumber);
      if (!target) return;
      const partIdx = target.part_index;
      const col = slots.filter((s) => s.part_index === partIdx);
      const i = col.findIndex((s) => s.mic_number === micNumber);
      const nextSlot = col[i + 1] || col[i - 1];

      const newSlots = slots.filter((s) => s.mic_number !== micNumber);
      onSlotsCommit(newSlots);

      const singerName = target.singer ? ` (${target.singer})` : '';
      onNotify(`Mic ${micNumber}${singerName} removed from this song.`, { type: 'info' });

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
    [slots, onSlotsCommit, onNotify, mics]
  );

  const handleSelectSlot = useCallback(
    (micNumber: number) => {
      if (liftedSlotMicNumberRef.current !== null) return;
      onStopPreview();
      setPickerSlotMicNumber(micNumber);
      setPickerAfterAdd(false);
      setAddListPartIndex(null);
    },
    [onStopPreview]
  );

  const handleSelectAdd = useCallback(
    (partIndex: number) => {
      if (liftedSlotMicNumberRef.current !== null) return;
      onStopPreview();
      setAddListPartIndex(partIndex);
      setPickerSlotMicNumber(null);
      setPickerAfterAdd(false);
    },
    [onStopPreview]
  );

  const handleAddMicToPart = useCallback(
    (micNumber: number, partIndex: number) => {
      onAddMic(micNumber, partIndex);
      setAddListPartIndex(null);
      setPickerSlotMicNumber(micNumber);
      setPickerAfterAdd(true);
    },
    [onAddMic]
  );

  const handleCloseOverlay = useCallback(() => {
    setPickerSlotMicNumber(null);
    setPickerAfterAdd(false);
    setAddListPartIndex(null);
  }, []);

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
    setSlots: onSlotsPreview,
    parts,
    onUpdateSlots: onSlotsCommit,
    focusedId: focusedIdRef.current,
    setFocusedId: (id) => setFocusedIdRef.current(id),
    stopPreview: onStopPreview,
    addToast: onNotify,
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
    onKeyChange,
    guideVocalPct,
    onGuideVocalChange,
    hasVocalTrack,
    isPreviewPlaying: previewPlaying,
    onTogglePreview,
    onStart,
    onSelectSlot: handleSelectSlot,
    onSelectAdd: handleSelectAdd,
    onBack,
    isOverlayOpen,
    overlayType,
    liftedSlotMicNumber,
    onPickUp: pickUp,
    onPlace: place,
    onPutBack: putBack,
    onMoveLifted: moveLifted,
    onRemoveSlot: handleRemoveSlot,
  });

  focusedIdRef.current = focusedId;
  setFocusedIdRef.current = setFocusedId;

  useImperativeHandle(ref, () => ({
    openPicker: (micNumber, afterAdd = false) => {
      onStopPreview();
      setPickerSlotMicNumber(micNumber);
      setPickerAfterAdd(afterAdd);
      setAddListPartIndex(null);
    },
    openAddList: (partIndex) => {
      onStopPreview();
      setAddListPartIndex(partIndex);
      setPickerSlotMicNumber(null);
      setPickerAfterAdd(false);
    },
    addMic: (micNumber, partIndex) => handleAddMicToPart(micNumber, partIndex),
    closeOverlays: () => handleCloseOverlay(),
    pickUpSlot: (micNumber) => pickUp(micNumber),
    placeSlot: () => place(),
    putBackSlot: () => putBack(),
    moveLiftedSlot: (dir) => moveLifted(dir),
    removeSlot: (micNumber) => handleRemoveSlot(micNumber),
    setFocus: (id) => setFocusedId(id),
    getFocusedId: () => focusedIdRef.current,
  }));

  const contextValue: GetReadyContextValue = useMemo(
    () => ({
      openPicker: (slot) => handleSelectSlot(slot.mic_number),
      openAddList: (part) => handleSelectAdd(part),
      stopPreview: onStopPreview,
      setFocus: setFocusedId,
    }),
    [handleSelectSlot, handleSelectAdd, onStopPreview, setFocusedId]
  );

  return (
    <ScopeProvider name="get-ready">
      <GetReadyContext.Provider value={contextValue}>
        <div className="w-full h-full relative" data-screen="get-ready">
          <ScreenColor color={screenColor} reduceMotionSetting={reduceMotion} />

          <Screen variant="reduced" title="Who's singing?" onBack={onBack} hints={hints}>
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
                reduceMotion={reduceMotion}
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
                onKeyChange={onKeyChange}
                onStart={onStart}
                onFocus={setFocusedId}
                previewPlaying={previewPlaying}
                onTogglePreview={onTogglePreview}
                guideVocalPct={guideVocalPct}
                onGuideVocalChange={onGuideVocalChange}
                hasVocalTrack={hasVocalTrack}
                coverUrl={coverUrl}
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
              voiced={voiced}
              names={names}
              onUpdateSlots={onSlotsCommit}
              onRemoveSlot={handleRemoveSlot}
              onAddMicToPart={handleAddMicToPart}
              onNameUsed={onNameUsed}
              onNotify={onNotify}
              onClose={handleCloseOverlay}
            />
          </Screen>
        </div>
      </GetReadyContext.Provider>
    </ScopeProvider>
  );
});
