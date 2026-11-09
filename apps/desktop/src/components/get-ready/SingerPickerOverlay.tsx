import React, { useState, useEffect, useMemo, useCallback } from 'react';
import {
  SingerPicker,
  type SingerPickerDifficulty,
  type MicColor,
} from '../../design-system';
import { namesList, namesAdd } from '../../services/api';
import type { GetReadySlot, Difficulty, Mic } from '../../ipc/bindings';
import { useShell } from '../../shell/ShellContext';

export interface SingerPickerOverlayProps {
  slot: GetReadySlot;
  slots: GetReadySlot[];
  mics: Mic[];
  afterAdd?: boolean;
  onUpdateSlots: (newSlots: GetReadySlot[]) => void;
  onRemoveSlot: (micNumber: number) => void;
  onClose: () => void;
}

export function SingerPickerOverlay({
  slot,
  slots,
  mics,
  afterAdd = false,
  onUpdateSlots,
  onRemoveSlot,
  onClose,
}: SingerPickerOverlayProps) {
  const { addToast } = useShell();
  const [names, setNames] = useState<string[]>([]);

  // Fetch names from Rust store, fallback to default set
  useEffect(() => {
    let active = true;
    namesList()
      .then((list) => {
        if (active) {
          if (list && list.length > 0) {
            setNames(list);
          } else {
            setNames(['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus']);
          }
        }
      })
      .catch((err) => {
        console.warn('namesList error:', err);
        if (active) {
          setNames(['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus']);
        }
      });
    return () => {
      active = false;
    };
  }, []);

  const micInfo = useMemo(
    () => mics.find((m) => m.number === slot.mic_number),
    [mics, slot.mic_number]
  );

  const diffMap: Record<Difficulty, SingerPickerDifficulty> = {
    easy: 'Easy',
    normal: 'Normal',
    medium: 'Normal',
    hard: 'Hard',
    strict: 'Hard',
  };
  const currentDiff = diffMap[slot.difficulty] || 'Normal';

  const handleDifficultyChange = useCallback(
    (newDiff: SingerPickerDifficulty) => {
      const diffVal = newDiff.toLowerCase() as Difficulty;
      const newSlots = slots.map((s) =>
        s.mic_number === slot.mic_number ? { ...s, difficulty: diffVal } : s
      );
      onUpdateSlots(newSlots);
    },
    [slot.mic_number, slots, onUpdateSlots]
  );

  const otherSlotNames = useMemo(() => {
    const map: Record<string, { mic: number; color?: MicColor }> = {};
    for (const s of slots) {
      if (s.mic_number !== slot.mic_number && s.singer) {
        const m = mics.find((x) => x.number === s.mic_number);
        map[s.singer] = { mic: s.mic_number, color: m?.color };
      }
    }
    return map;
  }, [slots, slot.mic_number, mics]);

  const handleSelectName = useCallback(
    (name: string) => {
      namesAdd(name).catch(console.warn);
      const otherSlot = slots.find(
        (s) => s.singer === name && s.mic_number !== slot.mic_number
      );
      const newSlots = slots.map((s) => {
        if (s.mic_number === slot.mic_number) {
          return { ...s, singer: name };
        }
        if (otherSlot && s.mic_number === otherSlot.mic_number) {
          return { ...s, singer: null };
        }
        return s;
      });
      onUpdateSlots(newSlots);
      if (otherSlot) {
        addToast(
          `${name} moved from Mic ${otherSlot.mic_number} to Mic ${slot.mic_number}. Mic ${otherSlot.mic_number} is now a guest.`,
          { type: 'info' }
        );
      }
      onClose();
    },
    [slots, slot.mic_number, onUpdateSlots, addToast, onClose]
  );

  const handleSelectGuest = useCallback(() => {
    const newSlots = slots.map((s) =>
      s.mic_number === slot.mic_number ? { ...s, singer: null } : s
    );
    onUpdateSlots(newSlots);
    onClose();
  }, [slots, slot.mic_number, onUpdateSlots, onClose]);

  const handleRemove = useCallback(() => {
    onRemoveSlot(slot.mic_number);
    onClose();
  }, [slot.mic_number, onRemoveSlot, onClose]);

  const title = afterAdd
    ? `Mic ${slot.mic_number} added. Who’s singing?`
    : `Who’s singing on Mic ${slot.mic_number}?`;

  // Determine initial focus:
  // - afterAdd: first name not on another slot, else Type a name (1 + names.length)
  // - normal: slot's current singer, else Guest
  const [focusedIndex, setFocusedIndex] = useState<number>(() => {
    if (afterAdd) return 1;
    return slot.singer ? 1 : 1 + 7 + 1;
  });

  useEffect(() => {
    if (names.length === 0) return;
    if (afterAdd) {
      let fi = -1;
      for (let i = 0; i < names.length; i++) {
        if (!slots.some((s) => s.singer === names[i])) {
          fi = 1 + i;
          break;
        }
      }
      setFocusedIndex(fi >= 0 ? fi : 1 + names.length);
    } else {
      if (slot.singer) {
        const idx = names.indexOf(slot.singer);
        setFocusedIndex(idx >= 0 ? 1 + idx : 1 + names.length + 1);
      } else {
        setFocusedIndex(1 + names.length + 1);
      }
    }
  }, [names, afterAdd, slot.singer, slots]);

  return (
    <SingerPicker
      overlay={true}
      mic={slot.mic_number}
      color={micInfo?.color}
      title={title}
      difficulty={currentDiff}
      onDifficultyChange={handleDifficultyChange}
      names={names}
      currentSinger={slot.singer}
      otherSlotNames={otherSlotNames}
      onSelectName={handleSelectName}
      onSelectGuest={handleSelectGuest}
      onRemove={handleRemove}
      removeLabel={`Remove Mic ${slot.mic_number} from this song`}
      onClose={onClose}
      focusedIndex={focusedIndex}
      onFocusChange={setFocusedIndex}
    />
  );
}
