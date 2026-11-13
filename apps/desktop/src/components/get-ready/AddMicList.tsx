import React, { useState, useEffect, useRef, useMemo, useCallback } from 'react';
import {
  Overlay,
  Icon,
  MicTag,
  cx,
  micColor,
} from '../../design-system';
import { useAction } from '../../input';
import type { GetReadyPart, GetReadySlot, Mic } from '../viewTypes';
import type { Source } from '../../lib/source';
import { getPartLabel } from './PartsArea';

export interface AddMicListProps {
  partIndex: number;
  parts: GetReadyPart[];
  slots: GetReadySlot[];
  mics: Mic[];
  levels: Record<number, number>;
  /** Mic numbers that are voiced right now, pushed by the container from the mic levels events. */
  voiced: Source<number[]>;
  onAddMic: (micNumber: number, partIndex: number) => void;
  onClose: () => void;
}

export function AddMicList({
  partIndex,
  parts,
  slots,
  mics,
  levels,
  voiced,
  onAddMic,
  onClose,
}: AddMicListProps) {
  const assignedMicNumbers = useMemo(
    () => new Set(slots.map((s) => s.mic_number)),
    [slots]
  );

  const freeMics = useMemo(() => {
    return mics
      .filter((m) => !assignedMicNumbers.has(m.number))
      .sort((a, b) => a.number - b.number);
  }, [mics, assignedMicNumbers]);

  const hasConnectedFreeMics = useMemo(() => {
    return freeMics.some((m) => m.connected && m.status === 'connected');
  }, [freeMics]);

  const partLabel = getPartLabel(partIndex, parts[partIndex]?.name_from_file);
  const title = parts.length > 1 ? `Add a mic to ${partLabel}` : 'Add a mic';

  // Live voiced status tracking with 1s hold
  const [voicedMics, setVoicedMics] = useState<Set<number>>(new Set());
  const voiceExpiryRef = useRef<Map<number, number>>(new Map());

  useEffect(() => {
    // Only changes after the list opens count, as before: the source's current value is not replayed.
    const unsubscribe = voiced.subscribe(() => {
      const now = Date.now();
      let changed = false;
      for (const num of voiced.get()) {
        voiceExpiryRef.current.set(num, now + 1000);
        changed = true;
      }
      if (changed) {
        setVoicedMics(new Set(voiceExpiryRef.current.keys()));
      }
    });

    const timer = setInterval(() => {
      const now = Date.now();
      let changed = false;
      for (const [micNum, expiry] of voiceExpiryRef.current.entries()) {
        if (now >= expiry) {
          voiceExpiryRef.current.delete(micNum);
          changed = true;
        }
      }
      if (changed) {
        setVoicedMics(new Set(voiceExpiryRef.current.keys()));
      }
    }, 80);

    // Test/capture helper
    (window as any).__setVoicedMics = (micNumbers: number[]) => {
      const now = Date.now();
      for (const num of micNumbers) {
        voiceExpiryRef.current.set(num, now + 10000);
      }
      setVoicedMics(new Set(voiceExpiryRef.current.keys()));
    };

    return () => {
      unsubscribe();
      clearInterval(timer);
      delete (window as any).__setVoicedMics;
    };
  }, [voiced]);

  const [focusedIndex, setFocusedIndex] = useState(0);

  // Keep focused row in view
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const listEl = listRef.current;
    if (!listEl) return;
    const focusedEl = listEl.querySelector<HTMLElement>(
      '.ah-add-mic-row.ah-focused, .ah-add-mic-row.is-focused'
    );
    if (!focusedEl) return;

    const listRect = listEl.getBoundingClientRect();
    const itemRect = focusedEl.getBoundingClientRect();
    if (itemRect.bottom > listRect.bottom) {
      listEl.scrollTop += itemRect.bottom - listRect.bottom + 12;
    } else if (itemRect.top < listRect.top) {
      listEl.scrollTop -= listRect.top - itemRect.top + 12;
    }
  }, [focusedIndex]);

  useAction(
    'move',
    (dir) => {
      if (dir === 'up') {
        setFocusedIndex((prev) => Math.max(0, prev - 1));
      } else if (dir === 'down') {
        setFocusedIndex((prev) => Math.min(freeMics.length - 1, prev + 1));
      }
    },
    { scope: 'add-mic-list' }
  );

  const confirmCurrentRow = useCallback(() => {
    const mic = freeMics[focusedIndex];
    if (mic) {
      onAddMic(mic.number, partIndex);
    }
  }, [freeMics, focusedIndex, onAddMic, partIndex]);

  useAction(
    'confirm',
    () => {
      confirmCurrentRow();
    },
    { scope: 'add-mic-list' }
  );

  useAction(
    'back',
    () => {
      onClose();
    },
    { scope: 'add-mic-list' }
  );

  // Physical keyboard support
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'ArrowUp') {
        e.stopPropagation();
        setFocusedIndex((prev) => Math.max(0, prev - 1));
      } else if (e.key === 'ArrowDown') {
        e.stopPropagation();
        setFocusedIndex((prev) => Math.min(freeMics.length - 1, prev + 1));
      } else if (e.key === 'Enter') {
        e.stopPropagation();
        confirmCurrentRow();
      } else if (e.key === 'Escape') {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', handleKeyDown, true);
    return () => window.removeEventListener('keydown', handleKeyDown, true);
  }, [confirmCurrentRow, onClose, freeMics.length]);

  return (
    <Overlay title={title} scope="add-mic-list" onClose={onClose}>
      <div
        className="ah-add-mic-card"
        role="dialog"
        aria-label={title}
      >
        <h2 className="ah-add-mic-title">{title}</h2>

        {hasConnectedFreeMics && (
          <div className="ah-add-mic-hear">
            <Icon name="mic" className="ah-pulse shrink-0" size={24} />
            <span>Sing into your mic: its row lights up. Then pick it.</span>
          </div>
        )}

        <div ref={listRef} className="ah-add-mic-list" role="listbox">
          {freeMics.map((m, idx) => {
            const isFoc = idx === focusedIndex;
            const isVoiced = voicedMics.has(m.number);
            const isMissing = !m.connected || m.status !== 'connected';
            const level = levels[m.number] ?? 0;
            const clampedLevel = Math.max(0, Math.min(1, level));

            return (
              <button
                key={m.number}
                type="button"
                className={cx(
                  'ah-add-mic-row',
                  isFoc && 'ah-focused is-focused',
                  isVoiced && 'is-voiced',
                  isMissing && 'is-dim'
                )}
                role="option"
                aria-selected={isFoc}
                tabIndex={-1}
                onClick={() => {
                  setFocusedIndex(idx);
                  onAddMic(m.number, partIndex);
                }}
                onMouseEnter={() => setFocusedIndex(idx)}
              >
                <MicTag
                  mic={m.number}
                  color={m.color}
                  variant="number"
                  status={m.status}
                  size={40}
                />
                <span className="ah-add-mic-row-label">Mic {m.number}</span>

                <span className="ah-add-mic-row-right">
                  {isVoiced ? (
                    <span className="ah-add-mic-singing">
                      <Icon name="mic" className="ah-pulse shrink-0" size={24} />
                      <span>Singing</span>
                    </span>
                  ) : isMissing ? (
                    <span className="ah-add-mic-status">Not connected</span>
                  ) : (
                    <span className="ah-add-mic-device">
                      {m.device_name || 'USB Audio Device'}
                    </span>
                  )}
                </span>

                {!isMissing && (
                  <div
                    className="ah-add-mic-lvl"
                    style={{ '--mc': micColor(m.color) } as any}
                  >
                    <div
                      className="ah-add-mic-lvl-fill"
                      style={{
                        width: `${clampedLevel * 100}%`,
                        background: micColor(m.color),
                      }}
                    />
                  </div>
                )}
              </button>
            );
          })}
        </div>
      </div>
    </Overlay>
  );
}
