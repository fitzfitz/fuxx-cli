# M11av — ACP client (design, 2026-12-02)

Your words: "Let's do level up our fuxx-cli. Let's do ACP integration … we'll do it without touch the current
claude/antigravity" → "I want to fully utilized ACP, our current claude and agy will use ACP" → "go with A" (side
by side, then switch) → "full client". This brings the roadmap's **ACP client** (📝 planned later, not ordered) forward:
it becomes the current milestone, ahead of M11as, M11at and M11ad (your reorder, 2026-12-02).

## Why

fuxx today writes a translator per agent (`src/providers/claude.rs` reads Claude's stream-json, `agy.rs` reads agy's).
ACP (Agent Client Protocol) is the standard both sides can speak: one generic client in fuxx, and any agent that speaks
ACP plugs in. "Fully utilize" means fuxx acts as a **full ACP client**: it shows the conversation *and* does work for
the agent (runs its shell commands in real fuxx terminals, writes its files), not just a chat view. Claude and agy are
meant to end up on ACP; the stream-json paths stay until each agent's ACP run is proven as good.

## Goals

1. **One generic ACP provider.** fuxx starts an ACP agent over stdio (newline-delimited JSON-RPC 2.0), runs
   `initialize` (advertising `fs.readTextFile`, `fs.writeTextFile`, `terminal: true`), `authenticate` when the agent
   asks for it, `session/new`, `session/load` (resume, when the agent advertises `loadSession`), `session/prompt`,
   `session/cancel`, `session/set_mode`, and the agent's session config options (model, effort where offered).
2. **Every `session/update` the agent sends lands in today's UI**, through the existing provider-neutral events — no
   second chat. `agent_message_chunk` / `agent_thought_chunk` → the reply and thinking; `user_message_chunk` → replayed
   history on load; `tool_call` / `tool_call_update` → steps, the Activity model (already shaped after ACP's tool call,
   note 93), diffs; `plan` → the plan card and tab; `available_commands_update` → the box's `/` menu;
   `current_mode_update` and config options → the mode chip and model menu; `usage_update` → the usage strip;
   `prompt_suggestions_update` → prompt suggestions, when the agent sends them.
