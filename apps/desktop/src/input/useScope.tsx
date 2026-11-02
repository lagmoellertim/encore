import { useContext, useEffect, type ReactNode } from 'react';
import { ScopeContext, useInputRouterContext } from './context';

/**
 * Pushes a scope onto the input router scope stack while mounted.
 * When an overlay scope is on top of the stack, only actions registered
 * for that scope will execute (capturing all inputs).
 */
export function useScope(name: string, active: boolean = true) {
  const { pushScope, popScope } = useInputRouterContext();

  useEffect(() => {
    if (!active) return;
    pushScope(name);
    return () => {
      popScope(name);
    };
  }, [name, active, pushScope, popScope]);
}

/**
 * Component to scope all nested action registrations to a specific scope.
 */
export function ScopeProvider({ name, children }: { name: string; children: ReactNode }) {
  useScope(name, true);
  return <ScopeContext.Provider value={name}>{children}</ScopeContext.Provider>;
}

export function useCurrentScope(): string {
  return useContext(ScopeContext);
}
