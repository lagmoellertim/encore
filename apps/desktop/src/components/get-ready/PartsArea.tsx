import React from 'react';
import { MicSlot } from '../../design-system';
import { FocusRegion } from '../../focus/FocusRegion';
import type { GetReadyPart, GetReadySlot, Mic } from '../../ipc/bindings';

export interface PartsAreaProps {
  parts: GetReadyPart[];
  slots: GetReadySlot[];
  mics: Mic[];
  levels: Record<number, number>;
  hasFreeMics: boolean;
  focusedId: string;
  liftedSlotMicNumber?: number | null;
  isDragging?: boolean;
  reduceMotion?: boolean;
  onFocus: (id: string) => void;
  onSelectSlot: (micNumber: number) => void;
  onRemoveSlot: (micNumber: number) => void;
  onSelectAdd: (partIndex: number) => void;
  onSlotMouseDown?: (e: React.MouseEvent, micNumber: number) => void;
  swallowClickRef?: React.RefObject<boolean | null>;
}

function formatVoiceLabel(label?: string | null): string | null {
  if (!label) return null;
  switch (label.toLowerCase()) {
    case 'higher':
      return 'Higher voice';
    case 'lower':
      return 'Lower voice';
    case 'highest':
      return 'Highest voice';
    case 'middle':
      return 'Middle voice';
    case 'lowest':
      return 'Lowest voice';
    default:
      return label;
  }
}

export function getPartLabel(partIndex: number, nameFromFile?: string | null): string {
  if (nameFromFile && nameFromFile.trim()) {
    const name = nameFromFile.trim();
    const suffix = /s$/i.test(name) ? '’ part' : '’s part';
    return `${name}${suffix}`;
  }
  return `Part ${String.fromCharCode(65 + partIndex)}`;
}

function capitalizeDiff(diff: string): 'Easy' | 'Normal' | 'Hard' {
  const lower = (diff || '').toLowerCase();
  if (lower === 'easy') return 'Easy';
  if (lower === 'hard') return 'Hard';
  return 'Normal';
}

export function PartsArea({
  parts,
  slots,
  mics,
  levels,
  hasFreeMics,
  focusedId,
  liftedSlotMicNumber = null,
  isDragging = false,
  reduceMotion,
  onFocus,
  onSelectSlot,
  onRemoveSlot,
  onSelectAdd,
  onSlotMouseDown,
  swallowClickRef,
}: PartsAreaProps) {
  const micMap = new Map<number, Mic>();
  for (const m of mics) {
    micMap.set(m.number, m);
  }

  const effectiveParts: GetReadyPart[] =
    parts.length > 0
      ? parts
      : [{ part_index: 0, name_from_file: null, voice_label: null }];

  const totalParts = effectiveParts.length;

  return (
    <div className="w-[1216px] shrink-0 flex gap-12 h-full">
      {effectiveParts.map((part, p) => {
        const partLabel = getPartLabel(p, part.name_from_file);
        const voiceText = formatVoiceLabel(part.voice_label);
        const partSlots = slots.filter((s) => s.part_index === p);
        const isSolo = totalParts === 1;

        return (
          <div
            key={p}
            data-part-col={p}
            className="flex-1 flex flex-col min-w-0 h-full"
          >
            {/* Part Heading */}
            <div className="flex items-baseline gap-2 mb-4 shrink-0">
              <span className="text-[22px] font-extrabold uppercase tracking-wider text-white">
                {partLabel}
              </span>
              {voiceText ? (
                <span className="text-white/60 text-[18px] font-semibold">
                  · {voiceText}
                </span>
              ) : null}
            </div>

            {/* Empty part message */}
            {partSlots.length === 0 && totalParts > 1 ? (
              <div className="text-white/60 text-[20px] font-medium py-4 shrink-0">
                Nobody on {partLabel} — the guide vocal sings it
              </div>
            ) : null}

            {/* Slots and Add button in FocusRegion */}
            <FocusRegion
              id={`part-region-${p}`}
              type={isSolo ? 'grid' : 'list'}
              orientation={isSolo ? 'both' : 'vertical'}
              scroll={true}
              className="flex-1 min-h-0"
              style={{ overflow: 'visible' }}
            >
              <div
                className={
                  isSolo
                    ? 'grid grid-cols-2 gap-4 pb-4'
                    : 'flex flex-col gap-4 pb-4'
                }
              >
                {partSlots.map((s) => {
                  const m = micMap.get(s.mic_number);
                  const status = !m ? 'missing' : m.status;
                  const slotFocusId = `slot:${s.mic_number}`;
                  const isLifted = liftedSlotMicNumber === s.mic_number;

                  return (
                    <div
                      key={s.mic_number}
                      data-focus-id={slotFocusId}
                      onMouseDown={(e) => onSlotMouseDown?.(e, s.mic_number)}
                      onMouseEnter={() => {
                        if (liftedSlotMicNumber === null) {
                          onFocus(slotFocusId);
                        }
                      }}
                    >
                      <MicSlot
                        mic={s.mic_number}
                        color={m?.color}
                        singer={s.singer}
                        difficulty={capitalizeDiff(s.difficulty)}
                        level={levels[s.mic_number] ?? 0}
                        status={status}
                        focused={focusedId === slotFocusId}
                        lifted={isLifted}
                        dragging={isLifted && isDragging}
                        reduceMotion={reduceMotion}
                        onSelect={() => {
                          if (swallowClickRef?.current) {
                            swallowClickRef.current = false;
                            return;
                          }
                          onSelectSlot(s.mic_number);
                        }}
                        onRemove={() => onRemoveSlot(s.mic_number)}
                      />
                    </div>
                  );
                })}

                {hasFreeMics ? (
                  <div
                    data-focus-id={`add:${p}`}
                    onMouseEnter={() => {
                      if (liftedSlotMicNumber === null) {
                        onFocus(`add:${p}`);
                      }
                    }}
                  >
                    <MicSlot
                      variant="add"
                      focused={focusedId === `add:${p}`}
                      onSelect={() => onSelectAdd(p)}
                    />
                  </div>
                ) : null}
              </div>
            </FocusRegion>
          </div>
        );
      })}
    </div>
  );
}
