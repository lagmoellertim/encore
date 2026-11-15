import type { CSSProperties, ReactNode } from 'react';
import { createPortal } from 'react-dom';

/*
 * Where a screen draws its pieces when it shares one frame with another (the Encore song screen: Library and Get
 * Ready). The frame owns the background, the top band, the content area, the card and the hint bar band; each screen
 * draws its own top line, content, card face and hints into the frame's spots, so its logic, state and input stay its
 * own.
 */

export interface ScreenSlots {
  top: HTMLElement;
  body: HTMLElement;
  card: HTMLElement;
  hints: HTMLElement;
}

export interface ScreenPieces {
  top: ReactNode;
  body: ReactNode;
  card: ReactNode;
  hints: ReactNode;
}

/**
 * The pieces drawn into the frame's spots. Each is wrapped in the screen's scope (a `display: contents` element with
 * the screen's class, data and custom properties), so the screen's styles and its song colour still reach them.
 */
export function InSlots({
  slots,
  pieces,
  className,
  style,
  data,
}: {
  slots: ScreenSlots;
  pieces: ScreenPieces;
  className: string;
  style?: CSSProperties;
  data?: Record<string, string>;
}) {
  const scope = (node: ReactNode) => (
    <div className={`enc-scope ${className}`} style={style} {...data}>
      {node}
    </div>
  );
  return (
    <>
      {createPortal(scope(pieces.top), slots.top)}
      {createPortal(scope(pieces.body), slots.body)}
      {createPortal(scope(pieces.card), slots.card)}
      {createPortal(scope(pieces.hints), slots.hints)}
    </>
  );
}
