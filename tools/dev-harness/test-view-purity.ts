import * as fs from 'node:fs';
import * as path from 'node:path';
import { repoRoot } from './commands.ts';

/**
 * A screen is a View plus a container (doc-4). A View draws from props and reports through callbacks,
 * so a View and the files it imports from its own folder may not reach the app's data, state or devices.
 * This check walks every *View.tsx under components/, and the files it imports from its own folder, and
 * fails when any of them imports:
 *
 * - ipc/ (the generated bindings), including type-only imports and re-exports of them
 * - services/, shell/, audio/
 * - hooks/useSettings, hooks/useAudioPreview
 * - @tauri-apps/ packages
 *
 * Views type their props with their own structural types, and containers map IPC data into them.
 * Each problem is printed with the import chain from the View that reaches it. Runs in pnpm verify.
 *
 *   node tools/dev-harness/test-view-purity.ts
 */

const SRC = path.join(repoRoot, 'apps/desktop/src');
const COMPONENTS = path.join(SRC, 'components');
const DESIGN_SYSTEM = path.join(SRC, 'design-system');
const EXTENSIONS = ['.ts', '.tsx', '.js', '.jsx'];

/**
 * Legacy Views that still use the old look and are not split yet (AGENTS.md §7). Each is removed from
 * this list when its screen is rebuilt on the Stage and split, so the list only shrinks.
 */
const LEGACY_VIEWS = new Set(['components/ResultsView.tsx']);

/** Targets under src/ that no View's import graph may reach. */
const FORBIDDEN_IN_SRC = [/^ipc(\/|$)/, /^services(\/|$)/, /^shell(\/|$)/, /^audio(\/|$)/, /^hooks\/useSettings(\.|$)/, /^hooks\/useAudioPreview(\.|$)/];
const FORBIDDEN_PACKAGE = /^@tauri-apps\//;

/**
 * Shared UI infrastructure every screen draws with (design-system/, input/, focus/). Views use it as
 * it is; it is not walked. A View's own folder and the shared data modules it imports are checked.
 */
const INFRASTRUCTURE = ['design-system/', 'input/', 'focus/'];

const IMPORT_RE = /(?:import|export)\s[^'"`;]*?from\s*['"]([^'"]+)['"]|import\s*\(\s*['"]([^'"]+)['"]\s*\)|import\s*['"]([^'"]+)['"]/g;

interface Import {
  specifier: string;
  line: number;
}

function importsOf(file: string): Import[] {
  const text = fs.readFileSync(file, 'utf8');
  const out: Import[] = [];
  for (const match of text.matchAll(IMPORT_RE)) {
    const specifier = match[1] ?? match[2] ?? match[3];
    const line = text.slice(0, match.index).split('\n').length;
    out.push({ specifier, line });
  }
  return out;
}

/** Resolves a relative import to a real file, trying the usual extensions and index files. */
function resolveRelative(from: string, specifier: string): string | null {
  const base = path.resolve(path.dirname(from), specifier);
  const candidates = [base, ...EXTENSIONS.map((e) => base + e), ...EXTENSIONS.map((e) => path.join(base, `index${e}`))];
  return candidates.find((c) => fs.existsSync(c) && fs.statSync(c).isFile()) ?? null;
}

function relSrc(file: string): string {
  return path.relative(SRC, file).split(path.sep).join('/');
}

function walk(dir: string, out: string[], accept: (name: string) => boolean): void {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out, accept);
    else if (accept(entry.name)) out.push(full);
  }
}

export interface Problem {
  /** The View the walk started from. */
  view: string;
  /** Import chain from the View to the file that breaks the rule. */
  chain: string[];
  /** The offending import, as written. */
  specifier: string;
  line: number;
}

/** True when a file names ipc/ in any import or export, type-only or not. */
function importsIpc(file: string): Import | null {
  for (const spec of importsOf(file)) {
    if (!spec.specifier.startsWith('.')) continue;
    const target = resolveRelative(file, spec.specifier);
    if (target && /^ipc(\/|$)/.test(relSrc(target))) return spec;
  }
  return null;
}

/**
 * Checks a View and the files it imports from its own folder. Shared infrastructure (design-system/,
 * input/, focus/) is not walked: it is the UI kit every screen draws with. But a View may not import a
 * shared module that itself names ipc/ (such as src/types.ts, which re-exports the bindings).
 */
function checkView(view: string, problems: Problem[]): void {
  const folder = path.dirname(view);
  const seen = new Set<string>();
  const stack: { file: string; chain: string[] }[] = [{ file: view, chain: [relSrc(view)] }];
  while (stack.length > 0) {
    const { file, chain } = stack.pop()!;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const spec of importsOf(file)) {
      if (FORBIDDEN_PACKAGE.test(spec.specifier)) {
        problems.push({ view: relSrc(view), chain, specifier: spec.specifier, line: spec.line });
        continue;
      }
      if (!spec.specifier.startsWith('.')) continue;
      const target = resolveRelative(file, spec.specifier);
      if (!target) continue;
      const rel = relSrc(target);
      if (rel.startsWith('..')) continue;
      if (FORBIDDEN_IN_SRC.some((re) => re.test(rel))) {
        problems.push({ view: relSrc(view), chain: [...chain, rel], specifier: spec.specifier, line: spec.line });
        continue;
      }
      if (INFRASTRUCTURE.some((dir) => rel.startsWith(dir))) continue;
      if (path.dirname(target) === folder) {
        stack.push({ file: target, chain: [...chain, rel] });
        continue;
      }
      const via = importsIpc(target);
      if (via) {
        problems.push({
          view: relSrc(view),
          chain: [...chain, rel, `${relSrc(target)} imports ${via.specifier}`],
          specifier: spec.specifier,
          line: spec.line,
        });
      }
    }
  }
}

export function viewPurityProblems(): { views: number; problems: Problem[] } {
  const views: string[] = [];
  if (fs.existsSync(COMPONENTS)) {
    walk(COMPONENTS, views, (name) => name.endsWith('View.tsx'));
  }
  const legacy = new Set([...LEGACY_VIEWS].map((rel) => path.join(SRC, rel)));
  const checked = views.filter((view) => !legacy.has(view));
  const problems: Problem[] = [];
  for (const view of checked) checkView(view, problems);
  return { views: checked.length, problems };
}

function main(): number {
  const { views, problems } = viewPurityProblems();
  if (problems.length > 0) {
    console.error(`View purity failed: ${problems.length} forbidden import(s) reachable from a View.`);
    for (const p of problems) {
      console.error(`  ${p.view}: ${p.chain.join(' -> ')} imports ${p.specifier} (line ${p.line})`);
    }
    return 1;
  }
  console.log(`View purity passed: ${views} View file(s), no IPC, services, shell, audio or Tauri reachable.`);
  return 0;
}

if (process.argv[1] && path.resolve(process.argv[1]) === path.resolve(new URL(import.meta.url).pathname)) {
  process.exit(main());
}
