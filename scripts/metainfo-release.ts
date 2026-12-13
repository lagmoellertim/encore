#!/usr/bin/env node

/**
 * Adds the release to the AppStream metainfo, which software centres show as the version history.
 * The release PR runs it (release-please.yml), so the entry ships with the release it describes.
 *
 * Usage: node scripts/metainfo-release.ts <version> [date YYYY-MM-DD, default today]
 *
 * The notes come from that version's section in CHANGELOG.md (GitHub's generated notes): the
 * breaking changes, features, bug fixes and performance entries, without their type, author and
 * link. An entry for the same version is replaced, so running it again on an updated release PR
 * keeps one entry.
 */

import { readFileSync, writeFileSync } from 'node:fs';

const METAINFO = 'packaging/flatpak/de.lagmoellertim.encore.metainfo.xml';
const CHANGELOG = 'CHANGELOG.md';
const REPO = 'https://github.com/lagmoellertim/encore';
/** The release.yml categories that go into the notes; other headings are skipped. */
const SECTIONS = /^### .*(Breaking|Features|Bug fixes|Performance)/;

const [version, date = new Date().toISOString().slice(0, 10)] = process.argv.slice(2);
if (!version || !/^\d+\.\d+\.\d+$/.test(version) || !/^\d{4}-\d{2}-\d{2}$/.test(date)) {
  console.error('Usage: node scripts/metainfo-release.ts <version> [YYYY-MM-DD]');
  process.exit(2);
}

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** "* fix(sing): notes fill by @someone in https://…/pull/7" -> "Notes fill" */
function item(line: string): string {
  const text = line
    .replace(/^\* /, '')
    .replace(/ by @\S+ in https:\/\/\S+$/, '')
    .replace(/^[a-z]+(\([^)]*\))?!?: /, '');
  return text.charAt(0).toUpperCase() + text.slice(1);
}

const changelog = readFileSync(CHANGELOG, 'utf8').split('\n');
const start = changelog.findIndex((l) => l.startsWith(`## ${version} `) || l === `## ${version}`);
const items: string[] = [];
if (start >= 0) {
  let take = false;
  for (const line of changelog.slice(start + 1)) {
    // The next version, or "## New Contributors" after the categories.
    if (line.startsWith('## ') && !line.startsWith("## What's Changed")) break;
    if (line.startsWith('### ')) take = SECTIONS.test(line);
    else if (take && line.startsWith('* ')) items.push(item(line));
  }
} else {
  console.log(`${CHANGELOG} has no section for ${version}; the entry links the release notes only.`);
}

const description = items.length
  ? ['        <ul>', ...items.map((i) => `          <li>${escape(i)}</li>`), '        </ul>']
  : ['        <p>Smaller changes and fixes.</p>'];
const entry = [
  `    <release version="${version}" date="${date}">`,
  '      <description>',
  ...description,
  '      </description>',
  `      <url type="details">${REPO}/releases/tag/v${version}</url>`,
  '    </release>',
].join('\n');

let xml = readFileSync(METAINFO, 'utf8');
const existing = new RegExp(`    <release version="${version.replace(/\./g, '\\.')}"[\\s\\S]*?</release>\\n`);
xml = xml.replace(existing, '');
if (!xml.includes('  <releases>\n')) {
  console.error(`${METAINFO} has no <releases> element`);
  process.exit(1);
}
xml = xml.replace('  <releases>\n', `  <releases>\n${entry}\n`);
writeFileSync(METAINFO, xml);
console.log(`${METAINFO}: ${version} (${date}), ${items.length} entries`);
