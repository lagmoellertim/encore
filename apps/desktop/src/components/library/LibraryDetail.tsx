import { SongDetailCard } from '../../design-system';
import type { SongDetail, SongSummary } from '../../lib/libraryTypes';
import { useSource, type Source } from '../../lib/source';

export interface LibraryDetailProps {
  song: SongSummary | null;
  detail: SongDetail | null;
  bestScore?: SongDetail['best_score'];
  /** Preview progress, 0 to 1. Changes several times a second, so it comes through a source. */
  previewProgress: Source<number>;
  isPlayingPreview: boolean;
}

/**
 * The song card on the right. It reads the preview progress itself, so the progress updates re-render
 * only this card and not the grid.
 */
export function LibraryDetail({ song, detail, bestScore, previewProgress, isPlayingPreview }: LibraryDetailProps) {
  const progress = useSource(previewProgress);
  return (
    <SongDetailCard
      song={song}
      detail={detail}
      bestScore={bestScore}
      previewProgress={progress}
      isPlayingPreview={isPlayingPreview}
    />
  );
}
