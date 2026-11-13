---
id: doc-4
title: Spec Process
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-13T12:00:00Z'
tags:
  - process
  - spec
---
# Spec Process

Specs are product decisions: they need the product owner, and an agent never writes or approves one alone. Every spec is its own ticket assigned to `human`. Its implementation ticket doesn't exist until the spec is approved, so the board holds no placeholders.

Every screen is prototyped in the **workbench** before it is built, and the prototype is the screen's UI: the app imports it rather than copying it. See "Prototypes and the workbench" below.

## How a spec gets done

1. Prototype the screen in the workbench and draft the spec next to it, as a document under `docs/screens/` from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md), derived from [UX Concept](../product/doc-1%20-%20UX-Concept.md). Ideas are tried in the prototype first and written into the spec once they hold up. An agent may prepare a prototype or a draft, but the decisions are the product owner's.
2. Each spec lists the **design-system components** it needs and the **data it needs from Rust**. The data is the props type of the screen's View, so the spec links it.
3. The product owner approves it: they choose one idea in the prototype, the spec document gets the `approved` tag and an *approved* status line with the date, and its ticket is closed.
4. Finishing the ticket also means promoting the chosen idea (see "From prototype to app") and creating its follow-ups: implementation tickets, fully briefed per "Ready for agent", with subtasks, dependencies and references, on `main`. Notes on what is already known go on the spec ticket until then.
5. Gaps the spec finds in steps that have already landed become new changesets in the current or next phase. They don't reopen a landed step.

## Prototypes and the workbench

The workbench is a dev-only page of the desktop frontend: run `pnpm --filter aura-desktop dev` and open `/?workbench`. It needs no Tauri and no Rust, and it isn't part of the release bundle. It's where the product owner and an agent brainstorm a screen together and check ideas in the real UI.

**Each screen splits in two:**

| Part | Lives in | Does |
| --- | --- | --- |
| `<Screen>View` | `apps/desktop/src/components/<screen>/<Screen>View.tsx` | Draws the screen from props and reports what the player does through callbacks. It owns focus and input inside the screen, but never calls IPC, the shell state machine or `services/`. |
| `<Screen>Screen` | `apps/desktop/src/components/<screen>/<Screen>Screen.tsx` | The container: loads data through IPC, reacts to Rust events, navigates through the shell, and renders the View. |

The View's props are built from the generated types in `ipc/bindings.ts`, so a change on the Rust side breaks the prototype at compile time instead of drifting from it.

**A prototype** is `apps/desktop/src/workbench/prototypes/<screen>/`. It registers the screen with three kinds of options, kept apart:

| Kind | What it changes | Example |
| --- | --- | --- |
| **Scenario** | The data | 1, 2, 4 and 8 singers, an empty library, 10,000 songs, loading, error. Shared mock data lives in `apps/desktop/src/workbench/scenarios/`. |
| **Idea** | The design | "Podium" against "Leaderboard": each idea is its own component. |
| **Knob** | A value inside an idea | Spacing, a color token, copy, animation speed. |

Every prototype also lists **Approved** once its screen has a View: that entry renders the real View, so what the app shows is always on the board next to the new ideas.

**Two modes:**

