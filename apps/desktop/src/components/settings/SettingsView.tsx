import { useRef, useLayoutEffect, useState, useCallback, useEffect, useMemo } from 'react';
import { Screen, SideNav, Panel, ScreenColor, ConfirmDialog, useInputDevice } from '../../design-system/encore';
import { ScopeProvider } from '../../input';
import './settings.css';
import type { AudioDeviceInfo, FreeInputTarget, LibraryFolderInfo, Mic, MicColor } from '../viewTypes';
import type { AboutInfo, Credits, FullSettings, Licences, SettingsPatch, UpdateStatus } from '../viewTypes';
import { updateRowModel, type UpdateAction } from './updateRow';
import { useSource, type Source } from '../../lib/source';
import {
  useSettingsFocus,
  SECTIONS,
  PLUGINS_SECTION,
  ABOUT_SECTION,
  type SettingsStart,
  type SingersControl,
} from './useSettingsFocus';
import { usePluginsSection, type PluginsSectionProps } from './usePluginsSection';
import { PluginsSection } from './sections/PluginsSection';
import { PluginPageView } from './PluginPageView';
import { MicsSection } from './sections/MicsSection';
import { AudioSection } from './sections/AudioSection';
import { GameplaySection } from './sections/GameplaySection';
import { DisplaySection } from './sections/DisplaySection';
import { LibrarySection, formatFolderPath } from './sections/LibrarySection';
import { AboutSection } from './sections/AboutSection';
import type { AboutCard } from './about/aboutRows';
import { WhatsNewCard } from './about/WhatsNewCard';
import { CreditsCard } from './about/CreditsCard';
import { LicencesCard } from './about/LicencesCard';
import { MicPageView } from './MicPageView';
import { InputChooserView, type FindBySinging } from './InputChooserView';
import { CalibrateLatencyView } from './CalibrateLatencyView';
import type { CalibrationProgress } from './calibrationModel';
import { VocalSplittingView, vocalSplittingSubtitle, type VocalSplittingViewProps } from './VocalSplittingView';

/** Props for Settings › Audio › Vocal splitting; `onBack` is optional because SettingsView handles returning to the row. */
export type SettingsVocalSplittingProps = Omit<VocalSplittingViewProps, 'onBack'> & {
  onBack?: () => void;
};

/*
 * Settings, drawn from props. The container (SettingsScreen) loads the data, talks to the app and plays
 * the sounds; this View draws it, moves focus and reports what the player does through the callbacks.
 * It imports no IPC, services, shell, audio or Tauri module (check-view-purity).
 */

export interface SettingsViewProps extends PluginsSectionProps {
  /** How the input chooser offers Find by singing (design exploration; the workbench switches it). */
  inputChooserSinging?: FindBySinging;
  settings: FullSettings;
  mics: Mic[];
  /** Live level of every mic, by mic number. */
  micLevels: Source<Record<number, number>>;
  folders: LibraryFolderInfo[];
  scanning: boolean;
  scanCount: number;
  appVersion: string;
  /** Calibrate latency's progress. */
  calibration: Source<CalibrationProgress>;
  /** Live levels of the inputs, by interface id, then input number. */
  inputLevels: Source<Record<string, Record<number, number>>>;
  /** Where the screen starts (for previews). The app resumes the session when this is absent. */
  start?: SettingsStart;
  /** Opens an overlay at first (for previews). */
  overlay?: 'chooser' | 'calibrate' | null;

