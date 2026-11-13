import { RESULTS_IDEAS } from './screens/results';
import type { FlowScreenKey } from './types';
import { WORLDS, type FlowSpeed, type WorldId } from './world';
import { MenuOption, MenuSection, Segmented, TopMenu, noFocus } from '../TopMenu';

/** The screens Go to can reach, in the order of the flow. */
export const GO_TO: { id: FlowScreenKey; label: string }[] = [
  { id: 'library', label: 'Library' },
  { id: 'search', label: 'Search' },
  { id: 'get-ready', label: 'Get Ready' },
  { id: 'sing', label: 'Sing' },
  { id: 'results', label: 'Results' },
  { id: 'settings', label: 'Settings' },
];

const SPEEDS: FlowSpeed[] = [1, 4, 16];

export interface FlowMenusProps {
  worldId: WorldId;
  onWorld: (id: WorldId) => void;
  onRestart: () => void;
  /** The screen the flow is on, marked in Go to. */
  current: FlowScreenKey;
  onGoTo: (screen: FlowScreenKey) => void;
  speed: FlowSpeed;
  onSpeed: (speed: FlowSpeed) => void;
  /** The Results idea, shown while on Results. */
  resultsIdea: string;
  onResultsIdea: (id: string) => void;
}

/** The flow's menus in the top bar's middle part: World, Restart, Go to, Speed and Results idea (on Results). */
export function FlowMenus({ worldId, onWorld, onRestart, current, onGoTo, speed, onSpeed, resultsIdea, onResultsIdea }: FlowMenusProps) {
  const world = WORLDS.find((w) => w.id === worldId);
  const goTo = GO_TO.find((g) => g.id === current);
  const idea = RESULTS_IDEAS.find((i) => i.id === resultsIdea);
  return (
    <>
      <TopMenu id="world" label="World" value={world?.label ?? worldId} changed={worldId !== 'default'}>
        {(close) => (
          <MenuSection title="World">
            {WORLDS.map((w) => (
              <MenuOption
                key={w.id}
                selected={w.id === worldId}
                onPick={() => {
                  close();
                  onWorld(w.id);
                }}
              >
                {w.label}
              </MenuOption>
            ))}
          </MenuSection>
        )}
      </TopMenu>
      <button type="button" {...noFocus} className="wb-top-btn" onClick={onRestart}>
        Restart
      </button>
      <TopMenu id="goto" label="Go to" value={goTo?.label ?? current}>
        {(close) => (
          <MenuSection title="Go to">
            {GO_TO.map((g) => (
              <MenuOption
                key={g.id}
                selected={g.id === current}
                onPick={() => {
                  close();
                  onGoTo(g.id);
                }}
              >
                {g.label}
              </MenuOption>
            ))}
          </MenuSection>
        )}
      </TopMenu>
      <TopMenu id="speed" label="Speed" value={`${speed}×`} changed={speed !== 1}>
        {(close) => (
          <MenuSection title="Speed">
            <Segmented
              options={SPEEDS.map((s) => ({ id: String(s), label: `${s}×` }))}
              value={String(speed)}
              onPick={(id) => {
                close();
                onSpeed(Number(id) as FlowSpeed);
              }}
            />
          </MenuSection>
        )}
      </TopMenu>
      {current === 'results' ? (
        <TopMenu id="results-idea" label="Results idea" value={idea?.label ?? resultsIdea} changed={resultsIdea !== RESULTS_IDEAS[0]?.id}>
          {(close) => (
            <MenuSection title="Results idea">
              {RESULTS_IDEAS.map((i) => (
                <MenuOption
                  key={i.id}
                  selected={i.id === resultsIdea}
                  onPick={() => {
                    close();
                    onResultsIdea(i.id);
                  }}
                >
                  {i.label}
                </MenuOption>
              ))}
            </MenuSection>
          )}
        </TopMenu>
      ) : null}
    </>
  );
}
