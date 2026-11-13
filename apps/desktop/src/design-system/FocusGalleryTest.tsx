import React, { useState } from 'react';
import {
  Stage,
  Screen,
  Button,
  SongTile,
  Slider,
  SettingRow,
  Overlay,
  type Song,
} from './';
import { useFocusable, FocusRegion } from '../focus';
import { InputRouter, useAction, useInputRouterContext } from '../input';

/**
 * Lets tools/dev-harness/test-input-router.ts check `<InputRouter enabled={false}>`: the probe's router
 * must ignore keys, pad and pointer events that the app's own router receives. It records them on
 * window.__disabledRouterProbe.
 */
function DisabledRouterProbeInner() {
  const router = useInputRouterContext();
  const probe = ((window as any).__disabledRouterProbe ??= { events: [] as string[], device: 'key' });
  probe.device = router.device;
  useAction('confirm', () => probe.events.push('confirm'));
  useAction('back', () => probe.events.push('back'));
  useAction('move', (dir) => probe.events.push(`move:${dir}`));
  return null;
}

function DisabledRouterProbe() {
  return (
    <InputRouter enabled={false}>
      <DisabledRouterProbeInner />
    </InputRouter>
  );
}

const TEST_SONGS: Song[] = [
  { title: 'Neon Highway', artist: 'Sola & Kit', year: 1986, art: { bg: '#5B1A3A', fg: '#7FD1FF' } },
  { title: 'Velvet Sunset', artist: 'Juno Vale', year: 2019, art: { bg: '#2B2D7A', fg: '#FF8A5B' } },
  { title: 'Golden Skies', artist: 'Marlow', year: 1997, art: { bg: '#1E3D2F', fg: '#FFB3C7' } },
  { title: 'Electric Echo', artist: 'The Lanterns', year: 2008, art: { bg: '#0F5257', fg: '#F2E86D' } },
  { title: 'Silent River', artist: 'Nova', year: 2021, art: { bg: '#3D1E3A', fg: '#B3FFC7' } },
  { title: 'Solar Flare', artist: 'Aura', year: 2024, art: { bg: '#520F1E', fg: '#E8F26D' } },
];

function FocusableTile({
  id,
  song,
  autoFocus,
}: {
  id: string;
  song: Song;
  autoFocus?: boolean;
}) {
  const { ref, focused, focusSelf, focusProps } = useFocusable({ id, autoFocus });
  return (
    <div ref={ref} {...focusProps} style={{ width: 180 }}>
      <SongTile song={song} focused={focused} onClick={focusSelf} />
    </div>
  );
}

function FocusableListItem({
  id,
  label,
  onDelete,
}: {
  id: string;
  label: string;
  onDelete: () => void;
}) {
  const { ref, focused, focusProps } = useFocusable({
    id,
    onConfirm: onDelete,
  });
  return (
    <div
      ref={ref}
      {...focusProps}
      className={`ah-int ${focused ? 'ah-focused' : ''}`}
      style={{
        padding: '10px 16px',
        background: focused ? 'var(--surface-raised)' : 'var(--surface)',
        borderRadius: 8,
        display: 'flex',
        justifyContent: 'space-between',
        alignItems: 'center',
        cursor: 'pointer',
        fontSize: 18,
        fontWeight: 600,
        color: 'var(--ink)',
      }}
    >
      <span>{label}</span>
      <span style={{ fontSize: 13, color: 'var(--ink-muted)' }}>Confirm to delete</span>
    </div>
  );
}

function FocusablePickerOption({
  id,
  label,
  selected,
  onSelect,
}: {
  id: string;
  label: string;
  selected: boolean;
  onSelect: () => void;
}) {
  const { ref, focused, focusProps } = useFocusable({
    id,
    onConfirm: onSelect,
  });
  return (
    <button
      ref={ref}
      type="button"
      {...focusProps}
      className={`ah-int ${focused ? 'ah-focused' : ''}`}
      style={{
        padding: '8px 16px',
        borderRadius: 20,
        background: selected ? 'var(--focus)' : 'var(--surface)',
        color: selected ? 'var(--on-focus)' : 'var(--ink)',
        border: 'none',
        fontWeight: 700,
        fontSize: 16,
        cursor: 'pointer',
      }}
    >
      {label}
    </button>
  );
}

