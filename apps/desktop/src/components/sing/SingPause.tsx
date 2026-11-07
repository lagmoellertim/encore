import { useCallback } from 'react';
import { Menu, Overlay } from '../../design-system';
import { useAction } from '../../input';
import type { SongSummary } from '../../types';

export interface SingPauseProps {
  summary: SongSummary;
  onResume: () => void;
  onExit: () => void;
}

export function SingPause({ summary, onResume, onExit }: SingPauseProps) {
  // Pad/keyboard navigation in pause scope
  useAction('confirm', onResume, { scope: 'sing-pause' });
  useAction('back', onExit, { scope: 'sing-pause' });
  useAction('pause', onResume, { scope: 'sing-pause' });
  useAction('menu', onResume, { scope: 'sing-pause' });

  const subtitle = `${summary.title} — ${summary.artist}`;

  return (
    <Overlay
      title="Paused"
      scope="sing-pause"
      onClose={onExit}
      className="bg-black/86"
    >
      <div className="w-[680px]">
        <Menu
          title="Paused"
          subtitle={subtitle}
          items={[
            {
              label: 'Resume',
              primary: true,
              onClick: onResume,
            },
            {
              label: 'Quit to library',
              onClick: onExit,
            },
          ]}
          onClose={onExit}
        />
      </div>
    </Overlay>
  );
}
