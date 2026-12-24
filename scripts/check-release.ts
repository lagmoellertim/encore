#!/usr/bin/env node

/**
 * Encore Release Build Check
 * A released Encore has no debug switches (ENCORE_DEBUG_…), nothing that records the microphones or the sound, and none
 * of the tests' plugins and models. What it does have for tests, and that nobody else can use it, is checked by
 * tools/dev-harness/package-suite.ts.
 *
 * Usage: node scripts/check-release.ts [program]
 *   program  an Encore built for release; without it, it is built first (`just build`)
 */

import { execSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

const FORBIDDEN = [
  'ENCORE_DEBUG',
  'record_voice',
  'record_output',
  'encore-echo-plugin',
  'encore-fake-source-plugin',
  'encore-stems-fake-model',
];

let program = process.argv[2];
if (!program) {
  execSync('just build', { stdio: 'inherit' });
  program = path.join('target/release', process.platform === 'win32' ? 'encore.exe' : 'encore');
}
const bytes = fs.readFileSync(program);
// Text every build has: without it, this isn't Encore, or not as plain text
if (!bytes.includes('de.lagmoellertim.encore')) {
  console.error(`${program} doesn't look like Encore`);
  process.exit(1);
}
const found = FORBIDDEN.filter((text) => bytes.includes(text));
if (found.length > 0) {
  console.error(`Debug tools in the release build ${program}: ${found.join(', ')}`);
  process.exit(1);
}
console.log(`${program}: no debug tools`);
