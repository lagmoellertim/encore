#!/usr/bin/env node

/**
 * Writes apps/desktop/src-tauri/about/licences.json, the list Settings › About › Licences shows: every
 * component the app is built from, grouped by the licence it is used under, with its copyright line.
 *
 * Usage: node scripts/licences.ts [--check]
 *   --check  exits 1 when the file on disk is out of date, instead of writing it.
 *
 * Sources:
 * - Rust: `cargo metadata` from the app crate (`encore`), normal dependencies on every platform. A
 *   package's copyright line is read from its licence files in Cargo's registry (run `cargo fetch`
 *   first), else its authors.
 * - npm: the app's dependencies (apps/desktop/package.json) and what they depend on, from node_modules.
 * - The vendored, bundled and downloaded-at-build parts listed in NATIVE below.
 *
 * A dual licence ("MIT OR Apache-2.0") counts once, under the choice Encore makes: MIT and Apache 2.0
 * together when both are offered, else MIT, else the first one Encore has a text for. A package
 * under several licences at once ("MIT AND BSD-3-Clause") is listed under each.
 * Licence texts are files in about/licences/<id>.txt; a licence without one stops the script.
 */

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, realpathSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

const ROOT = process.cwd();
const OUT = join(ROOT, 'apps/desktop/src-tauri/about/licences.json');
const TEXTS = join(ROOT, 'apps/desktop/src-tauri/about/licences');
const check = process.argv.includes('--check');

interface Component {
  name: string;
  version?: string;
  copyright?: string;
  /** Only shipped on these platforms ("windows", "macos", "linux"). Missing: everywhere. */
  platforms?: string[];
}

interface Group {
  /** The licence's SPDX id, or the name of a program with its own notices. */
  id: string;
  name: string;
  /** Text ids, shown in this order (files in about/licences/). `resource:<file>`: read from the app's resources. */
  texts: string[];
  components: Component[];
}

/** How each licence is shown, in the order the list shows them when counts tie. */
const LICENCES: Record<string, { name: string; texts: string[] }> = {
  'MIT OR Apache-2.0': { name: 'MIT or Apache 2.0', texts: ['MIT', 'Apache-2.0'] },
  MIT: { name: 'MIT', texts: ['MIT'] },
  'Apache-2.0': { name: 'Apache 2.0', texts: ['Apache-2.0'] },
  'MPL-2.0': { name: 'Mozilla Public License 2.0', texts: ['MPL-2.0'] },
  'Unicode-3.0': { name: 'Unicode 3.0', texts: ['Unicode-3.0'] },
  'BSD-3-Clause': { name: 'BSD 3-Clause', texts: ['BSD-3-Clause'] },
  'BSD-2-Clause': { name: 'BSD 2-Clause', texts: ['BSD-2-Clause'] },
  ISC: { name: 'ISC', texts: ['ISC'] },
  Zlib: { name: 'zlib', texts: ['Zlib'] },
  'OFL-1.1': { name: 'SIL Open Font License 1.1', texts: ['OFL-1.1'] },
  'CDLA-Permissive-2.0': { name: 'CDLA Permissive 2.0', texts: ['CDLA-Permissive-2.0'] },
};

/** Parts that are not Rust or npm packages: vendored code, bundled programs and the fonts' copyrights. */
const NATIVE: Array<Component & { licence: string }> = [
  {
    name: 'Signalsmith Stretch',
    licence: 'MIT',
    copyright: 'Copyright (c) 2022 Geraint Luff / Signalsmith Audio Ltd.',
  },
  { name: 'Signalsmith Linear', licence: 'MIT', copyright: 'Copyright (c) 2025 Signalsmith Audio' },
  { name: 'uv', licence: 'MIT OR Apache-2.0', copyright: 'Copyright (c) 2025 Astral Software Inc.' },
];

/** Programs with their own licence files, each a group of its own. */
const PROGRAMS: Group[] = [
  {
    id: 'ONNX-Runtime',
    name: 'ONNX Runtime',
    texts: ['ONNX-Runtime', 'ONNX-Runtime-Notices'],
    components: [
      { name: 'ONNX Runtime', version: onnxRuntimeVersion(), copyright: 'Copyright (c) Microsoft Corporation' },
    ],
  },
  {
    id: 'Dawn',
    name: 'Dawn',
    texts: ['Dawn'],
    components: [{ name: 'Dawn', copyright: 'Copyright 2017-2026 The Dawn & Tint Authors' }],
  },
  {
    id: 'FFmpeg',
    name: 'FFmpeg',
    // The release workflow bundles FFmpeg's own licence file next to it (artifacts.yml).
    texts: ['resource:LICENSE.ffmpeg.txt'],
    components: [{ name: 'FFmpeg', copyright: 'Copyright (c) the FFmpeg developers' }],
  },
];

