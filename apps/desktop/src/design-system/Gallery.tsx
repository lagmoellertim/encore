// Dev-only component gallery: open the Vite dev server with `?ah-gallery`.
// Use it to eyeball components against the After Hours design system after changing them.
import { useState, useEffect } from 'react';
import {
  Avatar, Button, DifficultyMeter, Icon, iconNames, IconButton, InputGlyph, LetterRail, LyricLine, MicCard, MicLevel, MicTag, Notice, PartyStatus,
  Picker, PitchLane, PlayerChip, ScoreCard, Screen, Segmented, SettingRow, Slider, SongTile, Stage, StarRating, TabBar, Tag, Toggle,
  Overlay, Toast, MicStrip, KeyButton, SideNav, MIC_COLORS, Menu, RatingPop, Stepper, SkipPrompt,
  SearchField, SongRow, OnScreenKeyboard,
  MicColorPicker, InputGrid, ConfirmDialog, ConfirmDialogCard,
  MicSlot, SingerPicker, SoundRow, capitalizeAsTyped,
  stepMicColor, moveInputGrid,
  type Song, type MicStripItem, type MicColor,
} from '.';
import { FocusGalleryTest } from './FocusGalleryTest';

const SONGS: Song[] = [
  { title: 'Midnight Ferris Wheel', artist: 'Juno Vale', year: 2019, art: { bg: '#2B2D7A', fg: '#FF8A5B' } },
  { title: 'Paper Crowns', artist: 'The Lanterns', year: 2008, art: { bg: '#0F5257', fg: '#F2E86D', cx: 38, cs: 48 } },
  { title: 'Neon Harbour', artist: 'Sola & Kit', year: 1986, art: { bg: '#5B1A3A', fg: '#7FD1FF', cy: 38, band: 80 } },
  { title: 'Slow Satellites', artist: 'Marlow', year: 1997, art: { bg: '#1E3D2F', fg: '#FFB3C7', cx: 62 } },
];

const GLYPH_ACTIONS = ['confirm', 'back', 'secondary', 'search', 'prev', 'next', 'jumpPrev', 'jumpNext', 'options', 'menu', 'move', 'scroll'] as const;
const GLYPH_ROWS = [
  { name: 'Xbox', device: 'pad', family: 'xbox' },
  { name: 'PlayStation', device: 'pad', family: 'playstation' },
  { name: 'Nintendo', device: 'pad', family: 'nintendo' },
  { name: 'Keyboard', device: 'key', family: undefined },
] as const;