function FocusableSliderSetting({
  id,
  label,
  value,
  onChange,
}: {
  id: string;
  label: string;
  value: number;
  onChange: (v: number) => void;
}) {
  const { ref, focused, focusProps } = useFocusable({
    id,
    onArrowLeft: () => {
      onChange(Math.max(0, value - 10));
      return true;
    },
    onArrowRight: () => {
      onChange(Math.min(100, value + 10));
      return true;
    },
  });

  return (
    <div ref={ref} {...focusProps}>
      <SettingRow label={label} focused={focused}>
        <Slider value={value} onChange={onChange} label={label} focused={focused} />
      </SettingRow>
    </div>
  );
}

export function FocusGalleryTest() {
  const [listItems, setListItems] = useState(['List Alpha', 'List Beta', 'List Gamma']);
  const [selectedGenre, setSelectedGenre] = useState('Pop');
  const [volume, setVolume] = useState(70);
  const [isOverlayOpen, setIsOverlayOpen] = useState(false);
  const [confirmCount, setConfirmCount] = useState(0);

  const genres = ['Pop', 'Rock', 'Electronic', 'Jazz'];

  // Button to open overlay
  const openOverlayBtn = useFocusable({
    id: 'btn-open-overlay',
    onConfirm: () => setIsOverlayOpen(true),
  });

  // Primary action button to reset list when empty
  const resetListBtn = useFocusable({
    id: 'btn-reset-list',
    isPrimary: true,
    onConfirm: () => setListItems(['List Alpha', 'List Beta', 'List Gamma']),
  });

  // Overlay primary action
  const overlayActionBtn = useFocusable({
    id: 'overlay-action-btn',
    scope: 'overlay-test',
    autoFocus: true,
    onConfirm: () => setConfirmCount((c) => c + 1),
  });

  // Overlay close button
  const overlayCloseBtn = useFocusable({
    id: 'overlay-close-btn',
    scope: 'overlay-test',
    onConfirm: () => setIsOverlayOpen(false),
  });

  return (
    <Stage>
      <DisabledRouterProbe />
      <Screen
        title="Focus Contract Test"
        count="Gallery"
        hints={[
          { action: 'move', label: 'Navigate' },
          { action: 'confirm', label: 'Select' },
          { action: 'back', label: 'Close / Back' },
        ]}
      >
        <div
          data-screen="focus-gallery"
          data-volume={volume}
          data-overlay-open={isOverlayOpen ? 'true' : 'false'}
          data-confirm-count={confirmCount}
          style={{
            display: 'grid',
            gridTemplateColumns: '620px 480px',
            gap: 40,
            height: '100%',
            overflow: 'hidden',
            padding: 20,
          }}
        >
          {/* Left Column: Grid and Looping Picker */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
            <div>
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--ink)' }}>
                1. Scrollable Grid (Translate3D, Safe TV Margins)
              </h3>
              <FocusRegion
                id="test-grid"
                type="grid"
                scroll
                rowHeight={160}
                style={{
                  height: 250,
                  width: '100%',
                  background: 'var(--surface-sunken)',
                  borderRadius: 16,
                  padding: 16,
                  boxSizing: 'border-box',
                }}
              >
                <div
                  style={{
                    display: 'grid',
                    gridTemplateColumns: 'repeat(3, 1fr)',
                    gap: 16,
                  }}
                >
                  {TEST_SONGS.map((song, i) => (
                    <FocusableTile
                      key={i}
                      id={`grid-tile-${i}`}
                      song={song}
                      autoFocus={i === 0}
                    />
                  ))}
                </div>
              </FocusRegion>
            </div>

            <div>
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--ink)' }}>
                2. Looping Picker (Wraps at boundaries)
              </h3>
              <FocusRegion
                id="test-picker"
                type="picker"
                wrap={true}
                orientation="horizontal"
                scroll={false}
              >
                <div style={{ display: 'flex', gap: 12 }}>
                  {genres.map((g) => (
                    <FocusablePickerOption
                      key={g}
                      id={`picker-${g.toLowerCase()}`}
                      label={g}
                      selected={selectedGenre === g}
                      onSelect={() => setSelectedGenre(g)}
                    />
                  ))}
                </div>
              </FocusRegion>
            </div>

            <div>
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--ink)' }}>
                3. In-Place Values (Slider Left/Right steps in place)
              </h3>
              <FocusRegion id="test-settings" type="row" scroll={false}>
                <FocusableSliderSetting
                  id="setting-volume"
                  label="Master Volume"
                  value={volume}
                  onChange={setVolume}
                />
              </FocusRegion>
            </div>
          </div>

          {/* Right Column: List (Focus Never Lost) and Overlay trigger */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
            <div>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', marginBottom: 12 }}>
                <h3 style={{ fontSize: 20, fontWeight: 700, color: 'var(--ink)' }}>
                  4. List (Focus Never Lost on Delete)
                </h3>
                <button
                  ref={resetListBtn.ref}
                  {...resetListBtn.focusProps}
                  type="button"
                  className={`ah-btn ah-int ah-btn-secondary ah-btn-m ${resetListBtn.focused ? 'ah-focused' : ''}`}
                >
                  Reset List
                </button>
              </div>

              <FocusRegion
                id="test-list"
                type="list"
                scroll={false}
                memory={true}
              >
                <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                  {listItems.map((item, i) => (
                    <FocusableListItem
                      key={item}
                      id={`list-item-${i}`}
                      label={item}
                      onDelete={() => {
                        setListItems((prev) => prev.filter((_, idx) => idx !== i));
                      }}
                    />
                  ))}
                  {listItems.length === 0 && (
                    <div style={{ padding: 16, color: 'var(--ink-muted)', fontStyle: 'italic' }}>
                      List is empty. Focus moves to primary action (Reset List)!
                    </div>
                  )}
                </div>
              </FocusRegion>
            </div>

            <div>
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--ink)' }}>
                5. Modal Overlay (Takes & Returns Focus)
              </h3>
              <button
                ref={openOverlayBtn.ref}
                {...openOverlayBtn.focusProps}
                type="button"
                className={`ah-btn ah-int ah-btn-primary ah-btn-l ${openOverlayBtn.focused ? 'ah-focused' : ''}`}
              >
                Open Test Overlay
              </button>
            </div>
          </div>
        </div>

        {/* Modal Overlay Dialog */}
        {isOverlayOpen && (
          <Overlay title="Test overlay" scope="overlay-test" onClose={() => setIsOverlayOpen(false)}>
              <div
                style={{
                  background: 'var(--surface-raised)',
                  padding: 36,
                  borderRadius: 24,
                  width: 500,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 20,
                  border: '1px solid var(--line-strong)',
                }}
              >
                <h2 style={{ fontSize: 28, fontWeight: 800, color: 'var(--ink)' }}>
                  Test Overlay Dialog
                </h2>
                <p style={{ color: 'var(--ink-muted)', fontSize: 18 }}>
                  Focus has been transferred to this overlay scope. Closing it will return focus to the opening button.
                </p>
                <div style={{ display: 'flex', gap: 16, marginTop: 12 }}>
                  <button
                    ref={overlayActionBtn.ref}
                    {...overlayActionBtn.focusProps}
                    type="button"
                    className={`ah-btn ah-int ah-btn-primary ah-btn-l ${overlayActionBtn.focused ? 'ah-focused' : ''}`}
                  >
                    Overlay Action ({confirmCount})
                  </button>
                  <button
                    ref={overlayCloseBtn.ref}
                    {...overlayCloseBtn.focusProps}
                    type="button"
                    className={`ah-btn ah-int ah-btn-secondary ah-btn-l ${overlayCloseBtn.focused ? 'ah-focused' : ''}`}
                  >
                    Close Overlay
                  </button>
                </div>
              </div>
            </Overlay>
        )}
      </Screen>
    </Stage>
  );
}
