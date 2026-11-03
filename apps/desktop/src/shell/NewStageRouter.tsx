import React from 'react';
import { Stage, HintBar, type Hint } from '../design-system';
import { useSettings } from '../hooks/useSettings';
import type { ScreenRoute } from './types';

interface NewStageRouterProps {
  route: ScreenRoute;
}

export function NewStageRouter({ route }: NewStageRouterProps) {
  const { settings } = useSettings();

  // Hints fed by the active route
  const getHints = (): Hint[] => {
    if (route.screen === 'get-songs') {
      return [
        { action: 'confirm', label: 'Download' },
        { action: 'back', label: 'Back' },
      ];
    }
    return [
      { action: 'confirm', label: 'Select' },
      { action: 'back', label: 'Back' },
    ];
  };

  return (
    <Stage reduceMotion={settings.reduce_motion}>
      <div className="flex flex-col w-full h-full relative" data-screen-type="new-stage">
        {/* Empty header slot for Phase 2.4 */}
        <header className="h-[88px] w-full flex items-center justify-between px-10" data-slot="header" />

        {/* Screen content slot */}
        <main className="flex-1 overflow-hidden px-10 py-6" data-slot="content">
          {route.screen === 'get-songs' && (
            <div className="w-full h-full flex flex-col items-center justify-center text-center">
              <h2 className="text-3xl font-black uppercase tracking-wider text-white mb-4">Get Songs</h2>
              <p className="text-white/60 max-w-md">
                Song downloads via unified sources will become available in Phase 3.
              </p>
            </div>
          )}
        </main>

        {/* HintBar slot fed by active route */}
        <footer data-slot="hint-bar">
          <HintBar hints={getHints()} />
        </footer>
      </div>
    </Stage>
  );
}
