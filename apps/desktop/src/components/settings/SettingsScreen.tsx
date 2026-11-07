import React, { useRef, useLayoutEffect, useState, useCallback, useEffect } from 'react';
import {
  Screen,
  TabBar,
  MicStrip,
  SideNav,
  Panel,
  ScreenColor,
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
import { LibrarySection } from './sections/LibrarySection';
import { AboutSection } from './sections/AboutSection';

export function SettingsScreen() {
  const { configuredMics, micLevels, openTab, pushOverlay, addToast } = useShell();
  const { settings, updateSettings } = useSettings();
  const { device } = useInputDevice();
  const isMouseMode = device === 'mouse';

  const rowsContainerRef = useRef<HTMLDivElement>(null);
  const rowsInnerRef = useRef<HTMLDivElement>(null);
  const [scrollOffset, setScrollOffset] = useState(0);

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

  const {
    selectedSection,
    setSelectedSection,
    zone,
    setZone,
    currentRowIndex,
    setRowForSection,
    hints,
    helpTitle,
    helpText,
  } = useSettingsFocus({
    settings,
    onSave: handleSave,
    isMouseMode,
  });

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
  }, [zone, currentRowIndex, selectedSection, isMouseMode]);

  // Reset scroll when section changes
  useEffect(() => {
    setScrollOffset(0);
  }, [selectedSection]);

  const handleFocusRow = useCallback(
    (index: number) => {
      setZone('rows');
      setRowForSection(selectedSection, index);
    },
    [selectedSection, setZone, setRowForSection]
  );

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
          hints={hints}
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
                  <MicsSection
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
                  />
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
                    focusedRow={zone === 'rows' ? currentRowIndex : -1}
                    onFocusRow={handleFocusRow}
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
      </div>
    </ScopeProvider>
  );
}
