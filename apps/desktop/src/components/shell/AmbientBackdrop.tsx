import React from 'react';

interface AmbientBackdropProps {
  coverPath?: string | null;
  accentColor?: string;
}

export const AmbientBackdrop: React.FC<AmbientBackdropProps> = () => {
  return (
    <div className="fixed inset-0 pointer-events-none overflow-hidden z-0 select-none">
      {/* 1. Deep midnight indigo edge background */}
      <div className="absolute inset-0 bg-[#07051A]" />

      {/* 2. Pure GPU-accelerated radial cobalt stage aura (zero runtime blur filter) */}
      <div
        className="absolute inset-0"
        style={{
          background:
            'radial-gradient(circle 800px at 52% 48%, rgba(30, 23, 110, 0.85) 0%, rgba(18, 12, 68, 0.55) 50%, rgba(7, 5, 26, 0) 100%)',
        }}
      />

      {/* 3. Subtle bottom stage bloom */}
      <div
        className="absolute inset-0"
        style={{
          background:
            'radial-gradient(ellipse 90% 40% at 50% 100%, rgba(42, 28, 138, 0.45) 0%, rgba(7, 5, 26, 0) 80%)',
        }}
      />

      {/* 4. Cinematic edge vignette */}
      <div className="absolute inset-0 bg-gradient-to-t from-[#060417]/80 via-transparent to-[#060417]/60 pointer-events-none" />
    </div>
  );
};
