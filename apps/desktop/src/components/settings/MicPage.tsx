import React, { useState, useMemo } from 'react';
import {
  SettingRow,
  MicTag,
  MicColorPicker,
  Slider,
  Stepper,
  ConfirmDialog,
  micColor,
  type MicColor,
} from '../../design-system';
import { micRemove, type Mic } from '../../services/api';

export interface MicPageProps {
  mic: Mic;
  allMics: Mic[];
  level?: number;
  focusedRow: number;
  onFocusRow: (index: number) => void;
  onOpenChooser: () => void;
  onColorChange: (color: MicColor) => void;
  onGainChange: (gain: number) => void;
  onLatencyChange: (ms: number) => void;
  onMicRemoved: () => void;
}

export function MicPage({
  mic,
  allMics,
  level = 0,
  focusedRow,
  onFocusRow,
  onOpenChooser,
  onColorChange,
  onGainChange,
  onLatencyChange,
  onMicRemoved,
}: MicPageProps) {
  const [confirmOpen, setConfirmOpen] = useState(false);

  const takenColors = useMemo(() => {
    return allMics
      .filter((m) => m.number !== mic.number)
      .map((m) => m.color);
  }, [allMics, mic.number]);

  return (
    <>
      {/* Title block */}
      <div className="flex items-center gap-5 pt-2 pb-4">
        <MicTag
          mic={mic.number}
          color={mic.color}
          variant="number"
          status={mic.status}
          size={72}
          className="text-[30px] font-black"
        />
        <div>
          <h2 className="text-[40px] font-extrabold m-0 text-white tracking-tight leading-tight">
            Mic {mic.number}
          </h2>
          <p className="text-[21px] font-medium text-white/70 m-0 mt-1.5">
            {mic.device_name} · Input {mic.channel}
            {mic.status === 'missing'
              ? ' · Not connected'
              : mic.status === 'needs_identifying'
              ? ' · Needs identifying'
              : ''}
          </p>
        </div>
      </div>

      {/* Full-width live level meter bar */}
      <div className="w-full h-3 rounded-full bg-white/10 overflow-hidden mb-3">
        <div
          className="h-full rounded-full transition-all duration-75"
          style={{
            width: mic.status === 'connected' ? `${Math.round(level * 100)}%` : '0%',
            background: micColor(mic.color),
          }}
        />
      </div>

      {/* Row 0: Input */}
      <SettingRow
        label="Input"
        opens
        detail={`${mic.device_name} · Input ${mic.channel}`}
        focused={focusedRow === 0}
        onFocus={() => onFocusRow(0)}
        onClick={onOpenChooser}
      />

      {/* Row 1: Color */}
      <SettingRow
        label="Color"
        focused={focusedRow === 1}
        onFocus={() => onFocusRow(1)}
      >
        <MicColorPicker
          value={mic.color}
          taken={takenColors}
          focused={focusedRow === 1}
          onChange={onColorChange}
        />
      </SettingRow>

      {/* Row 2: Input level */}
      <SettingRow
        label="Input level"
        focused={focusedRow === 2}
        onFocus={() => onFocusRow(2)}
      >
        <Slider
          value={Math.round(mic.gain * 100)}
          min={10}
          max={200}
          step={10}
          format={(v) => `${v}%`}
          label="Input level"
          focused={focusedRow === 2}
          onChange={(v) => onGainChange(v / 100)}
        />
      </SettingRow>

      {/* Row 3: Latency */}
      <SettingRow
        label="Latency"
        focused={focusedRow === 3}
        onFocus={() => onFocusRow(3)}
      >
        <div className="flex items-center gap-4">
          <span className="text-[21px] text-white/40 font-medium whitespace-nowrap">
            {mic.calibrated ? 'Calibrated' : 'Not calibrated'}
          </span>
          <Stepper
            value={mic.latency_ms}
            min={0}
            max={300}
            step={5}
            format={(v) => `${v} ms`}
            label="Latency"
            focused={focusedRow === 3}
            onChange={onLatencyChange}
          />
        </div>
      </SettingRow>

      {/* Row 4: Remove mic */}
      <SettingRow
        label="Remove mic"
        action
        icon="trash"
        tone="danger"
        focused={focusedRow === 4}
        onFocus={() => onFocusRow(4)}
        onClick={() => setConfirmOpen(true)}
      />

      {confirmOpen && (
        <ConfirmDialog
          title="Remove mic"
          message={`Remove Mic ${mic.number}? Its color and settings are lost; the input can be added again.`}
          confirmLabel="Remove mic"
          cancelLabel="Cancel"
          onConfirm={async () => {
            try {
              await micRemove(mic.number);
            } catch (e) {
              console.warn('Failed to remove mic:', e);
            }
            setConfirmOpen(false);
            onMicRemoved();
          }}
          onCancel={() => setConfirmOpen(false)}
        />
      )}
    </>
  );
}