import React, { useState, useEffect, useMemo, useRef, useCallback } from 'react';
import {
  Overlay,
  Button,
  Icon,
  MicTag,
  HintBar,
  cx,
  type Hint,
} from '../../design-system';
import { useAction } from '../../input';
import { useShell } from '../../shell';
import {
  latencyCalibrateStart,
  latencyCalibrateCancel,
  listenLatencyCalibrationClick,
  listenLatencyCalibrationResult,
  deviceSetLatency,
  type DeviceCalibrationResult,
  type Mic,
} from '../../services/api';

export type CalibrateStep = 'prep' | 'measuring' | 'results';

export interface CalibrateLatencyProps {
  isOpen: boolean;
  onClose: () => void;
  configuredMics?: Mic[];
  onSaved?: () => void;
}

interface ActiveDevice {
  id: string;
  name: string;
  mics: Mic[];
}

export function CalibrateLatency({
  isOpen,
  onClose,
  configuredMics: propMics,
  onSaved,
}: CalibrateLatencyProps) {
  const shell = useShell();
  const configuredMics = propMics ?? shell.configuredMics;
  const micLevels = shell.micLevels;
  const addToast = shell.addToast;

  const [step, setStep] = useState<CalibrateStep>('prep');
  const [clickCount, setClickCount] = useState<number>(0);
  const [isPulsing, setIsPulsing] = useState<boolean>(false);
  const [heardClicks, setHeardClicks] = useState<Record<string, boolean[]>>({});
  const [results, setResults] = useState<Record<string, DeviceCalibrationResult>>({});
  const [focusedButton, setFocusedButton] = useState<'start' | 'save' | 'again'>('start');

  const pulseTimerRef = useRef<any>(null);
  const stepRef = useRef<CalibrateStep>(step);
  stepRef.current = step;

  // Active interfaces with connected mics
  const activeDevices = useMemo<ActiveDevice[]>(() => {
    const connected = configuredMics.filter((m) => m.status !== 'missing');
    const map = new Map<string, ActiveDevice>();

    for (const mic of connected) {
      const devId = mic.device_id;
      if (!map.has(devId)) {
        map.set(devId, {
          id: devId,
          name: mic.device_name || devId,
          mics: [],
        });
      }
      map.get(devId)!.mics.push(mic);
    }

    const list = Array.from(map.values());
    for (const item of list) {
      item.mics.sort((a, b) => a.number - b.number);
    }
    list.sort((a, b) => (a.mics[0]?.number ?? 0) - (b.mics[0]?.number ?? 0));
    return list;
  }, [configuredMics]);

  // Reset when dialog opens or closes
  useEffect(() => {
    if (isOpen) {
      setStep('prep');
      setClickCount(0);
      setIsPulsing(false);
      setHeardClicks({});
      setResults({});
      setFocusedButton('start');
    } else {
      if (pulseTimerRef.current) {
        clearTimeout(pulseTimerRef.current);
        pulseTimerRef.current = null;
      }
    }
  }, [isOpen]);

  // Expose test helper on window
  useEffect(() => {
    (window as any).__setCalibrateState = (state: {
      step?: CalibrateStep;
      clickCount?: number;
      isPulsing?: boolean;
      heardClicks?: Record<string, boolean[]>;
      results?: Record<string, DeviceCalibrationResult>;
      focusedButton?: 'start' | 'save' | 'again';
    }) => {
      if (state.step) setStep(state.step);
      if (state.clickCount !== undefined) setClickCount(state.clickCount);
      if (state.isPulsing !== undefined) setIsPulsing(state.isPulsing);
      if (state.heardClicks) setHeardClicks(state.heardClicks);
      if (state.results) setResults(state.results);
      if (state.focusedButton) setFocusedButton(state.focusedButton);
    };
  }, []);

  const handleStart = useCallback(async () => {
    setStep('measuring');
    setClickCount(0);
    setIsPulsing(false);

    const initialHeard: Record<string, boolean[]> = {};
    for (const d of activeDevices) {
      initialHeard[d.id] = [];
    }
    setHeardClicks(initialHeard);
    setResults({});

    try {
      const devIds = activeDevices.map((d) => d.id);
      await latencyCalibrateStart(devIds);
    } catch (err) {
      console.warn('Failed to start latency calibration:', err);
    }
  }, [activeDevices]);

  const handleCancel = useCallback(async () => {
    try {
      await latencyCalibrateCancel();
    } catch (e) {
      console.warn('Failed to cancel latency calibration:', e);
    }
    setStep('prep');
    onClose();
  }, [onClose]);

  // Calibration event subscriptions during Measuring step
  useEffect(() => {
    if (!isOpen || step !== 'measuring') return;

    let unlistenClick: (() => void) | null = null;
    let unlistenResult: (() => void) | null = null;

    listenLatencyCalibrationClick((evt) => {
      setClickCount(evt.click_index + 1);
      setIsPulsing(true);
      if (pulseTimerRef.current) clearTimeout(pulseTimerRef.current);
      pulseTimerRef.current = setTimeout(() => setIsPulsing(false), 150);

      setHeardClicks((prev) => {
        const next = { ...prev };
        for (const dev of activeDevices) {
          const heard = evt.devices.includes(dev.id);
          const list = [...(next[dev.id] || [])];
          list.push(heard);
          next[dev.id] = list;
        }
        return next;
      });
    }).then((un) => {
      unlistenClick = un;
    });

    listenLatencyCalibrationResult((evt) => {
      const resMap: Record<string, DeviceCalibrationResult> = {};
      for (const res of evt.results) {
        resMap[res.device_id] = res;
      }
      setResults(resMap);
      setStep('results');
      const hasGood = evt.results.some((r) => r.good);
      setFocusedButton(hasGood ? 'save' : 'again');
    }).then((un) => {
      unlistenResult = un;
    });

    return () => {
      if (unlistenClick) unlistenClick();
      if (unlistenResult) unlistenResult();
      if (pulseTimerRef.current) {
        clearTimeout(pulseTimerRef.current);
        pulseTimerRef.current = null;
      }
    };
  }, [isOpen, step, activeDevices]);

  // Clean up if closed during measuring
  useEffect(() => {
    return () => {
      if (stepRef.current === 'measuring') {
        latencyCalibrateCancel().catch(console.warn);
      }
    };
  }, []);

  const hasGoodResults = useMemo(() => {
    return Object.values(results).some((r) => r.good);
  }, [results]);

  const handleSave = useCallback(async () => {
    const goodDevIds: string[] = [];
    for (const [devId, res] of Object.entries(results)) {
      if (res.good && res.median_ms != null) {
        try {
          await deviceSetLatency(devId, res.median_ms, true);
          goodDevIds.push(devId);
        } catch (err) {
          console.warn(`Failed to save latency for device ${devId}:`, err);
        }
      }
    }

    // Update mock mics if in testing / dev-harness
    if (typeof (window as any).__setConfiguredMics === 'function') {
      const updated = configuredMics.map((m) => {
        if (goodDevIds.includes(m.device_id)) {
          const res = results[m.device_id];
          if (res && res.median_ms != null) {
            return { ...m, latency_ms: res.median_ms, calibrated: true };
          }
        }
        return m;
      });
      (window as any).__setConfiguredMics(updated);
    }

    addToast('Latency saved.', { type: 'success' });
    onSaved?.();
    onClose();
  }, [results, configuredMics, addToast, onSaved, onClose]);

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
        className="ah-overlay-card"
        style={{
          width: 1120,
          maxWidth: 1120,
          boxSizing: 'border-box',
        }}
      >
        {/* Header / Subtitle */}
        <div className="flex flex-col gap-2">
          <h2 className="ah-overlay-title">Calibrate latency</h2>
          <p className="text-white/70 text-[22px] font-bold m-0">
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
                    isPastOrCurrent ? 'bg-[var(--ink)]' : 'bg-[var(--line-strong)]',
                    isPulsingCurrent && 'scale-150 bg-[var(--focus)]'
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
                className="h-[84px] rounded-[24px] bg-[var(--surface-raised)] flex items-center gap-5 px-6 text-[23px] font-extrabold text-[var(--ink)]"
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
                    className="ml-auto w-[300px] h-3 rounded-full bg-[rgba(245,242,250,0.14)] overflow-hidden"
                    role="meter"
                    aria-label={`${dev.name} level`}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={Math.round(loudestLevel * 100)}
                  >
                    <div
                      className="h-full bg-[var(--ink)] transition-all duration-75"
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
                            ? 'bg-[var(--success)]'
                            : 'bg-[var(--line-strong)] ring-2 ring-inset ring-[var(--warn)]'
                        )}
                      />
                    ))}
                  </div>
                )}

                {step === 'results' && (
                  <>
                    {devResult?.good ? (
                      <div className="ml-auto flex items-center gap-2.5 text-[var(--success)] font-extrabold text-[23px]">
                        <Icon name="check" size={26} strokeWidth={2.6} />
                        <span>{devResult.median_ms} ms · Looks good</span>
                      </div>
                    ) : (
                      <div className="ml-auto text-[var(--warn)] font-bold text-[19px] max-w-[420px] text-right leading-tight">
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

