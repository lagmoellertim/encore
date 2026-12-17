import React, {
  createContext,
  useContext,
  useReducer,
  useState,
  useEffect,
  useLayoutEffect,
  useRef,
  useCallback,
  type ReactNode,
} from 'react';
import type {
  ShellState,
  ScreenRoute,
  ScreenName,
  OverlayId,
  ToastItem,
  TabRoute,
  SingSetup,
  ResultsData,
} from './types';
import { shellReducer, INITIAL_SHELL_STATE } from './stateMachine';
import type { Song, SongSummary, MicConfig, Mic, MicStatus } from '../types';
import {
  fetchSongLibrary,
  micsList,
  micAdd,
  listenMicsChanged,
  listenSongAdded,
  loadSongDetails,
  singSessionStart,
  singSessionFinish,
  updatesStatus,
  aboutInfo,
  listenUpdateStatus,
} from '../services/api';
import type { UpdateStatus } from '../ipc';

/** Settings › About, where the Updates row is (useSettingsFocus's ABOUT_SECTION). */
const ABOUT_SECTION_INDEX = 6;
import { events } from '../ipc/bindings';
import { startDownloadsStore, onDownloadFailed, getDownloadJobs, subscribeDownloads } from './downloads';
import { micHex, meterLevel, MIC_COLORS } from '../design-system/lib';
import { isMicColor, micColorName } from '../design-system/encore/mics';
import { makeDebugRound } from '../components/results/resultsDebug';

/** A mic in a toast: "Pink mic" (a mic is known by its colour), or "A mic" without one. */
const micLabel = (color: string | undefined) => (isMicColor(color) ? `${micColorName(color)} mic` : 'A mic');

const DEFAULT_MICS: MicConfig[] = [
  {
    id: 'mic-1',
    name: 'Microphone 1',
    deviceId: '',
    deviceName: 'Default Interface',
    channel: 1,
    color: '#06B6D4',
    gain: 2.5,
  },
  {
    id: 'mic-2',
    name: 'Microphone 2',
    deviceId: '',
    deviceName: 'Default Interface',
    channel: 2,
    color: '#EC4899',
    gain: 2.5,
  },
];

export interface ShellContextValue {
  state: ShellState;
  route: ScreenRoute;
  currentScreen: ScreenName;
  overlays: OverlayId[];
  topOverlay: OverlayId | null;
  toasts: ToastItem[];

  // Navigation
  openTab: (
    tab: TabRoute,
    options?: { tab?: 'discover' | 'downloads'; section?: string | number; shelf?: string; eventId?: string }
  ) => void;
  openGetReady: (songId: string, summary?: SongSummary, song?: Song, from?: 'library' | 'search') => void;
  startSinging: (setup: SingSetup) => void;
  finishSinging: (data: ResultsData) => void;
  exitSinging: () => void;
  singAgain: (setup?: SingSetup) => void;
  back: () => void;

  // Overlays
  pushOverlay: (overlay: OverlayId) => void;
  popOverlay: () => void;
  closeAllOverlays: () => void;

  // Toasts
  addToast: (
    message: string,
    options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number; onClick?: () => void }
  ) => string;
  removeToast: (id: string) => void;

  // Mics & Library
  configuredMics: Mic[];
  micLevels: Record<number, number>;
  mics: MicConfig[];
  setMics: React.Dispatch<React.SetStateAction<MicConfig[]>>;
  songs: SongSummary[];
  /** The library has been read once. Until then `songs` is empty because it is still loading, not because there are none. */
  songsLoaded: boolean;
  loadSongs: () => Promise<void>;
}

const ShellContext = createContext<ShellContextValue | null>(null);

