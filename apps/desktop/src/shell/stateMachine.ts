import type { ShellState, ShellAction } from './types';

export const INITIAL_SHELL_STATE: ShellState = {
  // The app opens on the main menu.
  route: { screen: 'main-menu' },
  overlays: [],
  toasts: [],
};

export function shellReducer(state: ShellState, action: ShellAction): ShellState {
  switch (action.type) {
    case 'NAVIGATE': {
      const { transition } = action;
      const currentScreen = state.route.screen;

      switch (transition.type) {
        case 'SWITCH_TAB': {
          if (
            currentScreen === 'main-menu' ||
            currentScreen === 'library' ||
            currentScreen === 'settings' ||
            currentScreen === 'get-songs' ||
            currentScreen === 'get-ready' ||
            currentScreen === 'events'
          ) {
            if (transition.tab === 'main-menu') {
              return { ...state, route: { screen: 'main-menu' }, overlays: [] };
            }
            if (transition.tab === 'get-songs') {
              return {
                ...state,
                route: { screen: 'get-songs', tab: transition.tabOption },
                overlays: [],
              };
            }
            if (transition.tab === 'events') {
              return { ...state, route: { screen: 'events', eventId: transition.eventId }, overlays: [] };
            }
            if (transition.tab === 'settings') {
              return {
                ...state,
                route: { screen: 'settings', section: transition.section },
                overlays: [],
              };
            }
            if (transition.tab === 'library') {
              return {
                ...state,
                route: transition.shelf ? { screen: 'library', shelf: transition.shelf } : { screen: 'library' },
                overlays: [],
              };
            }
            return {
              ...state,
              route: { screen: transition.tab },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition SWITCH_TAB from screen: ${currentScreen}`);
          return state;
        }

        case 'OPEN_GET_READY': {
          if (
            currentScreen === 'library' ||
            currentScreen === 'results' ||
            currentScreen === 'get-ready' ||
            currentScreen === 'get-songs'
          ) {
            const from =
              transition.from ?? (state.overlays[state.overlays.length - 1] === 'search' ? 'search' : 'library');
            return {
              ...state,
              route: {
                screen: 'get-ready',
                songId: transition.songId,
                summary: transition.summary,
                song: transition.song,
                from,
              },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition OPEN_GET_READY from screen: ${currentScreen}`);
          return state;
        }

        case 'START_SINGING': {
          if (currentScreen === 'get-ready' || currentScreen === 'results') {
            return {
              ...state,
              route: {
                screen: 'sing',
                setup: transition.setup,
              },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition START_SINGING from screen: ${currentScreen}`);
          return state;
        }

        case 'FINISH_SINGING': {
          if (currentScreen === 'sing') {
            return {
              ...state,
              route: {
                screen: 'results',
                resultId: transition.data.resultId,
                data: transition.data,
              },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition FINISH_SINGING from screen: ${currentScreen}`);
          return state;
        }

        case 'EXIT_SINGING': {
          if (currentScreen === 'sing') {
            return {
              ...state,
              route: { screen: 'library' },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition EXIT_SINGING from screen: ${currentScreen}`);
          return state;
        }

        case 'SING_AGAIN': {
          if (currentScreen === 'results') {
            if (transition.setup) {
              return {
                ...state,
                route: {
                  screen: 'sing',
                  setup: transition.setup,
                },
                overlays: [],
              };
            }
            if (state.route.screen === 'results' && state.route.data) {
              const resData = state.route.data;
              return {
                ...state,
                route: {
                  screen: 'get-ready',
                  songId: resData.songId,
                  summary: resData.summary,
                  song: resData.song,
                },
                overlays: [],
              };
            }
            return {
              ...state,
              route: { screen: 'library' },
              overlays: [],
            };
          }
          console.warn(`[Shell] Invalid transition SING_AGAIN from screen: ${currentScreen}`);
          return state;
        }

        case 'SHOW_DEBUG_RESULTS': {
          if (currentScreen === 'sing') {
            console.warn('[Shell] Invalid transition SHOW_DEBUG_RESULTS from screen: sing');
            return state;
          }
          return {
            ...state,
            route: { screen: 'results', resultId: transition.data.resultId, data: transition.data },
            overlays: [],
          };
        }

        case 'BACK_TO_LIBRARY': {
          return {
            ...state,
            route: { screen: 'library' },
            overlays: [],
          };
        }

        default:
          return state;
      }
    }

    case 'BACK': {
      // 1. Back always pops the top overlay first
      if (state.overlays.length > 0) {
        return {
          ...state,
          overlays: state.overlays.slice(0, -1),
        };
      }

      // 2. Back on Settings or Library -> the main menu; on the main menu -> nothing (it is the root);
      //    on Get songs and Results -> Library
      switch (state.route.screen) {
        case 'events':
          // An event's summary goes back to the events; the events go back to the main menu.
          return state.route.eventId
            ? { ...state, route: { screen: 'events' } }
            : { ...state, route: { screen: 'main-menu' } };
        case 'settings':
          return {
            ...state,
            route: { screen: 'main-menu' },
          };
        case 'results':
        case 'get-songs':
          return {
            ...state,
            route: { screen: 'library' },
          };
        case 'get-ready':
          if (state.route.from === 'search') {
            return {
              ...state,
              route: { screen: 'library' },
              overlays: ['search'],
            };
          }
          return {
            ...state,
            route: { screen: 'library' },
            overlays: [],
          };
        case 'sing':
          // Handled inside gameplay
          return state;
        case 'library':
          return {
            ...state,
            route: { screen: 'main-menu' },
          };
        case 'main-menu':
          // The root: nothing. Quitting is the menu's Quit button or the window's close button.
          return state;
        default:
          return state;
      }
    }

    case 'PUSH_OVERLAY': {
      if (state.overlays[state.overlays.length - 1] === action.overlay) {
        return state;
      }
      if (state.route.screen === 'sing') {
        console.warn('[Shell] Overlays cannot be pushed during sing');
        return state;
      }
      return {
        ...state,
        overlays: [...state.overlays, action.overlay],
      };
    }

    case 'POP_OVERLAY': {
      if (state.overlays.length === 0) return state;
      return {
        ...state,
        overlays: state.overlays.slice(0, -1),
      };
    }

    case 'CLOSE_ALL_OVERLAYS': {
      if (state.overlays.length === 0) return state;
      return {
        ...state,
        overlays: [],
      };
    }

    case 'ADD_TOAST': {
      const nextToasts = [...state.toasts, action.toast];
      return {
        ...state,
        toasts: nextToasts.slice(-3),
      };
    }

    case 'REMOVE_TOAST': {
      return {
        ...state,
        toasts: state.toasts.filter((t) => t.id !== action.id),
      };
    }

    default:
      return state;
  }
}
