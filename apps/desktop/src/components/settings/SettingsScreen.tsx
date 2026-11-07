import React, { useRef, useLayoutEffect, useState, useCallback, useEffect } from 'react';
import {
  Screen,
  TabBar,
  MicStrip,
  SideNav,
  Panel,
  ScreenColor,
  ConfirmDialog,
  useInputDevice,
} from '../../design-system';
import { useShell } from '../../shell/ShellContext';
import { useSettings, type SettingsPatch } from '../../hooks/useSettings';
import { ScopeProvider } from '../../input';
import { useSettingsFocus, SECTIONS } from './useSettingsFocus';
import { MicsSection } from './sections/MicsSection';
import { AudioSection } from './sections/AudioSection';
import { GameplaySection } from './sections/GameplaySection';
import { DisplaySection } from './sections/DisplaySection';
import { LibrarySection, formatFolderPath } from './sections/LibrarySection';
import { AboutSection } from './sections/AboutSection';
import { MicPage } from './MicPage';
import { InputChooser } from './InputChooser';
import { CalibrateLatency } from './CalibrateLatency';
import {
  micsListen,
  micsRelease,
  micSetColor,
  micSetGain,
  deviceSetLatency,
  getLibraryFolders,
  addLibraryFolder,
  removeLibraryFolder,
  openFolderDialog,
  scanLibrary,
  listenLibraryScanProgress,
  type Mic,
  type LibraryFolderInfo,
} from '../../services/api';