export function ShellProvider({ children }: { children: ReactNode }) {
  const [state, dispatch] = useReducer(shellReducer, INITIAL_SHELL_STATE);

  // Raw configured mics from Rust registry (includes MicStatus)
  const [configuredMics, setConfiguredMics] = useState<Mic[]>([]);
  const prevMicStatusRef = useRef<Record<number, MicStatus>>({});
  const isFirstMicsSync = useRef<boolean>(true);

  // Passive live levels from mic_levels event
  const [micLevels, setMicLevels] = useState<Record<number, number>>({});
  const lastLevelsTimeRef = useRef<number>(0);

  // Mics state synchronized from Rust registry
  const [mics, setMics] = useState<MicConfig[]>(DEFAULT_MICS);

  // Songs library state
  const [songs, setSongs] = useState<SongSummary[]>([]);
  const [songsLoaded, setSongsLoaded] = useState(false);

  const loadSongs = useCallback(async () => {
    try {
      const list = await fetchSongLibrary();
      setSongs(list);
    } catch (e) {
      console.error('Failed to load songs:', e);
    } finally {
      setSongsLoaded(true);
    }
  }, []);

  useEffect(() => {
    void loadSongs();
    const unlistenPromise = events.libraryScanProgress.listen((e) => {
      if (e.payload.done) {
        void loadSongs();
      }
    });
    return () => {
      void unlistenPromise.then((unlisten) => unlisten());
    };
  }, [loadSongs]);

  // Sync mics with Rust registry
  const currentScreenRef = useRef(state.route.screen);
  currentScreenRef.current = state.route.screen;
  const syncMicsRef = useRef<(mics: Mic[]) => void>(() => {});

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    const syncMics = (rustMics: Mic[]) => {
      setConfiguredMics(rustMics || []);

      if (rustMics && rustMics.length > 0) {
        const mapped = rustMics.map((m) => ({
          id: `mic-${m.number}`,
          name: `Microphone ${m.number}`,
          deviceId: m.device_id,
          deviceName: m.device_name,
          channel: m.channel,
          color: m.color.startsWith('#') ? m.color : micHex(m.color),
          gain: m.gain,
        }));
        setMics(mapped);

        // Check for mic status transitions outside sing
        if (!isFirstMicsSync.current && currentScreenRef.current !== 'sing') {
          for (const m of rustMics) {
            const prev = prevMicStatusRef.current[m.number];
            if (prev === 'connected' && m.status === 'missing') {
              // The mic by its colour, as on Get Ready ("Pink mic disconnected").
              addToast(`${micLabel(m.color)} disconnected`, { type: 'warning' });
            } else if (prev === 'missing' && m.status === 'connected') {
              addToast(`${micLabel(m.color)} is back`, { type: 'success' });
            }
          }
        }
        isFirstMicsSync.current = false;
        const nextStatus: Record<number, MicStatus> = {};
        for (const m of rustMics) {
          nextStatus[m.number] = m.status;
        }
        prevMicStatusRef.current = nextStatus;
      }
    };
    syncMicsRef.current = syncMics;

    micsList().then(syncMics).catch(console.warn);

    listenMicsChanged((event) => {
      syncMics(event.mics);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  // Re-sync mics list on screen change without unlistening
  useEffect(() => {
    micsList()
      .then((list) => syncMicsRef.current(list))
      .catch(console.warn);
  }, [state.route.screen]);

  // Passive mic levels listener (never takes its own lease)
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    events.micLevels
      .listen((e) => {
        lastLevelsTimeRef.current = Date.now();
        const map: Record<number, number> = {};
        for (const item of e.payload) {
          if (item.number != null) {
            map[item.number] = meterLevel(item.rms);
          }
        }
        setMicLevels(map);
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    // If no levels arrive for 600ms (screen ended lease), clear levels
    const interval = setInterval(() => {
      if (Date.now() - lastLevelsTimeRef.current > 600) {
        setMicLevels({});
      }
    }, 300);

    return () => {
      if (unlisten) unlisten();
      clearInterval(interval);
    };
  }, []);

  // Expose test helpers for dev-harness and automated tests
  useEffect(() => {
    window.__setConfiguredMics = (newMics: Mic[]) => {
      setConfiguredMics(newMics);
    };
    window.__setMicLevels = (newLevels: Record<number, number>) => {
      setMicLevels(newLevels);
    };
    window.__setMics = async (newMics: MicConfig[]) => {
      setMics(newMics);
      const existing = await micsList().catch(() => []);
      for (const mic of newMics) {
        const match = existing.find((m) => m.device_id === mic.deviceId && m.channel === mic.channel);
        if (!match) {
          try {
            const colorKey = MIC_COLORS.find((c) => c === mic.color) || null;
            await micAdd(mic.deviceId, mic.channel, colorKey);
          } catch (e) {
            console.warn('Failed to add mic to registry from __setMics:', e);
          }
        }
      }
    };
  }, []);

  // Navigation action creators
  const openTab = useCallback(
    (
      tab: TabRoute,
      options?: { tab?: 'discover' | 'downloads'; section?: string | number; shelf?: string; eventId?: string }
    ) => {
      dispatch({
        type: 'NAVIGATE',
        transition: {
          type: 'SWITCH_TAB',
          tab,
          tabOption: options?.tab,
          section: options?.section,
          shelf: options?.shelf,
          eventId: options?.eventId,
        },
      });
    },
    []
  );

  const openGetReady = useCallback(
    (songId: string, summary?: SongSummary, song?: Song, from?: 'library' | 'search') => {
      dispatch({
        type: 'NAVIGATE',
        transition: { type: 'OPEN_GET_READY', songId, summary, song, from },
      });
    },
    []
  );

  const startSinging = useCallback((setup: SingSetup) => {
    dispatch({ type: 'NAVIGATE', transition: { type: 'START_SINGING', setup } });
  }, []);

  const finishSinging = useCallback((data: ResultsData) => {
    dispatch({ type: 'NAVIGATE', transition: { type: 'FINISH_SINGING', data } });
  }, []);

  const exitSinging = useCallback(() => {
    dispatch({ type: 'NAVIGATE', transition: { type: 'EXIT_SINGING' } });
  }, []);

  const singAgain = useCallback(
    (setup?: SingSetup) => {
      if (setup) {
        startSinging(setup);
      } else {
        dispatch({ type: 'NAVIGATE', transition: { type: 'SING_AGAIN' } });
      }
    },
    [startSinging]
  );

  const back = useCallback(() => {
    dispatch({ type: 'BACK' });
  }, []);

  const pushOverlay = useCallback((overlay: OverlayId) => {
    dispatch({ type: 'PUSH_OVERLAY', overlay });
  }, []);

  const popOverlay = useCallback(() => {
    dispatch({ type: 'POP_OVERLAY' });
  }, []);

  const closeAllOverlays = useCallback(() => {
    dispatch({ type: 'CLOSE_ALL_OVERLAYS' });
  }, []);

  const heldToastsRef = useRef<
    Array<{
      message: string;
      options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number; onClick?: () => void };
    }>
  >([]);
  const prevScreenRef = useRef<ScreenName>(state.route.screen);

  const addToast = useCallback(
    (
      message: string,
      options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number; onClick?: () => void }
    ) => {
      // Suppress toasts during Sing; hold them to flush on Results / Library
      if (state.route.screen === 'sing') {
        heldToastsRef.current.push({ message, options });
        return `held-${Date.now()}`;
      }

      const id = `toast-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      dispatch({
        type: 'ADD_TOAST',
        toast: {
          id,
          message,
          type: options?.type ?? 'info',
          durationMs: options?.durationMs ?? 4000,
          onClick: options?.onClick,
        },
      });
      return id;
    },
    [state.route.screen]
  );

  // Listen to songs added through downloads
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listenSongAdded((e) => {
      // Opens nothing (doc-33 part 9, "Toasts").
      addToast(`Song added: ${e.title}`, { type: 'success' });
      loadSongs().catch(console.warn);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [addToast, openTab, loadSongs]);

  // A new version of Encore: one toast per version per launch (Rust checks at launch and every hour).
  // During Sing it is held like every toast, and shown once the song is over.
  const announcedUpdateRef = useRef<string | null>(null);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let live = true;
    const announce = (status: UpdateStatus) => {
      if (status.state.state !== 'available') return;
      const { version } = status.state;
      if (announcedUpdateRef.current === version) return;
      announcedUpdateRef.current = version;
      const text =
        status.install.kind === 'self_update' || status.install.kind === 'managed'
          ? `Encore ${version} is ready to install in Settings`
          : `Encore ${version} is out. Details in Settings`;
      addToast(text, {
        type: 'info',
        durationMs: 8000,
        onClick: () => openTab('settings', { section: ABOUT_SECTION_INDEX }),
      });
    };
    updatesStatus().then(announce).catch(console.warn);
    listenUpdateStatus(announce)
      .then((fn) => {
        if (live) unlisten = fn;
        else fn();
      })
      .catch(console.warn);
    return () => {
      live = false;
      if (unlisten) unlisten();
    };
  }, [addToast, openTab]);

  // Encore was just updated: once per launch, a toast that opens What's new (Settings › About) on a click.
  useEffect(() => {
    let live = true;
    aboutInfo()
      .then((info) => {
        if (!live || !info.updated_from) return;
        addToast(`Encore is updated to ${info.version}. See what's new`, {
          type: 'info',
          durationMs: 8000,
          onClick: () => openTab('settings', { section: 'whats-new' }),
        });
      })
      .catch(console.warn);
    return () => {
      live = false;
    };
  }, [addToast, openTab]);

  // The app-wide downloads store, started once; a job that turns failed toasts and opens the Downloads shelf
  useEffect(() => {
    void startDownloadsStore();
    // For the dev harness: the store's jobs, read from the console.
    window.__downloads = { jobs: getDownloadJobs, subscribe: subscribeDownloads };
  }, []);

  useEffect(
    () =>
      onDownloadFailed((job) => {
        addToast(`Couldn't get ${job.song.title}`, {
          type: 'error',
          onClick: () => openTab('library', { shelf: 'downloads' }),
        });
      }),
    [addToast, openTab]
  );

  // When leaving Sing, flush held toasts
  useEffect(() => {
    if (prevScreenRef.current === 'sing' && state.route.screen !== 'sing') {
      const held = heldToastsRef.current;
      heldToastsRef.current = [];
      if (held.length > 0) {
        // Merge toasts by message kind
        const counts: Record<string, { count: number; original: (typeof held)[0] }> = {};
        for (const t of held) {
          const key = t.message;
          if (!counts[key]) counts[key] = { count: 0, original: t };
          counts[key].count++;
        }
        for (const { count, original } of Object.values(counts)) {
          let msg = original.message;
          if (count > 1) {
            if (msg.toLowerCase().includes('song added')) {
              msg = `${count} songs added`;
            } else {
              msg = `${msg} (${count}×)`;
            }
          }
          addToast(msg, original.options);
        }
      }
    }
    prevScreenRef.current = state.route.screen;
  }, [state.route.screen, addToast]);

  const removeToast = useCallback((id: string) => {
    dispatch({ type: 'REMOVE_TOAST', id });
  }, []);

  const topOverlay = state.overlays.length > 0 ? state.overlays[state.overlays.length - 1] : null;

  // The hidden debug end screen: Ctrl+Shift+E shows Results for a made-up round on a random song (not while
  // singing), Ctrl+Alt+Shift+E one with twelve singers. Pressed again on Results, it makes another round.
  const songsRef = useRef(songs);
  songsRef.current = songs;
  const screenRef = useRef(state.route.screen);
  screenRef.current = state.route.screen;
  useEffect(() => {
    const show = async (singers?: number) => {
      const list = songsRef.current.length ? songsRef.current : await fetchSongLibrary().catch(() => []);
      if (!list.length) return;
      const summary = list[Math.floor(Math.random() * list.length)];
      const round = makeDebugRound(summary, Date.now(), singers);
      dispatch({
        type: 'NAVIGATE',
        transition: {
          type: 'SHOW_DEBUG_RESULTS',
          data: {
            resultId: round.session.id,
            songId: summary.id,
            results: { resultId: round.session.id },
            summary,
            progress: round.progress,
            debug: { session: round.session, colors: round.colors },
          },
        },
      });
    };
    const onKey = (e: KeyboardEvent) => {
      if (!(e.ctrlKey && e.shiftKey && e.code === 'KeyE') || e.repeat) return;
      e.preventDefault();
      if (screenRef.current !== 'sing') void show(e.altKey ? 12 : undefined);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const value: ShellContextValue = {
    state,
    route: state.route,
    currentScreen: state.route.screen,
    overlays: state.overlays,
    topOverlay,
    toasts: state.toasts,

    openTab,
    openGetReady,
    startSinging,
    finishSinging,
    exitSinging,
    singAgain,
    back,

    pushOverlay,
    popOverlay,
    closeAllOverlays,

    addToast,
    removeToast,

    configuredMics,
    micLevels,
    mics,
    setMics,
    songs,
    songsLoaded,
    loadSongs,
  };

  useLayoutEffect(() => {
    window.__shell = value;
    window.__simulateSongPlayed = async (song: SongSummary) => {
      const songData = await loadSongDetails(song.path).catch(() => null);
      if (songData) {
        await singSessionStart(song.id, songData, 0, []);
        await singSessionFinish();
      }
    };
  }, [value]);

  return <ShellContext.Provider value={value}>{children}</ShellContext.Provider>;
}

export function useShell(): ShellContextValue {
  const ctx = useContext(ShellContext);
  if (!ctx) {
    throw new Error('useShell must be used within a ShellProvider');
  }
  return ctx;
}
