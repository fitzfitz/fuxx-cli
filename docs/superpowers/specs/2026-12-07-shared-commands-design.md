# M11ay — Shared commands, skills and `@` files in every agent tab — Design

**Status:** approved 2026-12-07 ("approve, start M11ay"). Roadmap entry M11ay and a line in
[`docs/01-Overview/12 - Scope.md`] added with the plan.

**Your words:** "seems like [Orca] has the same slash command on each agent providers like oc, claude, agy, gemini,
codex" → "same behavior across all agents, like orca's shared layer" → "yes, add /clear same as /new … what about skills
or `@ mention`?" → "one milestone on all of them" → "yes, go with B" → on reaching an agent's own commands: "agree, no
escape key needed".

## Why

Today every agent tab's `/` menu is whatever that agent says about itself, and fuxx answers only `/model`, `/effort` and
`/usage` itself — and only in Claude and agy terminal tabs (`Provider::own_command`, `src/providers/claude.rs:350`,
`src/providers/agy.rs:303`). In Native tabs (Claude Native, Codex, opencode, Gemini) `/model` goes to the agent as text,
and Codex Native's `/` menu is empty (`crates/fuxx-codex/src/menus.rs:174`). Skills show only for Claude. A picked `@`
file is sent as its path in plain text.

Orca (stablyai/orca, `src/shared/agent-session/view/structured-agent-session-slash-menu.ts`,
`src/shared/native-chat/input/commands/native-chat-slash-commands.ts`) puts one host-owned layer on top of each agent's
own list: `/model`, `/effort`, `/clear`, `/compact`, `/plan`, `/new` behave the same in every chat; the agent's reported
list and a curated per-agent list sit under it; skills are their own group. You want that: **the same `/` commands
doing the same thing in every agent tab, with each agent's own commands still there.**

## Goals

