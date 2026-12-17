#!/usr/bin/env node

/**
 * Writes apps/desktop/src-tauri/about/contributors.json, the Contributors list of Settings › About ›
 * Credits: the GitHub usernames of everyone with a commit in the repository, without bots and the
 * people already under "Made by" (credits.json). GitHub gives a username for every contributor; a
 * display name is optional, so the list is usernames.
 *
 * Usage: node scripts/contributors.ts [owner/repo]   (needs the GitHub CLI, `gh`, signed in or GH_TOKEN)
 * The release PR runs it (release-please.yml), so a release ships with the list as it was then.
 */

import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';

const repo = process.argv[2] ?? 'lagmoellertim/encore';
const DIR = 'apps/desktop/src-tauri/about';

const credits = JSON.parse(readFileSync(`${DIR}/credits.json`, 'utf8')) as { made_by_logins: string[] };
const skip = new Set(credits.made_by_logins.map((l) => l.toLowerCase()));

const raw = execFileSync('gh', ['api', '--paginate', `repos/${repo}/contributors`], { encoding: 'utf8' });
// --paginate concatenates the pages' arrays: "][" between them.
const people = JSON.parse(
  `[${raw
    .trim()
    .replace(/^\[|\]$/g, '')
    .replace(/\]\s*\[/g, ',')}]`
) as Array<{
  login: string;
  type: string;
}>;
const logins = people
  .filter((p) => p.type === 'User' && !p.login.endsWith('[bot]') && !skip.has(p.login.toLowerCase()))
  .map((p) => p.login);

writeFileSync(`${DIR}/contributors.json`, `${JSON.stringify(logins)}\n`);
console.log(`${DIR}/contributors.json: ${logins.join(', ') || 'nobody yet'}`);
