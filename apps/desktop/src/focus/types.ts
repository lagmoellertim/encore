import type { ReactNode } from 'react';
import type { Direction } from '../input/types';

export type FocusRegionType = 'grid' | 'list' | 'row' | 'picker';

export interface FocusItemCallbacks {
  onConfirm?: () => void;
  onFocus?: () => void;
  onBlur?: () => void;
  onArrowLeft?: () => boolean | void;
  onArrowRight?: () => boolean | void;
  onArrowUp?: () => boolean | void;
  onArrowDown?: () => boolean | void;
  onMove?: (direction: Direction) => boolean | void;
}

export interface FocusItem {
  id: string;
  regionId?: string;
  scope: string;
  node: HTMLElement | null;
  disabled?: boolean;
  isPrimary?: boolean;
  autoFocus?: boolean;
  getCallbacks: () => FocusItemCallbacks;
  lastRect?: DOMRect | null;
}

export interface FocusRegionConfig {
  id: string;
  scope: string;
  type: FocusRegionType;
  wrap: boolean;
  memory: boolean;
  orientation?: 'vertical' | 'horizontal' | 'both';
  scroll?: boolean;
  rowHeight?: number;
  colWidth?: number;
  lastFocusedId?: string;
}

export interface UseFocusableOptions {
  id: string;
  regionId?: string;
  scope?: string;
  onConfirm?: () => void;
  onFocus?: () => void;
  onBlur?: () => void;
  onArrowLeft?: () => boolean | void;
  onArrowRight?: () => boolean | void;
  onArrowUp?: () => boolean | void;
  onArrowDown?: () => boolean | void;
  onMove?: (direction: Direction) => boolean | void;
  disabled?: boolean;
  isPrimary?: boolean;
  autoFocus?: boolean;
}

export interface UseFocusableReturn<T extends HTMLElement = HTMLElement> {
  ref: (node: T | null) => void;
  focused: boolean;
  focusSelf: () => void;
  focusProps: {
    'data-focus-id': string;
    'data-focused'?: 'true';
    tabIndex: number;
    onMouseEnter: () => void;
    onMouseOver?: () => void;
    onClick: () => void;
  };
}

export interface RegionContextValue {
  id: string;
  scope: string;
  type: FocusRegionType;
  wrap: boolean;
  memory: boolean;
  focusedItemRect: DOMRect | null;
  scrollOffset: { x: number; y: number };
  scrollToItem: (id: string) => void;
}

export interface SetFocusOptions {
  fromMouse?: boolean;
  preventScroll?: boolean;
  reason?: 'navigation' | 'mouse' | 'memory' | 'initial' | 'fallback';
}