- **Overview (`/`):** all screens at once, like a design file. Each screen has a row of **pinned frames**, each one a saved scenario, idea and knob values. Frames are laid out in the order of the flow (Library, Search, Get Ready, Sing, Results), and Settings sits apart. Frames on the canvas don't take input. Pins live in `apps/desktop/src/workbench/pins/<screen>.json`, one file per screen, committed with the prototype. The workbench only reads them: agents add, label and order pins by editing those JSON files, and the product owner doesn't edit them in the workbench. The top bar holds the title, *Play flow* (see below) and the global options. A click on a frame opens it full window; a press that drags pans the canvas instead. A frame under the pointer gets a lime outline.
- **Frame:** one frame filling the window, with pad, keyboard and mouse working as in the app. A small *← Overview* pill sits over the frame's corner and returns to the overview in one click. Browser Back, the mouse back button and Shift+Escape do the same, at the same pan and zoom, and the frame just left is outlined on the overview for 1.5 s; Forward opens the frame again. Plain Escape still goes to the frame. Switching scenario, idea or knobs replaces the history entry, so Back doesn't step through them. The **dock** runs along the bottom: screen, scenario, idea, knobs and view, in one line. It hides itself two seconds after the pointer leaves it or stops moving, and comes back when the pointer moves into the bottom 120 px of the window. *O* pins it up; pressing *O* again lets it hide, and the choice is remembered per browser. The address holds the whole configuration, so every state has a link to share and for `pnpm capture` to open.
- **Play flow:** runs the app's own screens one after another on one shared mock world, using the app's navigation rules (`shell/stateMachine.ts`), so a whole evening can be walked through without Rust. The flow lives in `workbench/flow/`: `world.ts` holds the world (Default, Big library, Solo, Party and Empty library) and changes it through named actions; `FlowMode.tsx` runs the shell reducer and renders the route's screen inside one full-window frame; each screen is a file in `flow/screens/` that exports `screen`, and a route with no file shows an "isn't connected yet" card. The dock holds World, Restart, Go to and View. Go to returns to Library and walks the app's transitions to the chosen screen. The address holds the world and the screen (and the song on Get Ready), so a reload returns to that screen; Sing and Results start from Library on reload, since their data isn't in the address. `pnpm harness:flow` checks a full evening against the reducer. The mock imitates the Rust side only approximately, and says so where it does.

**While exploring, anything goes:** an idea may fork a design-system component locally, use hard-coded values, or be thrown away. The rules of the UI/UX Guidelines apply from promotion on.

**From prototype to app.** When the spec is approved:

1. The chosen idea becomes `<Screen>View`. Forked components go back into the design system first, as for any new component.
2. Knobs are either fixed at the chosen value or become real settings in the spec. The other ideas are deleted, and their pinned frames with them. Git keeps the history.
3. The prototype keeps its scenarios and its Approved entry. A later change to the screen starts as a new idea next to Approved.

The built screens (Library, Search, Get Ready, Settings, Sing) are split into View and container by bd-p2.30, so each one shows in the workbench as it is today. Its old HTML prototype under `docs/screens/references/<screen>/` stays as the reference.