const FONT_COPYRIGHT: Record<string, string> = {
  '@fontsource-variable/bricolage-grotesque': 'Copyright 2022 The Bricolage Grotesque Project Authors',
  '@fontsource-variable/inter': 'Copyright (c) 2016 The Inter Project Authors',
};

function onnxRuntimeVersion(): string | undefined {
  const p = join(ROOT, 'packaging/onnxruntime.json');
  if (!existsSync(p)) return undefined;
  const { release } = JSON.parse(readFileSync(p, 'utf8')) as { release: string };
  return release.replace(/^v/, '').replace(/-.*$/, '');
}

/** "MIT/Apache-2.0", "(MIT OR Apache-2.0) AND Unicode-3.0" -> the licences Encore uses it under. */
export function chooseLicences(expression: string): string[] {
  const expr = expression.replace(/\s*\/\s*/g, ' OR ').trim();
  // Split the top level on AND; every part applies.
  const parts: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < expr.length; i++) {
    if (expr[i] === '(') depth++;
    else if (expr[i] === ')') depth--;
    else if (depth === 0 && expr.startsWith(' AND ', i)) {
      parts.push(expr.slice(start, i));
      start = i + 5;
    }
  }
  parts.push(expr.slice(start));
  const chosen = parts.map((part) => {
    const options = part
      .replace(/^\(|\)$/g, '')
      .split(' OR ')
      .map((o) => o.replace(/ WITH .*$/, '').trim());
    if (options.includes('MIT') && options.includes('Apache-2.0')) return 'MIT OR Apache-2.0';
    if (options.includes('MIT')) return 'MIT';
    const known = options.find((o) => o in LICENCES);
    if (!known) throw new Error(`No licence text for "${expression}": add one to ${TEXTS}`);
    return known;
  });
  return [...new Set(chosen)];
}

/** A copyright line, not a licence's own wording ("Copyright notice", "Copyright [yyyy]"). */
const COPYRIGHT = /^\s*(?:Copyright\b(?!\s+(?:notice|holder|owner|law|license|and|\[))|\([cC]\)\s*\d|©\s*\d)[^\n]{3,}/;

function copyrightIn(dir: string): string | undefined {
  if (!existsSync(dir)) return undefined;
  const files = readdirSync(dir).filter((f) => /^(licen[sc]e|copying|notice)/i.test(f));
  for (const f of files.sort()) {
    const text = readFileSync(join(dir, f), 'utf8');
    for (const line of text.split('\n')) {
      const m = line.match(COPYRIGHT);
      if (m && !/\[yyyy\]|<year>|\{yyyy\}/i.test(m[0])) return m[0].trim().replace(/\s+/g, ' ');
    }
  }
  return undefined;
}

function authors(list: string[] | undefined): string | undefined {
  const names = (list ?? []).map((a) => a.replace(/\s*<[^>]*>/, '').trim()).filter(Boolean);
  return names.length ? names.join(', ') : undefined;
}

interface CargoPackage {
  id: string;
  name: string;
  version: string;
  license: string | null;
  authors: string[];
  manifest_path: string;
}

function rustComponents(): Array<Component & { licences: string[] }> {
  const raw = execFileSync('cargo', ['metadata', '--format-version', '1', '--locked'], {
    cwd: ROOT,
    maxBuffer: 256 * 1024 * 1024,
    encoding: 'utf8',
  });
  const meta = JSON.parse(raw) as {
    packages: CargoPackage[];
    workspace_members: string[];
    resolve: { nodes: Array<{ id: string; deps: Array<{ pkg: string; dep_kinds: Array<{ kind: string | null }> }> }> };
  };
  const packages = new Map(meta.packages.map((p) => [p.id, p]));
  const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
  const workspace = new Set(meta.workspace_members);
  const app = meta.workspace_members.find((id) => packages.get(id)?.name === 'encore');
  if (!app) throw new Error('No `encore` package in the workspace');

  const seen = new Set<string>();
  const stack = [app];
  while (stack.length) {
    const id = stack.pop()!;
    if (seen.has(id)) continue;
    seen.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) {
      if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
    }
  }
  const out: Array<Component & { licences: string[] }> = [];
  for (const id of seen) {
    if (workspace.has(id)) continue;
    const p = packages.get(id)!;
    if (!p.license) throw new Error(`${p.name} ${p.version} has no licence expression`);
    out.push({
      name: p.name,
      version: p.version,
      copyright: copyrightIn(dirname(p.manifest_path)) ?? authors(p.authors),
      licences: chooseLicences(p.license),
    });
  }
  return out;
}

