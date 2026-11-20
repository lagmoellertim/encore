import { ECHO_LIKELY_MS } from './MicPageView';
import React, { useState, useEffect, useMemo, useCallback } from 'react';
import {
  Overlay,
  Button,
  Icon,
  MicTag,
  HintBar,
  cx,
  type Hint,
} from '../../design-system/encore';
import { useAction } from '../../input';
import type { Mic } from '../viewTypes';
import { useSource, type Source } from '../../lib/source';
import { activeInterfaces, type CalibrationProgress } from './calibrationModel';

export interface CalibrateLatencyViewProps {
  isOpen: boolean;
  /** The calibration so far: the step, the clicks heard and the results. Set by the container. */
  progress: Source<CalibrationProgress>;
  configuredMics: Mic[];
  /** Live level of every mic, by mic number. */
  micLevels: Source<Record<number, number>>;
  /** The overlay opened: the container starts over at the prepare step. */
  onOpen: () => void;
  /** Start measuring on these interfaces. */
  onStart: (deviceIds: string[]) => void;
  /** Stop a measurement that is running. */
  onCancel: () => void;
  /** Save the good results. */
  onSave: () => Promise<void>;
  onClose: () => void;
}

export function CalibrateLatencyView({
  isOpen,
  progress,
  configuredMics,
  micLevels: levelsSource,
  onOpen,
  onStart,
  onCancel,
  onSave,
  onClose,
}: CalibrateLatencyViewProps) {
  const { step, clickCount, isPulsing, heardClicks, results } = useSource(progress);
  const micLevels = useSource(levelsSource);
  const [focusedButton, setFocusedButton] = useState<'start' | 'save' | 'again'>('start');

  // Active interfaces with connected mics
  const activeDevices = useMemo(() => activeInterfaces(configuredMics), [configuredMics]);

  const hasGoodResults = useMemo(() => {
    return Object.values(results).some((r) => r.good);
  }, [results]);

  // Reset when the dialog opens
  useEffect(() => {
    if (isOpen) {
      onOpen();
      setFocusedButton('start');
    }
    // onOpen is stable for the container's lifetime
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isOpen]);

  // Results arrive: focus Save when anything was measured, otherwise Try again
  useEffect(() => {
    if (step === 'results') {
      setFocusedButton(hasGoodResults ? 'save' : 'again');
    }
    // Runs when the step changes to results only
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [step]);

  const handleStart = useCallback(() => {
    onStart(activeDevices.map((d) => d.id));
  }, [activeDevices, onStart]);

  const handleCancel = useCallback(() => {
    onCancel();
    onClose();
  }, [onCancel, onClose]);

  const handleSave = useCallback(async () => {
    await onSave();
    onClose();
  }, [onSave, onClose]);

  const handleAgain = useCallback(() => {
    handleStart();
  }, [handleStart]);

  // Action registrations
  useAction(
    'confirm',
    () => {
      if (step === 'prep') {
        handleStart();
      } else if (step === 'results') {
        if (focusedButton === 'save' && hasGoodResults) {
          handleSave();
        } else {
          handleAgain();
        }
      }
    },
    { scope: 'calibrate-latency' }
  );

  useAction(
    'move',
    (dir) => {
      if (step === 'results' && hasGoodResults) {
        if (dir === 'left' || dir === 'up') setFocusedButton('save');
        else if (dir === 'right' || dir === 'down') setFocusedButton('again');
      }
    },
    { scope: 'calibrate-latency' }
  );

  useAction(
    'back',
    () => {
      if (step === 'measuring') {
        handleCancel();
      } else {
        onClose();
      }
    },
    { scope: 'calibrate-latency' }
  );

  // Hints configuration
  const hints = useMemo<Hint[]>(() => {
    if (step === 'prep') {
      return [
        { action: 'confirm', label: 'Start', onClick: handleStart },
        { action: 'back', label: 'Close', onClick: onClose },
      ];
    }
    if (step === 'measuring') {
      return [{ action: 'back', label: 'Cancel', onClick: handleCancel }];
    }
    return [
      {
        action: 'confirm',
        label: focusedButton === 'save' && hasGoodResults ? 'Save' : 'Try again',
        onClick: focusedButton === 'save' && hasGoodResults ? handleSave : handleAgain,
      },
      { action: 'back', label: 'Close', onClick: onClose },
    ];
  }, [step, focusedButton, hasGoodResults, handleStart, handleCancel, handleSave, handleAgain, onClose]);

  if (!isOpen) return null;

  return (
    <Overlay
      title="Calibrate latency"
      scope="calibrate-latency"
      onClose={step === 'measuring' ? handleCancel : onClose}
    >
      <div
        className="enck-card"
        style={{
          width: 1120,
          maxWidth: 1120,
          boxSizing: 'border-box',
        }}
      >
        {/* Header / Subtitle */}
        <div className="flex flex-col gap-2">
          <h2 className="enck-h2">Calibrate latency</h2>
          <p className="text-[var(--enc-text-2)] text-[22px] font-bold m-0">
            {step === 'prep' &&
              'Hold every mic close to a speaker. The app plays 8 clicks, which takes about 10 seconds.'}
            {step === 'measuring' &&
              'Listening… keep the mics close to the speaker.'}
            {step === 'results' &&
              'Each interface’s delay, measured from the speaker to the mic.'}
          </p>
        </div>

        {/* Measuring beat indicator */}
        {step !== 'prep' && (
          <div className="flex gap-[14px] justify-center py-2" aria-label="Beats">
            {[0, 1, 2, 3, 4, 5, 6, 7].map((i) => {
              const isPastOrCurrent = i < clickCount;
              const isPulsingCurrent = isPulsing && i === clickCount - 1;
              return (
                <span
                  key={i}
                  className={cx(
                    'w-[22px] h-[22px] rounded-full transition-transform duration-150',
                    isPastOrCurrent ? 'bg-[var(--enc-ivory)]' : 'bg-[var(--enc-raised-2)]',
                    isPulsingCurrent && 'scale-150 bg-[var(--enc-ivory)]'
                  )}
                />
              );
            })}
          </div>
        )}

        {/* Interface rows */}
        <div className="flex flex-col gap-3">
          {activeDevices.map((dev) => {
            const loudestLevel = Math.max(
              0,
              ...dev.mics.map((m) => micLevels[m.number] ?? 0)
            );
            const devResult = results[dev.id];
            const heardList = heardClicks[dev.id] || [];

            return (
              <div
                key={dev.id}
                className="h-[84px] rounded-[24px] bg-[var(--enc-raised)] flex items-center gap-5 px-6 text-[23px] font-extrabold text-[var(--enc-ivory)]"
              >
                <span className="w-[300px] whitespace-nowrap overflow-hidden text-ellipsis">
                  {dev.name}
                </span>

                <div className="flex gap-1.5 w-[200px]">
                  {dev.mics.map((m) => (
                    <MicTag
                      key={m.number}
                      mic={m.number}
                      color={m.color}
                      variant="number"
                      size={36}
                      className="!w-9 !h-9 !text-[17px] font-extrabold"
                    />
                  ))}
                </div>

                {/* Right side by step */}
                {step === 'prep' && (
                  <div
                    className="ml-auto w-[300px] h-3 rounded-full bg-[var(--enc-raised-2)] overflow-hidden"
                    role="meter"
                    aria-label={`${dev.name} level`}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={Math.round(loudestLevel * 100)}
                  >
                    <div
                      className="h-full bg-[var(--enc-ivory)] transition-all duration-75"
                      style={{ width: `${Math.round(loudestLevel * 100)}%` }}
                    />
                  </div>
                )}

                {step === 'measuring' && (
                  <div className="ml-auto flex gap-2">
                    {heardList.map((heard, idx) => (
                      <i
                        key={idx}
                        className={cx(
                          'w-4 h-4 rounded-full not-italic inline-block',
                          heard
                            ? 'bg-[#2fbf8f]'
                            : 'bg-[var(--enc-raised-2)] ring-2 ring-inset ring-[#ffc23d]'
                        )}
                      />
                    ))}
                  </div>
                )}

                {step === 'results' && (
                  <>
                    {devResult?.good ? (
                      <div className="ml-auto flex flex-col items-end gap-1">
                        <div className="flex items-center gap-2.5 text-[#2fbf8f] font-extrabold text-[23px]">
                          <Icon name="check" size={26} strokeWidth={2.6} />
                          <span>{devResult.median_ms} ms · Looks good</span>
                        </div>
                        {/* The measurement is fine, but singers on this interface will hear themselves late. */}
                        {(devResult.median_ms ?? 0) > ECHO_LIKELY_MS && (
                          <span className="text-[19px] font-medium text-[var(--enc-text-3)]">
                            Echo likely through the speakers
                          </span>
                        )}
                      </div>
                    ) : (
                      <div className="ml-auto text-[#ffc23d] font-bold text-[19px] max-w-[420px] text-right leading-tight">
                        Didn’t hear the clicks clearly. Move the mic closer to the speaker.
                      </div>
                    )}
                  </>
                )}
              </div>
            );
          })}
        </div>

        {/* Buttons Row */}
        {step === 'prep' && (
          <div className="flex gap-4 mt-4">
            <Button
              variant="primary"
              size="l"
              className="flex-1 !h-[84px] !rounded-[24px] !text-[26px] font-extrabold"
              focused={true}
              onClick={handleStart}
            >
              Start
            </Button>
          </div>
        )}

        {step === 'results' && (
          <div className="flex gap-4 mt-4">
            {hasGoodResults && (
              <Button
                variant="primary"
                size="l"
                className="flex-1 !h-[84px] !rounded-[24px] !text-[26px] font-extrabold"
                focused={focusedButton === 'save'}
                onClick={handleSave}
              >
                Save
              </Button>
            )}
            <Button
              variant={hasGoodResults ? 'secondary' : 'primary'}
              size="l"
              className="flex-1 !h-[84px] !rounded-[24px] !text-[26px] font-extrabold"
              focused={focusedButton === 'again'}
              onClick={handleAgain}
            >
              Try again
            </Button>
          </div>
        )}
      </div>

      {/* Hints bar in safe area */}
      <div className="absolute left-[96px] right-[96px] bottom-[44px] flex items-center z-10 pointer-events-none">
        <HintBar hints={hints} />
      </div>
    </Overlay>
  );
}
