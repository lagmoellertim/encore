import { useEffect, useMemo, useState } from 'react';
import { InputRouter } from '../input';
import { buildAddress, ideaKnobs, parseAddress, withIdea, withScreen, type WorkbenchState } from './address';
import { FocusMode } from './FocusMode';
import { useGamepadBridge } from './gamepadBridge';
import { getPrototypes, WORKBENCH_MARKER } from './registry';
import './prototypes';
import './workbench.css';

export default function Workbench() {
  const prototypes = useMemo(() => getPrototypes(), []);
  const [state, setState] = useState<WorkbenchState | null>(() => parseAddress(window.location.search));
  useGamepadBridge();

  // The address always holds the whole configuration, so a reload or a copied link opens the same state.
  useEffect(() => {
    if (!state) return;
    const next = buildAddress(state);
    if (next !== window.location.search) {
      window.history.replaceState(null, '', next + window.location.hash);
    }
  }, [state]);

  const proto = state ? prototypes.find((p) => p.id === state.screen) : undefined;
  if (!state || !proto) {
    return (
      <div className="wb-empty" data-workbench={WORKBENCH_MARKER}>
        No prototypes are registered.
      </div>
    );
  }

  return (
    <InputRouter>
      <FocusMode
        prototypes={prototypes}
        proto={proto}
        state={state}
        onScreen={(screen) => setState(withScreen(screen))}
        onScenario={(scenario) => setState({ ...state, scenario })}
        onIdea={(idea) => setState(withIdea(state, idea))}
        onKnob={(id, value) =>
          setState((prev) =>
            prev && ideaKnobs(proto, prev.idea).some((k) => k.id === id)
              ? { ...prev, knobs: { ...prev.knobs, [id]: value } }
              : prev
          )
        }
      />
    </InputRouter>
  );
}
