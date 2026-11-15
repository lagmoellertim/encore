import React, { useState } from 'react';
import { Stage, Screen, Button, Slider, SettingRow, Overlay, cx } from '../design-system/encore';

/** The test songs' fields the tiles show. */
interface Song {
  title: string;
  artist: string;
  year?: number;
  art?: { bg: string; fg: string };
}
import { useFocusable, FocusRegion } from './index';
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
  { title: 'Solar Flare', artist: 'Encore', year: 2024, art: { bg: '#520F1E', fg: '#E8F26D' } },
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
      <button
        type="button"
        className={cx('enc-btn enck-row', focused && 'is-focus')}
        {...(focused ? { 'data-focus': '' } : {})}
        style={{ width: '100%', minHeight: 120, flexDirection: 'column', alignItems: 'flex-start', justifyContent: 'center' }}
        onClick={focusSelf}
      >
        <b className="enck-row-title">{song.title}</b>
        <span className="enck-row-sub">{song.artist}</span>
      </button>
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
      className={cx('enc-btn', focused && 'is-focus')} {...(focused ? { 'data-focus': '' } : {})}
      style={{
        padding: '10px 16px',
        background: focused ? 'var(--enc-raised-2)' : 'var(--enc-raised)',
        borderRadius: 8,
        display: 'flex',
        justifyContent: 'space-between',
        alignItems: 'center',
        cursor: 'pointer',
        fontSize: 18,
        fontWeight: 600,
        color: 'var(--enc-text)',
      }}
    >
      <span>{label}</span>
      <span style={{ fontSize: 13, color: 'var(--enc-text-3)' }}>Confirm to delete</span>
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
      className={cx('enc-btn', focused && 'is-focus')} {...(focused ? { 'data-focus': '' } : {})}
      style={{
        padding: '8px 16px',
        borderRadius: 20,
        background: selected ? 'var(--enc-ivory)' : 'var(--enc-raised)',
        color: selected ? 'var(--enc-ink)' : 'var(--enc-text)',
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

/** The focus contract test page (dev only, `?focus-test`): test-focus-manager.ts and test-input-router.ts drive it. */
export function FocusContractTest() {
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
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--enc-text)' }}>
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
                  background: 'var(--enc-panel)',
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
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--enc-text)' }}>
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
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--enc-text)' }}>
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
                <h3 style={{ fontSize: 20, fontWeight: 700, color: 'var(--enc-text)' }}>
                  4. List (Focus Never Lost on Delete)
                </h3>
                <button
                  ref={resetListBtn.ref}
                  {...resetListBtn.focusProps}
                  type="button"
                  className={cx('enc-btn enck-button is-secondary is-m', resetListBtn.focused && 'is-focus')} {...(resetListBtn.focused ? { 'data-focus': '' } : {})}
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
                    <div style={{ padding: 16, color: 'var(--enc-text-3)', fontStyle: 'italic' }}>
                      List is empty. Focus moves to primary action (Reset List)!
                    </div>
                  )}
                </div>
              </FocusRegion>
            </div>

            <div>
              <h3 style={{ fontSize: 20, fontWeight: 700, marginBottom: 12, color: 'var(--enc-text)' }}>
                5. Modal Overlay (Takes & Returns Focus)
              </h3>
              <button
                ref={openOverlayBtn.ref}
                {...openOverlayBtn.focusProps}
                type="button"
                className={cx('enc-btn enck-button is-primary is-l', openOverlayBtn.focused && 'is-focus')} {...(openOverlayBtn.focused ? { 'data-focus': '' } : {})}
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
                  background: 'var(--enc-raised-2)',
                  padding: 36,
                  borderRadius: 24,
                  width: 500,
                  display: 'flex',
                  flexDirection: 'column',
                  gap: 20,
                  border: '1px solid var(--enc-rule)',
                }}
              >
                <h2 style={{ fontSize: 28, fontWeight: 800, color: 'var(--enc-text)' }}>
                  Test Overlay Dialog
                </h2>
                <p style={{ color: 'var(--enc-text-3)', fontSize: 18 }}>
                  Focus has been transferred to this overlay scope. Closing it will return focus to the opening button.
                </p>
                <div style={{ display: 'flex', gap: 16, marginTop: 12 }}>
                  <button
                    ref={overlayActionBtn.ref}
                    {...overlayActionBtn.focusProps}
                    type="button"
                    className={cx('enc-btn enck-button is-primary is-l', overlayActionBtn.focused && 'is-focus')} {...(overlayActionBtn.focused ? { 'data-focus': '' } : {})}
                  >
                    Overlay Action ({confirmCount})
                  </button>
                  <button
                    ref={overlayCloseBtn.ref}
                    {...overlayCloseBtn.focusProps}
                    type="button"
                    className={cx('enc-btn enck-button is-secondary is-l', overlayCloseBtn.focused && 'is-focus')} {...(overlayCloseBtn.focused ? { 'data-focus': '' } : {})}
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
