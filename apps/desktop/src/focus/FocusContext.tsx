import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { useAction } from '../input/useAction';
import { useInputRouterContext } from '../input/context';
import type { Direction } from '../input/types';
import {
  findCandidateInDirection,
  findNearestCandidate,
  findPrimaryOrFirst,
  getItemRect,
} from './geometry';
import type {
  FocusItem,
  FocusRegionConfig,
  RegionContextValue,
  SetFocusOptions,
} from './types';

export interface FocusContextValue {
  currentFocusedId: string | null;
  focusedScope: string;
  showFocusRing: boolean;
  registerItem: (item: FocusItem) => () => void;
  updateItem: (id: string, partial: Partial<FocusItem>) => void;
  registerRegion: (region: FocusRegionConfig) => () => void;
  updateRegion: (id: string, partial: Partial<FocusRegionConfig>) => void;
  setFocus: (id: string, options?: SetFocusOptions) => void;
  move: (direction: Direction) => boolean;
  confirm: () => boolean;
  getFocusedItem: () => FocusItem | null;
  getRegion: (id: string) => FocusRegionConfig | undefined;
}

export const FocusContext = createContext<FocusContextValue | null>(null);

export const RegionContext = createContext<RegionContextValue | null>(null);

export function useFocusManager(): FocusContextValue {
  const ctx = useContext(FocusContext);
  if (!ctx) {
    throw new Error('useFocusManager must be used within a <FocusProvider>');
  }
  return ctx;
}

export function useCurrentRegion(): RegionContextValue | null {
  return useContext(RegionContext);
}

export function useFocusRegion(): RegionContextValue {
  const ctx = useContext(RegionContext);
  if (!ctx) {
    throw new Error('useFocusRegion must be used within a <FocusRegion>');
  }
  return ctx;
}

