import { spawnSync } from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { parseArgs } from 'node:util';

/**
 * Checks that a ticket and its subtasks can be handed to autonomous agents, and prints the order to
 * run them in:
 *
 *   pnpm check-handoff <id> [--base <branch>]
 *
 * The orchestrator runs this before building anything. See "Ready for agent" in doc-4. It only reads:
 * a failure is the planner's to fix.
 */

interface Check {
  index: number;
  text: string;
  checked: boolean;
}

interface Ticket {
  id: string;
  title: string;
  status: string;
  labels: string[];
  references: string[];
  documentation: string[];
  assignees: string[];
  dependencies: string[];
  subtasks?: Array<string | { id: string }>;
  acceptanceCriteria: Check[];
  path: string;
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { base: { type: 'string', default: 'main' } },
});
const rootId = positionals[0]?.replace(/^task-/i, '');
if (positionals.length !== 1 || !rootId || !/^\d+(\.\d+)*$/.test(rootId)) {
  console.error('Usage: pnpm check-handoff <id> [--base <branch>]');
  process.exit(2);
}
const base = values.base!;

function run(cmd: string, args: string[]) {
  const res = spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  return { ok: res.status === 0, stdout: (res.stdout ?? '').trim() };
}

function readTicket(id: string): Ticket | null {
  const res = run('backlog', ['task', 'view', id.replace(/^task-/i, ''), '--json']);
  return res.ok ? (JSON.parse(res.stdout).task as Ticket) : null;
}

const key = (id: string) => id.toUpperCase();
const root = readTicket(rootId);
if (!root) {
  console.error(`TASK-${rootId} doesn't exist.`);
  process.exit(1);
}

const subtasks = (root.subtasks ?? [])
  .map((sub) => readTicket(typeof sub === 'string' ? sub : sub.id))
  .filter((t): t is Ticket => t !== null);
const work = subtasks.length > 0 ? subtasks : [root];
const inRun = new Set(work.map((t) => key(t.id)));
const problems: string[] = [];

/** Repo-relative files a ticket links. Web links and Groma element IDs aren't checked. */
function linkedFiles(ticket: Ticket): string[] {
  return [...ticket.documentation, ...ticket.references].filter((link) => !/^[a-z]+:\/\//i.test(link) && link.includes('/'));
}

function checkBrief(ticket: Ticket): void {
  const file = path.relative(process.cwd(), ticket.path);
  if (!run('git', ['diff', '--quiet', base, '--', file]).ok || run('git', ['ls-files', '--others', '--', file]).stdout) {
    problems.push(`${ticket.id} differs from ${base}. Agents only get the committed brief, so land it there first.`);
  }
  if (ticket.labels.includes('needs-brief')) problems.push(`${ticket.id} is labelled needs-brief.`);
  for (const link of linkedFiles(ticket)) {
    if (!fs.existsSync(link)) problems.push(`${ticket.id} links a file that doesn't exist: ${link}`);
  }
}

checkBrief(root);
for (const ticket of work) {
  if (ticket !== root) checkBrief(ticket);
  if (ticket.status !== 'To Do') problems.push(`${ticket.id} has status "${ticket.status}", not To Do.`);
  if (!ticket.assignees.includes('agent')) problems.push(`${ticket.id} isn't assigned to agent.`);
  if (ticket.acceptanceCriteria.length === 0) problems.push(`${ticket.id} has no acceptance criteria.`);
  if (ticket.labels.includes('ui') && ticket.references.length === 0) {
    problems.push(`${ticket.id} is a ui ticket with no linked reference. Add its images or prototype with --ref.`);
  }
  for (const dep of ticket.dependencies) {
    if (inRun.has(key(dep))) continue;
    const other = readTicket(dep);
    if (!other) problems.push(`${ticket.id} depends on ${dep}, which doesn't exist.`);
    else if (other.status !== 'Done') problems.push(`${ticket.id} depends on ${dep}, which isn't Done.`);
  }
}

/** Groups the work into rounds: everything in a round can run in parallel once earlier rounds are merged. */
const rounds: string[][] = [];
const placed = new Set<string>();
while (placed.size < work.length) {
  const round = work.filter(
    (t) => !placed.has(key(t.id)) && t.dependencies.every((dep) => !inRun.has(key(dep)) || placed.has(key(dep))),
  );
  if (round.length === 0) {
    const stuck = work.filter((t) => !placed.has(key(t.id))).map((t) => t.id);
    problems.push(`These tickets depend on each other in a cycle: ${stuck.join(', ')}`);
    break;
  }
  for (const t of round) placed.add(key(t.id));
  rounds.push(round.map((t) => t.id));
}

if (problems.length > 0) {
  console.error(`${root.id} isn't ready to hand off:`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log(`${root.id} is ready. Rounds:`);
rounds.forEach((round, i) => console.log(`  ${i + 1}. ${round.join(', ')}`));
