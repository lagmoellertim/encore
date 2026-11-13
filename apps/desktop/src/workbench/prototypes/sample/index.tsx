import { useMemo, type CSSProperties } from 'react';
import { Screen, SongRow, SongTile, type Hint, type Song } from '../../../design-system';
import { FocusRegion, useFocusable } from '../../../focus';
import { registerPrototype, type IdeaProps, type Knob, type KnobValues } from '../../registry';

/*
 * A throw-away prototype that exercises every part of the workbench with design-system parts only:
 * two ideas, two scenarios and one knob of each kind. The Results prototype (bd-p2.29.4) replaces it.
 */

export interface SampleProps {
  songs: Song[];
}

const ART: Song['art'][] = [
  { bg: '#5B1A3A', fg: '#7FD1FF' },
  { bg: '#2B2D7A', fg: '#FF8A5B' },
  { bg: '#1E3D2F', fg: '#FFB3C7' },
  { bg: '#0F5257', fg: '#F2E86D' },
  { bg: '#3D1E3A', fg: '#B3FFC7' },
  { bg: '#520F1E', fg: '#E8F26D' },
];
const TITLES = ['Neon Highway', 'Velvet Sunset', 'Golden Skies', 'Electric Echo', 'Silent River', 'Solar Flare'];
const ARTISTS = ['Sola & Kit', 'Juno Vale', 'Marlow', 'The Lanterns', 'Nova', 'Aura'];

function makeSongs(count: number): Song[] {
  return Array.from({ length: count }, (_, i) => ({
    title: count > TITLES.length ? `${TITLES[i % TITLES.length]} ${Math.floor(i / TITLES.length) + 1}` : TITLES[i % TITLES.length],
    artist: ARTISTS[(i * 5) % ARTISTS.length],
    year: 1980 + ((i * 7) % 45),
    art: ART[i % ART.length],
    favorite: i % 4 === 0,
  }));
}

function sortSongs(songs: Song[], sort: string): Song[] {
  if (sort === 'Title') return [...songs].sort((a, b) => a.title.localeCompare(b.title));
  if (sort === 'Artist') return [...songs].sort((a, b) => a.artist.localeCompare(b.artist));
  return songs;
}

const hints: Hint[] = [
  { label: 'Select', action: 'confirm' },
  { label: 'Back', action: 'back' },
];

function useView(songs: Song[], knobs: KnobValues) {
  const sorted = useMemo(() => sortSongs(songs, String(knobs.sort)), [songs, knobs.sort]);
  return { sorted, showFavorites: !!knobs.favorites, heading: String(knobs.heading) };
}

function FocusableTile({ id, song, showFavorites }: { id: string; song: Song; showFavorites: boolean }) {
  const { ref, focused, focusProps } = useFocusable<HTMLDivElement>({ id });
  return (
    <div ref={ref} {...focusProps}>
      <SongTile song={song} focused={focused} favorite={showFavorites && !!song.favorite} />
    </div>
  );
}

function FocusableRow({ id, song, showFavorites }: { id: string; song: Song; showFavorites: boolean }) {
  const { ref, focused, focusProps } = useFocusable<HTMLDivElement>({ id });
  return (
    <div ref={ref} {...focusProps}>
      <SongRow song={song} focused={focused} favorite={showFavorites && !!song.favorite} />
    </div>
  );
}

function GridIdea({ songs, knobs }: IdeaProps<SampleProps>) {
  const { sorted, showFavorites, heading } = useView(songs, knobs);
  const columns = Number(knobs.columns);
  const grid: CSSProperties = { display: 'grid', gridTemplateColumns: `repeat(${columns}, 1fr)`, gap: 24, padding: '8px 8px 0' };
  return (
    <Screen title={heading} count={songs.length} hints={hints}>
      <FocusRegion type="grid" style={{ height: '100%' }}>
        <div style={grid}>
          {sorted.map((song, i) => (
            <FocusableTile key={`${song.title}-${i}`} id={`tile-${i}`} song={song} showFavorites={showFavorites} />
          ))}
        </div>
      </FocusRegion>
    </Screen>
  );
}

function ListIdea({ songs, knobs }: IdeaProps<SampleProps>) {
  const { sorted, showFavorites, heading } = useView(songs, knobs);
  return (
    <Screen title={heading} count={songs.length} hints={hints}>
      <FocusRegion type="list" style={{ height: '100%' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: Number(knobs.gap), padding: '8px 8px 0' }}>
          {sorted.map((song, i) => (
            <FocusableRow key={`${song.title}-${i}`} id={`row-${i}`} song={song} showFavorites={showFavorites} />
          ))}
        </div>
      </FocusRegion>
    </Screen>
  );
}

const common: Knob[] = [
  { id: 'sort', label: 'Sort', kind: 'select', default: 'As listed', options: ['As listed', 'Title', 'Artist'] },
  { id: 'favorites', label: 'Show favorites', kind: 'toggle', default: true },
  { id: 'heading', label: 'Heading', kind: 'text', default: 'Sample songs' },
];

registerPrototype<SampleProps>({
  id: 'sample',
  title: 'Sample',
  flowOrder: 0,
  scenarios: [
    { id: 'few', label: '6 songs', props: { songs: makeSongs(6) } },
    { id: 'many', label: '40 songs', props: { songs: makeSongs(40) } },
  ],
  ideas: [
    {
      id: 'grid',
      label: 'Tile grid',
      component: GridIdea,
      knobs: [{ id: 'columns', label: 'Columns', kind: 'number', default: 5, min: 3, max: 8 }, ...common],
    },
    {
      id: 'list',
      label: 'Song list',
      component: ListIdea,
      knobs: [{ id: 'gap', label: 'Row gap (px)', kind: 'number', default: 8, min: 0, max: 40, step: 4 }, ...common],
    },
  ],
});
