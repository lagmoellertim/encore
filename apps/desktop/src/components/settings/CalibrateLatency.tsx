import React from 'react';

export interface CalibrateLatencyProps {
  isOpen: boolean;
  onClose: () => void;
}

/**
 * Calibrate latency modal stub.
 * Implemented in Phase 2 ticket bd-p2.26.5 / bd-p2.26.6.
 */
export function CalibrateLatency({ isOpen, onClose }: CalibrateLatencyProps) {
  if (!isOpen) return null;
  return null;
}
