import { useContext, useEffect, useRef } from 'react';
import { useInputRouterContext, ScopeContext } from './context';
import type { Action, ActionHandler, ActionOptions } from './types';

/**
 * Register a semantic action handler on the input router.
 * Only triggers if the handler's scope is currently on top of the scope stack.
 */
export function useAction<A extends Action>(action: A, handler: ActionHandler<A>, options?: ActionOptions) {
  const { registerAction } = useInputRouterContext();
  const contextScope = useContext(ScopeContext);
  const scope = options?.scope ?? contextScope;
  const enabled = options?.enabled !== false;
  const suppressSound = options?.suppressSound ?? false;

  const handlerRef = useRef(handler);
  handlerRef.current = handler;

  useEffect(() => {
    if (!enabled) return;

    const wrappedHandler = ((arg?: unknown) => {
      (handlerRef.current as (arg?: unknown) => void)(arg);
    }) as ActionHandler;

    return registerAction(action, wrappedHandler, {
      scope,
      enabled,
      suppressSound,
    });
  }, [action, scope, enabled, suppressSound, registerAction]);
}

/**
 * Convenience hook to register multiple semantic actions simultaneously.
 */
export function useActions(handlers: Partial<{ [A in Action]: ActionHandler<A> }>, options?: ActionOptions) {
  const { registerAction } = useInputRouterContext();
  const contextScope = useContext(ScopeContext);
  const scope = options?.scope ?? contextScope;
  const enabled = options?.enabled !== false;
  const suppressSound = options?.suppressSound ?? false;

  const handlersRef = useRef(handlers);
  handlersRef.current = handlers;

  useEffect(() => {
    if (!enabled) return;

    const unregisters: Array<() => void> = [];

    (Object.keys(handlersRef.current) as Action[]).forEach((action) => {
      const wrappedHandler = ((arg?: unknown) => {
        const fn = handlersRef.current[action];
        if (fn) {
          (fn as (arg?: unknown) => void)(arg);
        }
      }) as ActionHandler;

      unregisters.push(
        registerAction(action, wrappedHandler, {
          scope,
          enabled,
          suppressSound,
        })
      );
    });

    return () => {
      unregisters.forEach((unreg) => unreg());
    };
  }, [scope, enabled, suppressSound, registerAction]);
}