**Live data and the View check.** Live values that change many times a second (mic levels, Sing's clock and pitch frames) are passed to a View as a source: a plain object with `get`, `set` and `subscribe` from `apps/desktop/src/lib/source.ts`, read with `useSource`. The container builds it from IPC events; the workbench feeds it scripted values. `pnpm verify` runs `tools/dev-harness/test-view-purity.ts`, which fails when a `*View.tsx` under `components/`, or a file it imports from its own folder, imports `ipc/`, `services/`, `shell/`, `audio/`, `hooks/useSettings`, `hooks/useAudioPreview` or `@tauri-apps/`. The legacy `ResultsView` is exempt until its screen is rebuilt.

## Ready for agent

Gemini 3.8 Flash High does all agent work, fully autonomously: nobody answers questions during a run. A contradiction or gap that reaches the coding agent is a planning and handoff failure (`bd-jl1`), so the planner checks all of this before a ticket gets the `agent` assignee:

- **Spec against code:** every icon, key, component and piece of data the spec names exists or is listed as new work.
- **No contradictions:** the ticket, spec, linked documents and code agree. Resolve any conflict with the product owner, and apply the spec's "Changes to other documents" first.
- **Links:** `--spec-id` links the spec, and `--metadata` holds `documentation` (the rules) and `references`. The ticket has no outdated content.
- **Capture:** a `ui` ticket says which states and inputs its capture has to show, when that isn't obvious from its criteria.
- **Prototype first:** a `ui` ticket for a new screen names its approved View and the pinned frames it has to match. For a screen built before the workbench, it names its HTML reference instead.
- **Observable criteria:** each acceptance criterion names what someone sees and how to reach it, including window sizes and inputs. "Built from the spec" isn't one.
- **Template:** the ticket follows "Ticket template" below.
- **Size:** one subsystem and one visible outcome. Data work is separate from UI work. Anything larger becomes an epic with subtasks (`bd create --parent <id>`), small enough to finish without the agent's context being compacted.
- **Order:** dependencies between subtasks (`bd dep add <blocked> <blocker>`) say what runs in parallel and what builds on what.
- **Committed:** what the ticket links is on `main`, because agents build from there. The ticket itself is in beads, so it needs no commit. `pnpm check-handoff <id>` refuses `needs-brief`, links to files missing from `main`, a `ui` ticket without a reference, a ticket without a starting point, and subtasks of one round that change the same file.

## Ticket template

Most of an agent's time goes on finding out what to do, so the ticket says it. The Library run spent 59% of its tool calls on reads and searches, and 8% on edits.

```markdown
Why this exists, in a few lines.

## Starting point
- Change: `apps/desktop/src/...`, `tools/dev-harness/capture.ts`
- Follow: `apps/desktop/src/...` for how focus moves here
```

```markdown
- [ ] Pad: pressing Down on the last row moves focus to the row below and scrolls it into view.
- [ ] Keyboard: F toggles the favorite on the focused song.
- [ ] Mouse: hovering a partly hidden tile leaves the scroll position where it was.
- [ ] 10,000 songs: moving focus stays smooth.
```

- **Starting point:** `Change` lists the files the ticket edits, in backticks, on one line. A file that doesn't exist yet is listed too. `Follow` names the existing code to copy, so the agent doesn't search for it.
- **Split by file, not only by feature.** Subtasks that change no file in common can run in the same round, and `pnpm check-handoff` refuses a round where they do. If one large file blocks that, the first subtask splits it.
- **Aim for a foundation, then parallel rounds.** Up to three implementers run at once, so one subtask that lays the shared structure followed by subtasks that fill it in is much faster than a chain. A dependency means "needs its result", not "comes later in the spec". `pnpm check-handoff` prints a note when a run would go one at a time.
- **Size by risk, not by area.** Break up the subtask most likely to stall: a large port of prototype drawing, or one with a frame-time budget. Split it into visible pieces, each with its own criteria. In the Sing run (bd-p2.23), the highway canvas needed two implementers and about 6.5 hours, while seven other subtasks were all merged within 1.5 hours. Lanes and notes, then pointers and fanning, then the height window would have been three subtasks of normal size.
- **Say where canvas values come from.** The capture and the screen rules measure the page, not what is drawn inside a canvas. So a ticket that draws on one says, as criteria, that its colors come from `tokens.json` and that its text follows the sizes in the UI/UX Guidelines.
- **Build for the final scale at once.** Scale, speed and window sizes are criteria of the subtask that builds the thing, not a later subtask that rewrites it.
- **Write behaviour as a check:** an action and what results from it, with one line per input where they differ. "Works with pad, keyboard and mouse" can't be checked.
- **Turn a general rule into a criterion when it matters on this screen,** unless `pnpm harness:screen-rules` already checks it. A rule that only lives in a document gets missed.
- **Definition of Done once.** In an epic, only the epic has the `## Definition of Done`, and it applies to every subtask, which lists only its own criteria. A ticket with no subtasks has its own.

## UI tickets

Label them `ui`. Implementers then follow the working order below, and a reviewer checks the final branch.

**Capture.** Each screen has steps in `tools/dev-harness/capture.ts`, so looking at it costs a few agent steps rather than many. It also measures what a script can judge exactly: things past the window edge or outside the safe area, empty icons, backgrounds that must fill the window, focus rings, and "Click" hints. Those go first in its report as facts, and it always runs hidden. Implementers keep it up to date in the same commit as their code: a ticket that adds a screen adds its capture, and one that adds a state, input or behavior extends it. A ticket can name the shots it wants. Reference images and prototypes stay as approved, and only change through the spec process.

**References.** The reference is the screen's approved View and its pinned frames in the workbench, linked as `references` in the ticket's metadata (`apps/desktop/src/components/<screen>/<Screen>View.tsx` and `apps/desktop/src/workbench/prototypes/<screen>/`). The implementation ticket wires the View to real data and doesn't redraw it. A change the build needs in the View, such as a missing state, goes back to the prototype and is shown to the product owner. Images and the older HTML prototypes stay under `docs/screens/references/<screen>/`. A `ui` ticket without a reference can't start. Replace third-party art with generated placeholders.

**Screen rules.** `pnpm harness:screen-rules [screen]` checks what every screen has to keep: the focus ring stays whole while walking the screen at two window sizes, glyphs stay on mouse move, key and pad glyphs differ only in shape, and hover never scrolls. It's part of `pnpm verify`. A ticket that adds a screen adds it to `screens` in `tools/dev-harness/test-screen-rules.ts`. It can't see CSS `:hover`, so how hover looks stays on the list to test by hand.

**Definition of Done.** Replace "walk the UI/UX Definition of Done" and the platform item with their actual rules as separate boxes in its `## Definition of Done` checklist, so each is checked on its own.

**Working order for the agent**

1. Study the reference: open the screen's pinned frames in the workbench and click through them in focus mode. For an older screen, open its images and HTML prototype.
2. Build one visible piece: for a prototyped screen, connect one part of the View to real data in the container.
3. Run `pnpm capture <screen>`, which walks the screen through its window sizes and inputs in about a minute. `pnpm capture --workbench <screen>` shoots the pinned frames the same way.
4. Compare the app's images with the frames, and fix what differs.
5. Repeat for the next piece.

**Proof.** The harness `screenshot` tool saves to `target/evidence/<worktree>/`, and the orchestrator keeps those screenshots per subtask. The final summary lists what was looked at, every difference from the spec, every changed test with its reason, and any contradiction found. If sources still disagree, the agent follows the approved spec, then the ticket, then other documents.

## Agent runs

The project's permission preset has to let commands leave the sandbox without a prompt, because setup, builds, `pnpm verify` and the harness all need to. The same goes for `bd`, whose database is in the main checkout. The agents skip the sandbox for exactly those commands.

Say `Run <bead-id>` in Antigravity, with Gemini 3.8 Flash High selected. Everything else is automatic, and defined in `.agents/`:

1. **Orchestrator:** starts in its own worktree, creates `run/<ticket>` from `main`, and runs `pnpm check-handoff`, which prints the rounds. If that fails, it stops: a gap in the brief is the planner's to fix.
2. **Implementers:** one per subtask in a round, at most 3 at once, each in its own worktree and on its own `task/<id>` branch from the current run branch. Implementers run quick checks for what they changed. The orchestrator merges each one into the run branch, so later rounds build on earlier ones, and frees that worktree's `target/`.
3. **Reviewer:** one fresh agent checks the final branch, using `pnpm capture <screen>`, within 25 steps. It reports what looks different, checks a few ticked criteria against the shots, and doesn't debug. Its findings go back to one implementer, once. Nobody reviews that fix, so the implementer holds it to the Definition of Done itself, and the orchestrator captures the screen again and reports what's left.
4. **Full verification:** the orchestrator runs `pnpm verify` once, on the final branch, and has any failure fixed.
5. **Product owner:** tests the `run/<ticket>` branch by hand, using the orchestrator's report and screenshots, and merges it. Agents never merge into or push `main`. Ticket state is shared, so if a run is abandoned, the product owner reopens its closed subtasks with `bd reopen`.
