---
id: doc-4
title: Spec Process
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T17:03:00Z'
tags:
  - process
  - spec
---
# Spec Process

Specs are product decisions: they need the product owner, and an agent never writes or approves one alone. Every spec is its own ticket assigned to `human`, and the implementation ticket that waits for it depends on it, so it cannot become ready before the spec is approved.

## How a spec gets done

1. Draft as a Backlog document under `screens/` from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md), derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md). An agent may prepare a draft, but the decisions are the product owner's.
2. Each spec lists the **design-system components** it needs and the **data it needs from Rust**.
3. The product owner approves it: the spec document gets the `approved` tag and an *approved* status line with the date, and its ticket moves to Done.
4. Gaps the spec finds in steps that have already landed become new changesets in the current or next phase. They don't reopen a landed step.

## Ready for agent

Gemini Flash codes every ticket through `pnpm task`, fully autonomously: nobody answers questions during a run. A contradiction or gap that reaches the coding agent is a planning and handoff failure ([decision-25](../../decisions/decision-25%20-%20Hand-off-UI-tickets-so-autonomous-agents-can-see-their-work.md)), so the planner checks all of this before a ticket gets the `agent` assignee:

- **Spec against code:** every icon, key, component and piece of data the spec names exists or is listed as new work.
- **No contradictions:** the ticket, spec, linked documents and code agree. Resolve any conflict with the product owner, and apply the spec's "Changes to other documents" first.
- **Links:** `--doc` links the spec and rules, `--ref` links the references. The ticket has no outdated content.
- **Observable criteria:** each acceptance criterion names what someone sees and how to reach it, including window sizes and inputs. "Built from the spec" isn't one.
- **Size:** one subsystem and one visible outcome. Data work is separate from UI work. Anything larger becomes subtasks (`backlog task create --parent <id>`) with dependencies, small enough to finish without the agent's context being compacted.
- **Committed:** the brief is on `main`, because the launcher builds from there. It refuses `needs-brief`, a ticket that differs in your checkout, and links to missing files.

## UI tickets

Label them `ui`. The launcher then builds the app, gives the agent the harness and a browser, adds the working order below to its prompt, and doesn't land the ticket by itself.

**References.** UI images and interactive prototypes are committed under `backlog/docs/screens/references/<screen>/` and linked with `--ref`. A `ui` ticket without one can't start. Replace third-party art with generated placeholders. Prototype source is part of the reference, so solved behavior gets reused.

**Definition of Done.** Replace "walk the UI/UX Definition of Done" and the platform item with their actual rules as separate boxes (`--dod`), so each is checked on its own.

**Working order for the agent**

1. Study the reference: open the images and click through the prototype.
2. Build one visible piece.
3. Use the running app with pad, keyboard and mouse, at several window sizes and shapes.
4. Compare screenshots with the reference, and fix what differs.
5. Repeat for the next piece.

**Proof.** The harness `screenshot` tool saves to `target/evidence/task-<id>/`. Without any screenshots there, the ticket can't finish. The final summary lists what was looked at, every difference from the spec, every changed test with its reason, and any contradiction found. If sources still disagree, the agent follows the approved spec, then the ticket, then other documents.

**Review, in order**

1. **Independent review:** the planner runs a fresh session with no access to the coding agent's reasoning. It gets only the spec, reference, running app and changed tests, and reports differences.
2. **Product owner:** reviews that report with the screenshots.
3. **Landing:** `pnpm task <id> --land`.