  onBack: () => void;
  onNotify: (message: string, type?: 'warning') => void;
  onChange: (patch: Partial<SettingsPatch>) => Promise<void>;
  onMicColor: (number: number, color: MicColor) => void;
  onMicGain: (number: number, gain: number) => void;
  onMicLatency: (deviceId: string, ms: number, calibrated: boolean) => void;
  onMicRemove: (number: number) => Promise<void>;
  /** Listens to every mic while the Mics section is open. Returns the function that stops listening. */
  onListenMics: () => () => void;
  onLoadInputDevices: () => Promise<AudioDeviceInfo[]>;
  /** Calls back with the new list when interfaces are plugged in or out. Returns the function that stops. */
  onWatchInputDevices?: (onChange: (devices: AudioDeviceInfo[]) => void) => () => void;
  onListenFreeInputs: (targets: FreeInputTarget[]) => () => void;
  onFindVoice: () => Promise<{ device_id: string; channel: number } | null>;
  onAddMic: (deviceId: string, channel: number) => Promise<number>;
  onChangeInput: (micNumber: number, deviceId: string, channel: number) => Promise<void>;
  onCalibrateOpen: () => void;
  onCalibrateStart: (deviceIds: string[]) => void;
  onCalibrateCancel: () => void;
  onCalibrateSave: () => Promise<void>;
  /** Asks for a folder; null when the player cancels. */
  onPickFolder: () => Promise<string | null>;
  /** Adds a folder to the library. Returns false when it could not be added. */
  onAddFolder: (path: string) => Promise<boolean>;
  /** Removes a folder. Returns the number of folders left, or null when it could not be removed. */
  onRemoveFolder: (path: string) => Promise<number | null>;
  onRescan: () => void;
  /** How loud the mics play through the speakers. */
  singers: SingersControl;
  /** Adds the Vocal splitting row to Audio and opens VocalSplittingView when chosen. */
  vocalSplitting?: SettingsVocalSplittingProps;
  /** How this copy updates, for About's Updates row. Missing: About shows only the version. */
  updateStatus?: UpdateStatus;
  /** A on the Updates row: check, install, restart or open the release page. */
  onUpdateAction?: (action: Exclude<UpdateAction, null>) => void;
  /** About's What's new and Credits. Missing: those rows open nothing (previews without them). */
  about?: { info: AboutInfo; credits: Credits };
  /** Reads the licences when Licences opens (they are large). */
  onLoadLicences?: () => Promise<Licences>;
}

