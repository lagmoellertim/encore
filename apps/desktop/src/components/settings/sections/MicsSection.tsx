import React from 'react';
import { SettingRow, Icon, MicTag, Notice, micColor } from '../../../design-system/encore';
import type { Mic } from '../../viewTypes';

export interface MicsSectionProps {
  mics: Mic[];
  micLevels: Record<number, number>;
  focusedRow: number;
  onFocusRow: (index: number) => void;
  onOpenMicPage: (micNumber: number) => void;
  onOpenAddMic: () => void;
  onOpenCalibrate: () => void;
}

export function MicsSection({
  mics,
  micLevels,
  focusedRow,
  onFocusRow,
  onOpenMicPage,
  onOpenAddMic,
  onOpenCalibrate,
}: MicsSectionProps) {
  const hasConnectedMics = mics.some((m) => m.status !== 'missing');

  if (mics.length === 0) {
    return (
      <>
        <Notice tone="warn">No mics yet. Add one to sing with it.</Notice>

        <SettingRow
          label="Add a mic"
          opens
          lead={
            <span
              className="w-14 h-14 rounded-full flex items-center justify-center flex-shrink-0"
              style={{ background: 'var(--enc-raised-2)', color: 'var(--enc-text-2)' }}
            >
              <Icon name="plus" size={28} />
            </span>
          }
          focused={focusedRow === 0}
          onFocus={() => onFocusRow(0)}
          onClick={onOpenAddMic}
        />

        <SettingRow
          label="Calibrate latency"
          action
          icon="clock"
          dimmed={true}
          focused={focusedRow === 1}
          onFocus={() => onFocusRow(1)}
          onClick={onOpenCalibrate}
        />
      </>
    );
  }

  return (
    <>
      {mics.map((m, idx) => {
        const level = micLevels[m.number] ?? 0;
        return (
          <SettingRow
            key={m.number}
            label={`Mic ${m.number}`}
            opens
            lead={
              <MicTag
                mic={m.number}
                color={m.color}
                variant="number"
                status={m.status}
                size={56}
                className="text-2xl font-extrabold"
              />
            }
            detail={
              <div className="flex flex-col items-end gap-2.5">
                <span className="text-[21px] text-[var(--enc-text-2)]">
                  {m.device_name} · Input {m.channel}
                </span>
                {m.status === 'missing' ? (
                  <span className="text-[21px] text-[var(--enc-text-4)] font-medium">Not connected</span>
                ) : m.status === 'needs_identifying' ? (
                  <span className="text-[21px] text-[#ffc23d] font-bold">Needs identifying</span>
                ) : (
                  <div className="w-[240px] h-2.5 rounded-full bg-[var(--enc-raised-2)] overflow-hidden">
                    <div
                      className="h-full rounded-full transition-all duration-75"
                      style={{
                        width: `${Math.round(level * 100)}%`,
                        background: micColor(m.color),
                      }}
                    />
                  </div>
                )}
              </div>
            }
            focused={focusedRow === idx}
            onFocus={() => onFocusRow(idx)}
            onClick={() => onOpenMicPage(m.number)}
          />
        );
      })}

      <SettingRow
        label="Add a mic"
        opens
        lead={
          <span
            className="w-14 h-14 rounded-full flex items-center justify-center flex-shrink-0"
            style={{ background: 'var(--enc-raised-2)', color: 'var(--enc-text-2)' }}
          >
            <Icon name="plus" size={28} />
          </span>
        }
        focused={focusedRow === mics.length}
        onFocus={() => onFocusRow(mics.length)}
        onClick={onOpenAddMic}
      />

      <SettingRow
        label="Calibrate latency"
        action
        icon="clock"
        dimmed={!hasConnectedMics}
        focused={focusedRow === mics.length + 1}
        onFocus={() => onFocusRow(mics.length + 1)}
        onClick={onOpenCalibrate}
      />
    </>
  );
}
