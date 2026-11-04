import { execSync, spawn, spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { parseArgs } from 'node:util';

/**
 * Runs one Backlog ticket end to end in its own jj workspace:
 *
 *   pnpm task <id> [--base <bookmark>] [--headless]
 *
 * 1. Creates .workspace/task-<id> on top of the base bookmark (default main). The ticket must be
 *    ready there, and is moved to In Progress in the workspace.
 * 2. Starts the Antigravity CLI there with permission prompts off and tells it to implement the
 *    ticket. You can watch it in its normal interface, and it closes by itself when its turn ends.
 *    --headless runs it without the interface, printing only its final message.
 * 3. Checks the ticket and the workspace (see `blockers`). If the ticket is finished, stacks its
 *    commits on the base bookmark, moves the bookmark and deletes the workspace.
 *
 * If anything is unfinished, the workspace stays. Run the same command again to resume: it starts
 * the agent again with what is still open, or goes straight to landing if nothing is.
 */

const ROOT = path.resolve(import.meta.dirname, '..');
const AGENT = process.env.AGY_BIN || 'agy';
/** How long the agent's final message stays on screen. New agent activity cancels the close. */
const CLOSE_DELAY_MS = 5000;

function fail(message: string): never {
  console.error(`\n[task-agent] ${message}`);
  process.exit(1);
}

function log(message: string): void {
  console.log(`[task-agent] ${message}`);
}

function capture(cmd: string, args: string[], cwd: string) {
  const res = spawnSync(cmd, args, { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  if (res.error) fail(`Could not run ${cmd}: ${res.error.message}`);
  return { ok: res.status === 0, stdout: res.stdout.trim(), stderr: res.stderr.trim() };
}

function jj(cwd: string, ...args: string[]): string {
  const res = capture('jj', ['--no-pager', '--color', 'never', ...args], cwd);
  if (!res.ok) fail(`jj ${args.join(' ')} failed:\n${res.stderr}`);
  return res.stdout;
}

/** Commit IDs and subjects of a revset, newest first. Empty if the revset is empty. */
function commits(cwd: string, revset: string, ...flags: string[]): string[] {
  const template = 'commit_id.short(8) ++ " " ++ description.first_line() ++ "\\n"';
  const out = jj(cwd, ...flags, 'log', '--no-graph', '-r', revset, '-T', template);
  return out ? out.split('\n') : [];
}

interface Check {
  index: number;
  text: string;
  checked: boolean;
}

interface Ticket {
  id: string;
  title: string;
  status: string;
  assignees: string[];
  isReady: boolean;
  dependencies: string[];
  acceptanceCriteria: Check[];
  definitionOfDone: Check[];
  finalSummary: string | null;
}

function readTicket(id: string, cwd: string): Ticket | null {
  const res = capture('backlog', ['task', 'view', id, '--json'], cwd);
  return res.ok ? (JSON.parse(res.stdout).task as Ticket) : null;
}

function editTicket(id: string, cwd: string, ...args: string[]): void {
  const res = capture('backlog', ['task', 'edit', id, ...args], cwd);
  if (!res.ok) fail(`backlog task edit ${id} failed:\n${res.stderr}`);
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    base: { type: 'string' },
    headless: { type: 'boolean', default: false },
  },
});

const id = positionals[0]?.replace(/^task-/i, '');
if (positionals.length !== 1 || !id || !/^\d+(\.\d+)*$/.test(id)) {
  fail('Usage: pnpm task <id> [--base <bookmark>] [--headless]');
}
if (!fs.statSync(path.join(ROOT, '.jj', 'repo')).isDirectory()) {
  fail('Run this from the main checkout, not from inside a workspace.');
}

const name = `task-${id}`;
const label = `TASK-${id}`;
const wsDir = path.join(ROOT, '.workspace', name);
const markerPath = path.join(wsDir, '.jj', 'task-agent.json');

function removeWorkspace(): void {
  jj(wsDir, 'workspace', 'forget', name);
  fs.rmSync(wsDir, { recursive: true, force: true });
}

/** Creates the workspace on the base bookmark and moves the ticket to In Progress there. */
function createWorkspace(base: string): void {
  const baseRev = JSON.stringify(base);
  const readOnly = '--ignore-working-copy';
  if (!capture('jj', [readOnly, 'log', '-r', baseRev, '--no-graph', '-T', '""'], ROOT).ok) {
    fail(`Bookmark "${base}" does not exist.`);
  }
  const notOnBase = commits(ROOT, `${baseRev}..@-`, readOnly);
  if (notOnBase.length > 0) {
    log(`Note: ${notOnBase.length} commit(s) under your working copy are not on ${base}, so this workspace won't have them.`);
  }

  fs.mkdirSync(path.dirname(wsDir), { recursive: true });
  jj(ROOT, 'workspace', 'add', wsDir, '--name', name, '-r', baseRev);
  fs.writeFileSync(markerPath, JSON.stringify({ base }));

  const ticket = readTicket(id!, wsDir);
  if (!ticket || !ticket.isReady || ticket.status !== 'To Do' || !ticket.assignees.includes('agent')) {
    removeWorkspace();
    fail(
      ticket
        ? `${label} is not ready on ${base}: status "${ticket.status}", assignees [${ticket.assignees}], depends on [${ticket.dependencies}]. Only a ready "To Do" ticket assigned to agent can start.`
        : `${label} does not exist on ${base}.`,
    );
  }
  editTicket(id!, wsDir, '-s', 'In Progress');
  log(`${label} "${ticket.title}" is In Progress in .workspace/${name}, on top of ${base}.`);
}

/** Everything that stops the ticket from landing. Empty means it is finished. */
function blockers(base: string): string[] {
  const baseRev = JSON.stringify(base);
  const found: string[] = [];
  const ticket = readTicket(id!, wsDir);
  if (!ticket) return [`${label} no longer exists in this workspace.`];

  const dirty = jj(wsDir, 'diff', '-r', '@', '--name-only');
  if (ticket.status !== 'Done') found.push(`${label} has status "${ticket.status}", not Done.`);
  if (!ticket.finalSummary?.trim()) found.push(`${label} has no final summary.`);
  for (const { index, text, checked } of ticket.acceptanceCriteria) {
    if (!checked) found.push(`Acceptance criterion #${index} is not checked: ${text}`);
  }
  for (const { index, text, checked } of ticket.definitionOfDone) {
    if (!checked) found.push(`Definition of Done item #${index} is not checked: ${text}`);
  }
  if (dirty) found.push(`Uncommitted files in the working copy: ${dirty.split('\n').join(', ')}`);
  if (commits(wsDir, `${baseRev}..@-`).length === 0) found.push(`No commits on top of ${base} yet.`);
  for (const commit of commits(wsDir, `conflicts() & ${baseRev}..@-`)) {
    found.push(`Commit has conflicts: ${commit}`);
  }
  return found;
}

function agentPrompt(base: string, resumeWith: string[]): string {
  const resume = resumeWith.length
    ? `An earlier run did not finish this ticket. Read its implementation notes and the commits in \`jj log -r '"${base}"..@'\`, then finish what is still open:\n${resumeWith.map((b) => `- ${b}`).join('\n')}\n\n`
    : '';
  return `Implement Backlog ticket ${label}. You are in its own jj workspace, on top of the \`${base}\` bookmark, and the ticket is already In Progress here. A launcher script stacks your commits on \`${base}\` and deletes this workspace once the ticket is finished. This session closes as soon as your turn ends, so keep working until the ticket is finished or you are blocked: don't stop to report progress or ask whether to continue.

${resume}Work in this order:
1. Read AGENTS.md. Then run \`groma agent-instructions\` and read the guide it names for changing files for a Backlog task.
2. Read the ticket with \`backlog task view ${id} --plain\`, and the documents it links. Use \`backlog search "<query>" --plain\` for anything else you need to know.
3. Record your plan with \`backlog task edit ${id} --plan "..."\`, and keep findings up to date with \`--append-notes "..."\`.
4. Implement the ticket, changing files in this directory only.
5. Verify as AGENTS.md section 3 requires, including \`pnpm verify\`.
6. With evidence for each, check off the acceptance criteria (\`--check-ac <n>\`) and the Definition of Done (\`--check-dod <n>\`). For a Definition of Done item that does not apply to this ticket, check it and say why in the final summary. Write the final summary with \`--final-summary "..."\`.
7. Set the ticket to Done (\`-s Done\`) and commit it in the same conventional commit as its code, naming your paths: \`jj commit <paths> -m "..."\`, including the ticket file under backlog/tasks/. Afterwards \`jj status\` must show no changes, because the launcher won't land a workspace with uncommitted files.

Rules:
- Use jj only, never git commands.
- Don't push, move bookmarks, rebase onto other work, or forget this workspace. The launcher does that.
- Don't create tickets, because IDs would collide with other workspaces. Put follow-ups in the final summary.
- If you are blocked or need a decision from the product owner, don't guess: leave the ticket In Progress, explain with \`--append-notes\`, and stop.`;
}

/**
 * Writes session-only Stop and PreInvocation hooks. They live under .jj, which jj doesn't snapshot,
 * and are deleted with the workspace. The agent loads them through --add-dir.
 */
function writeCloseHooks(): { hookDir: string; stopFile: string } {
  const hookDir = path.join(fs.realpathSync(wsDir), '.jj', 'task-agent-hooks');
  const stopFile = path.join(hookDir, 'stopped.json');
  const quoted = `'${stopFile.replaceAll("'", "'\\''")}'`;
  const hooks = {
    'task-agent-close': {
      Stop: [{ type: 'command', command: `cat > ${quoted}; echo '{}'` }],
      PreInvocation: [{ type: 'command', command: `rm -f ${quoted}; echo '{}'` }],
    },
  };
  fs.mkdirSync(path.join(hookDir, '.agents'), { recursive: true });
  fs.writeFileSync(path.join(hookDir, '.agents', 'hooks.json'), JSON.stringify(hooks));
  fs.rmSync(stopFile, { force: true });
  return { hookDir, stopFile };
}

/** True once the Stop hook reported a finished turn. Removes a report that shouldn't close the agent. */
function turnFinished(stopFile: string): boolean {
  let stop;
  try {
    stop = JSON.parse(fs.readFileSync(stopFile, 'utf8'));
  } catch {
    return false; // Not there, or still being written.
  }
  if (stop.terminationReason !== 'USER_CANCELED' && stop.fullyIdle !== false) return true;
  fs.rmSync(stopFile, { force: true });
  return false;
}

async function runAgent(base: string, resumeWith: string[]): Promise<void> {
  // Trusts these folders for this session only, so deleted workspaces don't pile up in settings.json.
  const trusted = [fs.realpathSync(wsDir)];
  const args = ['--dangerously-skip-permissions'];
  const hooks = values.headless ? null : writeCloseHooks();
  if (hooks) {
    trusted.push(hooks.hookDir);
    args.push('--add-dir', hooks.hookDir);
    log('The agent closes by itself when its turn ends. Landing starts then.');
  }
  args.push('--settings', JSON.stringify({ trustedWorkspaces: trusted }));
  args.push(values.headless ? '-p' : '-i', agentPrompt(base, resumeWith));

  const child = spawn(AGENT, args, { cwd: wsDir, stdio: 'inherit' });
  let finishedAt: number | null = null;
  const watcher = hooks
    ? setInterval(() => {
        if (!turnFinished(hooks.stopFile)) {
          finishedAt = null;
        } else if (finishedAt === null) {
          finishedAt = Date.now();
        } else if (Date.now() - finishedAt >= CLOSE_DELAY_MS) {
          child.kill('SIGTERM');
        }
      }, 500)
    : null;

  await new Promise<void>((resolve) => {
    child.once('error', (err) => {
      fail(`Could not start ${AGENT}: ${err.message}. The workspace stays at .workspace/${name}.`);
    });
    child.once('close', (code, signal) => {
      if (watcher) clearInterval(watcher);
      log(`Agent exited with ${signal ?? `status ${code}`}.`);
      resolve();
    });
  });
}

function keepWorkspace(reason: string, details: string[] = []): never {
  fail(
    `${reason}\n` +
      details.map((d) => `  - ${d}\n`).join('') +
      `${label} did not land. The workspace stays at .workspace/${name}. Run \`pnpm task ${id}\` to resume.`,
  );
}

function land(base: string): void {
  const baseRev = JSON.stringify(base);

  if (commits(wsDir, `${baseRev} ~ ::@`).length > 0) {
    log(`${base} moved while this ran. Rebasing the ticket's commits onto it.`);
    jj(wsDir, 'rebase', '-b', '@', '-o', baseRev);
    const problems = blockers(base);
    if (problems.length > 0) keepWorkspace(`The rebase onto ${base} needs work.`, problems);

    log('Running pnpm verify on the rebased commits.');
    try {
      execSync('pnpm verify', { cwd: wsDir, stdio: 'inherit' });
    } catch {
      editTicket(id!, wsDir, '-s', 'In Progress', '--append-notes', `pnpm verify failed after rebasing onto ${base}. Fix it in the commits, then mark the ticket Done again.`);
      keepWorkspace(`pnpm verify failed after the rebase onto ${base}, so ${label} is back to In Progress.`);
    }
    const afterVerify = blockers(base);
    if (afterVerify.length > 0) keepWorkspace('pnpm verify left the workspace unfinished.', afterVerify);
  }

  const doctor = capture('backlog', ['doctor'], wsDir);
  if (!doctor.ok || !doctor.stdout.startsWith('No duplicate IDs')) {
    keepWorkspace('backlog doctor found problems.', [doctor.stdout || doctor.stderr]);
  }

  const landed = commits(wsDir, `${baseRev}..@-`);
  const move = capture('jj', ['bookmark', 'move', base, '--to', '@-'], wsDir);
  if (!move.ok) keepWorkspace(`Could not move ${base}:`, [move.stderr]);
  removeWorkspace();

  log(`${label} landed on ${base} and its workspace is deleted. Commits:`);
  for (const commit of landed) console.log(`  ${commit}`);
  if (commits(ROOT, `${baseRev} ~ ::@`, '--ignore-working-copy').length > 0) {
    log(`Your working copy isn't on top of ${base}. To bring it there: jj rebase -b @ -o ${base}`);
  }
}

const resuming = fs.existsSync(wsDir);
let base = values.base ?? 'main';
if (resuming) {
  if (!fs.existsSync(markerPath)) {
    fail(`.workspace/${name} exists but this script did not create it, so it can't tell which commits belong to ${label}. Finish it by hand, or remove it with \`jj workspace forget ${name}\` and delete the folder.`);
  }
  base = JSON.parse(fs.readFileSync(markerPath, 'utf8')).base;
  log(`Resuming .workspace/${name}, based on ${base}.`);
} else {
  createWorkspace(base);
}

if (!fs.existsSync(path.join(wsDir, 'node_modules'))) {
  log('Setting up the workspace (tools and dependencies).');
  try {
    execSync('node scripts/setup-worktree.ts --no-prompt', { cwd: wsDir, stdio: 'inherit' });
  } catch {
    keepWorkspace('Workspace setup failed.');
  }
}

const open = resuming ? blockers(base) : ['not started'];
if (open.length > 0) {
  await runAgent(base, resuming ? open : []);
  const remaining = blockers(base);
  if (remaining.length > 0) keepWorkspace(`${label} is not finished.`, remaining);
} else {
  log(`${label} is already finished. Going straight to landing.`);
}
land(base);
