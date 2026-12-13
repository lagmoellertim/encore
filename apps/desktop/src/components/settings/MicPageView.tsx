import { useState, useMemo } from 'react';
import {
  SettingRow,
  MicTag,
  MicColorGrid,
  Slider,
  Stepper,
  ConfirmDialog,
  micColor,
  type MicColor,
} from '../../design-system/encore';
import type { Mic } from '../viewTypes';

/**
 * Above this calibrated latency, the singer hears themselves noticeably late through the speakers
 * (an echo). The mic page says so; the mic is still heard and still scores.
 */
export const ECHO_LIKELY_MS = 40;

/** True when this mic's measured delay is long enough to hear as an echo through the speakers. */
export function echoLikely(mic: Pick<Mic, 'latency_ms' | 'calibrated'>): boolean {
  return mic.calibrated && mic.latency_ms > ECHO_LIKELY_MS;
}

export interface MicPageViewProps {
  mic: Mic;
  allMics: Mic[];
  level?: number;
  focusedRow: number;
  adjustingRow?: number;
  onFocusRow: (index: number) => void;
  /** A click on a value row: focus it and start adjusting (doc-5 §5 rule 3). */
  onEditRow?: (index: number) => void;
  onOpenChooser: () => void;
  onColorChange: (color: MicColor) => void;
  /** The mouse opened the color grid from its chip (the pad opens it with A, as any value row). */
  onOpenColor?: () => void;
  /** The grid closed by the mouse, keeping the color. */
  onCloseColor?: () => void;
  onGainChange: (gain: number) => void;
  onLatencyChange: (ms: number) => void;
  /** Removes this mic. The container calls micRemove and reports failures. */
  onRemove: () => Promise<void>;
  onMicRemoved: () => void;
}

export function MicPageView({
  mic,
  allMics,
  level = 0,
  focusedRow,
  adjustingRow = -1,
  onFocusRow,
  onEditRow,
  onOpenChooser,
  onColorChange,
  onOpenColor,
  onCloseColor,
  onGainChange,
  onLatencyChange,
  onRemove,
  onMicRemoved,
}: MicPageViewProps) {
  const [confirmOpen, setConfirmOpen] = useState(false);

  const takenColors = useMemo(() => {
    return allMics.filter((m) => m.number !== mic.number).map((m) => m.color);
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
          className="text-[30px] font-extrabold"
        />
        <div>
          <h2 className="enck-h2">Mic {mic.number}</h2>
          <p className="text-[21px] font-medium text-[var(--enc-text-2)] m-0 mt-1.5">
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
      <div className="w-full h-3 rounded-full bg-[var(--enc-raised-2)] overflow-hidden mb-3">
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
      <SettingRow label="Color" focused={focusedRow === 1} adjusting={adjustingRow === 1} onFocus={() => onFocusRow(1)}>
        <MicColorGrid
          value={mic.color}
          taken={takenColors}
          open={adjustingRow === 1}
          onPick={onColorChange}
          onOpen={onOpenColor}
          onClose={onCloseColor}
        />
      </SettingRow>

      {/* Row 2: Input level */}
      <SettingRow
        label="Input level"
        focused={focusedRow === 2}
        adjusting={adjustingRow === 2}
        onFocus={() => onFocusRow(2)}
        onClick={() => onEditRow?.(2)}
      >
        <Slider
          value={Math.round(mic.gain * 100)}
          min={10}
          max={200}
          step={10}
          format={(v) => `${v}%`}
          label="Input level"
          focused={focusedRow === 2}
          adjusting={adjustingRow === 2}
          onChange={(v) => onGainChange(v / 100)}
        />
      </SettingRow>

      {/* Row 3: Latency */}
      <SettingRow
        label="Latency"
        focused={focusedRow === 3}
        adjusting={adjustingRow === 3}
        onFocus={() => onFocusRow(3)}
        onClick={() => onEditRow?.(3)}
      >
        <div className="flex items-center gap-4">
          {echoLikely(mic) ? (
            <span className="text-[21px] text-[var(--enc-text-2)] font-medium whitespace-nowrap">
              Calibrated · Echo likely
            </span>
          ) : (
            <span className="text-[21px] text-[var(--enc-text-4)] font-medium whitespace-nowrap">
              {mic.calibrated ? 'Calibrated' : 'Not calibrated'}
            </span>
          )}
          <Stepper
            value={mic.latency_ms}
            min={0}
            max={300}
            step={5}
            format={(v) => `${v} ms`}
            label="Latency"
            focused={focusedRow === 3}
            adjusting={adjustingRow === 3}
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
          onConfirm={() => {
            void (async () => {
              await onRemove();
              setConfirmOpen(false);
              onMicRemoved();
            })();
          }}
          onCancel={() => setConfirmOpen(false)}
        />
      )}
    </>
  );
}
