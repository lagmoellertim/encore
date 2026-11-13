import type { MicStatus } from '../ipc/bindings';
import { micHex } from '../design-system';
import { FLOW_DEFAULT, PRESETS, QUICK_STATUSES, micCountOf, micsWith, overridesOf } from './environment';
import { mics as micsOf } from './scenarios';
import { DEFAULT_ENVIRONMENT, DEFAULT_GLOBALS, MIC_MAX, type Environment, type GlobalOptions } from './globalOptions';
import { MenuOption, MenuSection, Segmented, TopMenu, noFocus } from './TopMenu';

const MIC_STATUS_OPTIONS: { id: MicStatus; label: string }[] = [
  { id: 'connected', label: 'Connected' },
  { id: 'missing', label: 'Missing' },
  { id: 'needs_identifying', label: 'Needs identifying' },
];

const SONG_OPTIONS: { id: string; label: string }[] = [
  { id: 'scenario', label: 'As scenario' },
  { id: '0', label: 'Empty' },
  { id: '5', label: '5' },
  { id: '40', label: '40' },
  { id: '10000', label: '10,000' },
];

const TOGGLE_OPTIONS: { id: string; label: string }[] = [
  { id: 'off', label: 'Off' },
  { id: 'on', label: 'On' },
];

/**
 * The environment's three menus in the top bar: Mics, Library and Presets. They change the global options' environment,
 * which the frames and the flow read. Presets set the menus they name; Reset all returns every global option to its default.
 */
export function EnvironmentMenus({ globals, onGlobals }: { globals: GlobalOptions; onGlobals: (globals: GlobalOptions) => void }) {
  const env = globals.environment;
  const setEnv = (patch: Partial<Environment>) => onGlobals({ ...globals, environment: { ...env, ...patch } });

  // The mics the menu lists: the environment's count, or the flow's default count when As scenario is chosen.
  const count = micCountOf(env, FLOW_DEFAULT.mics);
  const shown = micsWith(micsOf(count), env);
  const songsLabel = env.songs === 'scenario' ? 'As scenario' : env.songs === 0 ? 'Empty' : env.songs.toLocaleString('en-US');

  return (
    <>
      <TopMenu
        id="mics"
        label="Mics"
        wide
        value={env.mics === 'scenario' ? 'As scenario' : String(env.mics)}
        changed={env.mics !== DEFAULT_ENVIRONMENT.mics || env.statuses !== DEFAULT_ENVIRONMENT.statuses}
      >
        <MenuSection title="Mics">
          <MenuOption selected={env.mics === 'scenario'} onPick={() => setEnv({ mics: 'scenario' })}>
            As scenario
          </MenuOption>
          <div className="wb-top-stepper" role="group" aria-label="Number of mics">
            <button
              type="button"
              {...noFocus}
              className="wb-top-jump"
              aria-label="One mic fewer"
              disabled={count <= 0}
              onClick={() => setEnv({ mics: Math.max(0, count - 1) })}
            >
              −
            </button>
            <span className="wb-top-stepper-count">{count}</span>
            <button
              type="button"
              {...noFocus}
              className="wb-top-jump"
              aria-label="One mic more"
              disabled={count >= MIC_MAX}
              onClick={() => setEnv({ mics: Math.min(MIC_MAX, count + 1) })}
            >
              +
            </button>
          </div>
        </MenuSection>
        <MenuSection title="Each mic">
          <div className="wb-mic-list">
          {shown.map((mic) => (
            <div key={mic.number} className="wb-mic-row">
              <span className="wb-mic-name">
                <span className="wb-mic-dot" style={{ background: micHex(mic.color) }} aria-hidden="true" />
                Mic {mic.number}
              </span>
              <Segmented<MicStatus>
                options={MIC_STATUS_OPTIONS}
                value={mic.status}
                onPick={(status) => {
                  const next = overridesOf(shown);
                  if (status === 'connected') delete next[mic.number];
                  else next[mic.number] = status;
                  setEnv({ statuses: next });
                }}
              />
            </div>
          ))}
          </div>
        </MenuSection>
        <MenuSection title="Quick choices">
          <div className="wb-top-row">
            {QUICK_STATUSES.map((q) => (
              <button key={q.id} type="button" {...noFocus} className="wb-top-jump" onClick={() => setEnv({ statuses: q.statuses })}>
                {q.label}
              </button>
            ))}
          </div>
        </MenuSection>
      </TopMenu>

      <TopMenu
        id="library-env"
        label="Library"
        value={songsLabel}
        changed={env.songs !== DEFAULT_ENVIRONMENT.songs || env.long || env.noCovers}
      >
        <MenuSection title="Songs">
          <Segmented<string>
            options={SONG_OPTIONS}
            value={String(env.songs)}
            onPick={(id) => setEnv({ songs: id === 'scenario' ? 'scenario' : Number(id) })}
          />
        </MenuSection>
        <MenuSection title="Long titles and names">
          <Segmented<string>
            options={TOGGLE_OPTIONS}
            value={env.long ? 'on' : 'off'}
            onPick={(id) => setEnv({ long: id === 'on' })}
          />
        </MenuSection>
        <MenuSection title="No covers">
          <Segmented<string>
            options={TOGGLE_OPTIONS}
            value={env.noCovers ? 'on' : 'off'}
            onPick={(id) => setEnv({ noCovers: id === 'on' })}
          />
        </MenuSection>
      </TopMenu>

      <TopMenu id="presets" label="Presets" end>
        {(close) => (
          <>
            <MenuSection title="Presets">
              {PRESETS.map((preset) => (
                <MenuOption
                  key={preset.id}
                  selected={false}
                  onPick={() => {
                    close();
                    setEnv(preset.patch);
                  }}
                >
                  {preset.label}
                </MenuOption>
              ))}
            </MenuSection>
            <MenuSection title="Reset">
              <MenuOption
                selected={false}
                description="Every global option and the environment go back to the defaults."
                onPick={() => {
                  close();
                  onGlobals(DEFAULT_GLOBALS);
                }}
              >
                Reset all
              </MenuOption>
            </MenuSection>
          </>
        )}
      </TopMenu>
    </>
  );
}
