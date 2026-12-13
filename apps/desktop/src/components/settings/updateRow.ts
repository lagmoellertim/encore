import type { UpdateStatus } from '../viewTypes';

/** What A on the Updates row does. `null`: the row can't be focused. */
export type UpdateAction = 'check' | 'install' | 'restart' | 'open-release' | null;

/** Settings › About's Updates row, from Rust's update status. */
export interface UpdateRowModel {
  label: string;
  detail: string;
  /** The help panel's text while the row is focused. */
  help: string;
  action: UpdateAction;
  /** Shown while something runs: A does nothing then. */
  busy: boolean;
}

export function updateRowModel(status: UpdateStatus): UpdateRowModel {
  const { install, state } = status;

  if (install.kind === 'development') {
    return { label: 'Updates', detail: 'Development build: no updates', help: '', action: null, busy: false };
  }
  // Flatpak and Homebrew copies install through their package manager, so it keeps knowing the version.
  const manager = install.kind === 'managed' ? install.manager : null;
  const installs = install.kind === 'self_update' || manager !== null;
  const installHelp = manager
    ? `${manager} downloads the new version and installs it. Restart Encore when it is done.`
    : 'Download the new version and install it. Encore restarts when it is done.';
  const checkHelp = 'Ask for the newest version now. Encore also looks when it starts and every hour.';

  switch (state.state) {
    case 'idle':
    case 'up_to_date':
      return {
        label: 'Check for updates',
        detail: state.state === 'up_to_date' ? 'You have the newest version' : '',
        help: checkHelp,
        action: 'check',
        busy: false,
      };
    case 'checking':
      return { label: 'Check for updates', detail: 'Checking…', help: checkHelp, action: 'check', busy: true };
    case 'available':
      return installs
        ? {
            label: `Update to ${state.version}`,
            detail: `You have ${status.current_version}`,
            help: installHelp,
            action: 'install',
            busy: false,
          }
        : {
            label: `Encore ${state.version} is out`,
            detail: `You have ${status.current_version}`,
            help: 'Open the download page in your browser, then install the new version the way you installed this one.',
            action: 'open-release',
            busy: false,
          };
    case 'downloading': {
      const doing = manager ? `Updating with ${manager}…` : 'Downloading…';
      return {
        label: `Update to ${state.version}`,
        detail: state.percent === null ? doing : `${doing} ${state.percent}%`,
        help: manager ? `${manager} is installing the new version.` : 'Downloading the new version.',
        action: 'install',
        busy: true,
      };
    }
    case 'ready_to_restart':
      // A Flatpak copy started by Steam can't start the new version itself: it quits, and is opened again.
      return state.relaunch
        ? {
            label: 'Restart to finish',
            detail: `Encore ${state.version} is installed`,
            help: 'Restart Encore to use the new version.',
            action: 'restart',
            busy: false,
          }
        : {
            label: 'Quit to finish',
            detail: `Encore ${state.version} is installed`,
            help: 'Quit Encore, then open it again to use the new version.',
            action: 'restart',
            busy: false,
          };
    case 'failed':
      if (state.version && installs) {
        return {
          label: `Update to ${state.version}`,
          detail: "Didn't install. Try again.",
          // The package manager's reason says what to do (a permission to give, a repository not updated yet).
          help: manager ? state.message : installHelp,
          action: 'install',
          busy: false,
        };
      }
      return {
        label: 'Check for updates',
        detail: "Couldn't check. Try again.",
        help: checkHelp,
        action: 'check',
        busy: false,
      };
  }
}
