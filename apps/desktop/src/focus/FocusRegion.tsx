import React, {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react';
import { useCurrentScope } from '../input/useScope';
import { RegionContext, useFocusManager } from './FocusContext';
import { getStageScale } from './geometry';
import type { FocusRegionType, RegionContextValue } from './types';

export interface FocusRegionProps {
  id?: string;
  type?: FocusRegionType;
  wrap?: boolean;
  memory?: boolean;
  orientation?: 'vertical' | 'horizontal' | 'both';
  scroll?: boolean;
  rowHeight?: number;
  colWidth?: number;
  className?: string;
  style?: CSSProperties;
  children: ReactNode;
}

export function FocusRegion({
  id: explicitId,
  type = 'grid',
  wrap: explicitWrap,
  memory = false,
  orientation: explicitOrientation,
  scroll: explicitScroll,
  rowHeight,
  colWidth,
  className,
  style,
  children,
}: FocusRegionProps) {
  const autoId = useId();
  const id = explicitId || autoId;
  const scope = useCurrentScope() || 'screen';

  const isPicker = type === 'picker';
  const wrap = explicitWrap ?? isPicker;
  const scroll = explicitScroll ?? (type === 'grid' || type === 'list');
  const orientation =
    explicitOrientation ??
    (type === 'grid' ? 'both' : type === 'list' ? 'vertical' : 'horizontal');

  const { currentFocusedId, showFocusRing, registerRegion, getFocusedItem } = useFocusManager();

  const containerRef = useRef<HTMLDivElement | null>(null);
  const trackRef = useRef<HTMLDivElement | null>(null);

  const [scrollOffset, setScrollOffset] = useState({ x: 0, y: 0 });
  const [focusedItemRect, setFocusedItemRect] = useState<DOMRect | null>(null);

  // Register region configuration with FocusManager
  useEffect(() => {
    return registerRegion({
      id,
      scope,
      type,
      wrap,
      memory,
      orientation,
      scroll,
      rowHeight,
      colWidth,
    });
  }, [
    id,
    scope,
    type,
    wrap,
    memory,
    orientation,
    scroll,
    rowHeight,
    colWidth,
    registerRegion,
  ]);

  // Adjust translate3d scroll when focused item changes within this region
  const scrollToItem = useCallback(
    (targetId: string) => {
      if (!scroll || !containerRef.current) return;

      const itemNode = containerRef.current.querySelector(
        `[data-focus-id="${targetId}"]`
      ) as HTMLElement | null;

      if (!itemNode) return;

      const containerRect = containerRef.current.getBoundingClientRect();
      const itemRect = itemNode.getBoundingClientRect();
      const scale = getStageScale(containerRef.current);

      setFocusedItemRect(itemRect);

      // Rule 6: Mouse hover never scrolls content
      if (!showFocusRing) {
        return;
      }

      setScrollOffset((prev) => {
        let newX = prev.x;
        let newY = prev.y;

        const padding = 24;

        if (orientation === 'vertical' || orientation === 'both') {
          const itemRelTop = (itemRect.top - containerRect.top) / scale + prev.y;
          const itemRelBottom = (itemRect.bottom - containerRect.top) / scale + prev.y;
          const containerHeight = containerRect.height / scale;

          if (itemRelTop - prev.y < padding) {
            newY = Math.max(0, itemRelTop - padding);
          } else if (itemRelBottom - prev.y > containerHeight - padding) {
            newY = Math.max(0, itemRelBottom - containerHeight + padding);
          }

          if (rowHeight && rowHeight > 0) {
            newY = Math.round(newY / rowHeight) * rowHeight;
          }
        }

        if (orientation === 'horizontal' || orientation === 'both') {
          const itemRelLeft = (itemRect.left - containerRect.left) / scale + prev.x;
          const itemRelRight = (itemRect.right - containerRect.left) / scale + prev.x;
          const containerWidth = containerRect.width / scale;

          if (itemRelLeft - prev.x < padding) {
            newX = Math.max(0, itemRelLeft - padding);
          } else if (itemRelRight - prev.x > containerWidth - padding) {
            newX = Math.max(0, itemRelRight - containerWidth + padding);
          }

          if (colWidth && colWidth > 0) {
            newX = Math.round(newX / colWidth) * colWidth;
          }
        }

        if (newX !== prev.x || newY !== prev.y) {
          return { x: newX, y: newY };
        }
        return prev;
      });
    },
    [scroll, orientation, showFocusRing, rowHeight, colWidth]
  );

  // When focused item changes, update rect and scroll if inside this region
  useEffect(() => {
    if (!currentFocusedId) {
      setFocusedItemRect(null);
      return;
    }
    const item = getFocusedItem();
    if (item && item.regionId === id) {
      scrollToItem(currentFocusedId);
    }
  }, [currentFocusedId, id, getFocusedItem, scrollToItem]);

  const contextValue: RegionContextValue = {
    id,
    scope,
    type,
    wrap,
    memory,
    focusedItemRect,
    scrollOffset,
    scrollToItem,
  };

  if (!scroll) {
    if (className || style) {
      return (
        <RegionContext.Provider value={contextValue}>
          <div className={className} style={style}>
            {children}
          </div>
        </RegionContext.Provider>
      );
    }
    return (
      <RegionContext.Provider value={contextValue}>
        {children}
      </RegionContext.Provider>
    );
  }

  return (
    <RegionContext.Provider value={contextValue}>
      <div
        ref={containerRef}
        data-focus-region={id}
        className={className}
        style={{
          position: 'relative',
          overflow: 'hidden',
          ...style,
        }}
      >
        <div
          ref={trackRef}
          data-focus-track={id}
          style={{
            transform: `translate3d(-${scrollOffset.x}px, -${scrollOffset.y}px, 0)`,
            transition: showFocusRing
              ? 'transform 200ms cubic-bezier(0.2, 0.8, 0.2, 1)'
              : 'none',
            willChange: 'transform',
          }}
        >
          {children}
        </div>
      </div>
    </RegionContext.Provider>
  );
}