export default function Gallery() {
  const [galleryMode, setGalleryMode] = useState<'components' | 'focus'>(() => {
    const params = new URLSearchParams(window.location.search);
    if (params.get('ah-gallery') === 'focus' || params.has('focus-test')) {
      return 'focus';
    }
    return 'components';
  });

  useEffect(() => {
    (window as any).__setGalleryMode = setGalleryMode;
    (window as any).__settingsDS = { stepMicColor, moveInputGrid };
    (window as any).__getReadyDS = { capitalizeAsTyped };
  }, []);

  const [tab, setTab] = useState(0);
  const [mode, setMode] = useState(1);
  const [vol, setVol] = useState(70);
  const [pick, setPick] = useState(0);
  const [on, setOn] = useState(true);
  const [overlayOpen, setOverlayOpen] = useState(false);
  const [keyShift, setKeyShift] = useState(-2);
  const [guideVol, setGuideVol] = useState(50);
  const [micColorVal, setMicColorVal] = useState<MicColor>('green');
  const [inputGridSelected, setInputGridSelected] = useState(2);
  const [confirmDialogOpen, setConfirmDialogOpen] = useState(false);
  const [confirmDialogConfirmed, setConfirmDialogConfirmed] = useState(false);
  const [galleryPreviewPlaying, setGalleryPreviewPlaying] = useState(false);
  const [galleryKeyShift, setGalleryKeyShift] = useState(-2);
  const [galleryGuideVol, setGalleryGuideVol] = useState(50);
  const [galleryPickerDiff, setGalleryPickerDiff] = useState<'Easy' | 'Normal' | 'Hard'>('Normal');
  const [galleryPicker12Diff, setGalleryPicker12Diff] = useState<'Easy' | 'Normal' | 'Hard'>('Normal');
  const [galleryPickerSinger, setGalleryPickerSinger] = useState<string | null>('Ana');
  const [pickerOverlayOpen, setPickerOverlayOpen] = useState(false);
  const [sheetOverlayOpen, setSheetOverlayOpen] = useState(false);

  const sample4Mics: MicStripItem[] = [
    { number: 1, color: 'cyan', status: 'connected', level: 0.7 },
    { number: 2, color: 'pink', status: 'missing' },
    { number: 3, color: 'yellow', status: 'needs_identifying' },
    { number: 4, color: 'purple', status: 'connected', level: 0.2 },
  ];

  const sample8Mics: MicStripItem[] = MIC_COLORS.slice(0, 8).map((color, i) => ({
    number: i + 1,
    color,
    status: 'connected',
    level: i % 2 === 0 ? 0.4 : 0,
  }));

  const sample12Mics: MicStripItem[] = MIC_COLORS.map((color, i) => ({
    number: i + 1,
    color,
    status: i === 4 ? 'missing' : 'connected',
  }));

  if (galleryMode === 'focus') {
    return <FocusGalleryTest />;
  }

  return (
    <Stage>
      <Screen
        title="Component gallery"
        count="After Hours"
        onBack={() => history.back()}
        status={
          <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
            <Button variant="secondary" size="m" onClick={() => setGalleryMode('focus')}>
              Focus Test
            </Button>
            <PartyStatus players={['Ana', 'Ben', 'Cleo', 'Dev', 'Eli', 'Fay', 'Gus']} mics={[0.6, 0.3, 0.8, 0.1]} colors={['cyan', 'pink', 'yellow', 'purple']} />
          </div>
        }
        hints={[
          { action: 'move', label: 'Move' },
          { action: 'confirm', label: 'Sing this' },
          { action: 'favorite', label: 'Favorite' },
          { action: 'options', label: 'Sort' },
          { action: 'menu', label: 'Mic check' },
          { action: 'back', label: 'Back' },
        ]}
      >
        <div style={{ display: 'grid', alignContent: 'start', gap: 32, height: '100%', overflowY: 'auto', padding: 12 }}>
          <TabBar tabs={['All songs', 'Favorites', 'Recently played', 'Duets', '70s & 80s', '90s', '2000s+']} value={tab} onChange={setTab} />
          <div style={{ display: 'flex', gap: 28 }}>
            {SONGS.map((s, i) => <div key={i} style={{ width: 220 }}><SongTile song={s} focused={i === 1} duet={i === 2} favorite={i === 1} /></div>)}
            <LetterRail available="ABCMNPS" active="M" height={300} />
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <div style={{ display: 'flex', gap: 12 }}><Tag>2019</Tag><Tag>Pop</Tag><Tag mics={[1, 2]} colors={['cyan', 'pink']}>Duet</Tag></div>
              <DifficultyMeter level={3} />
              <StarRating value={4} />
              <div style={{ display: 'flex', gap: 16 }}><Button action="confirm" icon="mic">Sing this</Button><IconButton icon="heart" label="Favorite" pressed /></div>
              <Button variant="secondary" size="m">Clear</Button>
            </div>
          </div>
          <div style={{ display: 'flex', gap: 24, alignItems: 'flex-start' }}>
            <MicCard mic={1} color="cyan" player="Ana" part="A" focused />
            <MicCard mic={2} color="pink" player={null} part="B" />
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <PlayerChip name="Ben" turns={0} />
              <PlayerChip name="Ana" mic={1} color="cyan" part="A" />
              <PlayerChip add="Guest" />
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: 620 }}>
              <Segmented options={['Together', 'Duet', 'Battle']} value={mode} onChange={setMode} />
              <Notice>Nobody is on Part B. The guide vocal will sing it.</Notice>
              <SettingRow label="Volume" focused><Slider value={vol} onChange={setVol} label="Volume" /></SettingRow>
              <SettingRow label="Background"><Picker options={['Music video', 'Artwork', 'Plain']} value={pick} onChange={setPick} label="Background" /></SettingRow>
              <SettingRow label="Live score"><Toggle checked={on} onChange={setOn} label="Live score" /></SettingRow>
              <MicLevel mic={3} color="yellow" label="Mic 3" level={0.6} />
            </div>
          </div>
          {/* ScoreCard regular states & RatingPop */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">ScoreCard & RatingPop</span>
            <div style={{ display: 'flex', gap: 16, alignItems: 'center' }}>
              <ScoreCard name="Ana" mic={1} color="cyan" score={8420} rating="perfect" />
              <ScoreCard name="Ben" mic={2} color="pink" score={7310} rating="great" />
              <ScoreCard name="Cleo" mic={3} color="yellow" score={5120} rating="good" />
              <ScoreCard name="Dev" mic={4} color="purple" score={0} notScored />
              <ScoreCard name="Dana" mic={5} color="orange" score={3200} dimmed />
              <Avatar name="Eli" mic={6} color="mint" size="l" />
            </div>
            {/* RatingPop plain words */}
            <div style={{ display: 'flex', gap: 24, alignItems: 'center' }}>
              <span className="ah-text-caption text-white/70">RatingPop plain words:</span>
              <RatingPop rating="good" />
              <RatingPop rating="great" />
              <RatingPop rating="perfect" />
            </div>
          </div>

          {/* 8 narrow cards in one row fitting 10,000 next to Perfect! without clipping */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">8 narrow cards in one row (10,000 + Perfect!)</span>
            <div style={{ width: 1728, display: 'flex', gap: 10 }}>
              {MIC_COLORS.slice(0, 8).map((color, i) => (
                <ScoreCard
                  key={color}
                  name={['Ana', 'Ben', 'Chris', 'Dana', 'Elias', 'Farah', 'Gus', 'Hana'][i]}
                  mic={i + 1}
                  color={color}
                  score={10000}
                  rating="perfect"
                  narrow
                />
              ))}
            </div>
          </div>

          {/* PitchLane reference */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">PitchLane (ink now-line)</span>
            <PitchLane
              part="A"
              now={2}
              height={200}
              singers={[{ name: 'Ana', mic: 1, color: 'cyan' }, { name: 'Cleo', mic: 3, color: 'yellow' }]}
              notes={[{ start: 0.5, dur: 1, pitch: 4 }, { start: 1.6, dur: 1.2, pitch: 6 }, { start: 3, dur: 1.5, pitch: 8, gold: true }, { start: 4.8, dur: 1, pitch: 5 }]}
              bubbles={[{ mic: 1, color: 'cyan', pitch: 6, trail: [6, 5.8, 5.5, 5] }, { mic: 3, color: 'yellow', pitch: 5, trail: [5, 5, 4.6] }]}
            />
          </div>

          {/* LyricLine: no box, dark edge shadow over bright background, lime wipe, lead-in dots */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">LyricLine (dark edge shadow over bright background)</span>
            <div
              style={{
                width: 1200,
                height: 240,
                borderRadius: 24,
                background: 'linear-gradient(135deg, #FFF6E5 0%, #FFFFFF 50%, #E8F0FE 100%)',
                position: 'relative',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                overflow: 'hidden',
              }}
            >
              <LyricLine
                leadIn={2}
                syllables={[
                  { text: 'Every ', wipe: 1 },
                  { text: 'light ', wipe: 1 },
                  { text: 'is ', wipe: 1 },
                  { text: 'ours ', wipe: 0.6 },
                  { text: 'to ', wipe: 0 },
                  { text: 'know' },
                ]}
                next="Sing it out across the water"
                size={60}
                nextSize={32}
              />
            </div>
          </div>

          {/* Menu with Stepper & Slider, and SkipPrompt */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">Menu (Pause menu with Stepper & Slider) & SkipPrompt</span>
            <div style={{ display: 'flex', gap: 48, alignItems: 'flex-start' }}>
              <Menu
                title="Paused"
                subtitle="Neon Harbor · The Late Trains"
                focusedIndex={0}
                items={[
                  { label: 'Resume', primary: true },
                  { label: 'Restart song' },
                  {
                    label: 'Key',
                    control: <Stepper value={keyShift} onChange={setKeyShift} min={-6} max={6} />,
                  },
                  {
                    label: 'Guide vocal',
                    control: (
                      <Slider
                        value={guideVol}
                        onChange={setGuideVol}
                        min={0}
                        max={100}
                        step={10}
                        format={(v) => `${v}%`}
                      />
                    ),
                  },
                  { label: 'End song' },
                  { label: 'Quit to library' },
                ]}
              />

              <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
                <span className="ah-text-title-m">SkipPrompt</span>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                  <SkipPrompt label="Skip intro" />
                  <SkipPrompt label="Skip break" />
                  <SkipPrompt label="Skip outro" />
                </div>
                <span className="ah-text-title-m">Standalone Stepper</span>
                <Stepper value={keyShift} onChange={setKeyShift} min={-6} max={6} />
              </div>
            </div>
          </div>
          {/* 12 Mic Ring Colors */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">Mic ring palette (12 colors)</span>
            <div style={{ display: 'flex', gap: 16, flexWrap: 'wrap' }}>
              {MIC_COLORS.map((color, i) => (
                <div key={color} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8, minWidth: 80 }}>
                  <MicTag mic={i + 1} color={color} variant="number" size={44} />
                  <span className="ah-text-caption" style={{ textTransform: 'capitalize' }}>{color}</span>
                </div>
              ))}
            </div>
          </div>
          {/* MicStrip states */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">MicStrip</span>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>0 mics (empty):</span>
                <MicStrip mics={[]} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>1 mic:</span>
                <MicStrip mics={sample4Mics.slice(0, 1)} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>2 mics:</span>
                <MicStrip mics={sample4Mics.slice(0, 2)} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>4 mics (mixed):</span>
                <MicStrip mics={sample4Mics} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>8 mics (full 40px):</span>
                <MicStrip mics={sample8Mics} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
              <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
                <span className="ah-text-body" style={{ width: 140 }}>12 mics (shrunk):</span>
                <MicStrip mics={sample12Mics} onOpenMicCheck={() => setOverlayOpen(true)} />
              </div>
            </div>
          </div>

          {/* Screen header variants (the routes that use reduced and none are still legacy) */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">Screen header variants</span>
            <div data-gallery-header="full" style={{ position: 'relative', height: 360, overflow: 'hidden', border: '2px solid var(--line)' }}>
              <Screen
                variant="full"
                tabs={<TabBar tabs={['Library', 'Settings']} value={0} onChange={() => {}} />}
                status={<MicStrip mics={sample4Mics} />}
                hints={[{ action: 'confirm', label: 'Sing' }, { action: 'menu', label: 'Mic check' }]}
              >
                <span className="ah-text-body">Tab routes: Library, Get songs, Settings</span>
              </Screen>
            </div>
            <div data-gallery-header="reduced" style={{ position: 'relative', height: 360, overflow: 'hidden', border: '2px solid var(--line)' }}>
              <Screen
                variant="reduced"
                title={SONGS[0].title}
                artist={SONGS[0].artist}
                onBack={() => {}}
                status={<MicStrip mics={sample4Mics} />}
                hints={[{ action: 'confirm', label: 'Change' }, { action: 'back', label: 'Back' }]}
              >
                <span className="ah-text-body">Get Ready, Results</span>
              </Screen>
            </div>
            <div data-gallery-header="none" style={{ position: 'relative', height: 200, overflow: 'hidden', border: '2px solid var(--line)' }}>
              <Screen variant="none">
                <span className="ah-text-body">No header and no hint bar (Sing)</span>
              </Screen>
            </div>
          </div>

          {/* SideNav */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">SideNav</span>
            <div data-gallery-sidenav style={{ display: 'flex', gap: 48 }}>
              <SideNav items={[{ label: 'Mics', icon: 'mic' }, { label: 'Audio' }, { label: 'Library' }]} value={0} />
              <SideNav items={[{ label: 'Mics', icon: 'mic' }, { label: 'Audio' }, { label: 'Library' }]} value={0} focusedIndex={1} />
            </div>
          </div>

          {/* Settings components */}
          <div data-gallery-settings style={{ display: 'flex', flexDirection: 'column', gap: 32 }}>
            <span className="ah-text-title-m">Settings components</span>

            {/* SettingRow forms: unfocused and focused */}
            <div data-gallery-settingrows style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <span className="ah-text-overline text-white/70">SettingRow forms (unfocused &amp; focused)</span>
              <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 24, maxWidth: 1800 }}>
                {/* 1. Slider */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Slider (unfocused)</span>
                  <SettingRow label="Music volume">
                    <Slider value={vol} onChange={setVol} label="Music volume" />
                  </SettingRow>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Slider (focused)</span>
                  <SettingRow label="Music volume" focused>
                    <Slider value={vol} onChange={setVol} label="Music volume" focused />
                  </SettingRow>
                </div>

                {/* 2. Picker */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Picker (unfocused)</span>
                  <SettingRow label="Lanes">
                    <Picker options={['Per part', 'Per mic']} value={0} label="Lanes" />
                  </SettingRow>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Picker (focused)</span>
                  <SettingRow label="Lanes" focused>
                    <Picker options={['Per part', 'Per mic']} value={0} label="Lanes" focused />
                  </SettingRow>
                </div>

                {/* 3. Toggle */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Toggle (unfocused)</span>
                  <SettingRow label="Music videos">
                    <Toggle checked={on} onChange={setOn} label="Music videos" />
                  </SettingRow>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Toggle (focused)</span>
                  <SettingRow label="Music videos" focused>
                    <Toggle checked={on} onChange={setOn} label="Music videos" />
                  </SettingRow>
                </div>

                {/* 4. Opening row */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Opening row (unfocused)</span>
                  <SettingRow
                    lead={<MicTag mic={1} color="cyan" variant="number" />}
                    label="Mic 1"
                    detail="USB Audio Device (2) · Input 1"
                    opens
                  />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Opening row (focused)</span>
                  <SettingRow
                    lead={<MicTag mic={1} color="cyan" variant="number" />}
                    label="Mic 1"
                    detail="USB Audio Device (2) · Input 1"
                    opens
                    focused
                  />
                </div>

                {/* 5. Action row */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Action row (unfocused)</span>
                  <SettingRow action icon="plus" label="Add folder" />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Action row (focused)</span>
                  <SettingRow action icon="plus" label="Add folder" focused />
                </div>

                {/* 6. Danger action row */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Danger action row (unfocused)</span>
                  <SettingRow action tone="danger" icon="close" label="Remove mic" />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Danger action row (focused)</span>
                  <SettingRow action tone="danger" icon="close" label="Remove mic" focused />
                </div>

                {/* 7. Folder row */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Folder row (unfocused)</span>
                  <SettingRow
                    lead={
                      <span className="ah-setting-folder-tile">
                        <Icon name="folder" size={28} />
                      </span>
                    }
                    label={
                      <span className="ah-setting-folder-path">
                        <span className="dim">~/Music/</span>Karaoke
                      </span>
                    }
                    sub="312 songs · Default"
                  >
                    <IconButton icon="close" size="s" label="Remove folder" />
                  </SettingRow>
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Folder row (focused)</span>
                  <SettingRow
                    lead={
                      <span className="ah-setting-folder-tile">
                        <Icon name="folder" size={28} />
                      </span>
                    }
                    label={
                      <span className="ah-setting-folder-path">
                        <span className="dim">~/Music/</span>Karaoke
                      </span>
                    }
                    sub="312 songs · Default"
                    focused
                  >
                    <IconButton icon="close" size="s" label="Remove folder" />
                  </SettingRow>
                </div>
              </div>
            </div>

            {/* MicColorPicker */}
            <div data-gallery-miccolorpicker style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <span className="ah-text-overline text-white/70">MicColorPicker (Red and Blue taken, wraps past taken)</span>
              <div style={{ display: 'flex', gap: 32, alignItems: 'center', flexWrap: 'wrap' }}>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Interactive (unfocused)</span>
                  <MicColorPicker
                    value={micColorVal}
                    onChange={setMicColorVal}
                    taken={['red', 'blue']}
                  />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Focused</span>
                  <MicColorPicker
                    value={micColorVal}
                    onChange={setMicColorVal}
                    taken={['red', 'blue']}
                    focused
                  />
                </div>
              </div>
            </div>

            {/* InputGrid */}
            <div data-gallery-inputgrid style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <span className="ah-text-overline text-white/70">
                InputGrid (32 inputs, 16 per row, 3 and 4 used by cyan &amp; pink, live levels, lit channel)
              </span>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 24, maxWidth: 1000 }}>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Click to select (used 3 &amp; 4 can't be picked)</span>
                  <InputGrid
                    inputs={32}
                    selected={inputGridSelected}
                    onSelect={setInputGridSelected}
                    used={{ 3: 'cyan', 4: 'pink' }}
                    litChannel={5}
                    levels={{ 1: 0.2, 2: 0.65, 5: 0.9, 12: 0.4, 20: 0.7 }}
                  />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Focused</span>
                  <InputGrid
                    inputs={32}
                    selected={inputGridSelected}
                    onSelect={setInputGridSelected}
                    used={{ 3: 'cyan', 4: 'pink' }}
                    litChannel={5}
                    levels={{ 1: 0.2, 2: 0.65, 5: 0.9, 12: 0.4, 20: 0.7 }}
                    focused
                  />
                </div>
              </div>
            </div>

            {/* ConfirmDialog */}
            <div data-gallery-confirmdialog style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
              <span className="ah-text-overline text-white/70">ConfirmDialog (one sentence, danger button, Cancel)</span>
              <div style={{ display: 'flex', gap: 32, alignItems: 'flex-start', flexWrap: 'wrap' }}>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Card: Focus on Cancel (default)</span>
                  <ConfirmDialogCard
                    message="Remove Mic 2? Its color and settings are lost; the input can be added again."
                    confirmLabel="Remove mic"
                    cancelLabel="Cancel"
                    focusedButton="cancel"
                  />
                </div>
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
                  <span className="ah-text-caption text-white/50">Card: Focus on Confirm (danger)</span>
                  <ConfirmDialogCard
                    message="Remove ~/Music/Karaoke? Its 312 songs leave the library. The files stay on disk."
                    confirmLabel="Remove folder"
                    cancelLabel="Cancel"
                    focusedButton="confirm"
                  />
                </div>
              </div>
              <div>
                <Button variant="secondary" size="m" onClick={() => setConfirmDialogOpen(true)}>
                  Open ConfirmDialog Modal Demo
                </Button>
                {confirmDialogConfirmed ? (
                  <span className="ah-text-caption text-lime-400" style={{ marginLeft: 16 }}>Confirmed!</span>
                ) : null}
              </div>
            </div>
          </div>

          {/* Toast notifications */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">Toasts</span>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 16 }}>
              <Toast message="Mic 2 disconnected" tone="warn" />
              <Toast message="Mic 2 is back" tone="success" />
              <Toast message="Song added" tone="info" />
              <Toast message="2 songs added" tone="default" />
              <Toast message="Download failed: Paper Crowns" tone="error" />
            </div>
          </div>

          {/* KeyButton on-screen keyboard keys */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">KeyButton</span>
            <div style={{ display: 'flex', gap: 12, alignItems: 'center' }}>
              <KeyButton label="A" />
              <KeyButton label="B" />
              <KeyButton label="C" focused />
              <KeyButton label="Space" span={3} action="jumpNext" />
              <KeyButton label="Delete" span={3} action="secondary" focused />
              <KeyButton label="Done" span={2} />
              <Button variant="secondary" size="m" onClick={() => setOverlayOpen(true)}>
                Open Overlay Demo
              </Button>
            </div>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <span className="ah-text-caption text-white/70" style={{ width: 140 }}>Compact 72 px:</span>
              <KeyButton label="A" size="compact" />
              <KeyButton label="123" size="compact" span={2} />
              <KeyButton label="Space" size="compact" span={3} focused />
              <KeyButton label="Delete" size="compact" span={2} />
              <KeyButton label="Done" size="compact" span={2} />
            </div>
          </div>

          {/* SearchField */}
          <div data-gallery-searchfield style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">SearchField</span>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: 900 }}>
              <div>
                <span className="ah-text-caption text-white/70">With query and count:</span>
                <SearchField value="queen" count={6} onChange={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">With no count:</span>
                <SearchField value="xyz" count={0} onChange={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">With close button:</span>
                <SearchField value="bohemian" showClose onClose={() => {}} onChange={() => {}} />
              </div>
            </div>
          </div>

          {/* SongRow */}
          <div data-gallery-songrow style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">SongRow</span>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12, width: 900 }}>
              <div>
                <span className="ah-text-caption text-white/70">Exact highlight:</span>
                <SongRow
                  song={{ title: 'Dancing Queen', artist: 'ABBA', year: 1976, duration: '3:51', art: { bg: '#8B1E4A', fg: '#FFB5D5' } }}
                  titleRanges={[[8, 13]]}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">Whole-word typo highlight:</span>
                <SongRow
                  song={{ title: 'Bohemian Rhapsody', artist: 'Queen', year: 1975, duration: '5:55', art: { bg: '#1B3B6F', fg: '#99C1DE' } }}
                  titleRanges={[[0, 8]]}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">Filled heart (favorited):</span>
                <SongRow
                  song={{ title: 'Another One Bites the Dust', artist: 'Queen', year: 1980, duration: '3:34', art: { bg: '#5E2B87', fg: '#C77DFF' } }}
                  favorite={true}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">Dimmed broken row:</span>
                <SongRow
                  song={{ title: 'Toxic', artist: 'Britney Spears', year: 2003, duration: '3:18', art: { bg: '#2D6A4F', fg: '#74C69D' } }}
                  broken={true}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70">Playing row (preview indicator):</span>
                <SongRow
                  song={{ title: 'Paper Crowns', artist: 'Juno Vale', year: 2019, duration: '3:45', art: { bg: '#2B2D7A', fg: '#FF8A5B' } }}
                  playing={true}
                />
              </div>
            </div>
          </div>

          {/* OnScreenKeyboard */}
          <div data-gallery-keyboard style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">OnScreenKeyboard</span>
            <div style={{ display: 'flex', gap: 48, flexWrap: 'wrap' }}>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Letters layer (interactive — arrow keys move across wide keys, LT/[ switches layer, Enter presses):
                </span>
                <OnScreenKeyboard />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Digits layer (bottom row stays in place at grid row 4):
                </span>
                <OnScreenKeyboard layer="digits" defaultLayer="digits" />
              </div>
            </div>
          </div>

          {/* Get Ready Components (doc-29 / bd-p2.28.2) */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }} data-gallery-get-ready>
            <span className="ah-text-title-m">Get Ready — MicSlot</span>
            <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(420px, 1fr))', gap: 20 }}>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Default connected slot:
                </span>
                <MicSlot mic={1} color="cyan" singer="Ana" difficulty="Normal" level={0.7} onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Long name (ellipsed at 30 chars):
                </span>
                <MicSlot mic={2} color="pink" singer="Alexandrina Maria Da Silva Pereira" difficulty="Hard" level={0.4} onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  No name (Guest in white 62%):
                </span>
                <MicSlot mic={3} color="yellow" singer={null} difficulty="Easy" level={0.5} onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Missing mic (dimmed 60%, warn notice):
                </span>
                <MicSlot mic={2} color="pink" singer={null} difficulty="Hard" status="missing" onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Needs identifying (warn notice):
                </span>
                <MicSlot mic={4} color="purple" singer="Ben" difficulty="Normal" status="needs_identifying" onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Focused slot (lime ring, same background):
                </span>
                <MicSlot mic={1} color="cyan" singer="Ana" difficulty="Normal" level={0.8} focused onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Lifted slot (scaled 1.03, shadow, white outline):
                </span>
                <MicSlot mic={3} color="yellow" singer="Cleo" difficulty="Normal" level={0.3} lifted onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Lifted with reduced motion (no scale):
                </span>
                <MicSlot mic={3} color="yellow" singer="Cleo" difficulty="Normal" level={0.3} lifted reduceMotion onRemove={() => {}} />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  variant="add" (Add a mic tile):
                </span>
                <MicSlot variant="add" />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  variant="add" focused:
                </span>
                <MicSlot variant="add" focused />
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
            <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
              <span className="ah-text-title-m">Get Ready — SingerPicker & Pad Name Sheet</span>
              <Button variant="secondary" size="m" onClick={() => setPickerOverlayOpen(true)}>
                Open Picker Overlay
              </Button>
              <Button variant="secondary" size="m" onClick={() => setSheetOverlayOpen(true)}>
                Open Pad Sheet Overlay
              </Button>
            </div>
            <div style={{ display: 'flex', gap: 32, flexWrap: 'wrap', alignItems: 'flex-start' }}>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Picker with 2 names (interactive inline card, Left/Right changes difficulty):
                </span>
                <SingerPicker
                  overlay={false}
                  mic={3}
                  color="yellow"
                  difficulty={galleryPickerDiff}
                  onDifficultyChange={setGalleryPickerDiff}
                  names={['Ana', 'Ben']}
                  currentSinger={galleryPickerSinger}
                  onSelectName={setGalleryPickerSinger}
                  onSelectGuest={() => setGalleryPickerSinger(null)}
                  onRemove={() => {}}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Picker with 12 names (keeps focused row in view as focus moves):
                </span>
                <SingerPicker
                  overlay={false}
                  mic={1}
                  color="cyan"
                  difficulty={galleryPicker12Diff}
                  onDifficultyChange={setGalleryPicker12Diff}
                  names={['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus', 'Hana', 'Ian', 'Juno', 'Kit', 'Leo']}
                  currentSinger="Juno"
                  otherSlotNames={{ Ben: { mic: 2, color: 'pink' } }}
                  onSelectName={() => {}}
                  onSelectGuest={() => {}}
                  onRemove={() => {}}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Pad Name Sheet (SearchField-style count, OnScreenKeyboard with 76px keys):
                </span>
                <SingerPicker
                  overlay={false}
                  mode="typing"
                  mic={2}
                  color="pink"
                  onSelectName={(name) => alert(`Selected name: ${name}`)}
                />
              </div>
            </div>
          </div>

          <div style={{ display: 'flex', flexDirection: 'column', gap: 24 }}>
            <span className="ah-text-title-m">Get Ready — SoundRow</span>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16, maxWidth: 540 }}>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Transport form stopped:
                </span>
                <SoundRow
                  variant="transport"
                  playing={galleryPreviewPlaying}
                  onTogglePlay={() => setGalleryPreviewPlaying((p) => !p)}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Transport form playing (filled pause glyph in lime disc, PreviewIndicator bars):
                </span>
                <SoundRow
                  variant="transport"
                  playing={true}
                  onTogglePlay={() => {}}
                />
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Value form — Key Stepper (at −2, with sub label):
                </span>
                <SoundRow
                  variant="value"
                  label="Key"
                  sub={galleryKeyShift !== 0 ? `Last time −2` : undefined}
                >
                  <Stepper
                    value={galleryKeyShift}
                    onChange={setGalleryKeyShift}
                    min={-6}
                    max={6}
                    format={(v) => (v === 0 ? 'Original key' : v > 0 ? `+${v}` : `−${Math.abs(v)}`)}
                  />
                </SoundRow>
              </div>
              <div>
                <span className="ah-text-caption text-white/70" style={{ display: 'block', marginBottom: 8 }}>
                  Value form — Guide vocal Slider at 50%:
                </span>
                <SoundRow
                  variant="value"
                  label="Guide vocal"
                  sub={<span className="gval">{galleryGuideVol ? `${galleryGuideVol}%` : 'Off'}</span>}
                >
                  <Slider
                    value={galleryGuideVol}
                    onChange={setGalleryGuideVol}
                    min={0}
                    max={100}
                    step={10}
                    label="Guide vocal"
                  />
                </SoundRow>
              </div>
            </div>
          </div>

          {/* Icons */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            <span className="ah-text-title-m">Icons</span>
            <div style={{ display: 'flex', flexWrap: 'wrap', gap: 16 }}>
              {iconNames.map((name) => (
                <div key={name} style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 8, minWidth: 64 }} data-gallery-icon={name}>
                  <Icon name={name} size={28} />
                  <span className="ah-text-caption text-white/70">{name}</span>
                </div>
              ))}
            </div>
          </div>

          {/* Input glyphs: the reference is docs/design/references/input-glyphs/index.html */}
          <div style={{ display: 'grid', gap: 16 }}>
            <span className="ah-text-title-m">InputGlyph</span>
            {GLYPH_ROWS.map((row) => (
              <div key={row.name} style={{ display: 'flex', alignItems: 'center', gap: 12, flexWrap: 'wrap', background: 'var(--surface)', padding: '12px 20px', borderRadius: 'var(--radius-md)' }}>
                <span className="ah-text-overline" style={{ width: 150 }}>{row.name}</span>
                {GLYPH_ACTIONS.map((a) => <InputGlyph key={a} action={a} device={row.device} family={row.family} />)}
              </div>
            ))}
            <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
              {(['s', 'm', 'l'] as const).map((size) => (
                <span key={size} style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <InputGlyph action="confirm" device="pad" family="playstation" size={size} />
                  <InputGlyph action="prev" device="pad" family="xbox" size={size} />
                  <InputGlyph action="confirm" device="key" size={size} />
                </span>
              ))}
              <Button action="confirm" device="pad" family="playstation">Sing</Button>
            </div>
          </div>
        </div>
      </Screen>

      {/* Overlay Modal Demo */}
      {overlayOpen && (
        <Overlay title="Overlay demo" onClose={() => setOverlayOpen(false)}>
          <div className="ah-overlay-card">
            <h2 className="ah-overlay-title">Overlay Modal</h2>
            <p className="ah-text-body text-white/70">
              Modal container with scrim, its own focus scope, and B/Esc close. Focus is given back on close.
            </p>
            <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 16, marginTop: 16 }}>
              <Button variant="secondary" size="m" onClick={() => setOverlayOpen(false)}>
                Cancel
              </Button>
              <Button variant="primary" size="m" action="confirm" onClick={() => setOverlayOpen(false)}>
                Close
              </Button>
            </div>
          </div>
        </Overlay>
      )}

      {/* ConfirmDialog Modal Demo */}
      {confirmDialogOpen && (
        <ConfirmDialog
          message="Remove Mic 2? Its color and settings are lost; the input can be added again."
          confirmLabel="Remove mic"
          cancelLabel="Cancel"
          onConfirm={() => {
            setConfirmDialogConfirmed(true);
            setConfirmDialogOpen(false);
          }}
          onCancel={() => setConfirmDialogOpen(false)}
        />
      )}

      {/* SingerPicker Overlay Demo */}
      {pickerOverlayOpen && (
        <SingerPicker
          overlay={true}
          mic={1}
          color="cyan"
          difficulty={galleryPickerDiff}
          onDifficultyChange={setGalleryPickerDiff}
          names={['Ana', 'Ben', 'Chris', 'Dana', 'Eli', 'Fay', 'Gus']}
          currentSinger={galleryPickerSinger}
          onSelectName={(name) => {
            setGalleryPickerSinger(name);
            setPickerOverlayOpen(false);
          }}
          onSelectGuest={() => {
            setGalleryPickerSinger(null);
            setPickerOverlayOpen(false);
          }}
          onRemove={() => setPickerOverlayOpen(false)}
          onClose={() => setPickerOverlayOpen(false)}
        />
      )}

      {/* Pad Name Sheet Overlay Demo */}
      {sheetOverlayOpen && (
        <SingerPicker
          overlay={true}
          mode="typing"
          mic={1}
          color="cyan"
          onSelectName={(name) => {
            setGalleryPickerSinger(name);
            setSheetOverlayOpen(false);
          }}
          onClose={() => setSheetOverlayOpen(false)}
        />
      )}
    </Stage>
  );
}
