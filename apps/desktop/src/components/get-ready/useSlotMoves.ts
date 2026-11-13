import { useState, useCallback, useRef, useEffect } from 'react';
import type { Direction } from '../../input/types';
import type { GetReadyPart, GetReadySlot } from '../viewTypes';
import { getPartLabel } from './PartsArea';

export interface UseSlotMovesOptions {
  slots: GetReadySlot[];
  /** In-flight slot changes while a slot is lifted or dragged: shown, not saved. */
  setSlots: (next: GetReadySlot[]) => void;
  parts: GetReadyPart[];
  onUpdateSlots: (newSlots: GetReadySlot[]) => void;
  focusedId: string;
  setFocusedId: (id: string) => void;
  stopPreview: () => void;
  addToast: (msg: string, opts?: { type?: 'info' | 'error' | 'success' }) => void;
  isOverlayOpen?: boolean;
}

/**
 * Reorders slots array by placing slot with `micNumber` into `targetPartIndex` at `targetIdx`.
 */
export function placeSlotAt(
  currentSlots: GetReadySlot[],
  micNumber: number,
  targetPartIndex: number,
  targetIdx: number
): GetReadySlot[] {
  const slot = currentSlots.find((x) => x.mic_number === micNumber);
  if (!slot) return currentSlots;

  const withoutSlot = currentSlots.filter((x) => x.mic_number !== micNumber);
  const updatedSlot: GetReadySlot = { ...slot, part_index: targetPartIndex };

  const targetPartSlots = withoutSlot.filter((x) => x.part_index === targetPartIndex);
  const clampedIdx = Math.max(0, Math.min(targetPartSlots.length, targetIdx));

  if (targetPartSlots.length === 0) {
    return [...withoutSlot, updatedSlot];
  }

  const result = [...withoutSlot];
  if (clampedIdx < targetPartSlots.length) {
    const anchor = targetPartSlots[clampedIdx];
    const insertPos = withoutSlot.indexOf(anchor);
    result.splice(insertPos, 0, updatedSlot);
  } else {
    const lastOfPart = targetPartSlots[targetPartSlots.length - 1];
    const insertPos = withoutSlot.indexOf(lastOfPart) + 1;
    result.splice(insertPos, 0, updatedSlot);
  }
  return result;
}

