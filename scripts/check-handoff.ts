import { spawnSync } from 'node:child_process';
import { parseArgs } from 'node:util';

/**
 * Checks that a ticket and its subtasks can be handed to autonomous agents, and prints the order to
 * run them in:
 *
 *   pnpm check-handoff <bead-id> [--base <branch>]
 *
 * The orchestrator runs this before building anything. See "Ready for agent" in doc-4. It only reads:
 * a failure is the planner's to fix.
 */

interface Dependency {
  id: string;
  status: string;
  dependency_type: string;
}

interface Ticket {
  id: string;
  title: string;
  status: string;
  assignee?: string;
  labels?: string[];
  description?: string;
  acceptance_criteria?: string;
  spec_id?: string;
  metadata?: { documentation?: string[]; references?: string[] };
  dependencies?: Dependency[];
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: { base: { type: 'string', default: 'main' } },
});
const rootId = positionals[0];
if (positionals.length !== 1 || !rootId) {
  console.error('Usage: pnpm check-handoff <bead-id> [--base <branch>]');
  process.exit(2);
}
const base = values.base!;

function run(cmd: string, args: string[]) {
  const res = spawnSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
  return { ok: res.status === 0, stdout: (res.stdout ?? '').trim() };
}

function readTicket(id: string): Ticket | null {
  const res = run('bd', ['show', id, '--json']);
  return res.ok ? (JSON.parse(res.stdout)[0] as Ticket) : null;
}

const root = readTicket(rootId);
if (!root) {
  console.error(`${rootId} doesn't exist.`);
  process.exit(1);
}

const children = run('bd', ['children', rootId, '--json']);
const subtasks = (children.ok ? (JSON.parse(children.stdout || '[]') as Ticket[]) : [])
  .map((child) => child.id)
  .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
  .map(readTicket)
  .filter((t): t is Ticket => t !== null);
const openSubtasks = subtasks.filter((t) => t.status === 'open');
const work = openSubtasks.length > 0 ? openSubtasks : subtasks.length > 0 ? subtasks : [root];
const inRun = new Set(work.map((t) => t.id));
const problems: string[] = [];

const blockers = (ticket: Ticket) => (ticket.dependencies ?? []).filter((dep) => dep.dependency_type === 'blocks');

/** Acceptance criteria are the checklist above the "Definition of Done" heading. */
function criteriaCount(ticket: Ticket): number {
  const criteria = (ticket.acceptance_criteria ?? '').split('## Definition of Done')[0];
  return criteria.split('\n').filter((line) => /^\s*- \[[ x]\]/.test(line)).length;
}

/** Repo-relative files a ticket links. Web links aren't checked. */
function linkedFiles(ticket: Ticket): string[] {
  const { documentation = [], references = [] } = ticket.metadata ?? {};
  const spec = ticket.spec_id ? [ticket.spec_id] : [];
  return [...spec, ...documentation, ...references].filter((link) => !/^[a-z]+:\/\//i.test(link) && link.includes('/'));
}

/** Files on the "- Change:" line of a ticket's starting point. Only called for a ticket that has one. */
function filesChanged(ticket: Ticket): string[] {
  const start = (ticket.description ?? '').split('## Starting point')[1] ?? '';
  const line = start.split('\n').find((l) => /^\s*- Change:/.test(l)) ?? '';
  return [...line.matchAll(/`([^`]+)`/g)].map((m) => m[1]);
}

function checkBrief(ticket: Ticket): void {
  if (ticket.labels?.includes('needs-brief')) problems.push(`${ticket.id} is labelled needs-brief.`);
  for (const link of linkedFiles(ticket)) {
    if (!run('git', ['cat-file', '-e', `${base}:${link}`]).ok) {
      problems.push(`${ticket.id} links a file that isn't on ${base}: ${link}`);
    }
  }
}

checkBrief(root);
for (const ticket of work) {
  if (ticket !== root) checkBrief(ticket);
  if (ticket.status !== 'open') problems.push(`${ticket.id} has status "${ticket.status}", not open.`);
  if (ticket.assignee !== 'agent') problems.push(`${ticket.id} isn't assigned to agent.`);
  if (criteriaCount(ticket) === 0) problems.push(`${ticket.id} has no acceptance criteria.`);
  if (filesChanged(ticket).length === 0) {
    problems.push(`${ticket.id} has no "## Starting point" listing its files on a "- Change:" line. See "Ticket template" in doc-4.`);
  }
  if (ticket.labels?.includes('ui') && (ticket.metadata?.references ?? []).length === 0) {
    problems.push(`${ticket.id} is a ui ticket with no linked reference. Add its images or prototype to its metadata.`);
  }
  for (const dep of blockers(ticket)) {
    if (inRun.has(dep.id)) continue;
    if (dep.status !== 'closed') problems.push(`${ticket.id} depends on ${dep.id}, which isn't closed.`);
  }
}

/** Groups the work into rounds: everything in a round can run in parallel once earlier rounds are merged. */
const rounds: string[][] = [];
const placed = new Set<string>();
while (placed.size < work.length) {
  const round = work.filter(
    (t) => !placed.has(t.id) && blockers(t).every((dep) => !inRun.has(dep.id) || placed.has(dep.id)),
  );
  if (round.length === 0) {
    const stuck = work.filter((t) => !placed.has(t.id)).map((t) => t.id);
    problems.push(`These tickets depend on each other in a cycle: ${stuck.join(', ')}`);
    break;
  }
  for (const t of round) placed.add(t.id);
  // A run merges each round, so two subtasks changing one file conflict and one gets redone.
  const owner = new Map<string, string>();
  for (const t of round) {
    for (const file of filesChanged(t)) {
      if (owner.has(file)) problems.push(`${owner.get(file)} and ${t.id} run in the same round and both change ${file}. Split the file or add a dependency.`);
      owner.set(file, t.id);
    }
  }
  rounds.push(round.map((t) => t.id));
}

if (problems.length > 0) {
  console.error(`${root.id} isn't ready to hand off:`);
  for (const problem of problems) console.error(`  - ${problem}`);
  process.exit(1);
}

console.log(`${root.id} is ready. Rounds:`);
rounds.forEach((round, i) => console.log(`  ${i + 1}. ${round.join(', ')}`));
if (work.length > 2 && rounds.length === work.length) {
  console.log('Note: these subtasks run one at a time. Check that each dependency really needs the earlier result. See "Ticket template" in doc-4.');
}