export function FocusProvider({ children }: { children: ReactNode }) {
  const { scopeStack, device } = useInputRouterContext();
  const currentTopScope = scopeStack[scopeStack.length - 1] || 'screen';

  const [currentFocusedId, setCurrentFocusedId] = useState<string | null>(null);
  const currentFocusedIdRef = useRef<string | null>(null);
  currentFocusedIdRef.current = currentFocusedId;

  const itemsRef = useRef<Map<string, FocusItem>>(new Map());
  const regionsRef = useRef<Map<string, FocusRegionConfig>>(new Map());

  // Focus memory
  const scopeMemoryRef = useRef<Map<string, string>>(new Map());
  const regionMemoryRef = useRef<Map<string, string>>(new Map());

  // Show focus ring: suppressed when input device is 'mouse'
  const showFocusRing = device !== 'mouse';

  // Keep track of the active scope
  const activeScopeRef = useRef(currentTopScope);
  activeScopeRef.current = currentTopScope;

  const getFocusedItem = useCallback((): FocusItem | null => {
    if (!currentFocusedIdRef.current) return null;
    return itemsRef.current.get(currentFocusedIdRef.current) || null;
  }, []);

  const getRegion = useCallback((id: string): FocusRegionConfig | undefined => {
    return regionsRef.current.get(id);
  }, []);

  const setFocus = useCallback(
    (id: string, options?: SetFocusOptions) => {
      const prevId = currentFocusedIdRef.current;
      if (prevId === id) return;

      const item = itemsRef.current.get(id);
      if (!item || item.disabled) return;

      const prevItem = prevId ? itemsRef.current.get(prevId) : null;
      if (prevItem) {
        if (prevItem.node) {
          prevItem.node.removeAttribute('data-focused');
          prevItem.lastRect = prevItem.node.getBoundingClientRect();
        }
        try {
          prevItem.getCallbacks().onBlur?.();
        } catch (e) {
          console.error(`Error in onBlur for item ${prevId}:`, e);
        }
      }

      // Ensure no stale data-focused attributes remain in the document
      if (typeof document !== 'undefined') {
        document.querySelectorAll('[data-focused="true"]').forEach((el) => {
          if (el.getAttribute('data-focus-id') !== id) {
            el.removeAttribute('data-focused');
          }
        });
      }

      currentFocusedIdRef.current = id;
      setCurrentFocusedId(id);

      const targetNode =
        item.node ||
        (typeof document !== 'undefined'
          ? (document.querySelector(`[data-focus-id="${id}"]`) as HTMLElement | null)
          : null);

      if (targetNode) {
        targetNode.setAttribute('data-focused', 'true');
        item.lastRect = targetNode.getBoundingClientRect();

        // Native DOM focus for accessibility, preventing browser scroll
        if (!options?.preventScroll) {
          targetNode.focus?.({ preventScroll: true });
        }
      }

      // Record in memory
      scopeMemoryRef.current.set(item.scope, id);
      if (item.regionId) {
        regionMemoryRef.current.set(item.regionId, id);
        const region = regionsRef.current.get(item.regionId);
        if (region) {
          region.lastFocusedId = id;
        }
      }

      // Notify item of focus
      try {
        item.getCallbacks().onFocus?.();
      } catch (e) {
        console.error(`Error in onFocus for item ${id}:`, e);
      }
    },
    []
  );

  // Switch focus when top scope changes (Overlay opened/closed or screen changed)
  useEffect(() => {
    const scope = currentTopScope;
    const prevScope = activeScopeRef.current;

    // Save previous scope's focused item
    if (prevScope !== scope && currentFocusedIdRef.current) {
      scopeMemoryRef.current.set(prevScope, currentFocusedIdRef.current);
    }

    const scopeItems = Array.from(itemsRef.current.values()).filter(
      (it) => it.scope === scope && !it.disabled && (it.node || it.lastRect)
    );

    if (scopeItems.length === 0) {
      // No items in new scope yet; registration will pick the first item
      return;
    }

    // 1. Try to restore remembered item in this scope
    const rememberedId = scopeMemoryRef.current.get(scope);
    if (rememberedId && scopeItems.some((it) => it.id === rememberedId)) {
      setFocus(rememberedId, { reason: 'memory' });
      return;
    }

    // 2. Pick primary or first item
    const target = findPrimaryOrFirst(scopeItems);
    if (target) {
      setFocus(target.id, { reason: 'initial' });
    }
  }, [currentTopScope, setFocus]);

  // Fallback: ensure exactly one element is focused in the active scope
  useEffect(() => {
    if (!currentFocusedIdRef.current) {
      const scopeItems = Array.from(itemsRef.current.values()).filter(
        (it) => it.scope === currentTopScope && !it.disabled && (it.node || it.lastRect)
      );
      if (scopeItems.length > 0) {
        const target = findPrimaryOrFirst(scopeItems);
        if (target) {
          setFocus(target.id, { reason: 'initial' });
        }
      }
    }
  });

  // Spatial movement handler
  const move = useCallback(
    (direction: Direction): boolean => {
      const currentItem = getFocusedItem();
      if (!currentItem) {
        // If nothing focused, try to focus first item in current scope
        const scopeItems = Array.from(itemsRef.current.values()).filter(
          (it) => it.scope === currentTopScope && !it.disabled && (it.node || it.lastRect)
        );
        const target = findPrimaryOrFirst(scopeItems);
        if (target) {
          setFocus(target.id, { reason: 'initial' });
          return true;
        }
        return false;
      }

      const callbacks = currentItem.getCallbacks();

      // Rule 3: Values change in place (left/right on a focused setting changes its value)
      if (callbacks.onMove) {
        const handled = callbacks.onMove(direction);
        if (handled === true) return true;
      }

      if (direction === 'left' && callbacks.onArrowLeft) {
        const handled = callbacks.onArrowLeft();
        if (handled !== false) return true;
      }
      if (direction === 'right' && callbacks.onArrowRight) {
        const handled = callbacks.onArrowRight();
        if (handled !== false) return true;
      }
      if (direction === 'up' && callbacks.onArrowUp) {
        const handled = callbacks.onArrowUp();
        if (handled !== false) return true;
      }
      if (direction === 'down' && callbacks.onArrowDown) {
        const handled = callbacks.onArrowDown();
        if (handled !== false) return true;
      }

      // Spatial navigation
      const currentRegion = currentItem.regionId ? regionsRef.current.get(currentItem.regionId) : undefined;
      const scopeItems = Array.from(itemsRef.current.values()).filter(
        (it) => it.scope === currentTopScope && !it.disabled
      );

      const candidate = findCandidateInDirection(
        currentItem,
        scopeItems,
        direction,
        currentRegion,
        regionsRef.current
      );

      if (candidate) {
        setFocus(candidate.id, { reason: 'navigation' });
        return true;
      }

      return false;
    },
    [currentTopScope, getFocusedItem, setFocus]
  );

  // Confirm handler
  const confirm = useCallback((): boolean => {
    const currentItem = getFocusedItem();
    if (!currentItem) return false;

    const callbacks = currentItem.getCallbacks();
    if (callbacks.onConfirm) {
      callbacks.onConfirm();
      return true;
    }
    return false;
  }, [getFocusedItem]);

  // Hook into InputRouter semantic actions for the current top scope
  useAction('move', (dir: Direction) => {
    move(dir);
  }, { scope: currentTopScope });

  useAction('confirm', () => {
    confirm();
  }, { scope: currentTopScope });

  // Register an item
  const registerItem = useCallback(
    (item: FocusItem) => {
      itemsRef.current.set(item.id, item);

      // Rule 1: Exactly one focused element per screen.
      // If current focus belongs to an inactive scope or nothing is focused:
      const currentItem = currentFocusedIdRef.current
        ? itemsRef.current.get(currentFocusedIdRef.current)
        : null;
      const isCurrentInInactiveScope =
        !currentItem || currentItem.scope !== activeScopeRef.current;

      if (
        isCurrentInInactiveScope &&
        item.scope === activeScopeRef.current &&
        !item.disabled
      ) {
        const rememberedId = scopeMemoryRef.current.get(item.scope);
        if (rememberedId === item.id) {
          setFocus(item.id, { reason: 'memory' });
        } else if (!rememberedId && item.autoFocus) {
          setFocus(item.id, { reason: 'initial' });
        } else if (!rememberedId && item.isPrimary) {
          setFocus(item.id, { reason: 'initial' });
        } else if (!rememberedId) {
          setFocus(item.id, { reason: 'initial' });
        }
      } else if (
        item.autoFocus &&
        currentFocusedIdRef.current &&
        item.scope === activeScopeRef.current &&
        !item.disabled
      ) {
        if (currentItem && !currentItem.autoFocus) {
          setFocus(item.id, { reason: 'initial' });
        }
      }

      return () => {
        const wasCurrent = currentFocusedIdRef.current === item.id;
        const lastRect = item.node ? item.node.getBoundingClientRect() : (item.lastRect ?? null);
        itemsRef.current.delete(item.id);

        // Rule 5: Focus is never lost.
        // When the focused item disappears, move focus to the nearest remaining item,
        // or to the screen's primary action if the list is empty.
        if (wasCurrent) {
          const remainingScopeItems = Array.from(itemsRef.current.values()).filter(
            (it) => it.scope === activeScopeRef.current && !it.disabled && (it.node || it.lastRect)
          );

          if (remainingScopeItems.length > 0) {
            // 1. Try to find nearest neighbor in same region
            const sameRegion = item.regionId
              ? remainingScopeItems.filter((it) => it.regionId === item.regionId)
              : [];

            let next: FocusItem | null = null;
            if (sameRegion.length > 0 && lastRect) {
              next = findNearestCandidate(lastRect, sameRegion);
            }

            // 2. Fall back to primary action or nearest across scope
            if (!next) {
              const primary = remainingScopeItems.find((it) => it.isPrimary);
              if (primary) {
                next = primary;
              } else if (lastRect) {
                next = findNearestCandidate(lastRect, remainingScopeItems);
              } else {
                next = remainingScopeItems[0];
              }
            }

            if (next) {
              setFocus(next.id, { reason: 'fallback' });
            } else {
              currentFocusedIdRef.current = null;
              setCurrentFocusedId(null);
            }
          } else {
            currentFocusedIdRef.current = null;
            setCurrentFocusedId(null);
          }
        }
      };
    },
    [setFocus]
  );

  const updateItem = useCallback((id: string, partial: Partial<FocusItem>) => {
    const existing = itemsRef.current.get(id);
    if (existing) {
      const updated = { ...existing, ...partial };
      itemsRef.current.set(id, updated);

      if (
        updated.scope === activeScopeRef.current &&
        !updated.disabled &&
        (!currentFocusedIdRef.current ||
          itemsRef.current.get(currentFocusedIdRef.current)?.scope !== activeScopeRef.current)
      ) {
        if (updated.autoFocus || updated.isPrimary || !currentFocusedIdRef.current) {
          setFocus(id, { reason: 'initial' });
        }
      }
    }
  }, [setFocus]);

  const registerRegion = useCallback((region: FocusRegionConfig) => {
    regionsRef.current.set(region.id, region);
    return () => {
      regionsRef.current.delete(region.id);
    };
  }, []);

  const updateRegion = useCallback((id: string, partial: Partial<FocusRegionConfig>) => {
    const existing = regionsRef.current.get(id);
    if (existing) {
      regionsRef.current.set(id, { ...existing, ...partial });
    }
  }, []);

  const contextValue: FocusContextValue = {
    currentFocusedId,
    focusedScope: currentTopScope,
    showFocusRing,
    registerItem,
    updateItem,
    registerRegion,
    updateRegion,
    setFocus,
    move,
    confirm,
    getFocusedItem,
    getRegion,
  };

  if (typeof window !== 'undefined') {
    (window as any).__focusManager = contextValue;
  }

  return (
    <FocusContext.Provider value={contextValue}>
      {children}
    </FocusContext.Provider>
  );
}
