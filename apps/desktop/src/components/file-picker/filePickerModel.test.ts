import assert from 'node:assert';
import {
  baseName,
  collapseCrumbs,
  crumbs,
  defaultEmptyText,
  entryIsUsable,
  formatFree,
  formatItems,
  formatSize,
  isPlaceRoot,
  joinPath,
  parentOf,
  placeOf,
  usedShare,
  type PickerPlace,
} from './filePickerModel.ts';

assert.equal(joinPath('/home/a', 'b', '/'), '/home/a/b');
assert.equal(joinPath('/', 'b', '/'), '/b');
assert.equal(joinPath('C:\\', 'Music', '\\'), 'C:\\Music');
assert.equal(joinPath('C:\\Music', 'x', '\\'), 'C:\\Music\\x');

assert.equal(parentOf('/home/a/b', '/'), '/home/a');
assert.equal(parentOf('/home', '/'), '/');
assert.equal(parentOf('/', '/'), null);
assert.equal(parentOf('C:\\Users\\me', '\\'), 'C:\\Users');
assert.equal(parentOf('C:\\Users', '\\'), 'C:\\');
assert.equal(parentOf('C:\\', '\\'), null);
assert.equal(baseName('/a/b', '/'), 'b');
assert.equal(baseName('C:\\a\\b\\', '\\'), 'b');

const places: PickerPlace[] = [
  { id: 'home', label: 'Home', kind: 'home', path: '/home/me' },
  { id: 'music', label: 'Music', kind: 'music', path: '/home/me/Music' },
  { id: 'sys', label: 'System', kind: 'system', path: '/' },
  { id: 'sd', label: 'SD card', kind: 'drive', path: '/run/media/me/SD' },
];
assert.equal(placeOf('/home/me/Music/x', places, '/')?.id, 'music');
assert.equal(placeOf('/home/me/Musical', places, '/')?.id, 'home');
assert.equal(placeOf('/run/media/me/SD/a', places, '/')?.id, 'sd');
assert.equal(placeOf('/opt', places, '/')?.id, 'sys');
assert.equal(placeOf('/x', [], '/'), undefined);
assert.equal(isPlaceRoot('/home/me', places), true);
assert.equal(isPlaceRoot('/home/me/a', places), false);
assert.deepEqual(crumbs('/home/me/Music/a/b', places[1], '/'), ['Music', 'a', 'b']);
assert.deepEqual(crumbs('/home/me/Music', places[1], '/'), ['Music']);
assert.deepEqual(crumbs('/a/b', undefined, '/'), ['a', 'b']);

const zip = { name: 'Plugin.ZIP', kind: 'file' as const, size: 1 };
const txt = { name: 'a.txt', kind: 'file' as const, size: 1 };
const dir = { name: 'd', kind: 'folder' as const, items: 1 };
assert.equal(entryIsUsable(zip, 'folder', undefined), false);
assert.equal(entryIsUsable(dir, 'folder', undefined), true);
assert.equal(entryIsUsable(zip, 'file', ['zip']), true);
assert.equal(entryIsUsable(txt, 'file', ['zip']), false);
assert.equal(entryIsUsable(txt, 'file', undefined), true);

assert.equal(formatSize(1_400_000), '1.4 MB');
assert.equal(formatSize(412_000), '412 KB');
assert.equal(formatSize(300), '1 KB');
assert.equal(formatSize(3_100_000_000), '3.1 GB');
assert.equal(formatSize(2_000_000), '2 MB');
assert.equal(formatFree(96_000_000_000), '96 GB free');
assert.equal(formatFree(1_500_000_000_000), '1.5 TB free');
assert.equal(formatItems(3), '3 items');
assert.equal(formatItems(1), '1 item');
assert.equal(usedShare({ total: 100, free: 25 }), 0.75);
assert.equal(usedShare({ total: 0, free: 0 }), 0);
assert.equal(defaultEmptyText('folder', undefined), 'No folders in here.');
assert.equal(defaultEmptyText('file', ['zip']), 'No .zip files in here.');

// A crumb line that is too wide keeps the first crumb, the last ones that fit, and one "…" between.
{
  const trail = ['Macintosh HD', 'var', 'folders', 'xh', 'T', 'encore-capture-picker', 'Songs'];
  const within = (n: number) => (items: string[]) => items.join(' > ').length <= n;
  assert.deepEqual(collapseCrumbs(trail, within(200)), trail);
  assert.deepEqual(collapseCrumbs(trail, within(52)), ['Macintosh HD', '…', 'T', 'encore-capture-picker', 'Songs']);
  assert.deepEqual(collapseCrumbs(trail, within(50)), ['Macintosh HD', '…', 'encore-capture-picker', 'Songs']);
  assert.deepEqual(collapseCrumbs(trail, within(5)), ['Macintosh HD', '…', 'Songs']);
  assert.deepEqual(collapseCrumbs(['A', 'B'], within(1)), ['A', 'B']);
}
