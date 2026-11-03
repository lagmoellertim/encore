import React from 'react';
import { ShellProvider, Shell } from './shell';

/**
 * Root application component.
 * Reduced to providers + shell; all routing state machines and screen flows
 * live inside the shell subsystem.
 */
export function App() {
  return (
    <ShellProvider>
      <Shell />
    </ShellProvider>
  );
}

export default App;