1. **One shared set of `/` commands in every agent tab** (terminal agentic and Native), run by fuxx itself:

   | Command | What it does, in every agent |
   |---|---|
   | `/model` | Opens fuxx's model menu (today's `BoxCommand::Model`) |
   | `/effort` | Opens the model menu with the running model's efforts (today's `BoxCommand::Effort`) |
   | `/usage` | Opens View Usage (today's `BoxCommand::Usage`) |
   | `/plan` | Switches the tab to the agent's Plan mode — the same path as the mode chip and ⇧Tab |
   | `/mode` | Opens the mode chip's menu (the way back out of Plan, or to any mode) |
   | `/new` | Starts a fresh conversation in this same tab |
   | `/clear` | The same as `/new` |
   | `/compact` | Asks the agent to compact its conversation now; today's compaction line shows it running and done |

2. **One merged `/` menu**, sections in this order: **fuxx** (the shared commands), **Commands** (the agent's own),
   **Skills**, **Agents** (sub-agents, Claude only) — the last three as today (`SLASH_HEADINGS`, `src/agent_box.rs:110`).
3. **Skills for every agent** that has them, in the `/` and `@` Skills sections as Claude's are today, picked the same
   way, and sent in that agent's own form.
4. **`@` files sent as real file references** where the agent takes one, so the agent gets the file, not just a word.
   The box still shows `@path` as today.
5. **Codex Native's own commands**: the Codex commands that actually work through `codex app-server`, from a hand-written
   list in Codex's provider code (Codex reports none). If Task 0 finds none work, the list stays empty — the menu still
   has the shared commands and Codex's skills, so it is never empty.

## Non-goals

- Orca's `/mcp` (fuxx has no MCP panel — outside the plan), its `opensInTerminal` switching, its `reply` targets.
- An escape key to force the agent's version of a clashing command (`//clear`) — you said not needed.
- New menus or screens: every shared command opens something fuxx already has, except `/new`/`/clear` in the same tab.
- Plain terminal tabs (no agent box) — unchanged.

## Anti-goals (a failure even if it works)

- **A shared command that does different things in different agents.** Same name, same result, or it is hidden.
- **A shared command shown where it can't work** (e.g. `/compact` for an agent with no way to compact). Hidden, never a
  dead row or an error after picking.
- **Losing the agent's own commands.** Every agent command without a clash stays exactly as reachable as today.
- **The same eight commands written into every provider file** (approach A below) — drift is what we are removing.
- **"ACP" anywhere a user reads it** (labels, notices, headings, scripting output).

## Constraints

- **Provider-specific code stays in provider files** (`src/providers/<agent>.rs`, `src/providers/acp/`,
  `crates/fuxx-codex`); the shared layer only asks.
- **Architecture rules for new code** (`docs/05-Agentic-Workflow/50 - Agentic Workflow.md`): one public door per module,
  tests in sibling files (`insta`, `proptest`), files ≤ 800 lines. `src/agent_tab.rs` (8189 lines) and
  `src/agent_box.rs` (3803) are already past the limit — new logic goes in a new module, not into them; they only call
  it.
- **Today's bare-line rule holds:** a shared command runs only when it is the whole line (trimmed). With arguments it is
  sent to the agent as typed (`src/providers/claude.rs:3046`).
- **Unknown `/words`** go to the agent as typed, as today.
- Context7 / the installed binaries for every protocol fact (Codex `app-server` schema, ACP prompt content); nothing from
  memory.

## Approaches

- **A. Each provider answers the shared commands itself** — extend `own_command` to every provider. Least new code; the
  same eight commands in five places, drifting apart. Rejected (anti-goal, no-duplication rule).
- **B. One shared command layer that asks each agent what it can do.** *(Chosen, "yes, go with B".)* One module owns the
  shared list, builds the merged `/` and `@` menus and runs each command with fuxx's existing actions. Each provider
  answers small questions: can it compact and how, which mode is Plan, its modes, its skills and how a skill is sent, how
  a file reference is sent, its own commands. The next agent added gets every shared command for free.
- **C. Translate each shared command into the agent's own text** (`/clear` → Codex `/new`). Cheap, but each agent then
  does its own version — the inconsistency being removed — and it fails where an agent has no matching command. Rejected.

## Design

### The `/` menu

```
fuxx        /model  /effort  /usage  /plan  /mode  /new  /clear  /compact
Commands    the agent's own: /init, /review, …   (as today)
Skills      the agent's skills
Agents      its sub-agents (Claude)
```

- Filtering, fuzzy matching, the row look, ↑/↓/Enter/Tab are today's (`slash_rows`, `slash_row_els`); the fuxx section
  is one more section first.
- **Hidden per agent:** each shared command shows only where the agent can do it (below). The fuxx section is left out
  when empty, like the other sections.
- **Clashes:** a shared command hides the agent's own command of the same name (and alias) from **Commands**, never a
  skill or a sub-agent. Typed bare → fuxx's version; typed with arguments → sent to the agent as typed.
- The `SLASH_LIST_FAILED` / `SLASH_NONE` notes keep their meaning for the agent's list; the fuxx section shows even
  while the agent's list is loading or failed.

### When each shared command is shown

| Command | Shown when the agent… |
|---|---|
| `/model` | has a models list (catalog `models` not empty) |
| `/effort` | its running model has efforts |
| `/usage` | has a usage source (a usage probe, or live limits like Codex's `account/rateLimits/updated`) |
| `/plan` | has a mode the provider names as Plan, and the tab isn't in it already |
| `/mode` | has two or more modes |
| `/new`, `/clear` | always (every agent tab can start fresh) |
| `/compact` | the provider says it can compact (below) |

**While the agent's list is loading or failed** *(my call, after the review)*: `/model`, `/effort`, `/plan` and `/mode`
stay shown and work as they do today (the menus show their own loading/failed state); they are hidden only once the
list is ready and has no models / efforts / Plan mode / second mode. A `/model` typed in the first seconds never goes to
the agent as text (that would be a step back from `own_command` today). The menu function takes the `Lookup`, not plain
lists.

**In a sub-agent lane's box** *(my call)*: `/model`, `/effort` and `/usage` behave as today (they act on the tab).
`/plan`, `/mode`, `/new`, `/clear` and `/compact` are not offered there and, typed bare, go to the lane as text — so
nothing typed in a lane resets or compacts the main conversation by surprise.

### `/new` and `/clear`

A fresh conversation **in this same tab**: same agent, folder, model and mode; the transcript empties. The previous
conversation is not deleted — it stays wherever that agent's past conversations are kept (resume). *(My call: `/clear`
means "same place, empty" in every agent that has it; opening a tab beside, as the folder chip's "New conversation"
does, would pile up tabs.)* How a provider starts fresh is its own: a new session on the same connection where the
protocol has one (Native agents, Codex `thread/start`), a restart without resume for terminal agentic tabs.

**While the agent is busy** *(my call, after the review)*: `/new` and `/clear` wait their turn like any message — a
running turn finishes, messages queued before it go to the old conversation in order, then the fresh one starts; what
is typed after goes to the fresh one. Nothing is stopped or dropped. A waiting permission prompt or plan card is
answered first, as with any queued message. (This matches how the agents' own `/clear` queues, and today's
`restart_waits`.)

### `/compact`

Each provider answers one of: *a protocol request* (if Codex's app-server has one — Task 0), *its own command sent as
text* (Claude's `/compact`, an agent's reported `/compact`), or *can't* (hidden). Progress shows through today's
compaction line (2026-12-05 chore); no new kind of row.

**The line in terminal agentic tabs** *(my call, after the review)*: today only Native tabs produce the compaction
event. So "same result everywhere" holds, Claude's terminal agentic provider learns to read its own compaction marker
from its stream (Task 0 confirms the shape from a recording) and gives the same event. agy shows `/compact` only if Task
0 finds it can compact, and gets the line the same way if its output says so.

### Skills

- A provider says which of its commands are skills and how a picked skill is sent. Today only Claude says
  (`Catalogs::mark_skills`, `src/agent_catalog.rs:116`).
- **Codex:** skills from `skills/list`; sent as Codex's skill input if the app-server takes one, else as `$name` text
  (Task 0 decides from the installed schema).
- **Native agents (opencode, Gemini, Claude Native) and agy:** whatever each reports as a skill; Task 0 checks what each
  says. An agent that reports none has no Skills section — not an error.
- Shown in `/` Skills and `@` Skills as today; picking inserts the agent's own form into the box.

### `@` files

- The picker and what the box shows stay as today (`at_rows`, `AT_HEADINGS`).
- On send, each `@path` inserted from the picker is also sent as a file reference where the agent takes one: a
  `resource_link` content block for Native agents (if the agent's prompt capabilities allow — Task 0), Codex's mention
  input (if the app-server has one — Task 0). The text stays in the message as well.
- Claude terminal agentic tabs already read `@path` themselves; agy keeps today's text. A provider that takes no file
  reference sends text only, as today.

### Codex's own commands

A hand-written list in Codex's provider code, containing only commands Task 0 shows to work through `codex app-server`
(as a protocol request or as text Codex acts on). Orca's 45-row list is TUI commands, most of which do nothing over the
app-server — copying it would break the "no dead rows" anti-goal.

### The per-agent questions (shape left to the builder)

Each provider answers, with defaults meaning "can't" or "none": the mode it calls Plan; how it starts fresh; how (or
whether) it compacts; which commands are skills and how a skill is sent; how a file reference is sent; its own command
list (Codex only, hand-written). The shared layer is pure given those answers and the catalog, and is tested without a
window.

## Verification

- Unit tests (sibling files, `insta`): the merged menu per agent (sections, order, hiding, clashes), the bare-line rule,
  each provider's answers.
- `scripts/ui-shots.sh` scenes: the `/` menu for each agent kind (Claude terminal, agy, Claude Native, Codex, opencode,
  Gemini); `@` with Skills for Codex.
- On-screen check by you (GPU/GUI): each shared command in each agent; a skill and an `@` file reaching Codex and one
  Native agent.

## Left to the builder

- Task 0 facts from the installed binaries: Codex app-server's compact request, skill input, mention input, and which
  Codex commands work over it; ACP prompt `resource_link` support per agent; what agy, opencode and Gemini report as
  skills; each agent's Plan mode id.
- The module's name and the exact shape of the provider questions (trait methods vs. one capability struct).
- How a terminal agentic tab restarts fresh for `/new`.

## Docs on approval

Roadmap entry M11ay (it becomes current; M11aw's on-screen checks stay open, as earlier milestones' did), a line in the
Scope note's "In", milestone note `98 - Milestone 11ay - Shared Commands`, Progress Log entry. Built as a milestone on
branch `m11ay-shared-commands` off master, merged when done; pushed on your word.
