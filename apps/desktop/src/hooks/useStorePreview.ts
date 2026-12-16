import { useEffect, useState } from 'react';
import type { StoreSong } from '../components/viewTypes';
import { previewStop, storePreviewPlay } from '../services/api';

export function useStorePreview(song: StoreSong | null) {
  const [status, setStatus] = useState<'loading' | 'playing' | 'unavailable'>('unavailable');
  const source = song?.sourceId;
  const result = song?.hasPreview ? (song.versions?.[0]?.resultId ?? song.key) : null;

  // Cover and color events replace the song object, but must not restart its preview.
  useEffect(() => {
    if (!source || !result) {
      setStatus('unavailable');
      return;
    }
    let gone = false;
    let started = false;
    setStatus('loading');
    const timer = window.setTimeout(() => {
      started = true;
      storePreviewPlay(source, result)
        .then(() => {
          if (!gone) setStatus('playing');
        })
        .catch((error) => {
          if (gone) return;
          console.warn('Failed to play store preview:', error);
          setStatus('unavailable');
        });
    }, 150);
    return () => {
      gone = true;
      window.clearTimeout(timer);
      if (started) previewStop().catch(console.warn);
    };
  }, [source, result]);
  return status;
}
