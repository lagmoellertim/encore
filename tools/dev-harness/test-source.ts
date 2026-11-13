import { createSource } from '../../apps/desktop/src/lib/source.ts';

/**
 * Unit check for lib/source.ts: a source notifies its listeners only when set to a new value, and
 * unsubscribed listeners are not called. useSource re-renders on those notifications (it is
 * useSyncExternalStore), and the Views that read sources check that in the workbench.
 *
 *   node tools/dev-harness/test-source.ts
 */

function check(name: string, ok: boolean, problems: string[]): void {
  if (!ok) problems.push(name);
}

const problems: string[] = [];
const source = createSource(1);
let calls = 0;
const unsubscribe = source.subscribe(() => calls++);

check('get returns the initial value', source.get() === 1, problems);
source.set(2);
check('set notifies once for a new value', calls === 1 && source.get() === 2, problems);
source.set(2);
check('set with the same value does not notify', calls === 1, problems);
source.set(NaN);
source.set(NaN);
check('NaN counts as unchanged after the first set', calls === 2, problems);
unsubscribe();
source.set(3);
check('unsubscribed listeners are not called', calls === 2 && source.get() === 3, problems);

if (problems.length > 0) {
  console.error(`Source check failed: ${problems.join('; ')}`);
  process.exit(1);
}
console.log('Source check passed: set notifies only on change; unsubscribed listeners are not called.');
