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
  (window as any).__events = events;
  (window as any).__commands = commands;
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
        return String(arg);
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
  const reason = event.reason;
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
        <div style={{ padding: '40px', color: '#ff6b6b', background: '#0b0d14', height: '100vh', fontFamily: 'monospace' }}>
          <h1 style={{ fontSize: '24px', fontWeight: 'bold' }}>Encore Startup Error</h1>
          <p style={{ marginTop: '10px', color: '#ccc' }}>An error occurred while loading the UI:</p>
          <pre style={{ background: '#131722', padding: '16px', borderRadius: '8px', marginTop: '16px', overflow: 'auto', border: '1px solid #232a40' }}>
            {this.state.error?.toString()}
            {'\n'}
            {this.state.error?.stack}
          </pre>
          <button
            onClick={() => window.location.reload()}
            style={{ marginTop: '20px', padding: '10px 20px', background: '#8b5cf6', color: 'white', border: 'none', borderRadius: '8px', cursor: 'pointer', fontWeight: 'bold' }}
          >
            Reload UI
          </button>
        </div>
      );
    }

    return this.props.children;
  }
}

// `?workbench` shows the prototype workbench. So does any address in a plain browser (no Tauri backend,
// so the app itself can't run), unless it asks for the gallery. Dev builds only: the dynamic import sits
// behind import.meta.env.DEV, so the release bundle has no workbench module (scripts/check-release.ts checks).
const showWorkbench = (() => {
  if (!import.meta.env.DEV) return false;
  const params = new URLSearchParams(window.location.search);
  if (params.has('workbench')) return true;
  const inTauri = '__TAURI_INTERNALS__' in window;
  return !inTauri && !params.has('focus-test');
})();

const LazyWorkbench = import.meta.env.DEV ? React.lazy(() => import('./workbench/Workbench')) : null;

function Root() {
  if (showWorkbench && LazyWorkbench) {
    return (
      <React.Suspense fallback={null}>
        <LazyWorkbench />
      </React.Suspense>
    );
  }
  return <AppRoot />;
}

function AppRoot() {
  // The focus contract test page (dev harness: `?focus-test`, or window.__setShowGallery(true) as the tests call it).
  const [testPage, setTestPage] = useState(() => new URLSearchParams(window.location.search).has('focus-test'));
  useEffect(() => {
    (window as any).__setShowGallery = setTestPage;
    (window as any).__setGalleryMode = (mode: string) => setTestPage(mode === 'focus');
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
      <Root />
    </RootErrorBoundary>
  </React.StrictMode>
);
