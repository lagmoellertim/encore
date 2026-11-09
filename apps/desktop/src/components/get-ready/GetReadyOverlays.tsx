import React from 'react';

export interface GetReadyOverlaysProps {
  pickerSlotMicNumber?: number | null;
  addListPartIndex?: number | null;
  onClose?: () => void;
}

/**
 * Overlays container for Get Ready screen (SingerPicker, Add a mic list).
 * Implemented in follow-up subtasks (bd-p2.28.5).
 */
export function GetReadyOverlays({
  pickerSlotMicNumber = null,
  addListPartIndex = null,
  onClose,
}: GetReadyOverlaysProps) {
  if (pickerSlotMicNumber === null && addListPartIndex === null) {
    return null;
  }
  return null;
}