export function useSlotMoves({
  slots,
  setSlots,
  parts,
  onUpdateSlots,
  focusedId,
  setFocusedId,
  stopPreview,
  addToast,
  isOverlayOpen = false,
}: UseSlotMovesOptions) {
  const [liftedSlotMicNumber, setLiftedSlotMicNumber] = useState<number | null>(null);
  const [isDragging, setIsDragging] = useState<boolean>(false);

  const origSlotsRef = useRef<GetReadySlot[] | null>(null);
  const dragRef = useRef<{
    micNumber: number;
    startX: number;
    startY: number;
    on: boolean;
  } | null>(null);
  const swallowClickRef = useRef<boolean>(false);

  const slotsRef = useRef(slots);
  slotsRef.current = slots;
  const partsRef = useRef(parts);
  partsRef.current = parts;
  const liftedSlotMicNumberRef = useRef(liftedSlotMicNumber);
  liftedSlotMicNumberRef.current = liftedSlotMicNumber;

  const pickUp = useCallback(
    (micNumber: number, dragging = false) => {
      stopPreview();
      liftedSlotMicNumberRef.current = micNumber;
      origSlotsRef.current = slotsRef.current.map((s) => ({ ...s }));
      setLiftedSlotMicNumber(micNumber);
      setIsDragging(dragging);
      setFocusedId(`slot:${micNumber}`);
    },
    [stopPreview, setFocusedId]
  );

  const place = useCallback(() => {
    const liftedMic = liftedSlotMicNumberRef.current;
    if (liftedMic === null) return;

    const currentSlots = slotsRef.current;
    const targetSlot = currentSlots.find((s) => s.mic_number === liftedMic);

    liftedSlotMicNumberRef.current = null;
    setLiftedSlotMicNumber(null);
    setIsDragging(false);
    origSlotsRef.current = null;
    dragRef.current = null;
    document.body.classList.remove('dragging');

    // Save setup
    onUpdateSlots(currentSlots);

    if (targetSlot) {
      const singerName = targetSlot.singer ? targetSlot.singer : 'Guest';
      const partIdx = targetSlot.part_index;
      const currentParts = partsRef.current;
      const partLabel = getPartLabel(
        partIdx,
        currentParts[partIdx]?.name_from_file
      );
      addToast(`${singerName} (Mic ${liftedMic}) placed in ${partLabel}.`, {
        type: 'info',
      });
    }
  }, [onUpdateSlots, addToast]);

  const putBack = useCallback(() => {
    const liftedMic = liftedSlotMicNumberRef.current;
    if (liftedMic === null && !dragRef.current?.on) return;

    if (origSlotsRef.current) {
      slotsRef.current = origSlotsRef.current;
      setSlots(origSlotsRef.current);
      origSlotsRef.current = null;
    }
    dragRef.current = null;
    document.body.classList.remove('dragging');
    liftedSlotMicNumberRef.current = null;
    setLiftedSlotMicNumber(null);
    setIsDragging(false);
  }, [setSlots]);

  const moveLifted = useCallback(
    (dir: Direction) => {
      const liftedMic = liftedSlotMicNumberRef.current;
      if (liftedMic === null) return;

      const currentSlots = slotsRef.current;
      const currentParts = partsRef.current;
      const n = currentParts.length > 0 ? currentParts.length : 1;
      const isSolo = n === 1;
      const cols = isSolo ? 2 : 1;

      const s = currentSlots.find((x) => x.mic_number === liftedMic);
      if (!s) return;

      const colSlots = currentSlots.filter((x) => x.part_index === s.part_index);
      const i = colSlots.findIndex((x) => x.mic_number === s.mic_number);
      if (i < 0) return;

      const step = dir === 'up' || dir === 'down' ? cols : 1;
      const d = dir === 'up' || dir === 'left' ? -1 : 1;

      if (n > 1 && (dir === 'left' || dir === 'right')) {
        const np = s.part_index + d;
        if (np < 0 || np >= n) return;
        const nextSlots = placeSlotAt(currentSlots, s.mic_number, np, i);
        slotsRef.current = nextSlots;
        setSlots(nextSlots);
      } else {
        const ni = i + d * step;
        if (ni < 0 || ni >= colSlots.length) return;
        const nextSlots = placeSlotAt(currentSlots, s.mic_number, s.part_index, ni);
        slotsRef.current = nextSlots;
        setSlots(nextSlots);
      }
    },
    [setSlots]
  );

  const handleSlotMouseDown = useCallback(
    (e: React.MouseEvent, micNumber: number) => {
      if (e.button !== 0 || isOverlayOpen || liftedSlotMicNumberRef.current !== null) return;
      if ((e.target as HTMLElement).closest('button, [data-click]')) return;

      dragRef.current = {
        micNumber,
        startX: e.clientX,
        startY: e.clientY,
        on: false,
      };
    },
    [isOverlayOpen]
  );

  useEffect(() => {
    const handleMouseMove = (e: MouseEvent) => {
      const drag = dragRef.current;
      if (!drag) return;

      if (!drag.on) {
        if (Math.abs(e.clientX - drag.startX) + Math.abs(e.clientY - drag.startY) < 8) {
          return;
        }
        drag.on = true;
        pickUp(drag.micNumber, true);
        document.body.classList.add('dragging');
      }

      if (liftedSlotMicNumberRef.current === null && !drag.on) return;
      const liftedMic = drag.micNumber;

      const cols = Array.from(document.querySelectorAll<HTMLElement>('[data-part-col]'));
      if (cols.length === 0) return;

      let bestCol: HTMLElement | null = null;
      let minDistance = 1e9;
      for (const col of cols) {
        const rect = col.getBoundingClientRect();
        const dist =
          e.clientX < rect.left
            ? rect.left - e.clientX
            : e.clientX > rect.right
            ? e.clientX - rect.right
            : 0;
        if (dist < minDistance) {
          minDistance = dist;
          bestCol = col;
        }
      }
      if (!bestCol) return;

      const targetPartIndex = parseInt(bestCol.getAttribute('data-part-col') ?? '0', 10);
      const isSolo = (partsRef.current.length > 0 ? partsRef.current.length : 1) === 1;

      const slotEls = Array.from(
        bestCol.querySelectorAll<HTMLElement>('[data-focus-id^="slot:"]')
      );
      let targetIdx = 0;
      for (const el of slotEls) {
        const id = el.getAttribute('data-focus-id');
        if (id === `slot:${liftedMic}`) continue;
        const rect = el.getBoundingClientRect();
        const cy = rect.top + rect.height / 2;
        if (isSolo) {
          if (
            cy < e.clientY - rect.height / 2 ||
            (Math.abs(cy - e.clientY) <= rect.height / 2 && rect.left + rect.width / 2 < e.clientX)
          ) {
            targetIdx++;
          }
        } else {
          if (cy < e.clientY) {
            targetIdx++;
          }
        }
      }

      const currentSlots = slotsRef.current;
      const currentSlot = currentSlots.find((s) => s.mic_number === liftedMic);
      if (!currentSlot) return;

      const currentPartSlots = currentSlots.filter((s) => s.part_index === targetPartIndex);
      const currentIndexInPart = currentPartSlots.findIndex((s) => s.mic_number === liftedMic);

      if (currentSlot.part_index !== targetPartIndex || currentIndexInPart !== targetIdx) {
        const nextSlots = placeSlotAt(currentSlots, liftedMic, targetPartIndex, targetIdx);
        slotsRef.current = nextSlots;
        setSlots(nextSlots);
      }
    };

    const handleMouseUp = () => {
      const drag = dragRef.current;
      if (!drag) return;
      const wasOn = drag.on;
      dragRef.current = null;
      document.body.classList.remove('dragging');

      if (wasOn) {
        swallowClickRef.current = true;
        place();
      }
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        if (liftedSlotMicNumberRef.current !== null || dragRef.current?.on) {
          e.preventDefault();
          putBack();
        }
      }
    };

    window.addEventListener('mousemove', handleMouseMove);
    window.addEventListener('mouseup', handleMouseUp);
    window.addEventListener('keydown', handleKeyDown);
    return () => {
      window.removeEventListener('mousemove', handleMouseMove);
      window.removeEventListener('mouseup', handleMouseUp);
      window.removeEventListener('keydown', handleKeyDown);
    };
  }, [pickUp, place, putBack, setSlots]);

  return {
    liftedSlotMicNumber,
    isDragging,
    pickUp,
    place,
    putBack,
    moveLifted,
    handleSlotMouseDown,
    swallowClickRef,
  };
}
