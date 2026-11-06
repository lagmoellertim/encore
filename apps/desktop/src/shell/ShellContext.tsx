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
import type {
  Song,
  SongSummary,
  PitchResult,
  PlayerConfig,
  MicConfig,
  ActiveSinger,
  Mic,
  MicStatus,
} from '../types';
import {
  fetchSongLibrary,
  startIndividualMic,
  stopAllMics,
  micsList,
  micAdd,
  listenMicsChanged,
  loadSongDetails,
  singSessionStart,
  singSessionFinish,
} from '../services/api';
import { events } from '../ipc/bindings';
import { micHex, MIC_COLORS, type MicColor } from '../design-system';

const DEFAULT_MICS: MicConfig[] = [
  { id: 'mic-1', name: 'Microphone 1', deviceId: '', deviceName: 'Default Interface', channel: 1, color: '#06B6D4', gain: 2.5 },
  { id: 'mic-2', name: 'Microphone 2', deviceId: '', deviceName: 'Default Interface', channel: 2, color: '#EC4899', gain: 2.5 },
];

const DEFAULT_PLAYERS: PlayerConfig[] = [
  { id: 1, name: 'Player 1', assignedMicId: 'mic-1' },
  { id: 2, name: 'Player 2', assignedMicId: 'mic-2' },
];

export interface ShellContextValue {
  state: ShellState;
  route: ScreenRoute;
  currentScreen: ScreenName;
  overlays: OverlayId[];
  topOverlay: OverlayId | null;
  toasts: ToastItem[];

