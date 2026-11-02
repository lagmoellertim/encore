import type { Options } from '@wdio/types';

export const config: Options.Testrunner = {
  runner: 'local',
  specs: ['./tests/e2e/**/*.spec.ts'],
  maxInstances: 1,
  capabilities: [
    {
      browserName: 'wry',
      'tauri:options': {
        application: './target/debug/aura-karaoke',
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
        appBinaryPath: './target/debug/aura-karaoke',
        driverProvider: 'embedded',
        env: {
          AURA_LIBRARY_DIR: process.env.AURA_LIBRARY_DIR || './target/test-songs',
          AURA_MUTE: process.env.AURA_MUTE || '1',
        },
      },
    ],
  ],
};
