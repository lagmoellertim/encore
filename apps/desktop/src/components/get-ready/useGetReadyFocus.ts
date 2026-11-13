import { useState, useCallback, useMemo, useEffect, useRef } from 'react';
import { useAction } from '../../input';
import type { Direction } from '../../input/types';
import type { Hint } from '../../design-system';
import type { GetReadySlot } from '../../ipc/bindings';

export interface UseGetReadyFocusOptions {
  slots: GetReadySlot[];
  partsCount: number;
  hasFreeMics: boolean;
  connectedMicNumbers: Set<number>;
  currentKey: number;
  onKeyChange: (newKey: number) => void;
  guideVocalPct?: number;
  onGuideVocalChange?: (newPct: number) => void;
  hasVocalTrack?: boolean;
  isPreviewPlaying?: boolean;
  onTogglePreview?: () => void;
  onStart: () => void;
  onSelectSlot: (micNumber: number) => void;
  onSelectAdd: (partIndex: number) => void;
  onBack: () => void;
  isOverlayOpen?: boolean;
  overlayType?: 'picker' | 'add-list' | null;
  liftedSlotMicNumber?: number | null;
  onPickUp?: (micNumber: number) => void;
  onPlace?: () => void;
  onPutBack?: () => void;
  onMoveLifted?: (dir: Direction) => void;
  onRemoveSlot?: (micNumber: number) => void;
}