3. **Permissions:** `session/request_permission` → today's permission card. Its buttons are the agent's own options
   (`allow_once` / `allow_always` / `reject_once` / `reject_always`, with the agent's labels), in today's
   Allow / Always allow / Deny look.
> **Goals 4 and 5 deferred (2026-12-03, your call "go with A" after Task 0):** neither Claude's adapter nor agy uses
> client terminals or file writes, so the host moves to the round with Codex, Gemini and opencode, and fuxx advertises
> neither `fs` nor `terminal` until then. Edits stay exact from the agents' `diff` content; command output shows in the
> tool rows. The standard drafts the agents do use (questions, subagents, plan updates) are generic (plan Task 4).

4. **Full client — terminals.** `terminal/create` runs the command in a real fuxx terminal (a PTY and
   `alacritty_terminal` grid, the same kind as a pane), hidden by default; `terminal/output`, `terminal/wait_for_exit`,
   `terminal/kill`, `terminal/release` behave as the spec says (output byte limit honoured, truncation reported).
   **On screen (AI's call, yours to correct):** the tool call's row in the chat shows the command and its last lines
   live while it runs, then the exit status; a click opens that terminal as a split pane on the right (where links
   open by default), showing the agent's output, scrollable; it stays viewable until the agent releases it and
   the tab is closed.
5. **Full client — files.** `fs/write_text_file` writes the file through fuxx (atomic write, folders created as
   needed); fuxx records the write as the agent's, so M11af's "who wrote this line" is **exact** for ACP agents.
   `fs/read_text_file` reads from disk (line and limit honoured); fuxx has no unsaved buffers to serve.
6. **Claude and agy on ACP, side by side (approach A).** agy through its own `agy acp` (1.5.20 has it); Claude through
   the `claude-agent-acp` adapter (a Node program on the Claude Agent SDK; the exact package name and install command
   verified in Task 0). If the adapter is missing, the agent tab says so with the install command instead of starting.
   Each agent's ACP specifics (program and arguments, install check, readers for its `_meta` extensions) live in its
   own profile file (`crates/fuxx-acp/src/profiles/claude.rs`, `…/agy.rs`) —
   **`src/providers/claude.rs` and `src/providers/agy.rs` are not changed.**
7. **A per-agent choice, default unchanged.** Settings file keys `agent-protocol.claude = stream | acp` and
   `agent-protocol.agy = stream | acp`, default `stream`, with a switch per agent on the Preferences page that holds the
   agent settings today (AI's call). The choice applies to **new** agent tabs; a tab keeps the protocol it started with
   (saved with the tab, so restore and resume use the same path).
8. **Plain ACP plus each agent's extras** (your call, 2026-12-02: "ACP plus extras"). Where an agent sends more than
   standard ACP (its `_meta` fields, or its own extension methods), its ACP profile file reads them into the same
   provider-neutral events today's translators produce, so the features fuxx already shows keep working: subagent
   lanes (and stopping one where the agent allows), agy's questions as the card, background shells, usage,
   Rewind/Fork, where the agent offers a way. About one task per agent; the generic ACP code never knows about them.
9. **A parity checklist per agent**, filled from real runs and kept in the milestone note: questions, permissions,
   subagents, plan, modes, models and effort, resume, Rewind/Fork, stop, queued messages, images, usage, prompt
   suggestions, background shells, `/` commands, cancel. Each row: stream-json today / ACP today / gap. ACP becomes an
   agent's **default** only when you approve its checklist; that switch is a later one-line change, not this milestone.

## Non-goals

- Removing or changing the stream-json translators. Retiring them is a separate decision after parity.
- Codex, Gemini, opencode and other ACP agents (the next round: mostly a preset plus an install check once the generic
  provider exists).
- ACP agents in the background service (M11ad), or on remote hosts.
- fuxx as an ACP **agent** (serving other editors), an agent registry or installer, MCP servers passed in
  `session/new` (empty list for now; the agent browser, M11as, may use it later).
- Editing files yourself: the file view stays read-only. `fs/write_text_file` is the agent's write, not an editor.
- Features neither ACP nor the agent's own extras carry are **not** rebuilt (for example Claude's Rewind/Fork, if the
  adapter gives no way at all). In ACP mode they're hidden, and the checklist records the gap.

## Anti-goals (a failure even if it works)

- Any change to how today's Claude or agy tabs behave with the setting left at `stream`.
- Claude- or agy-specific branches in the generic ACP code (provider-specific code stays in provider files).
- A second chat UI or a second permission card for ACP.
- A command from the agent running anywhere you can't see it on request.

## Constraints

- AGENTS.md: Context7 before adding the crate; GPUI rev stays pinned; no `notify-rust`; tests first; the per-task
  gate (`cargo test --bin fuxx`, both clippy runs, `cargo fmt --check`); screenshots only at the end; build-folder
  hygiene (`test_temp::dir`, prune after gates). Public repo: no work-project names in fixtures.
- ACP agents are children of the app, as agent tabs are today (quitting stops them; resume via `session/load`).
- Agent processes go through the existing process handling (`src/agent_process.rs`: process groups, end-all on quit)
  or something just as careful; no orphaned agents.

## Approaches

- **A. Side by side, then switch — chosen** ("go with A"). The generic ACP provider is added next to today's two; Claude
  and agy each get an ACP way to run, chosen per agent, default unchanged; the switch comes once a checklist passes.
  Nothing you use today breaks; two paths per agent for a while.
- **B. Replace outright.** One path, but whatever ACP or the Claude adapter can't carry (Rewind/Fork, subagent stop and
  relay, `/usage`, background shells) is lost on day one. Not chosen.
- Earlier (note 93, 2026-11-22, Approaches B) ACP was not chosen for subagents because agy 1.5.14's ACP showed less than
  its stream-json and Claude has no native ACP. Approach A keeps that risk off your daily path while it's measured.

Also decided: **full client** (terminals and file writes through fuxx), not chat only.

## Task 0 (before any build): real runs and fixtures

Run `agy acp` (1.5.20) and the Claude adapter by hand with a small script; record fixtures (public example paths only)
for initialize, a plain turn, a tool call with permission, a terminal command, a file write, a plan, a mode change, a
question, a subagent, cancel, and load. Fill the parity checklist's "ACP today" column. Report a **GO / NO-GO per
agent** to you before Task 1; a NO-GO agent drops out of this milestone and is written up as such.

## Calls made after the builder check (AI's, yours to correct)

- **Disk and terminals:** fuxx trusts the agent's own `session/request_permission`, as today's tabs do; no extra fuxx
  prompt. It refuses relative paths (ACP requires absolute ones) and reports errors back to the agent as JSON-RPC
  errors.
- **An agent's terminal:** view-only for you (the agent owns its input); ⌃C in its pane is not sent. Its output is
  kept after `terminal/release` until the agent tab closes, so the row and pane still show it.
- **Where those terminals show:** only in the chat row and the split pane it opens; not in the sidebar, the scripting
  API, rings or state detection (the agent tab's own state already covers "working").
- **Task 0 outcome:** if one agent passes, the milestone goes on with that one; if both fail, the build stops and comes
  back to you before anything else is built.
- **Resume that can't happen** (no `loadSession`, or `session/load` fails): fuxx starts a fresh ACP session and says so
  in the chat ("couldn't resume — started a new conversation"); it never falls back to stream-json silently. The
  agent's own transcript on disk is untouched.

## Architecture (your call, 2026-12-03: "love all these")

Built to the new architecture rules ([[50 - Agentic Workflow]] "Architecture rules for new code"):

- **A Cargo workspace, same repo, one binary.** `crates/fuxx-acp` is a GPUI-free library crate built into `fuxx`
  (`fuxx-acp = { path = "crates/fuxx-acp" }`); nothing published. Its tests run alone (`cargo test -p fuxx-acp`).
- **Sans-IO.** The crate is a pure state machine: agent lines in → `AcpEvent`s, lines to write, and `HostRequest`s
  out; the app does every I/O (process, disk, terminals) and feeds results back. JSON-RPC is written by hand over the
  existing line-based `agent_process` (no async runtime); the official `agent-client-protocol` crate is not used for
  its connection. Its types-only schema crate may be used for the wire types if Task 0 finds it types-only.
- **Typed.** JSON becomes typed structs in `wire/`; ids are newtypes (`SessionId`, `ToolCallId`, `TerminalId`,
  `RpcId`); errors are a `thiserror` enum (`AcpError`).
- **Layout.** `crates/fuxx-acp/src/{lib.rs (the door), ids.rs, error.rs, event.rs, wire/, session/, host/ (pure
  helpers only), profiles/}` and `tests/` (+ `fixtures/`, `insta` snapshots). In the app, a thin subfeature
  `src/providers/acp/{mod.rs (door), adapter.rs (AcpEvent → today's Event), agents.rs (the two providers' info),
  host/ (files, terminals), components/terminal_row.rs}`.
- **Tests and gates.** `insta` snapshots (fixture in → events out), `proptest` for the JSON-RPC parser and the pure
  helpers, `[lints]` on the crate, `scripts/check-file-size.sh` in the per-task gate.

## Left to the builder

- File splits inside the layout above, as long as each file stays under the size budget.
- How the hidden terminals are hosted (reusing the pane's terminal and PTY code).
- Task split (4–7 bigger tasks), scenes for the final ui-shots run.

## Docs this milestone updates

[[12 - Scope]] (ACP client moves to "In scope", your words and date; the "Out" line about other providers changes),
[[40 - Roadmap]] (M11av current, the reorder), a new note **95 - Milestone 11av - ACP Client** (with the checklists),
[[30 - Tech Stack]], [[20 - Architecture Overview]], [[11 - Features]], and the Progress Log.
