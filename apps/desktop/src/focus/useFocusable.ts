import { useCallback, useContext, useEffect, useId, useRef } from 'react';
import { InputRouterContext } from '../input/context';
import { useCurrentScope } from '../input/useScope';
import { useCurrentRegion, useFocusManager } from './FocusContext';
import type { UseFocusableOptions, UseFocusableReturn } from './types';

export function useFocusable<T extends HTMLElement = HTMLElement>(
  options: UseFocusableOptions
): UseFocusableReturn<T> {
  const autoId = useId();
  const id = options.id || autoId;

  const {
    regionId: explicitRegionId,
    scope: explicitScope,
    onConfirm,
    onFocus,
    onBlur,
    onArrowLeft,
    onArrowRight,
    onArrowUp,
    onArrowDown,
    onMove,
    disabled = false,
    isPrimary = false,
    autoFocus = false,
  } = options;

  const contextRegion = useCurrentRegion();
  const regionId = explicitRegionId ?? contextRegion?.id;
  const contextScope = useCurrentScope();
  const scope = explicitScope ?? contextRegion?.scope ?? contextScope ?? 'screen';

  const { currentFocusedId, registerItem, updateItem, setFocus } = useFocusManager();
  const inputEnabled = useContext(InputRouterContext)?.enabled !== false;
  const isFocused = currentFocusedId === id;
  const domRef = useRef<T | null>(null);

  // Keep latest callbacks in ref to avoid re-registering on every render
  const callbacksRef = useRef({
    onConfirm,
    onFocus,
    onBlur,
    onArrowLeft,
    onArrowRight,
    onArrowUp,
    onArrowDown,
    onMove,
  });
  callbacksRef.current = {
    onConfirm,
    onFocus,
    onBlur,
    onArrowLeft,
    onArrowRight,
    onArrowUp,
    onArrowDown,
    onMove,
  };

  // Register item with FocusManager
  useEffect(() => {
    return registerItem({
      id,
      regionId,
      scope,
      node: domRef.current,
      disabled,
      isPrimary,
      autoFocus,
      getCallbacks: () => callbacksRef.current,
    });
  }, [id, regionId, scope, disabled, isPrimary, autoFocus, registerItem]);

  // Keep node reference updated in focus manager
  useEffect(() => {
    if (domRef.current) {
      updateItem(id, { node: domRef.current });
    }
  }, [id, updateItem]);

  // Sync DOM attributes (data-focus-id and data-focused)
  const attachRef = useCallback(
    (node: T | null) => {
      domRef.current = node;
      updateItem(id, { node });
      if (node) {
        node.setAttribute('data-focus-id', id);
        if (isFocused) {
          node.setAttribute('data-focused', 'true');
        } else {
          node.removeAttribute('data-focused');
        }
      }
    },
    [id, isFocused, updateItem]
  );

  useEffect(() => {
    const node = domRef.current;
    if (node) {
      node.setAttribute('data-focus-id', id);
      if (isFocused) {
        node.setAttribute('data-focused', 'true');
      } else {
        node.removeAttribute('data-focused');
      }
    }
  }, [id, isFocused]);

  const focusSelf = useCallback(() => {
    setFocus(id);
  }, [id, setFocus]);

  // Rule 6: Mouse hover moves logical focus without scrolling or drawing lime ring
  const handleMouseEnter = useCallback(() => {
    if (!inputEnabled) return;
    if (typeof document !== 'undefined') {
      document.documentElement.setAttribute('data-input-device', 'mouse');
    }
    setFocus(id, { fromMouse: true, preventScroll: true });
  }, [id, setFocus, inputEnabled]);

  const handleClick = useCallback(() => {
    if (!inputEnabled) return;
    setFocus(id);
    callbacksRef.current.onConfirm?.();
  }, [id, setFocus, inputEnabled]);

  return {
    ref: attachRef,
    focused: isFocused,
    focusSelf,
    focusProps: {
      'data-focus-id': id,
      'data-focused': isFocused ? ('true' as const) : undefined,
      tabIndex: -1,
      onMouseEnter: handleMouseEnter,
      onMouseOver: handleMouseEnter,
      onClick: handleClick,
    },
  };
}
