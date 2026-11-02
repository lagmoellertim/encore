import React, { Component, ErrorInfo, ReactNode } from 'react';
import ReactDOM from 'react-dom/client';
import '@wdio/tauri-plugin';
import App from './App';
import './index.css';
import { InputDeviceProvider } from './design-system';
import Gallery from './design-system/Gallery';

// Dev-only: `?ah-gallery` shows the After Hours component gallery instead of the app.
const showGallery = import.meta.env.DEV && new URLSearchParams(window.location.search).has('ah-gallery');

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
    console.error('Uncaught error in AuraKaraoke UI:', error, errorInfo);
  }

  public render() {
    if (this.state.hasError) {
      return (
        <div style={{ padding: '40px', color: '#ff6b6b', background: '#0b0d14', height: '100vh', fontFamily: 'monospace' }}>
          <h1 style={{ fontSize: '24px', fontWeight: 'bold' }}>AuraKaraoke Startup Error</h1>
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

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <RootErrorBoundary>
      <InputDeviceProvider>
        {showGallery ? <Gallery /> : <App />}
      </InputDeviceProvider>
    </RootErrorBoundary>
  </React.StrictMode>
);
