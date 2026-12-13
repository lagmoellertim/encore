#!/usr/bin/env node

/**
 * Writes latest.json, the update manifest Tauri's updater reads from the newest published release
 * (https://github.com/<repo>/releases/latest/download/latest.json).
 *
 * Usage: node scripts/make-latest-json.ts <release-artifacts-dir> <version> <owner/repo>
 *
 * Every package that updates itself has its signature next to it (`<file>.sig`, made by
 * `tauri build` with createUpdaterArtifacts). A platform the workflow switched off has no files
 * and is left out. The updater looks for `<os>-<arch>-<installer>` first, then `<os>-<arch>`.
 * Run it from the repository root: `notes` is CHANGELOG.md.
 */

import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [dir, version, repo] = process.argv.slice(2);
if (!dir || !version || !repo) {
  console.error('Usage: node scripts/make-latest-json.ts <release-artifacts-dir> <version> <owner/repo>');
  process.exit(2);
}

/** Manifest keys and the release file each one installs. */
const TARGETS: Array<{ keys: string[]; file: string }> = [
  { keys: ['darwin-aarch64', 'darwin-aarch64-app'], file: `encore-${version}-macos-arm64.app.tar.gz` },
  { keys: ['darwin-x86_64', 'darwin-x86_64-app'], file: `encore-${version}-macos-x64.app.tar.gz` },
  { keys: ['windows-x86_64', 'windows-x86_64-nsis'], file: `encore-${version}-windows-x64-setup.exe` },
  { keys: ['windows-aarch64', 'windows-aarch64-nsis'], file: `encore-${version}-windows-arm64-setup.exe` },
  { keys: ['linux-x86_64', 'linux-x86_64-appimage'], file: `encore-${version}-linux-x86_64.AppImage` },
  { keys: ['linux-aarch64', 'linux-aarch64-appimage'], file: `encore-${version}-linux-aarch64.AppImage` },
];

const platforms: Record<string, { signature: string; url: string }> = {};
for (const { keys, file } of TARGETS) {
  const sig = join(dir, `${file}.sig`);
  if (!existsSync(join(dir, file)) || !existsSync(sig)) {
    console.log(`skip ${file}: ${existsSync(join(dir, file)) ? 'no .sig' : 'not built'}`);
    continue;
  }
  const entry = {
    signature: readFileSync(sig, 'utf8').trim(),
    url: `https://github.com/${repo}/releases/download/v${version}/${file}`,
  };
  for (const key of keys) platforms[key] = entry;
}

if (Object.keys(platforms).length === 0) {
  console.error('No signed updater packages found: was TAURI_SIGNING_PRIVATE_KEY set?');
  process.exit(1);
}

// The notes are the changelog: the app shows what each release after the installed one brings, so a
// copy several versions behind sees them all (Settings › About, the Install card).
const notes = existsSync('CHANGELOG.md') ? readFileSync('CHANGELOG.md', 'utf8') : '';
const manifest = { version, notes, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(dir, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(`latest.json: ${Object.keys(platforms).join(', ')}`);
