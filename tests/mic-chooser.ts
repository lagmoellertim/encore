import * as path from 'node:path';
import * as tools from '../tools/dev-harness/tools.ts';

const fixture = path.resolve('crates/encore-audio/tests/fixtures/synthesized_test.wav');

try {
  await tools.appStart({ headless: true, muted: true, fake_mics: [fixture, fixture], rebuild: false });
  await tools.waitFor('shell is mounted', () => tools.evalJs('return !!window.__shell?.openTab;'));
  await tools.evalJs(`window.__shell.openTab('settings');`);
  await tools.waitFor('settings is mounted', () => tools.evalJs('return !!window.__settingsOpenChooser;'));
  await tools.evalJs(`
    window.__mockAudioDevices = [
      { id: 'fake:1', display_name: 'USB mic', max_channels: 2 },
      { id: 'fake:2', display_name: 'A much longer microphone interface name', max_channels: 1 },
    ];
    window.__settingsOpenChooser(null);
  `);
  const picker = `document.querySelector('[aria-label="Interface"]')`;
  await tools.waitFor('input chooser opens', () => tools.evalJs(`return !!${picker};`));
  const result = await tools.evalJs(`
    const picker = ${picker};
    const next = picker.querySelector('[aria-label="Next option"]');
    const position = () => [next.getBoundingClientRect().x, next.getBoundingClientRect().y];
    const render = () => new Promise(resolve => setTimeout(resolve, 100));
    const initial = position();
    next.click();
    await render();
    const moved = position();
    const refreshed = new Promise((resolve, reject) => {
      setTimeout(() => reject(new Error('Mic refresh timed out')), 3000);
      window.__events.micsChanged.once(resolve);
    });
    await window.__TAURI_INTERNALS__.invoke('mics_list');
    await refreshed;
    await render();
    return { initial, moved, selected: picker.querySelector('b').textContent };
  `);
  if (result.selected !== 'A much longer microphone interface name') {
    throw new Error(`Mic refresh reset the chosen interface to ${result.selected}`);
  }
  if (JSON.stringify(result.initial) !== JSON.stringify(result.moved)) {
    throw new Error(`Next moved from ${result.initial} to ${result.moved}`);
  }
  await tools.evalJs(`
    ${picker}.querySelector('[aria-label="Previous option"]').click();
  `);
  for (const button of ['right', 'up', 'south', 'right', 'east', 'down']) {
    await tools.pressPad({ button, delay_ms: 125 });
  }
  if (!(await tools.evalJs(`return !!document.querySelector('.enck-cell.is-focus[aria-label="Input 2"]');`))) {
    throw new Error('Canceling a device change did not restore the second input');
  }
  await tools.pressPad({ button: 'west' });
  await tools.evalJs(`
    await window.__TAURI_INTERNALS__.invoke('mics_list');
  `);
  await tools.waitFor('finds a singing input across a mic refresh', () =>
    tools.evalJs(`return document.querySelector('.enck-veil-card')?.textContent.includes('Found ');`)
  );
} finally {
  await tools.appStop();
}
