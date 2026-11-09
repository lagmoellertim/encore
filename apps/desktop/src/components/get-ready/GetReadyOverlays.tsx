import React from 'react';
import type { GetReadyPart, GetReadySlot, Mic } from '../../ipc/bindings';
import { SingerPickerOverlay } from './SingerPickerOverlay';
import { AddMicList } from './AddMicList';

export interface GetReadyOverlaysProps {
  pickerSlotMicNumber?: number | null;
  pickerAfterAdd?: boolean;
  addListPartIndex?: number | null;
  slots: GetReadySlot[];
  parts: GetReadyPart[];
  mics: Mic[];
  levels: Record<number, number>;
  onUpdateSlots: (newSlots: GetReadySlot[]) => void;
  onRemoveSlot: (micNumber: number) => void;
  onAddMicToPart: (micNumber: number, partIndex: number) => void;
  onClose: () => void;
}

/**
 * Overlays container for Get Ready screen (SingerPicker, Add a mic list).
 */
export function GetReadyOverlays({
  pickerSlotMicNumber = null,
  pickerAfterAdd = false,
  addListPartIndex = null,
  slots,
  parts,
  mics,
  levels,
  onUpdateSlots,
  onRemoveSlot,
  onAddMicToPart,
  onClose,
}: GetReadyOverlaysProps) {
  if (pickerSlotMicNumber !== null && pickerSlotMicNumber !== undefined) {
    const slot = slots.find((s) => s.mic_number === pickerSlotMicNumber);
    if (slot) {
      return (
        <SingerPickerOverlay
          slot={slot}
          slots={slots}
          mics={mics}
          afterAdd={pickerAfterAdd}
          onUpdateSlots={onUpdateSlots}
          onRemoveSlot={onRemoveSlot}
          onClose={onClose}
        />
      );
    }
  }

  if (addListPartIndex !== null && addListPartIndex !== undefined) {
    return (
      <AddMicList
        partIndex={addListPartIndex}
        parts={parts}
        slots={slots}
        mics={mics}
        levels={levels}
        onAddMic={onAddMicToPart}
        onClose={onClose}
      />
    );
  }

  return null;
}