export function SettingsScreen() {
  const { configuredMics, micLevels, openTab, pushOverlay, addToast } = useShell();
  const { settings, updateSettings } = useSettings();
  const { device } = useInputDevice();
  const isMouseMode = device === 'mouse';

  const rowsContainerRef = useRef<HTMLDivElement>(null);
  const rowsInnerRef = useRef<HTMLDivElement>(null);
  const [scrollOffset, setScrollOffset] = useState(0);

  // Modal states
  const [chooserOpen, setChooserOpen] = useState(false);
  const [chooserTargetMic, setChooserTargetMic] = useState<Mic | null>(null);
  const [calibrateOpen, setCalibrateOpen] = useState(false);

  // Library section state
  const [libraryFolders, setLibraryFolders] = useState<LibraryFolderInfo[]>([]);
  const [scanning, setScanning] = useState(false);
  const [scanCount, setScanCount] = useState(0);
  const [confirmFolder, setConfirmFolder] = useState<LibraryFolderInfo | null>(null);
  const lastProgressRefreshRef = useRef<number>(0);
  const setRowForSectionRef = useRef<(sec: number, r: number) => void>(() => {});

  const loadFolders = useCallback(async () => {
    try {
      const list = await getLibraryFolders();
      setLibraryFolders(list);
    } catch (e) {
      console.warn('Failed to get library folders:', e);
    }
  }, []);

  useEffect(() => {
    loadFolders();
  }, [loadFolders]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    listenLibraryScanProgress((event) => {
      setScanCount(event.found);
      const now = Date.now();
      if (now - lastProgressRefreshRef.current >= 1000) {
        lastProgressRefreshRef.current = now;
        loadFolders();
      }
      if (event.done) {
        setScanning(false);
        loadFolders();
      }
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(console.warn);

    return () => {
      if (unlisten) unlisten();
    };
  }, [loadFolders]);

  const handleSave = useCallback(
    async (patch: Partial<SettingsPatch>) => {
      try {
        await updateSettings(patch);
      } catch (err) {
        addToast("Couldn't save that setting.", { type: 'error' });
      }
    },
    [updateSettings, addToast]
  );

  const handleOpenAddMic = useCallback(() => {
    setChooserTargetMic(null);
    setChooserOpen(true);
  }, []);

  const handleOpenCalibrate = useCallback(() => {
    const hasConnected = configuredMics.some((m) => m.status !== 'missing');
    if (!hasConnected) {
      addToast('Add a mic first.', { type: 'warning' });
    } else {
      setChooserOpen(false);
      setCalibrateOpen(true);
    }
  }, [configuredMics, addToast]);

  const handlePromptRemoveFolder = useCallback((folder: LibraryFolderInfo) => {
    setConfirmFolder(folder);
  }, []);

  const handleConfirmRemoveFolder = useCallback(async () => {
    if (!confirmFolder) return;
    const target = confirmFolder;
    setConfirmFolder(null);

    try {
      await removeLibraryFolder(target.path);
      const updated = await getLibraryFolders();
      setLibraryFolders(updated);

      const removedIdx = libraryFolders.findIndex((f) => f.path === target.path);
      const nextIdx = Math.min(removedIdx >= 0 ? removedIdx : 0, updated.length);
      setRowForSectionRef.current(4, nextIdx);
    } catch (err) {
      console.error('Failed to remove folder:', err);
      addToast("Couldn't remove that folder.", { type: 'error' });
    }
  }, [confirmFolder, libraryFolders, addToast]);

  const handleAddFolder = useCallback(async () => {
    try {
      const chosen = await openFolderDialog();
      if (!chosen) return;

      const isDuplicate = libraryFolders.some((f) => {
        const normA = f.path.replace(/[\\/]+$/, '').toLowerCase();
        const normB = chosen.replace(/[\\/]+$/, '').toLowerCase();
        return normA === normB;
      });

      if (isDuplicate) {
        addToast('That folder is already in your library.');
        return;
      }

      try {
        await addLibraryFolder(chosen);
        await loadFolders();
        setRowForSectionRef.current(4, libraryFolders.length + 1);
      } catch (err: any) {
        const msg = err?.message || String(err);
        if (msg.includes('already in your library') || msg.includes('is_duplicate')) {
          addToast('That folder is already in your library.');
        } else {
          addToast("Couldn't add that folder.", { type: 'error' });
        }
      }
    } catch (e) {
      console.warn('Failed to add folder:', e);
    }
  }, [libraryFolders, loadFolders, addToast]);

  const handleRescan = useCallback(async () => {
    if (scanning) return;
    setScanning(true);
    setScanCount(0);
    try {
      await scanLibrary();
      await loadFolders();
    } catch (e) {
      console.warn('Rescan failed:', e);
    } finally {
      setScanning(false);
    }
  }, [scanning, loadFolders]);

  const {
    selectedSection,
    setSelectedSection,
    zone,
    setZone,
    currentRowIndex,
    setRowForSection,
    activeMicNumber,
    setActiveMicNumber,
    hints,
    helpTitle,
    helpText,
  } = useSettingsFocus({
    settings,
    onSave: handleSave,
    isMouseMode,
    configuredMics,
    libraryFolders,
    scanning,
    scanCount,
    onOpenAddMic: handleOpenAddMic,
    onOpenCalibrate: handleOpenCalibrate,
    onOpenChooserForMic: () => {
      const current = configuredMics.find((m) => m.number === activeMicNumber);
      if (current) {
        setChooserTargetMic(current);
        setChooserOpen(true);
      }
    },
    onConfirmRemoveMic: () => {
      // The MicPage handles the ConfirmDialog internally, but if triggered via confirm:
      const el = rowsInnerRef.current?.querySelector('.ah-setting.is-danger') as HTMLElement | null;
      el?.click();
    },
    onOpenAddFolder: handleAddFolder,
    onRescan: handleRescan,
    onPromptRemoveFolder: handlePromptRemoveFolder,
  });

  setRowForSectionRef.current = setRowForSection;

  useEffect(() => {
    (window as any).__settingsOpenChooser = (targetMic: Mic | null) => {
      setChooserTargetMic(targetMic);
      setChooserOpen(true);
    };
    (window as any).__settingsOpenMicPage = (micNumber: number) => {
      setActiveMicNumber(micNumber);
      setZone('rows');
      setRowForSection(0, 0);
    };
    (window as any).__setLibraryFolders = (folders: LibraryFolderInfo[]) => {
      setLibraryFolders(folders);
    };
    (window as any).__setScanning = (isScanning: boolean, count: number = 0) => {
      setScanning(isScanning);
      setScanCount(count);
    };
    (window as any).__settingsOpenCalibrate = () => {
      setChooserOpen(false);
      setCalibrateOpen(true);
    };
    (window as any).__settingsCloseCalibrate = () => {
      setCalibrateOpen(false);
    };
    (window as any).__settingsCloseChooser = () => {
      setChooserOpen(false);
    };
  }, [setZone, setRowForSection, setActiveMicNumber]);

  // Mics section lease: active only while on Mics section (selectedSection === 0)
  useEffect(() => {
    let leaseId: string | null = null;
    if (selectedSection === 0) {
      micsListen({ mics: 'all', mode: 'level' })
        .then((id) => {
          leaseId = id;
        })
        .catch(console.warn);
    }
    return () => {
      if (leaseId) {
        micsRelease(leaseId).catch(console.warn);
      }
    };
  }, [selectedSection]);

  // Vertical scroll calculation for rows column (hover never scrolls)
  useLayoutEffect(() => {
    if (isMouseMode || zone !== 'rows') return;

    const container = rowsContainerRef.current;
    const inner = rowsInnerRef.current;
    if (!container || !inner) return;

    // Find the focused row element
    const focusedEl = inner.querySelector('.ah-setting.is-focused') as HTMLElement | null;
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
  }, [zone, currentRowIndex, selectedSection, isMouseMode, activeMicNumber]);

  // Reset scroll when section or page changes
  useEffect(() => {
    setScrollOffset(0);
  }, [selectedSection, activeMicNumber]);

  const handleFocusRow = useCallback(
    (index: number) => {
      setZone('rows');
      setRowForSection(selectedSection, index);
    },
    [selectedSection, setZone, setRowForSection]
  );

  const activeMic = configuredMics.find((m) => m.number === activeMicNumber);
  const isAnyOverlayOpen = chooserOpen || calibrateOpen || confirmFolder !== null;

  return (
    <ScopeProvider name="settings">
      <div className="w-full h-full relative" data-screen="settings">
        {/* Full-window background covering the stage */}
        <ScreenColor color={null} />

        <Screen
          variant="full"
          tabs={
            <TabBar
              tabs={['Library', 'Settings']}
              value={1}
              onChange={(idx) => openTab(idx === 0 ? 'library' : 'settings')}
            />
          }
          status={
            <MicStrip
              mics={configuredMics}
              levels={micLevels}
              onOpenMicCheck={() => pushOverlay('mic-check')}
            />
          }
          hints={isAnyOverlayOpen ? [] : hints}
        >
          <div className="ah-settings-body">
            {/* Column 1: Sections SideNav */}
            <div className="ah-settings-nav">
              <SideNav
                items={SECTIONS.map((s) => ({ label: s.label, icon: s.icon }))}
                value={selectedSection}
                focusedIndex={zone === 'nav' ? selectedSection : undefined}
                onChange={(idx) => {
                  setSelectedSection(idx);
                  setZone('nav');
                }}
              />
            </div>

            {/* Column 2: Rows Column */}
            <div ref={rowsContainerRef} className="ah-settings-rows">
              <div
                ref={rowsInnerRef}
                className="ah-settings-rows-inner"
                style={{
                  transform: `translateY(-${scrollOffset}px)`,
                }}
              >
                {selectedSection === 0 && (
                  activeMic ? (
                    <MicPage
                      mic={activeMic}
                      allMics={configuredMics}
                      level={micLevels[activeMic.number] ?? 0}
                      focusedRow={zone === 'rows' ? currentRowIndex : -1}
                      onFocusRow={handleFocusRow}
                      onOpenChooser={() => {
                        setChooserTargetMic(activeMic);
                        setChooserOpen(true);
                      }}
                      onColorChange={(color) => {
                        micSetColor(activeMic.number, color).catch(console.warn);
                      }}
                      onGainChange={(gain) => {
                        micSetGain(activeMic.number, gain).catch(console.warn);
                      }}
                      onLatencyChange={(ms) => {
                        deviceSetLatency(activeMic.device_id, ms, activeMic.calibrated).catch(console.warn);
                      }}
                      onMicRemoved={() => {
                        setActiveMicNumber(null);
                        const removedIdx = configuredMics.findIndex((m) => m.number === activeMic.number);
                        const nextIdx = Math.min(removedIdx, Math.max(0, configuredMics.length - 2));
                        setRowForSection(0, nextIdx);
                      }}
                    />
                  ) : (
                    <MicsSection
                      mics={configuredMics}
                      micLevels={micLevels}
                      focusedRow={zone === 'rows' ? currentRowIndex : -1}
                      onFocusRow={handleFocusRow}
                      onOpenMicPage={(micNumber) => {
                        setActiveMicNumber(micNumber);
                        setRowForSection(0, 0);
                        setZone('rows');
                      }}
                      onOpenAddMic={handleOpenAddMic}
                      onOpenCalibrate={handleOpenCalibrate}
                    />
                  )
                )}
                {selectedSection === 1 && (
                  <AudioSection
                    settings={settings}
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
                    onSave={handleSave}
                  />
                )}
                {selectedSection === 2 && (
                  <GameplaySection
                    settings={settings}
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
                    onSave={handleSave}
                  />
                )}
                {selectedSection === 3 && (
                  <DisplaySection
                    settings={settings}
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
                    onSave={handleSave}
                  />
                )}
                {selectedSection === 4 && (
                  <LibrarySection
                    folders={libraryFolders}
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
                    scanning={scanning}
                    scanCount={scanCount}
                    onAddFolder={handleAddFolder}
                    onRescan={handleRescan}
                    onRemoveFolder={handlePromptRemoveFolder}
                  />
                )}
                {selectedSection === 5 && <AboutSection />}
              </div>
            </div>

            {/* Column 3: Help Panel */}
            <Panel className="ah-settings-help">
              <h3
                className="ah-text-label-l"
                style={{ margin: 0, fontSize: 25, fontWeight: 800 }}
              >
                {helpTitle}
              </h3>
              <p
                className="ah-text-body"
                style={{
                  margin: 0,
                  fontSize: 22,
                  lineHeight: 1.45,
                  color: 'var(--ink-soft)',
                }}
              >
                {helpText}
              </p>
            </Panel>
          </div>
        </Screen>

        {/* Input Chooser Modal */}
        <InputChooser
          isOpen={chooserOpen}
          targetMic={chooserTargetMic}
          configuredMics={configuredMics}
          onClose={() => setChooserOpen(false)}
          onAdded={(micNum) => {
            const nextIdx = configuredMics.length;
            setZone('rows');
            setRowForSection(0, nextIdx);
          }}
          onChangedInput={() => {
            // Updated input stays on mic page
          }}
        />

        {/* Calibrate Latency Modal */}
        <CalibrateLatency
          isOpen={calibrateOpen}
          configuredMics={configuredMics}
          onClose={() => setCalibrateOpen(false)}
        />

        {/* Confirm Remove Folder Modal */}
        {confirmFolder && (
          <ConfirmDialog
            title="Remove folder"
            message={`Remove ${formatFolderPath(confirmFolder.path).displayPath}? Its ${confirmFolder.song_count.toLocaleString('en')} songs leave the library. The files stay on disk.`}
            confirmLabel="Remove folder"
            cancelLabel="Cancel"
            initialFocus="cancel"
            onConfirm={handleConfirmRemoveFolder}
            onCancel={() => setConfirmFolder(null)}
          />
        )}
      </div>
    </ScopeProvider>
  );
}
