import * as fs from 'node:fs';
import * as path from 'node:path';
import { repoRoot } from './commands.ts';

/**
 * A screen is a View plus a container (doc-4). A View draws from props and reports through callbacks,
 * so it never reaches the app's data, state or devices. This check fails when a *View.tsx under
 * components/, or a file it imports from its own folder, imports any of:
 *
 * - ipc/ (the generated bindings), services/, shell/, audio/
 * - hooks/useSettings, hooks/useAudioPreview
 * - @tauri-apps/ packages
 *
 * Type-only imports (`import type ...`) are erased at build time, so they load nothing at runtime and are
 * allowed: a View types its props with ipc/bindings types this way. Each offending import is printed with
 * its file and line. Runs in pnpm verify.
 *
 *   node tools/dev-harness/test-view-purity.ts
 */

const SRC = path.join(repoRoot, 'apps/desktop/src');
const COMPONENTS = path.join(SRC, 'components');
const EXTENSIONS = ['.ts', '.tsx', '.js', '.jsx'];
/**
 * Legacy Views that still use the old look and are not split yet (AGENTS.md §7). Each is removed from
 * this list when its screen is rebuilt on the Stage and split, so the list only shrinks.
 */
const LEGACY_VIEWS = new Set(['components/ResultsView.tsx']);

/** Import specifiers as they appear in source: a bare package, or a path relative to the file. */
const FORBIDDEN_IN_SRC = [/^ipc(\/|$)/, /^services(\/|$)/, /^shell(\/|$)/, /^audio(\/|$)/, /^hooks\/useSettings(\.|$)/, /^hooks\/useAudioPreview(\.|$)/];
const FORBIDDEN_PACKAGE = /^@tauri-apps\//;

const IMPORT_RE = /(?:import|export)\s[^'"`;]*?from\s*['"]([^'"]+)['"]|import\s*\(\s*['"]([^'"]+)['"]\s*\)|import\s*['"]([^'"]+)['"]/g;

interface Import {
  specifier: string;
  line: number;
  /** `import type` / `export type`: erased at build time, so it is not a runtime dependency. */
  typeOnly: boolean;
}

function importsOf(file: string): Import[] {
  const text = fs.readFileSync(file, 'utf8');
  const out: Import[] = [];
  for (const match of text.matchAll(IMPORT_RE)) {
    const specifier = match[1] ?? match[2] ?? match[3];
    const line = text.slice(0, match.index).split('\n').length;
    const typeOnly = /^(?:import|export)\s+type\b/.test(match[0]);
    out.push({ specifier, line, typeOnly });
  }
  return out;
}

/** Resolves a relative import to a real file, trying the usual extensions and index files. */
function resolveRelative(from: string, specifier: string): string | null {
  const base = path.resolve(path.dirname(from), specifier);
  const candidates = [base, ...EXTENSIONS.map((e) => base + e), ...EXTENSIONS.map((e) => path.join(base, `index${e}`))];
  return candidates.find((c) => fs.existsSync(c) && fs.statSync(c).isFile()) ?? null;
}

function forbidden(file: string, spec: Import): string | null {
  if (spec.typeOnly) return null;
  if (FORBIDDEN_PACKAGE.test(spec.specifier)) return `imports ${spec.specifier}`;
  if (!spec.specifier.startsWith('.')) return null;
  const target = resolveRelative(file, spec.specifier) ?? path.resolve(path.dirname(file), spec.specifier);
  const rel = path.relative(SRC, target).split(path.sep).join('/');
  if (rel.startsWith('..')) return null;
  return FORBIDDEN_IN_SRC.some((re) => re.test(rel)) ? `imports ${spec.specifier} (src/${rel})` : null;
}

function walk(dir: string, out: string[]): void {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out);
    else if (entry.name.endsWith('View.tsx') && !LEGACY_VIEWS.has(path.relative(SRC, full).split(path.sep).join('/'))) out.push(full);
  }
}

/** Checks a View, then the files it imports from its own folder, each once. */
function check(view: string, problems: string[], seen: Set<string>): void {
  if (seen.has(view)) return;
  seen.add(view);
  const folder = path.dirname(view);
  for (const spec of importsOf(view)) {
    const problem = forbidden(view, spec);
    if (problem) {
      problems.push(`${path.relative(repoRoot, view)}:${spec.line} ${problem}`);
      continue;
    }
    if (spec.typeOnly || !spec.specifier.startsWith('.')) continue;
    const target = resolveRelative(view, spec.specifier);
    if (target && path.dirname(target) === folder) check(target, problems, seen);
  }
}

/** Design-system components are drawn by Views, so they must not read settings or devices either. */
const DESIGN_SYSTEM = path.join(SRC, 'design-system');
const FORBIDDEN_IN_DESIGN_SYSTEM = [/^hooks\/useSettings(\.|$)/, /^hooks\/useAudioPreview(\.|$)/, /^services(\/|$)/, /^audio(\/|$)/];

function checkDesignSystem(file: string, problems: string[]): void {
  for (const spec of importsOf(file)) {
    if (FORBIDDEN_PACKAGE.test(spec.specifier)) {
      problems.push(`${path.relative(repoRoot, file)}:${spec.line} imports ${spec.specifier}`);
      continue;
    }
    if (!spec.specifier.startsWith('.')) continue;
    const target = resolveRelative(file, spec.specifier) ?? path.resolve(path.dirname(file), spec.specifier);
    const rel = path.relative(SRC, target).split(path.sep).join('/');
    if (!rel.startsWith('..') && FORBIDDEN_IN_DESIGN_SYSTEM.some((re) => re.test(rel))) {
      problems.push(`${path.relative(repoRoot, file)}:${spec.line} imports ${spec.specifier} (src/${rel})`);
    }
  }
}

function walkAll(dir: string, out: string[]): void {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkAll(full, out);
    else if (/\.tsx?$/.test(entry.name)) out.push(full);
  }
}

export function viewPurityProblems(): { views: number; problems: string[] } {
  const views: string[] = [];
  if (fs.existsSync(COMPONENTS)) walk(COMPONENTS, views);
  const problems: string[] = [];
  const seen = new Set<string>();
  for (const view of views) check(view, problems, seen);
  if (fs.existsSync(DESIGN_SYSTEM)) {
    const files: string[] = [];
    walkAll(DESIGN_SYSTEM, files);
    for (const file of files) checkDesignSystem(file, problems);
  }
  return { views: views.length, problems };
}

function main(): number {
  const { views, problems } = viewPurityProblems();
  if (problems.length > 0) {
    console.error(`View purity failed: ${problems.length} import(s) in a View must go to its container.`);
    for (const problem of problems) console.error(`  ${problem}`);
    return 1;
  }
  console.log(`View purity passed: ${views} View file(s), no IPC, services, shell, audio or Tauri imports.`);
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(new URL(import.meta.url).pathname)) {
  process.exit(main());
}
