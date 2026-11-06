import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';

/**
 * The routine steps of an agent run, one command each, so they cost one agent step rather than many:
 *
 *   node scripts/task.ts start <id> --base <branch> --branch <branch>
 *   node scripts/task.ts tick <id> "<box text>" ["<box text>" ...]
 *   node scripts/task.ts merge <id> --from <worktree>
 *
 * start creates the branch, sets up the worktree, marks the subtask in progress, and prints what to
 * read. tick checks boxes without rewriting the whole text. merge brings a finished subtask into the
 * current branch, keeps its screenshots, and frees its disk space.
 */

interface Ticket {
  id: string;
  acceptance_criteria?: string;
  description?: string;
  dependencies?: { id: string; dependency_type: string }[];
}

function run(cmd: string, args: string[], cwd?: string) {
  const res = spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], cwd, maxBuffer: 64 * 1024 * 1024 });
  return { ok: res.status === 0, stdout: (res.stdout ?? '').trim(), stderr: (res.stderr ?? '').trim() };
}

function must(cmd: string, args: string[], cwd?: string): string {
  const res = run(cmd, args, cwd);
  if (!res.ok) throw new Error(`${cmd} ${args.join(' ')} failed:\n${res.stderr || res.stdout}`);
  return res.stdout;
}

function readTicket(id: string): Ticket {
  return JSON.parse(must('bd', ['show', id, '--json']))[0] as Ticket;
}

function option(args: string[], name: string): string {
  const i = args.indexOf(`--${name}`);
  if (i === -1 || !args[i + 1]) throw new Error(`Missing --${name}`);
  return args[i + 1];
}

function start(id: string, args: string[]): void {
  must('git', ['switch', '-c', option(args, 'branch'), option(args, 'base')]);
  must('node', ['scripts/setup-worktree.ts', '--no-prompt']);
  must('bd', ['update', id, '--status', 'in_progress']);

  console.log(must('bd', ['show', id]));
  const ticket = readTicket(id);

  const parent = ticket.dependencies?.find((dep) => dep.dependency_type === 'parent-child');
  const done = parent && readTicket(parent.id).acceptance_criteria?.split('## Definition of Done')[1];
  if (done) console.log(`\nDefinition of Done, from ${parent.id}. It applies to this subtask too:\n${done.trim()}`);

  const starting = (ticket.description ?? '').split('## Starting point')[1] ?? '';
  const files = [...starting.matchAll(/`([^`]+)`/g)].map((m) => m[1]).filter((file) => fs.existsSync(file) && fs.statSync(file).isFile());
  if (files.length > 0) {
    console.log('\nStarting files, to read whole in one step:');
    for (const file of files) console.log(`  ${file} (${fs.readFileSync(file, 'utf8').split('\n').length} lines)`);
  }
}

function tick(id: string, boxes: string[]): void {
  if (boxes.length === 0) throw new Error('Name at least one box to tick.');
  const lines = (readTicket(id).acceptance_criteria ?? '').split('\n');
  for (const box of boxes) {
    const matches = lines.flatMap((line, i) => (/^\s*- \[ \]/.test(line) && line.includes(box) ? [i] : []));
    if (matches.length !== 1) throw new Error(`"${box}" matches ${matches.length} open boxes in ${id}, and has to match one.`);
    lines[matches[0]] = lines[matches[0]].replace('- [ ]', '- [x]');
  }
  must('bd', ['update', id, '--acceptance', lines.join('\n')]);
  const open = lines.filter((line) => /^\s*- \[ \]/.test(line));
  console.log(`Ticked ${boxes.length} in ${id}. Still open: ${open.length}`);
  for (const line of open) console.log(line);
}

function merge(id: string, args: string[]): void {
  const from = path.resolve(option(args, 'from'));
  const branch = `task/${id}`;
  if (!run('git', ['rev-parse', '--verify', `refs/heads/${branch}`]).ok) throw new Error(`${branch} doesn't exist.`);
  if (must('git', ['rev-list', '--count', `HEAD..${branch}`]) === '0') throw new Error(`${branch} has no commits to merge.`);

  // Only ever delete inside a worktree of this repository, and never this one.
  const worktrees = must('git', ['worktree', 'list', '--porcelain'])
    .split('\n')
    .filter((line) => line.startsWith('worktree '))
    .map((line) => fs.realpathSync(line.slice('worktree '.length)));
  const fromReal = fs.realpathSync(from);
  const main = worktrees[0];
  const here = fs.realpathSync(must('git', ['rev-parse', '--show-toplevel']));
  if (!worktrees.includes(fromReal) || fromReal === here || fromReal === main) {
    throw new Error(`${from} isn't another agent's worktree.`);
  }

  const evidence = path.join(from, 'target/evidence');
  if (fs.existsSync(evidence)) fs.cpSync(evidence, path.join('target/evidence', id), { recursive: true });

  const merged = run('git', ['merge', '--no-ff', '--no-edit', branch]);
  if (!merged.ok) {
    const conflicts = run('git', ['diff', '--name-only', '--diff-filter=U']).stdout;
    run('git', ['merge', '--abort']);
    throw new Error(`Merging ${branch} conflicts, so it was aborted. Files:\n${conflicts || merged.stderr || merged.stdout}`);
  }

  fs.rmSync(path.join(fromReal, 'target'), { recursive: true, force: true });
  console.log(`Merged ${branch}. Screenshots are in target/evidence/${id}/ when it had any.`);
}

const [command, id, ...rest] = process.argv.slice(2);
try {
  if (!id) throw new Error('Usage: node scripts/task.ts start|tick|merge <id> ...');
  if (command === 'start') start(id, rest);
  else if (command === 'tick') tick(id, rest);
  else if (command === 'merge') merge(id, rest);
  else throw new Error(`Unknown command "${command}". Use start, tick or merge.`);
} catch (err: any) {
  console.error(err.message ?? err);
  process.exit(1);
}