interface PackageJson {
  version: string;
  license: string;
  author?: string | { name: string };
  dependencies?: Record<string, string>;
}

const readPackage = (dir: string) => JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')) as PackageJson;

function npmComponents(): Array<Component & { licences: string[] }> {
  const appDir = join(ROOT, 'apps/desktop');
  const deps = Object.keys(readPackage(appDir).dependencies ?? {});
  const out: Array<Component & { licences: string[] }> = [];
  const seen = new Set<string>();
  const visit = (name: string, from: string) => {
    if (seen.has(name)) return;
    // Node's resolution: the package's own node_modules, then its parents'.
    let dir = from;
    let pkgDir: string | undefined;
    for (;;) {
      const candidate = join(dir, 'node_modules', name);
      if (existsSync(join(candidate, 'package.json'))) {
        // pnpm links each package to its real folder, which has its dependencies beside it.
        pkgDir = realpathSync(candidate);
        break;
      }
      const up = dirname(dir);
      if (up === dir) break;
      dir = up;
    }
    if (!pkgDir) throw new Error(`${name} is not installed: run pnpm install`);
    seen.add(name);
    const pkg = readPackage(pkgDir);
    const font = FONT_COPYRIGHT[name];
    out.push({
      name,
      version: pkg.version,
      copyright: font ?? copyrightIn(pkgDir) ?? authors(typeof pkg.author === 'string' ? [pkg.author] : undefined),
      licences: chooseLicences(font ? 'OFL-1.1' : pkg.license),
    });
    for (const dep of Object.keys(pkg.dependencies ?? {})) visit(dep, pkgDir);
  };
  // The dev harness's WebDriver plugin is in the app's dependencies but never in a release build.
  for (const dep of deps.filter((d) => !d.startsWith('@wdio/'))) visit(dep, appDir);
  return out;
}

function build(): { groups: Group[] } {
  const groups = new Map<string, Group>();
  const add = (licence: string, c: Component) => {
    let g = groups.get(licence);
    if (!g) {
      g = { id: licence, ...LICENCES[licence], components: [] };
      groups.set(licence, g);
    }
    // One entry per name: several versions of a crate are one component.
    const same = g.components.find((x) => x.name === c.name);
    if (same) {
      if (c.version && same.version && !same.version.split(', ').includes(c.version)) {
        same.version = [...same.version.split(', '), c.version].sort().join(', ');
      }
      same.copyright ??= c.copyright;
    } else g.components.push({ ...c });
  };
  for (const { licences, ...c } of [...rustComponents(), ...npmComponents()]) {
    for (const l of licences) add(l, c);
  }
  for (const { licence, ...c } of NATIVE) add(licence, c);

  for (const g of groups.values()) {
    g.components.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
    for (const c of g.components) if (!c.copyright) delete c.copyright;
  }
  const order = Object.keys(LICENCES);
  const sorted = [...groups.values()].sort(
    (a, b) => b.components.length - a.components.length || order.indexOf(a.id) - order.indexOf(b.id)
  );
  const all = [...sorted, ...PROGRAMS];
  for (const g of all) {
    for (const t of g.texts) {
      if (!t.startsWith('resource:') && !existsSync(join(TEXTS, `${t}.txt`))) {
        throw new Error(`No text for ${t}: add ${join(TEXTS, `${t}.txt`)}`);
      }
    }
  }
  return { groups: all };
}

const json = `${JSON.stringify(build(), null, 2)}\n`;
if (check) {
  const current = existsSync(OUT) ? readFileSync(OUT, 'utf8') : '';
  if (current !== json) {
    console.error(`${OUT} is out of date: run \`just licences\``);
    process.exit(1);
  }
  console.log('licences.json is up to date');
} else {
  writeFileSync(OUT, json);
  const { groups } = JSON.parse(json) as { groups: Group[] };
  const total = new Set(groups.flatMap((g) => g.components.map((c) => c.name))).size;
  console.log(`${OUT}: ${total} components`);
}
