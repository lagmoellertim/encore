// Dev-only component gallery: open the Vite dev server with `?ah-gallery`.
// Use it to eyeball components against the After Hours design system after changing them.
import { useState, useEffect } from 'react';
import {
  Avatar, Button, DifficultyMeter, IconButton, InputGlyph, LetterRail, LyricLine, MicCard, MicLevel, Notice, PartyStatus,
  Picker, PitchLane, PlayerChip, ScoreCard, Screen, Segmented, SettingRow, Slider, SongTile, Stage, StarRating, TabBar, Tag, Toggle,
  type Song,
} from '.';
import { FocusGalleryTest } from './FocusGalleryTest';

const SONGS: Song[] = [
  { title: 'Midnight Ferris Wheel', artist: 'Juno Vale', year: 2019, art: { bg: '#2B2D7A', fg: '#FF8A5B' } },
  { title: 'Paper Crowns', artist: 'The Lanterns', year: 2008, art: { bg: '#0F5257', fg: '#F2E86D', cx: 38, cs: 48 } },
  { title: 'Neon Harbour', artist: 'Sola & Kit', year: 1986, art: { bg: '#5B1A3A', fg: '#7FD1FF', cy: 38, band: 80 } },
  { title: 'Slow Satellites', artist: 'Marlow', year: 1997, art: { bg: '#1E3D2F', fg: '#FFB3C7', cx: 62 } },
];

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
  }, []);

  const [tab, setTab] = useState(0);
  const [mode, setMode] = useState(1);
  const [vol, setVol] = useState(70);
  const [pick, setPick] = useState(0);
  const [on, setOn] = useState(true);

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
            <PartyStatus players={['Ana', 'Ben', 'Cleo', 'Dev', 'Eli', 'Fay', 'Gus']} mics={[0.6, 0.3, 0.8, 0.1]} />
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
              <div style={{ display: 'flex', gap: 12 }}><Tag>2019</Tag><Tag>Pop</Tag><Tag mics={[1, 2]}>Duet</Tag></div>
              <DifficultyMeter level={3} />
              <StarRating value={4} />
              <div style={{ display: 'flex', gap: 16 }}><Button action="confirm" icon="mic">Sing this</Button><IconButton icon="heart" label="Favorite" pressed /></div>
              <Button variant="secondary" size="m">Next in line</Button>
            </div>
          </div>
          <div style={{ display: 'flex', gap: 24, alignItems: 'flex-start' }}>
            <MicCard mic={1} player="Ana" part="A" focused />
            <MicCard mic={2} player={null} part="B" />
            <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
              <PlayerChip name="Ben" turns={0} />
              <PlayerChip name="Ana" mic={1} part="A" />
              <PlayerChip add="Guest" />
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 16, width: 620 }}>
              <Segmented options={['Together', 'Duet', 'Battle']} value={mode} onChange={setMode} />
              <Notice>Nobody is on Part B. The guide vocal will sing it.</Notice>
              <SettingRow label="Volume" focused><Slider value={vol} onChange={setVol} label="Volume" /></SettingRow>
              <SettingRow label="Background"><Picker options={['Music video', 'Artwork', 'Plain']} value={pick} onChange={setPick} label="Background" /></SettingRow>
              <SettingRow label="Live score"><Toggle checked={on} onChange={setOn} label="Live score" /></SettingRow>
              <MicLevel mic={3} label="Mic 3" level={0.6} />
            </div>
          </div>
          <div style={{ display: 'flex', gap: 16 }}>
            <ScoreCard name="Ana" mic={1} score={8420} rank={1} rating="perfect" />
            <ScoreCard name="Ben" mic={2} score={7310} rank={2} />
            <ScoreCard name="Cleo" mic={3} score={5120} rank={3} />
            <Avatar name="Dev" mic={4} size="l" />
          </div>
          <PitchLane
            part="A"
            now={2}
            height={200}
            singers={[{ name: 'Ana', mic: 1 }, { name: 'Cleo', mic: 3 }]}
            notes={[{ start: 0.5, dur: 1, pitch: 4 }, { start: 1.6, dur: 1.2, pitch: 6 }, { start: 3, dur: 1.5, pitch: 8, gold: true }, { start: 4.8, dur: 1, pitch: 5 }]}
            bubbles={[{ mic: 1, pitch: 6, trail: [6, 5.8, 5.5, 5] }, { mic: 3, pitch: 5, trail: [5, 5, 4.6] }]}
          />
          <LyricLine part="A" leadIn={0} syllables={[{ text: 'Round ', wipe: 1 }, { text: 'and ', wipe: 1 }, { text: 'round ', wipe: 0.4 }, { text: 'we go' }]} next="Next line comes in small" />
          <div style={{ display: 'flex', gap: 24, alignItems: 'center' }}>
            {(['xbox', 'playstation', 'nintendo', 'generic'] as const).map((fam) => (
              <div key={fam} style={{ display: 'flex', alignItems: 'center', gap: 8, background: 'var(--surface)', padding: '8px 16px', borderRadius: 'var(--radius-pill)' }}>
                <span className="ah-text-overline" style={{ opacity: 0.6 }}>{fam}</span>
                <InputGlyph action="confirm" device="pad" family={fam} size="s" />
                <InputGlyph action="back" device="pad" family={fam} size="s" />
                <InputGlyph action="secondary" device="pad" family={fam} size="s" />
                <InputGlyph action="search" device="pad" family={fam} size="s" />
                <InputGlyph action="options" device="pad" family={fam} size="s" />
                <InputGlyph action="menu" device="pad" family={fam} size="s" />
              </div>
            ))}
          </div>
        </div>
      </Screen>
    </Stage>
  );
}
