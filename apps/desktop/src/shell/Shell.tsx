import { useShell } from './ShellContext';
import { NewStageRouter } from './NewStageRouter';
import { Toasts } from './Toasts';
import { useAction } from '../input';

export function Shell() {
  const { route, topOverlay, toasts, removeToast, back } = useShell();

  // Root Back action handler
  useAction('back', () => {
    // The Library handles its own Back (closing search first, then the main menu), and every handler in a scope
    // runs, so here it would also leave the Library while search closes.
    if (route.screen === 'library' && !topOverlay) return;
    back();
  });

  return (
    <div
      id="app-root"
      data-screen={route.screen}
      data-overlay={topOverlay || undefined}
      className="w-screen h-screen flex flex-col bg-[#14110F] text-white overflow-hidden select-none relative"
    >
      {/* Every route renders inside the Stage; the toasts too, so they scale with the screen (suppressed during Sing
          and while a confirmation is open) */}
      <NewStageRouter
        route={route}
        overlay={
          <Toasts
            toasts={toasts}
            onDismiss={removeToast}
            suppressed={route.screen === 'sing' || topOverlay === 'confirm'}
            position={route.screen === 'get-ready' || route.screen === 'library' ? 'bottom-left' : 'bottom-right'}
          />
        }
      />
    </div>
  );
}