export function useGetReadyFocus({
  slots,
  partsCount,
  hasFreeMics,
  connectedMicNumbers,
  currentKey,
  onKeyChange,
  guideVocalPct = 50,
  onGuideVocalChange,
  hasVocalTrack = false,
  isPreviewPlaying = false,
  onTogglePreview,
  onStart,
  onSelectSlot,
  onSelectAdd,
  onBack,
  isOverlayOpen = false,
  overlayType = null,
  liftedSlotMicNumber = null,
  onPickUp,
  onPlace,
  onPutBack,
  onMoveLifted,
  onRemoveSlot,
}: UseGetReadyFocusOptions) {
  // Determine initial focus: Start when a slot has a connected mic, else the first *+ Add a mic*, else Start.
  const determineInitialFocus = useCallback((): string => {
    const hasConnected = slots.some((s) => connectedMicNumbers.has(s.mic_number));
    if (hasConnected) return 'start';
    if (hasFreeMics && partsCount > 0) return 'add:0';
    return 'start';
  }, [slots, connectedMicNumbers, hasFreeMics, partsCount]);

  const [focusedId, setFocusedId] = useState<string>(determineInitialFocus);
  const overlayFocusMemoryRef = useRef<string | null>(null);

  // Focus memory across overlays
  useEffect(() => {
    if (isOverlayOpen) {
      overlayFocusMemoryRef.current = focusedId;
    } else if (overlayFocusMemoryRef.current !== null) {
      setFocusedId(overlayFocusMemoryRef.current);
      overlayFocusMemoryRef.current = null;
    }
  }, [isOverlayOpen]);

  // When focused item disappears: next slot in its column, or *+ Add a mic*, or Start
  const prevSlotsRef = useRef<GetReadySlot[]>(slots);
  useEffect(() => {
    const prevSlots = prevSlotsRef.current;
    prevSlotsRef.current = slots;

    if (focusedId.startsWith('slot:')) {
      const micNum = parseInt(focusedId.replace('slot:', ''), 10);
      const stillExists = slots.some((s) => s.mic_number === micNum);
      if (!stillExists) {
        const oldSlot = prevSlots.find((s) => s.mic_number === micNum);
        const partIdx = oldSlot ? oldSlot.part_index : 0;
        const partSlots = slots.filter((s) => s.part_index === partIdx);

        if (partSlots.length > 0) {
          setFocusedId(`slot:${partSlots[0].mic_number}`);
        } else if (hasFreeMics) {
          setFocusedId(`add:${partIdx}`);
        } else {
          setFocusedId('start');
        }
      }
    } else if (focusedId.startsWith('add:')) {
      if (!hasFreeMics) {
        setFocusedId('start');
      }
    }
  }, [slots, hasFreeMics, focusedId]);

  // Reset focus if guide row disappears
  useEffect(() => {
    if (focusedId === 'guide' && !hasVocalTrack) {
      setFocusedId('key');
    }
  }, [focusedId, hasVocalTrack]);

  // Spatial navigation
  const moveFocus = useCallback(
    (dir: Direction) => {
      // Key control special case: Left/Right change the key
      if (focusedId === 'key' && (dir === 'left' || dir === 'right')) {
        const delta = dir === 'right' ? 1 : -1;
        const next = Math.max(-6, Math.min(6, currentKey + delta));
        if (next !== currentKey) {
          onKeyChange(next);
        }
        return;
      }

      // Guide vocal control special case: Left/Right change the guide vocal volume
      if (focusedId === 'guide' && (dir === 'left' || dir === 'right')) {
        const delta = dir === 'right' ? 10 : -10;
        const next = Math.max(0, Math.min(100, guideVocalPct + delta));
        if (next !== guideVocalPct) {
          onGuideVocalChange?.(next);
        }
        return;
      }

      const cur = document.querySelector(`[data-focus-id="${focusedId}"]`);
      if (!cur) {
        setFocusedId(determineInitialFocus());
        return;
      }

      const a = cur.getBoundingClientRect();
      let best: Element | null = null;
      let bs = 1e9;

      const ccol = cur.closest('[data-part-col]');
      const vert = dir === 'up' || dir === 'down';

      const candidates = document.querySelectorAll('[data-focus-id]');
      candidates.forEach((el) => {
        if (el === cur) return;
        // Up/Down stay inside a part's column
        if (ccol && vert && el.closest('[data-part-col]') !== ccol) return;

        const b = el.getBoundingClientRect();
        let d: number;
        let off: number;

        if (dir === 'right') {
          if (b.left < a.right - 4) return;
          d = b.left - a.right;
          off = Math.max(0, Math.max(a.top, b.top) - Math.min(a.bottom, b.bottom));
        } else if (dir === 'left') {
          if (b.right > a.left + 4) return;
          d = a.left - b.right;
          off = Math.max(0, Math.max(a.top, b.top) - Math.min(a.bottom, b.bottom));
        } else if (dir === 'down') {
          if (b.top < a.bottom - 4) return;
          d = b.top - a.bottom;
          off = Math.max(0, Math.max(a.left, b.left) - Math.min(a.right, b.right));
        } else {
          // dir === 'up'
          if (b.bottom > a.top + 4) return;
          d = a.top - b.bottom;
          off = Math.max(0, Math.max(a.left, b.left) - Math.min(a.right, b.right));
        }

        const sc = Math.max(0, d) + off * 3;
        if (sc < bs) {
          bs = sc;
          best = el;
        }
      });

      // Down from a part column's last item goes to Start
      if (!best && ccol && dir === 'down') {
        best = document.querySelector('[data-focus-id="start"]');
      }

      if (best) {
        const nextId = best.getAttribute('data-focus-id');
        if (nextId) setFocusedId(nextId);
      }
    },
    [
      focusedId,
      currentKey,
      onKeyChange,
      guideVocalPct,
      onGuideVocalChange,
      determineInitialFocus,
    ]
  );

  // Register input actions
  useAction(
    'move',
    (dir) => {
      if (isOverlayOpen) return;
      if (liftedSlotMicNumber !== null) {
        onMoveLifted?.(dir);
      } else {
        moveFocus(dir);
      }
    },
    { scope: 'get-ready' }
  );

  useAction(
    'confirm',
    () => {
      if (isOverlayOpen || liftedSlotMicNumber !== null) return;
      if (focusedId === 'start') {
        onStart();
      } else if (focusedId === 'preview') {
        onTogglePreview?.();
      } else if (focusedId.startsWith('slot:')) {
        const micNum = parseInt(focusedId.replace('slot:', ''), 10);
        onSelectSlot(micNum);
      } else if (focusedId.startsWith('add:')) {
        const partIdx = parseInt(focusedId.replace('add:', ''), 10);
        onSelectAdd(partIdx);
      }
    },
    { scope: 'get-ready' }
  );

  useAction(
    'secondary',
    () => {
      if (isOverlayOpen) return;
      if (liftedSlotMicNumber !== null) {
        onPlace?.();
      } else if (focusedId.startsWith('slot:')) {
        const micNum = parseInt(focusedId.replace('slot:', ''), 10);
        onPickUp?.(micNum);
      }
    },
    { scope: 'get-ready' }
  );

  useAction(
    'search',
    () => {
      if (isOverlayOpen || liftedSlotMicNumber !== null) return;
      if (focusedId.startsWith('slot:')) {
        const micNum = parseInt(focusedId.replace('slot:', ''), 10);
        onRemoveSlot?.(micNum);
      }
    },
    { scope: 'get-ready' }
  );

  useAction(
    'back',
    () => {
      if (isOverlayOpen) return;
      if (liftedSlotMicNumber !== null) {
        onPutBack?.();
      } else {
        onBack();
      }
    },
    { scope: 'get-ready' }
  );

  // Hint bar configuration
  const hints = useMemo<Hint[]>(() => {
    if (overlayType === 'picker') {
      return [
        { action: 'confirm', label: 'Select' },
        { action: 'back', label: 'Cancel' },
      ];
    }
    if (overlayType === 'add-list') {
      return [
        { action: 'confirm', label: 'Add mic' },
        { action: 'back', label: 'Cancel' },
      ];
    }
    if (liftedSlotMicNumber !== null) {
      return [
        { action: 'move', label: 'Move' },
        { action: 'secondary', label: 'Place' },
        { action: 'back', label: 'Put back' },
      ];
    }
    if (focusedId.startsWith('slot:')) {
      return [
        { action: 'confirm', label: 'Singer and difficulty' },
        { action: 'secondary', label: 'Pick up' },
        { action: 'search', label: 'Remove' },
        { action: 'back', label: 'Back' },
      ];
    }
    if (focusedId.startsWith('add:')) {
      return [
        { action: 'confirm', label: 'Choose a mic' },
        { action: 'back', label: 'Back' },
      ];
    }
    if (focusedId === 'key') {
      return [
        { action: 'move', label: 'Key' },
        { action: 'back', label: 'Back' },
      ];
    }
    if (focusedId === 'guide') {
      return [
        { action: 'move', label: 'Guide vocal' },
        { action: 'back', label: 'Back' },
      ];
    }
    if (focusedId === 'preview') {
      return [
        { action: 'confirm', label: isPreviewPlaying ? 'Stop preview' : 'Preview' },
        { action: 'back', label: 'Back' },
      ];
    }
    if (focusedId === 'start') {
      return [
        { action: 'confirm', label: 'Start' },
        { action: 'back', label: 'Back' },
      ];
    }
    return [{ action: 'back', label: 'Back' }];
  }, [overlayType, focusedId, isPreviewPlaying, liftedSlotMicNumber]);

  return {
    focusedId,
    setFocusedId,
    hints,
  };
}
