import type { LibraryFolderInfo, PluginInfo } from './ipc/bindings';
import type { Mic, MicConfig, SongSummary } from './types';

export {};

declare global {
  interface Window {
    __events?: unknown;
    __commands?: unknown;
    __shell?: unknown;
    __downloads?: unknown;
    __focusManager?: unknown;
    __inputRouter?: unknown;
    __disabledRouterProbe?: { events: string[]; device: string };
    __videoBackdropPerf?: unknown;
    __videoFramesShown?: Array<[number, number]>;
    __getSongs?: unknown;
    __getReady?: unknown;
    __libraryState?: unknown;
    __mockAudioDevices?: unknown;
    __setShowGallery?: (show: boolean) => void;
    __setGalleryMode?: (mode: string) => void;
    __setConfiguredMics?: (mics: Mic[]) => void;
    __setMicLevels?: (levels: Record<number, number>) => void;
    __setMics?: (mics: MicConfig[]) => Promise<void>;
    __simulateSongPlayed?: (song: SongSummary) => Promise<void>;
    __settingsOpenChooser?: (targetMic: Mic | null) => void;
    __settingsOpenMicPage?: (micNumber: number) => void;
    __settingsOpenCalibrate?: () => void;
    __settingsCloseCalibrate?: () => void;
    __settingsCloseChooser?: () => void;
    __settingsOpenPlugin?: (id: string | null) => void;
    __settingsOpenVocalSplitting?: (open?: boolean) => void;
    __singSimulateMicAutoPause?: (micNumber: number, isBack?: boolean) => void;
    __singSimulateOutputAutoPause?: () => void;
    __singSimulatePerfectLine?: (micNumber: number, golden?: boolean) => void;
    __setStemsOverview?: (ov: Record<string, unknown>) => void;
    __setCalibrateState?: (state: Record<string, unknown>) => void;
    __setLibraryFolders?: (folders: LibraryFolderInfo[]) => void;
    __setScanning?: (isScanning: boolean, count?: number) => void;
    __setPlugins?: (p: PluginInfo[]) => void;
  }
}