  // Navigation
  openTab: (tab: TabRoute) => void;
  openGetReady: (
    songId: string,
    summary?: SongSummary,
    song?: Song,
    from?: 'library' | 'search'
  ) => void;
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
    options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number }
  ) => string;
  removeToast: (id: string) => void;

  // Mics & Players
  configuredMics: Mic[];
  micLevels: Record<number, number>;
  mics: MicConfig[];
  setMics: React.Dispatch<React.SetStateAction<MicConfig[]>>;
  players: PlayerConfig[];
  setPlayers: React.Dispatch<React.SetStateAction<PlayerConfig[]>>;
  songs: SongSummary[];
  loadSongs: () => Promise<void>;

  // Audio / mic refs for gameplay
  micPitchRefs: React.MutableRefObject<Record<string, PitchResult | null>>;
  pitchP1Ref: React.MutableRefObject<PitchResult | null>;
  pitchP2Ref: React.MutableRefObject<PitchResult | null>;
  startMicsForGameplay: (singers: ActiveSinger[]) => Promise<void>;
  stopActiveMics: () => void;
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

  // Players state persisted in localStorage per allow-list
  const [players, setPlayers] = useState<PlayerConfig[]>(() => {
    try {
      const saved = localStorage.getItem('aura_players');
      if (saved) return JSON.parse(saved);
    } catch (e) {
      console.warn('Failed to load players from localStorage:', e);
    }
    return DEFAULT_PLAYERS;
  });

  useEffect(() => {
    try {
      localStorage.setItem('aura_players', JSON.stringify(players));
    } catch (e) {
      console.warn('Failed to save players to localStorage:', e);
    }
  }, [players]);

  // Songs library state
  const [songs, setSongs] = useState<SongSummary[]>([]);

  const loadSongs = useCallback(async () => {
    try {
      const list = await fetchSongLibrary();
      setSongs(list);
    } catch (e) {
      console.error('Failed to load songs:', e);
    }
  }, []);

  useEffect(() => {
    loadSongs();
    const unlistenPromise = events.libraryScanProgress.listen((e) => {
      if (e.payload.done) {
        loadSongs();
      }
    });
    return () => {
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [loadSongs]);

  // Sync mics with Rust registry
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
        if (!isFirstMicsSync.current && state.route.screen !== 'sing') {
          for (const m of rustMics) {
            const prev = prevMicStatusRef.current[m.number];
            if (prev === 'connected' && m.status === 'missing') {
              addToast(`Mic ${m.number} disconnected`, { type: 'warning' });
            } else if (prev === 'missing' && m.status === 'connected') {
              addToast(`Mic ${m.number} is back`, { type: 'success' });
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

    micsList().then(syncMics).catch(console.warn);

    listenMicsChanged((event) => {
      syncMics(event.mics);
    }).then((fn) => {
      unlisten = fn;
    }).catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [state.route.screen]);

  // Passive mic levels listener (never takes its own lease)
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    events.micLevels.listen((e) => {
      lastLevelsTimeRef.current = Date.now();
      const map: Record<number, number> = {};
      for (const item of e.payload) {
        map[item.number] = item.rms;
      }
      setMicLevels(map);
    }).then((fn) => {
      unlisten = fn;
    }).catch(console.warn);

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

  // Expose __setMics in DEV mode for dev-harness and automated tests
  useEffect(() => {
    if (import.meta.env.DEV) {
      (window as any).__setMics = async (newMics: MicConfig[]) => {
        setMics(newMics);
        const existing = await micsList().catch(() => []);
        for (const mic of newMics) {
          const match = existing.find(
            (m) => m.device_id === mic.deviceId && m.channel === mic.channel
          );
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
    }
  }, []);

  // Audio / mic refs
  const micPitchRefs = useRef<Record<string, PitchResult | null>>({});
  const pitchP1Ref = useRef<PitchResult | null>(null);
  const pitchP2Ref = useRef<PitchResult | null>(null);
  const activeMicCleanupsRef = useRef<Record<string, () => void>>({});

  const stopActiveMics = useCallback(() => {
    Object.values(activeMicCleanupsRef.current).forEach((cleanup) => {
      try {
        cleanup();
      } catch (e) {
        console.warn('Error cleaning up mic stream:', e);
      }
    });
    activeMicCleanupsRef.current = {};
    micPitchRefs.current = {};
    pitchP1Ref.current = null;
    pitchP2Ref.current = null;
    stopAllMics();
  }, []);

  const startMicsForGameplay = useCallback(
    async (singers: ActiveSinger[]) => {
      stopActiveMics();

      const uniqueMics = new Map<string, MicConfig>();
      for (const singer of singers) {
        if (singer.mic && singer.mic.id) {
          uniqueMics.set(singer.mic.id, singer.mic);
        }
      }

      if (uniqueMics.size === 0 && mics.length > 0) {
        uniqueMics.set(mics[0].id, mics[0]);
      }

      for (const mic of uniqueMics.values()) {
        try {
          const cleanup = await startIndividualMic(
            mic.id,
            mic.deviceId || undefined,
            mic.channel,
            (pitch) => {
              const pitchWithTime = { ...pitch, receivedAt: performance.now() };
              micPitchRefs.current[mic.id] = pitchWithTime;
              if (mic.id === mics[0]?.id) {
                pitchP1Ref.current = pitchWithTime;
              } else if (mic.id === mics[1]?.id) {
                pitchP2Ref.current = pitchWithTime;
              }
            },
            mic.gain
          );
          activeMicCleanupsRef.current[mic.id] = cleanup;
        } catch (err) {
          console.warn(`Failed to start mic ${mic.name} (${mic.id}):`, err);
        }
      }
    },
    [mics, stopActiveMics]
  );

  // Stop mics whenever navigating away from sing or on unmount
  useEffect(() => {
    if (state.route.screen !== 'sing') {
      stopActiveMics();
    }
  }, [state.route.screen, stopActiveMics]);

  useEffect(() => {
    return () => {
      stopActiveMics();
    };
  }, [stopActiveMics]);

  // Navigation action creators
  const openTab = useCallback((tab: TabRoute) => {
    dispatch({ type: 'NAVIGATE', transition: { type: 'SWITCH_TAB', tab } });
  }, []);

  const openGetReady = useCallback(
    (songId: string, summary?: SongSummary, song?: Song, from?: 'library' | 'search') => {
      dispatch({
        type: 'NAVIGATE',
        transition: { type: 'OPEN_GET_READY', songId, summary, song, from },
      });
    },
    []
  );

  const startSinging = useCallback(
    (setup: SingSetup) => {
      dispatch({ type: 'NAVIGATE', transition: { type: 'START_SINGING', setup } });
      startMicsForGameplay(setup.singers).catch((err) =>
        console.warn('Mic start warning:', err)
      );
    },
    [startMicsForGameplay]
  );

  const finishSinging = useCallback(
    (data: ResultsData) => {
      stopActiveMics();
      dispatch({ type: 'NAVIGATE', transition: { type: 'FINISH_SINGING', data } });
    },
    [stopActiveMics]
  );

  const exitSinging = useCallback(() => {
    stopActiveMics();
    dispatch({ type: 'NAVIGATE', transition: { type: 'EXIT_SINGING' } });
  }, [stopActiveMics]);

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

  const heldToastsRef = useRef<Array<{ message: string; options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number } }>>([]);
  const prevScreenRef = useRef<ScreenName>(state.route.screen);

  const addToast = useCallback(
    (
      message: string,
      options?: { type?: 'info' | 'success' | 'warning' | 'error'; durationMs?: number }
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
        },
      });
      return id;
    },
    [state.route.screen]
  );

  // When leaving Sing, flush held toasts
  useEffect(() => {
    if (prevScreenRef.current === 'sing' && state.route.screen !== 'sing') {
      const held = heldToastsRef.current;
      heldToastsRef.current = [];
      if (held.length > 0) {
        // Merge toasts by message kind
        const counts: Record<string, { count: number; original: typeof held[0] }> = {};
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
    players,
    setPlayers,
    songs,
    loadSongs,

    micPitchRefs,
    pitchP1Ref,
    pitchP2Ref,
    startMicsForGameplay,
    stopActiveMics,
  };

  useLayoutEffect(() => {
    (window as any).__shell = value;
    (window as any).__simulateSongPlayed = async (song: SongSummary) => {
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
