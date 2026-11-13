import { useEffect, useMemo, useState } from 'react';
import { LibraryView, type LibraryViewData } from '../../../components/library/LibraryView';
import type { SongSummary } from '../../../lib/libraryTypes';
import { createSource, type Source } from '../../../lib/source';

/*
 * The Approved entry: the real LibraryView with the workbench's callbacks and a scripted preview source.
 * Calls that would leave the screen are logged. A favorite toggle stays on this screen, so it updates
 * the scenario's song. Focus and scroll reports are the View's own bookkeeping and are not logged.
 */

function useScriptedPreview(playing: boolean): Source<number> {
  const source = useMemo(() => createSource(0.3), []);
  useEffect(() => {
    if (!playing) return;
    const id = setInterval(() => source.set((source.get() + 0.02) % 1), 250);
    return () => clearInterval(id);
  }, [playing, source]);
  return source;
}

function log(name: string, detail?: unknown) {
  console.info(`[workbench library] ${name}`, detail ?? '');
}

export function LibraryApproved(props: LibraryViewData) {
  const progress = useScriptedPreview(props.previewPlaying);
  const [favorites, setFavorites] = useState<Record<string, boolean>>({});

  const songMap = useMemo(() => {
    if (Object.keys(favorites).length === 0) return props.songMap;
    const next = new Map<number, SongSummary>();
    props.songMap.forEach((song, index) => {
      const override = favorites[song.id];
      next.set(index, override === undefined ? song : { ...song, is_favorite: override });
    });
    return next;
  }, [props.songMap, favorites]);

  return (
    <LibraryView
      {...props}
      songMap={songMap}
      previewProgress={progress}
      onSelectShelf={(shelf) => log('select shelf', shelf)}
      onSortChange={(index, label) => log('sort', { index, label })}
      onFocusChange={() => {}}
      onVisibleChange={() => {}}
      onFastScrollChange={() => {}}
      onSing={(song) => log('sing', song.id)}
      onToggleFavorite={(song) => {
        log('favorite', { id: song.id, on: !song.is_favorite });
        setFavorites((prev) => ({ ...prev, [song.id]: !song.is_favorite }));
      }}
      onRandom={async (currentSongId) => {
        const total = props.totalSongs;
        if (total === 0) return null;
        let index = Math.floor(Math.random() * total);
        if (props.songMap.get(index)?.id === currentSongId && total > 1) index = (index + 1) % total;
        return index;
      }}
      onOpenSearch={() => log('open search')}
      onOpenSettings={() => log('open settings')}
    />
  );
}
