import React, { useState } from 'react';
import { Music, Users } from 'lucide-react';
import { SongSummary } from '../../types';
import { getMediaUrlSync } from '../../services/api';

interface SongCardProps {
  song: SongSummary;
  isFocused: boolean;
  onClick: () => void;
  onMouseEnter?: () => void;
}

export const SongCard: React.FC<SongCardProps> = React.memo(
  ({ song, isFocused, onClick, onMouseEnter }) => {
    const [imgFailed, setImgFailed] = useState(false);
    const coverUrl = !imgFailed ? getMediaUrlSync(song.cover) : null;

    if (isFocused) {
      // Selected Card: Clean Solid Cyan Border with Soft Aura (Zero multi-color gradients)
      return (
        <div
          onClick={onClick}
          onMouseEnter={onMouseEnter}
          className="group cursor-pointer select-none transition-transform duration-200 ease-out flex-shrink-0 scale-104 z-30 w-[188px]"
        >
          <div className="p-2 rounded-[20px] bg-[#120D3E] border-2 border-cyan-400 shadow-[0_0_22px_rgba(34,211,238,0.35),0_10px_25px_rgba(0,0,0,0.6)]">
            {/* Artwork */}
            <div className="relative aspect-square w-full rounded-[14px] overflow-hidden bg-slate-900 shadow-inner">
              {coverUrl ? (
                <img
                  src={coverUrl}
                  alt={song.title}
                  className="w-full h-full object-cover"
                  onError={() => setImgFailed(true)}
                />
              ) : (
                <div className="w-full h-full bg-[#18123B] flex items-center justify-center">
                  <Music className="w-9 h-9 text-white/20" />
                </div>
              )}

              {song.is_duet && (
                <div className="absolute top-2 left-2 p-1 rounded-md bg-pink-600/90 text-white shadow">
                  <Users className="w-3 h-3" />
                </div>
              )}
            </div>

            {/* Typography */}
            <div className="pt-2 pb-0.5 px-0.5">
              <p className="text-[11px] font-semibold text-white/70 truncate tracking-wide">
                {song.artist}
              </p>
              <h3 className="text-xs xl:text-sm font-black text-white italic truncate tracking-tight drop-shadow-sm mt-0.5">
                {song.title}
              </h3>
            </div>
          </div>
        </div>
      );
    }

    // Unselected Card: Clean, pure artwork sitting directly on stage canvas without bulky box
    return (
      <div
        onClick={onClick}
        onMouseEnter={onMouseEnter}
        className="group cursor-pointer select-none transition-transform duration-200 ease-out flex-shrink-0 hover:scale-[1.02] opacity-75 hover:opacity-100 z-10 w-[188px]"
      >
        <div className="p-1">
          {/* Pure Artwork Container */}
          <div className="relative aspect-square w-full rounded-[18px] overflow-hidden bg-slate-900 border border-white/10 shadow-lg">
            {coverUrl ? (
              <img
                src={coverUrl}
                alt={song.title}
                className="w-full h-full object-cover"
                onError={() => setImgFailed(true)}
              />
            ) : (
              <div className="w-full h-full bg-[#141030] flex items-center justify-center">
                <Music className="w-8 h-8 text-white/20" />
              </div>
            )}

            {song.is_duet && (
              <div className="absolute top-2 left-2 p-1 rounded-md bg-pink-600/80 text-white shadow">
                <Users className="w-3 h-3" />
              </div>
            )}
          </div>

          {/* Typography below artwork */}
          <div className="pt-2 pb-0.5 px-0.5">
            <p className="text-[11px] font-medium text-white/50 truncate tracking-wide">
              {song.artist}
            </p>
            <h3 className="text-xs xl:text-sm font-bold text-white/95 truncate tracking-tight mt-0.5">
              {song.title}
            </h3>
            <h3 className="text-xs xl:text-sm font-bold text-white/95 truncate tracking-tight mt-0.5">
              {song.title}
            </h3>
          </div>
        </div>
      </div>
    );
  }
);