export function SettingsView({
  settings,
  mics,
  micLevels: micLevelsSource,
  folders,
  scanning,
  scanCount,
  appVersion,
  calibration,
  inputLevels,
  start,
  overlay,
  onBack,
  onNotify,
  onChange,
  onMicColor,
  onMicGain,
  onMicLatency,
  onMicRemove,
  onListenMics,
  onLoadInputDevices,
  onWatchInputDevices,
  onListenFreeInputs,
  onFindVoice,
  inputChooserSinging,
  onAddMic,
  onChangeInput,
  onCalibrateOpen,
  onCalibrateStart,
  onCalibrateCancel,
  onCalibrateSave,
  onPickFolder,
  onAddFolder,
  onRemoveFolder,
  onRescan,
  singers,
  vocalSplitting,
  updateStatus,
  onUpdateAction,
  about,
  onLoadLicences,
  ...pluginProps
}: SettingsViewProps) {
  const { device } = useInputDevice();
  const updateRow = useMemo(() => (updateStatus ? updateRowModel(updateStatus) : null), [updateStatus]);
  // About's cards. Install shows what the update brings before it installs; What's new can open from the
  // "Encore is updated" toast (start.aboutCard).
  // A card asked for at the start shows once its data is there (the container reads it after the first render).
  const [aboutCard, setAboutCard] = useState<AboutCard | 'install' | null>(() => start?.aboutCard ?? null);
  const [aboutFromUpdate, setAboutFromUpdate] = useState(start?.aboutCard === 'whats-new');
  const [licences, setLicences] = useState<Licences | null>(null);
  // A card open from the start must push its input scope after the screen's own: effects run child first, so the
  // cards render from the second commit on.
  const [mounted, setMounted] = useState(false);
  useEffect(() => setMounted(true), []);
  const handleUpdateAction = useCallback(() => {
    if (!updateRow?.action || updateRow.busy) return;
    if (updateRow.action === 'install' && about) setAboutCard('install');
    else onUpdateAction?.(updateRow.action);
  }, [updateRow, onUpdateAction, about]);
  const openAbout = useCallback(
    (card: AboutCard) => {
      if (card === 'licences' && !licences) {
        onLoadLicences?.()
          .then(setLicences)
          .catch((e) => {
            console.warn('Failed to read the licences:', e);
            setAboutCard(null);
            onNotify("Couldn't read the licences.", 'warning');
          });
      }
      if (card !== 'licences' && !about) return;
      setAboutFromUpdate(false);
      setAboutCard(card);
    },
    [about, licences, onLoadLicences, onNotify]
  );
  const pluginsState = usePluginsSection(pluginProps, onNotify, start?.pluginId);
  const isMouseMode = device === 'mouse';
  const micLevels = useSource(micLevelsSource);

  const rowsContainerRef = useRef<HTMLDivElement>(null);
  const rowsInnerRef = useRef<HTMLDivElement>(null);
  const [scrollOffset, setScrollOffset] = useState(0);

  // Overlay states
  const [chooserOpen, setChooserOpen] = useState(overlay === 'chooser');
  const [chooserTargetMic, setChooserTargetMic] = useState<Mic | null>(null);
  const [calibrateOpen, setCalibrateOpen] = useState(overlay === 'calibrate');
  const [confirmFolder, setConfirmFolder] = useState<LibraryFolderInfo | null>(null);
  const [confirmMic, setConfirmMic] = useState<Mic | null>(null);
  const [vocalSplittingOpen, setVocalSplittingOpen] = useState(() => Boolean(start?.vocalSplitting && vocalSplitting));

  const handleOpenAddMic = () => {
    setChooserTargetMic(null);
    setChooserOpen(true);
  };

  const handleOpenCalibrate = () => {
    const hasConnected = mics.some((m) => m.status !== 'missing');
    if (!hasConnected) {
      onNotify('Add a mic first.', 'warning');
    } else {
      setChooserOpen(false);
      setCalibrateOpen(true);
    }
  };

  const {
    selectedSection,
    setSelectedSection,
    zone,
    setZone,
    currentRowIndex,
    setRowForSection,
    activeMicNumber,
    setActiveMicNumber,
    adjustingRow,
    beginEditRow,
    openMicColor,
    closeMicColor,
    hints,
    helpTitle,
    helpText,
  } = useSettingsFocus({
    start,
    settings,
    singers,
    onSave: onChange,
    onBack,
    onNotify,
    onMicColor,
    onMicGain,
    onMicLatency,
    isMouseMode,
    configuredMics: mics,
    libraryFolders: folders,
    scanning,
    scanCount,
    onOpenAddMic: handleOpenAddMic,
    onOpenCalibrate: handleOpenCalibrate,
    onOpenChooserForMic: () => {
      const current = mics.find((m) => m.number === activeMicNumber);
      if (current) {
        setChooserTargetMic(current);
        setChooserOpen(true);
      }
    },
    onConfirmRemoveMic: () => {
      const current = mics.find((m) => m.number === activeMicNumber);
      if (current) setConfirmMic(current);
    },
    onOpenAddFolder: () => {
      void handleAddFolder();
    },
    onRescan,
    onPromptRemoveFolder: (folder) => setConfirmFolder(folder),
    plugins: pluginsState.controller,
    hasVocalSplitting: Boolean(vocalSplitting),
    onOpenVocalSplitting: () => {
      if (vocalSplitting) setVocalSplittingOpen(true);
    },
    updateRow,
    onUpdateAction: handleUpdateAction,
    onOpenAbout: openAbout,
  });

  const vocalSplittingRowIndex = 3;

  const handleOpenVocalSplitting = useCallback(() => {
    if (!vocalSplitting) return;
    setZone('rows');
    setRowForSection(1, vocalSplittingRowIndex);
    setVocalSplittingOpen(true);
  }, [vocalSplitting, setZone, setRowForSection, vocalSplittingRowIndex]);

  const handleCloseVocalSplitting = useCallback(() => {
    setVocalSplittingOpen(false);
    setZone('rows');
    setRowForSection(1, vocalSplittingRowIndex);
    vocalSplitting?.onBack?.();
  }, [setZone, setRowForSection, vocalSplittingRowIndex, vocalSplitting]);

  useEffect(() => {
    if (selectedSection !== 1 || !vocalSplitting) {
      setVocalSplittingOpen(false);
    }
  }, [selectedSection, vocalSplitting]);

  const setRowForSectionRef = useRef<(sec: number, r: number) => void>(() => {});
  setRowForSectionRef.current = setRowForSection;

  const handleAddFolder = useCallback(async () => {
    const chosen = await onPickFolder();
    if (!chosen) return;

    const isDuplicate = folders.some((f) => {
      const normA = f.path.replace(/[\\/]+$/, '').toLowerCase();
      const normB = chosen.replace(/[\\/]+$/, '').toLowerCase();
      return normA === normB;
    });
    if (isDuplicate) {
      onNotify('That folder is already in your library.');
      return;
    }

    const count = folders.length;
    const added = await onAddFolder(chosen);
    if (added) setRowForSectionRef.current(4, count + 1);
  }, [folders, onPickFolder, onAddFolder, onNotify]);

  const handleConfirmRemoveMic = useCallback(async () => {
    if (!confirmMic) return;
    const target = confirmMic;
    await onMicRemove(target.number);
    setConfirmMic(null);
    setActiveMicNumber(null);
    const removedIdx = mics.findIndex((m) => m.number === target.number);
    setRowForSection(0, Math.min(removedIdx, Math.max(0, mics.length - 2)));
  }, [confirmMic, mics, onMicRemove, setActiveMicNumber, setRowForSection]);

  const handleConfirmRemoveFolder = useCallback(async () => {
    if (!confirmFolder) return;
    const target = confirmFolder;
    setConfirmFolder(null);

    const left = await onRemoveFolder(target.path);
    if (left === null) return;

    const removedIdx = folders.findIndex((f) => f.path === target.path);
    const nextIdx = Math.min(removedIdx >= 0 ? removedIdx : 0, left);
    setRowForSectionRef.current(4, nextIdx);
  }, [confirmFolder, folders, onRemoveFolder]);

  useEffect(() => {
    window.__settingsOpenChooser = (targetMic: Mic | null) => {
      setChooserTargetMic(targetMic);
      setChooserOpen(true);
    };
    window.__settingsOpenMicPage = (micNumber: number) => {
      setSelectedSection(0);
      setActiveMicNumber(micNumber);
      setZone('rows');
      setRowForSection(0, 0);
    };
    window.__settingsOpenCalibrate = () => {
      setChooserOpen(false);
      setCalibrateOpen(true);
    };
    window.__settingsCloseCalibrate = () => {
      setCalibrateOpen(false);
    };
    window.__settingsCloseChooser = () => {
      setChooserOpen(false);
    };
    window.__settingsOpenPlugin = (id: string | null) => {
      setSelectedSection(PLUGINS_SECTION);
      setZone('rows');
      if (id) {
        pluginsState.openPage(id);
      } else {
        pluginsState.controller.setRow(0);
      }
    };
    window.__settingsOpenVocalSplitting = (open: boolean = true) => {
      setSelectedSection(1);
      setZone('rows');
      setRowForSection(1, vocalSplittingRowIndex);
      setVocalSplittingOpen(open && Boolean(vocalSplitting));
    };
  }, [
    setSelectedSection,
    setZone,
    setRowForSection,
    setActiveMicNumber,
    pluginsState,
    vocalSplittingRowIndex,
    vocalSplitting,
  ]);

  // Mics section lease: active only while on Mics section (selectedSection === 0)
  useEffect(() => {
    if (selectedSection !== 0) return;
    return onListenMics();
    // onListenMics is stable for the container's lifetime
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selectedSection]);

  // Vertical scroll calculation for rows column (hover never scrolls)
  useLayoutEffect(() => {
    if (isMouseMode || zone !== 'rows') return;

    const container = rowsContainerRef.current;
    const inner = rowsInnerRef.current;
    if (!container || !inner) return;

    // Find the focused row element
    const focusedEl = inner.querySelector<HTMLElement>('.enck-row.is-focus');
    if (!focusedEl) return;

    const top = focusedEl.offsetTop;
    const height = focusedEl.offsetHeight;
    const bot = top + height;
    const containerH = container.clientHeight;

    setScrollOffset((currentY) => {
      let y = currentY;
      if (top - 24 < y) {
        y = Math.max(0, top - 24);
      }
      if (bot + 24 > y + containerH) {
        y = bot + 24 - containerH;
      }
      const maxY = Math.max(0, inner.scrollHeight - containerH);
      return Math.max(0, Math.min(y, maxY));
    });
  }, [
    zone,
    currentRowIndex,
    selectedSection,
    isMouseMode,
    activeMicNumber,
    pluginsState.plugin?.id,
    vocalSplittingOpen,
  ]);

  // Reset scroll when section or page changes
  useEffect(() => {
    setScrollOffset(0);
  }, [selectedSection, activeMicNumber, pluginsState.plugin?.id, vocalSplittingOpen]);

  const handleFocusRow = useCallback(
    (index: number) => {
      setZone('rows');
      if (selectedSection === PLUGINS_SECTION) pluginsState.controller.setRow(index);
      else setRowForSection(selectedSection, index);
    },
    [selectedSection, setZone, setRowForSection, pluginsState.controller]
  );

  const activeMic = mics.find((m) => m.number === activeMicNumber);
  const isAnyOverlayOpen =
    chooserOpen ||
    calibrateOpen ||
    confirmFolder !== null ||
    confirmMic !== null ||
    pluginsState.overlayOpen ||
    aboutCard !== null;
  const effectiveFocusedRow = !isAnyOverlayOpen && zone === 'rows' ? currentRowIndex : -1;
  const effectiveNavIndex = !isAnyOverlayOpen && zone === 'nav' ? selectedSection : undefined;
  const vsSubtitle = vocalSplitting
    ? vocalSplittingSubtitle(vocalSplitting.models, vocalSplitting.settings.model, vocalSplitting.settings.mode)
    : undefined;

  return (
    <ScopeProvider name="settings">
      {vocalSplittingOpen && vocalSplitting ? (
        <VocalSplittingView
          {...vocalSplitting}
          onBack={handleCloseVocalSplitting}
          onSelectSection={(idx) => {
            setVocalSplittingOpen(false);
            setSelectedSection(idx);
            setZone('nav');
          }}
        />
      ) : (
        <div className="enc" data-screen="settings">
          {/* Full-window background covering the stage */}
          <ScreenColor color={null} reduceMotionSetting={settings.reduce_motion} />

          <Screen variant="reduced" title="Settings" onBack={onBack} hints={isAnyOverlayOpen ? [] : hints}>
            <div className="enck-settings">
              {/* Column 1: Sections SideNav */}
              <div className="enck-settings-nav">
                <SideNav
                  items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))}
                  value={selectedSection}
                  focusedIndex={effectiveNavIndex}
                  onChange={(idx) => {
                    setSelectedSection(idx);
                    setZone('nav');
                  }}
                />
              </div>

              {/* Column 2: Rows Column */}
              <div ref={rowsContainerRef} className="enck-settings-rows">
                <div
                  ref={rowsInnerRef}
                  className="enck-settings-rows-inner"
                  style={{
                    transform: `translateY(-${scrollOffset}px)`,
                  }}
                >
                  {selectedSection === 0 &&
                    (activeMic ? (
                      <MicPageView
                        mic={activeMic}
                        allMics={mics}
                        level={micLevels[activeMic.number] ?? 0}
                        focusedRow={effectiveFocusedRow}
                        adjustingRow={!isAnyOverlayOpen && zone === 'rows' ? adjustingRow : -1}
                        onFocusRow={handleFocusRow}
                        onEditRow={beginEditRow}
                        onOpenChooser={() => {
                          setChooserTargetMic(activeMic);
                          setChooserOpen(true);
                        }}
                        onColorChange={(color) => onMicColor(activeMic.number, color)}
                        onOpenColor={openMicColor}
                        onCloseColor={closeMicColor}
                        onGainChange={(gain) => onMicGain(activeMic.number, gain)}
                        onLatencyChange={(ms) => onMicLatency(activeMic.device_id, ms, activeMic.calibrated)}
                        onAskRemove={() => setConfirmMic(activeMic)}
                      />
                    ) : (
                      <MicsSection
                        mics={mics}
                        micLevels={micLevels}
                        focusedRow={effectiveFocusedRow}
                        onFocusRow={handleFocusRow}
                        onOpenMicPage={(micNumber) => {
                          setActiveMicNumber(micNumber);
                          setRowForSection(0, 0);
                          setZone('rows');
                        }}
                        onOpenAddMic={handleOpenAddMic}
                        onOpenCalibrate={handleOpenCalibrate}
                      />
                    ))}
                  {selectedSection === 1 && (
                    <AudioSection
                      settings={settings}
                      singers={singers}
                      vocalSplittingSubtitle={vsSubtitle}
                      onOpenVocalSplitting={handleOpenVocalSplitting}
                      focusedRow={effectiveFocusedRow}
                      adjustingRow={!isAnyOverlayOpen && zone === 'rows' ? adjustingRow : -1}
                      onFocusRow={handleFocusRow}
                      onEditRow={beginEditRow}
                      onSave={onChange}
                    />
                  )}
                  {selectedSection === 2 && (
                    <GameplaySection
                      settings={settings}
                      focusedRow={effectiveFocusedRow}
                      adjustingRow={!isAnyOverlayOpen && zone === 'rows' ? adjustingRow : -1}
                      onFocusRow={handleFocusRow}
                      onEditRow={beginEditRow}
                      onSave={onChange}
                    />
                  )}
                  {selectedSection === 3 && (
                    <DisplaySection
                      settings={settings}
                      focusedRow={effectiveFocusedRow}
                      adjustingRow={!isAnyOverlayOpen && zone === 'rows' ? adjustingRow : -1}
                      onFocusRow={handleFocusRow}
                      onEditRow={beginEditRow}
                      onSave={onChange}
                    />
                  )}
                  {selectedSection === 4 && (
                    <LibrarySection
                      folders={folders}
                      focusedRow={effectiveFocusedRow}
                      onFocusRow={handleFocusRow}
                      scanning={scanning}
                      scanCount={scanCount}
                      onAddFolder={() => {
                        void handleAddFolder();
                      }}
                      onRescan={onRescan}
                      onRemoveFolder={(folder) => setConfirmFolder(folder)}
                    />
                  )}
                  {selectedSection === PLUGINS_SECTION &&
                    (pluginsState.plugin ? (
                      <PluginPageView
                        plugin={pluginsState.plugin}
                        rows={pluginsState.pageRows}
                        values={pluginsState.values}
                        applyError={pluginsState.applyError}
                        focusedRow={effectiveFocusedRow}
                        adjustingRow={!isAnyOverlayOpen && zone === 'rows' ? pluginsState.adjustingRow : -1}
                        chip={pluginsState.chip}
                        onPad={pluginsState.onPad}
                        onFocusRow={handleFocusRow}
                        onEditRow={(i) => {
                          setZone('rows');
                          pluginsState.beginAdjustRow(i);
                        }}
                        onToggleEnabled={() => pluginsState.toggleEnabled(pluginsState.plugin!)}
                        onRetry={pluginsState.retry}
                        onRemove={() => pluginsState.askRemove(pluginsState.plugin!)}
                        onSetOption={(option, value) => {
                          void pluginsState.setOption(option, value);
                        }}
                        onToggleChip={pluginsState.toggleChip}
                        onEditText={pluginsState.editText}
                      />
                    ) : (
                      <PluginsSection
                        plugins={pluginProps.plugins}
                        focusedRow={effectiveFocusedRow}
                        onFocusRow={handleFocusRow}
                        onOpenPlugin={pluginsState.openPage}
                        onInstall={() => {
                          void pluginsState.pickZip();
                        }}
                        onRescan={pluginsState.rescan}
                        onOpenFolder={pluginsState.openFolder}
                      />
                    ))}
                  {selectedSection === ABOUT_SECTION && (
                    <AboutSection
                      version={appVersion}
                      update={updateRow}
                      focusedRow={effectiveFocusedRow}
                      onFocusRow={handleFocusRow}
                      onUpdate={handleUpdateAction}
                      onOpen={openAbout}
                    />
                  )}
                </div>
              </div>

              {/* Column 3: Help Panel */}
              <Panel className="enck-settings-help">
                <h3 className="enck-help-title" style={{ margin: 0, fontSize: 25, fontWeight: 800 }}>
                  {helpTitle}
                </h3>
                <p
                  className="enck-help-body"
                  style={{
                    margin: 0,
                    fontSize: 22,
                    lineHeight: 1.45,
                    color: 'var(--enc-text-2)',
                  }}
                >
                  {helpText}
                </p>
              </Panel>
            </div>
          </Screen>

          {/* Input Chooser Modal */}
          <InputChooserView
            singing={inputChooserSinging}
            isOpen={chooserOpen}
            targetMic={chooserTargetMic}
            configuredMics={mics}
            loadDevices={onLoadInputDevices}
            watchDevices={onWatchInputDevices}
            levels={inputLevels}
            listenFreeInputs={onListenFreeInputs}
            findVoice={onFindVoice}
            onAddMic={onAddMic}
            onChangeInput={onChangeInput}
            onClose={() => setChooserOpen(false)}
            onAdded={() => {
              setZone('rows');
              setRowForSection(0, mics.length);
            }}
            onChangedInput={() => {
              // Updated input stays on mic page
            }}
          />

          {/* Calibrate Latency Modal */}
          <CalibrateLatencyView
            isOpen={calibrateOpen}
            progress={calibration}
            configuredMics={mics}
            micLevels={micLevelsSource}
            onOpen={onCalibrateOpen}
            onStart={onCalibrateStart}
            onCancel={onCalibrateCancel}
            onSave={onCalibrateSave}
            onClose={() => setCalibrateOpen(false)}
          />

          {/* Plugins: the typing card and the Turn on, Update and Remove questions */}
          {pluginsState.overlays}

          {/* Confirm Remove Mic Modal: over the whole screen, not inside the scrolled rows */}
          {confirmMic && (
            <ConfirmDialog
              title="Remove mic"
              message={`Remove Mic ${confirmMic.number}? Its color and settings are lost; the input can be added again.`}
              confirmLabel="Remove mic"
              cancelLabel="Cancel"
              onConfirm={() => {
                void handleConfirmRemoveMic();
              }}
              onCancel={() => setConfirmMic(null)}
            />
          )}

          {/* About: What's new and the Install card, Credits, Licences */}
          {mounted && (aboutCard === 'whats-new' || aboutCard === 'install') && about && (
            <WhatsNewCard
              mode={aboutCard === 'install' ? 'install' : 'browse'}
              current={about.info.version}
              releases={about.info.releases}
              upcoming={updateStatus?.notes ?? []}
              updateVersion={updateStatus && 'version' in updateStatus.state ? updateStatus.state.version : null}
              // Flatpak and Homebrew install it; the person restarts Encore afterwards.
              installNote={
                updateStatus?.install.kind === 'managed'
                  ? `${updateStatus.install.manager} installs it. Restart Encore when it is done.`
                  : undefined
              }
              updatedFrom={about.info.updated_from}
              fromUpdate={aboutFromUpdate}
              onInstall={() => {
                setAboutCard(null);
                onUpdateAction?.('install');
              }}
              onClose={() => setAboutCard(null)}
            />
          )}
          {mounted && aboutCard === 'credits' && about && (
            <CreditsCard credits={about.credits} onClose={() => setAboutCard(null)} />
          )}
          {mounted && aboutCard === 'licences' && (
            <LicencesCard licences={licences} onClose={() => setAboutCard(null)} />
          )}

          {/* Confirm Remove Folder Modal */}
          {confirmFolder && (
            <ConfirmDialog
              title="Remove folder"
              message={`Remove ${formatFolderPath(confirmFolder.path).displayPath}? Its ${confirmFolder.song_count.toLocaleString('en')} songs leave the library. The files stay on disk.`}
              confirmLabel="Remove folder"
              cancelLabel="Cancel"
              initialFocus="cancel"
              onConfirm={() => {
                void handleConfirmRemoveFolder();
              }}
              onCancel={() => setConfirmFolder(null)}
            />
          )}
        </div>
      )}
    </ScopeProvider>
  );
}
