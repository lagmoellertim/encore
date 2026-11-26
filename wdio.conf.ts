import type { Options } from '@wdio/types';

const isWindows = process.platform === 'win32';
const appBinary = isWindows ? './target/debug/encore.exe' : './target/debug/encore';

export const config: Options.Testrunner & { capabilities: Record<string, unknown>[] } = {
  runner: 'local',
  specs: ['./tests/e2e/**/*.spec.ts'],
  maxInstances: 1,
  capabilities: [
    {
      browserName: 'wry',
      'tauri:options': {
        application: appBinary,
      },
    },
  ],
  logLevel: 'warn',
  bail: 0,
  waitforTimeout: 15000,
  connectionRetryTimeout: 120000,
  connectionRetryCount: 3,
  framework: 'mocha',
  reporters: ['spec'],
  mochaOpts: {
    ui: 'bdd',
    timeout: 60000,
  },
  services: [
    [
      'tauri',
      {
        appBinaryPath: appBinary,
        driverProvider: 'embedded',
        env: {
          ENCORE_LIBRARY_DIR: process.env.ENCORE_LIBRARY_DIR || './target/test-songs',
          ENCORE_MUTE: process.env.ENCORE_MUTE || '1',
          ENCORE_HEADLESS: process.env.ENCORE_HEADLESS || '1',
        },
      },
    ],
  ],
};
