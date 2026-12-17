import { useCallback, useEffect, useState } from 'react';
import type { UpdateStatus } from '../ipc';
import {
  listenUpdateStatus,
  updatesCheck,
  updatesInstall,
  updatesOpenReleasePage,
  updatesRestart,
  updatesStatus,
} from '../services/api';

export type UpdateCommand = 'check' | 'install' | 'restart' | 'open-release';

/** Rust's update status, kept current from its events, and the commands of About's Updates row. */
export function useUpdateStatus(notify: (message: string, type: 'info' | 'error') => void) {
  const [status, setStatus] = useState<UpdateStatus | undefined>(undefined);

  useEffect(() => {
    let live = true;
    let unlisten: (() => void) | null = null;
    updatesStatus()
      .then((s) => live && setStatus(s))
      .catch((e) => console.warn('Failed to read the update status:', e));
    listenUpdateStatus((s) => setStatus(s))
      .then((u) => {
        if (live) unlisten = u;
        else u();
      })
      .catch(() => {});
    return () => {
      live = false;
      unlisten?.();
    };
  }, []);

  const run = useCallback(
    (command: UpdateCommand) => {
      const done = (s: UpdateStatus | void) => {
        if (!s) return;
        setStatus(s);
        // A check the person asked for answers even when nothing is new: the row may already have said so.
        if (command === 'check' && s.state.state === 'up_to_date') {
          notify(`Encore ${s.current_version} is the newest version`, 'info');
        }
        // Flatpak and Homebrew say why an update didn't install (a permission to give, a repository behind).
        if (command === 'install' && s.state.state === 'failed' && s.install.kind === 'managed') {
          notify(s.state.message, 'error');
        }
      };
      const fail = (e: unknown) => {
        console.warn(`Update ${command} failed:`, e);
        if (command === 'open-release') notify("Couldn't open the download page.", 'error');
        if (command === 'restart') notify('Quit Encore and open it again to use the new version.', 'error');
      };
      switch (command) {
        case 'check':
          updatesCheck().then(done, fail);
          break;
        case 'install':
          updatesInstall().then(done, fail);
          break;
        case 'restart':
          updatesRestart().catch(fail);
          break;
        case 'open-release':
          updatesOpenReleasePage().catch(fail);
          break;
      }
    },
    [notify]
  );

  return { status, run };
}
