import React, { Component, ErrorInfo, ReactNode, useEffect, useState } from 'react';
import ReactDOM from 'react-dom/client';
import '@wdio/tauri-plugin';
import { isTauri } from '@tauri-apps/api/core';
import App from './App';
import './index.css';
import { InputRouter } from './input';
import { FocusProvider } from './focus';
import { FocusContractTest } from './focus/FocusContractTest';
import { commands, events } from './ipc';
import { getMediaUrlSync } from './services/api';
import { setMediaUrlResolver } from './lib/mediaUrl';

setMediaUrlResolver(getMediaUrlSync);

// Esc is the game's Back key. An Esc the page leaves unhandled reaches the window, and macOS leaves native fullscreen
// on it, so mark every Esc as handled before anything else sees it. Registered here, before React renders, so it runs
// ahead of every other listener (overlays catch Esc in the capture phase too); it doesn't stop the event, so every
// Back handler still gets it.
if (isTauri()) {
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key === 'Escape') e.preventDefault();
    },
    true
  );
}

if (typeof window !== 'undefined') {
  window.__events = events;
  window.__commands = commands;
}

// Webview console and error forwarding to backend stderr
let isForwarding = false;

function formatConsoleArgs(args: unknown[]): { message: string; stack?: string } {
  let stack: string | undefined;
  const parts = args.map((arg) => {
    if (arg instanceof Error) {
      if (!stack && arg.stack) {
        stack = arg.stack;
      }
      return `${arg.name}: ${arg.message}`;
    }
    if (typeof arg === 'object' && arg !== null) {
      try {
        return JSON.stringify(arg);
      } catch {
        return '[unserializable object]';
      }
    }
    return String(arg);
  });
  return { message: parts.join(' '), stack };
}

function forwardToBackend(level: string, message: string, stack?: string) {
  if (!isTauri() || !import.meta.env.DEV || isForwarding) return;
  isForwarding = true;
  import('./ipc/debug_bindings')
    .then(({ debugCommands }) => debugCommands.debugConsole(level, message, stack || null))
    .catch(() => {})
    .finally(() => {
      isForwarding = false;
    });
}

/* eslint-disable no-console -- Intercepts console.log and console.info to forward webview logs to the Rust backend. */
const origLog = console.log.bind(console);
const origInfo = console.info.bind(console);
const origWarn = console.warn.bind(console);
const origError = console.error.bind(console);

console.log = (...args: unknown[]) => {
  origLog(...args);
  const { message, stack } = formatConsoleArgs(args);
  forwardToBackend('info', message, stack);
};

console.info = (...args: unknown[]) => {
  origInfo(...args);
  const { message, stack } = formatConsoleArgs(args);
  forwardToBackend('info', message, stack);
};
/* eslint-enable no-console */

console.warn = (...args: unknown[]) => {
  origWarn(...args);
  const { message, stack } = formatConsoleArgs(args);
  forwardToBackend('warn', message, stack);
};

console.error = (...args: unknown[]) => {
  origError(...args);
  const { message, stack } = formatConsoleArgs(args);
  forwardToBackend('error', message, stack);
};

window.addEventListener('error', (event) => {
  const stack = event.error instanceof Error ? event.error.stack : undefined;
  forwardToBackend('error', event.message || 'Uncaught Error', stack);
});

window.addEventListener('unhandledrejection', (event) => {
  const reason: unknown = event.reason;
  const stack = reason instanceof Error ? reason.stack : undefined;
  const message = reason instanceof Error ? reason.message : String(reason);
  forwardToBackend('error', `Unhandled Promise Rejection: ${message}`, stack);
});

interface Props {
  children: ReactNode;
}

interface State {
  hasError: boolean;
  error: Error | null;
}

class RootErrorBoundary extends Component<Props, State> {
  public state: State = {
    hasError: false,
    error: null,
  };

  public static getDerivedStateFromError(error: Error): State {
    return { hasError: true, error };
  }

  public componentDidCatch(error: Error, errorInfo: ErrorInfo) {
    console.error('Uncaught error in Encore UI:', error, errorInfo);
  }

  public render() {
    if (this.state.hasError) {
      return (
        <div
          style={{ padding: '40px', color: '#ff6b6b', background: '#0b0d14', height: '100vh', fontFamily: 'monospace' }}
        >
          <h1 style={{ fontSize: '24px', fontWeight: 'bold' }}>Encore Startup Error</h1>
          <p style={{ marginTop: '10px', color: '#ccc' }}>An error occurred while loading the UI:</p>
          <pre
            style={{
              background: '#131722',
              padding: '16px',
              borderRadius: '8px',
              marginTop: '16px',
              overflow: 'auto',
              border: '1px solid #232a40',
            }}
          >
            {this.state.error?.toString()}
            {'\n'}
            {this.state.error?.stack}
          </pre>
          <button
            onClick={() => window.location.reload()}
            style={{
              marginTop: '20px',
              padding: '10px 20px',
              background: '#8b5cf6',
              color: 'white',
              border: 'none',
              borderRadius: '8px',
              cursor: 'pointer',
              fontWeight: 'bold',
            }}
          >
            Reload UI
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}

function AppRoot() {
  // The focus contract test page (dev harness: `?focus-test`, or window.__setShowGallery(true) as the tests call it).
  const [testPage, setTestPage] = useState(() => new URLSearchParams(window.location.search).has('focus-test'));
  useEffect(() => {
    window.__setShowGallery = setTestPage;
    window.__setGalleryMode = (mode: string) => setTestPage(mode === 'focus');
  }, []);

  return (
    <InputRouter>
      <FocusProvider>{testPage ? <FocusContractTest /> : <App />}</FocusProvider>
    </InputRouter>
  );
}

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <RootErrorBoundary>
      <AppRoot />
    </RootErrorBoundary>
  </React.StrictMode>
);
