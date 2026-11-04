import React from 'react';
import { Overlay, Button, MicTag, MicLevel, useFocusable, type MicColor } from '../design-system';
import { useShell } from './ShellContext';
import { useAction } from '../input';

interface MicCheckOverlayProps {
  onClose: () => void;
}

/**
 * Placeholder Mic Check overlay until Phase 4.
 * Shows configured mics, numbers, colors, connection status, and levels.
 */
export function MicCheckOverlay({ onClose }: MicCheckOverlayProps) {
  const { configuredMics, micLevels, mics } = useShell();

  // Menu key closes the overlay when already inside mic-check
  useAction('menu', onClose, { scope: 'mic-check' });

  const { ref, focused, focusProps } = useFocusable({
    id: 'mic-check-done-btn',
    scope: 'mic-check',
    isPrimary: true,
    onConfirm: onClose,
  });

  // Display either configuredMics (with status) or legacy mics list
  const displayMics: Array<{
    number: number;
    device_id: string;
    device_name?: string;
    channel: number;
    color: MicColor;
    gain?: number;
    status: 'connected' | 'missing' | 'needs_identifying';
  }> =
    configuredMics && configuredMics.length > 0
      ? configuredMics
      : mics.map((m, idx) => ({
          number: idx + 1,
          device_id: m.deviceId,
          device_name: m.deviceName || m.name,
          channel: m.channel,
          color: (idx === 0 ? 'cyan' : idx === 1 ? 'pink' : 'yellow') as MicColor,
          gain: m.gain,
          status: 'connected' as const,
        }));

  return (
    <Overlay title="Mic check" scope="mic-check" onClose={onClose}>
      <div className="ah-overlay-card" style={{ maxWidth: 680 }}>
        <div className="flex items-baseline justify-between border-b border-white/10 pb-4">
          <h2 className="ah-overlay-title">Mic check</h2>
          <span className="text-white/40 text-lg font-medium">Phase 4 placeholder</span>
        </div>

        <div className="flex flex-col gap-4 max-h-[460px] overflow-y-auto py-2">
          {displayMics.length === 0 ? (
            <div className="text-center py-8 text-white/50 text-xl font-medium">
              No microphones configured.
            </div>
          ) : (
            displayMics.map((m) => {
              const statusLabel =
                m.status === 'connected'
                  ? 'Connected'
                  : m.status === 'needs_identifying'
                  ? 'Needs identifying'
                  : 'Not connected';

              const statusColor =
                m.status === 'connected'
                  ? 'text-emerald-400'
                  : m.status === 'needs_identifying'
                  ? 'text-amber-400'
                  : 'text-pink-400';

              const level = micLevels[m.number] ?? 0;

              return (
                <div
                  key={m.number}
                  className="flex flex-col gap-2 p-4 rounded-2xl bg-white/5 border border-white/10"
                >
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-3">
                      <MicTag mic={m.number} color={m.color} variant="number" size={36} />
                      <div className="flex flex-col">
                        <span className="text-xl font-bold text-white">Mic {m.number}</span>
                        <span className="text-sm text-white/50 truncate max-w-[280px]">
                          {m.device_name || `Channel ${m.channel}`}
                        </span>
                      </div>
                    </div>
                    <span className={`text-base font-bold uppercase tracking-wider ${statusColor}`}>
                      {statusLabel}
                    </span>
                  </div>

                  {m.status === 'connected' && (
                    <div className="mt-1">
                      <MicLevel mic={m.number} color={m.color} level={level} live={level > 0} />
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>

        <div className="flex justify-end pt-4 border-t border-white/10">
          <div ref={ref} {...focusProps}>
            <Button
              action="confirm"
              variant="primary"
              size="m"
              onClick={onClose}
              focused={focused}
            >
              Done
            </Button>
          </div>
        </div>
      </div>
    </Overlay>
  );
}
