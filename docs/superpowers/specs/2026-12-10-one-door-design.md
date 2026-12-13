# M11bj — One door: plans, subagents, shells (design)

**Date:** 2026-12-10 · **Status:** design approved 2026-12-10 ("yes approved"); background shells per agent added
2026-12-13 ("go", "1 yes"; see Shells); plan written when M11bj is next

**Your words:** "it's always bugging on the task step list: sometimes it checks it, sometimes it says all list is in
progress, sometimes it doesn't write any progress at all … until all task done" → "we want plans, subagents, shell
commands in 1 door only" → picked **B** ("seems reasonable and trustworthy") over A (every agent over ACP) → plan
file as a **labelled fallback** ("i'd go with 2") → subagents and background shells **kept as two models**, both fed by
every agent (my pick, your "cool").

## Why

The Plan popover (burger tab `8/9` and its list) can't be trusted today. It shows the agent's own list only when one
arrives, and for most agents none does, so it falls back to a guess from the plan file and the branch's commits
(`crates/fuxx/src/plan_progress.rs`). That guess is where every symptom comes from: tasks flip only when a matching
commit lands (one commit at the end ticks all of them at once — your screenshot: tasks 1–8 all on `2db4ae7f3`), and a
task shows ◐ whenever some of its boxes are ticked. Subagents and shells have the same shape of problem on a smaller
scale: one shared model exists, but only some agents feed it.

What each agent sends today, and what fuxx does with it (checked 2026-12-10 against the installed builds):

| Agent (path) | Task list it sends | fuxx today |
|---|---|---|
| Claude (stream-json) | `TaskCreate` / `TaskUpdate` / `TaskList` tool calls (seen in a real session; this build has no `TodoWrite`) | reads only `TodoWrite` (`providers/claude.rs:1777`) → **dropped** (shown as plain tool rows) |
| Claude (ACP, `claude-agent-acp` 0.114.0) | `plan_update` / `plan_removed` (because fuxx advertises the `plan` capability) | reads only the older `plan` (`fuxx-acp/src/wire/updates.rs`) → **dropped** as `Other` |
| Codex (app-server) | `turn/plan/updated`, statuses `pending` / `inProgress` / `completed` (from its generated types) | ✓ read (`fuxx-codex/src/session/items.rs:179`) |
| Gemini CLI 0.72.0 (ACP) | no plan message; a `write_todos` tool call | tool call shown as a row, list **not read** |
| opencode 1.19.6 (ACP) | no plan message; a `todowrite` tool call | the same |
| agy (stream-json and ACP) | none seen on 1.5.20 (note 95); **Orca reads agy's `update_steps` from its transcripts and its ACP `plan` / `plan_update` / `plan_removed`** — installed agy is now 1.5.26 | none read |

## Goal

**One door per thing, whatever the agent speaks.** Each agent keeps the wire it has today; its translator turns what it
really sends into the one shared shape; the UI reads only that shape.

1. **Plans.** Every agent that keeps a task list shows it live in the Plan popover: Claude (both paths), Codex,
   Gemini, opencode, and agy if 1.5.26 sends one.
2. **Plan file as a labelled fallback.** When the agent has sent no list, the popover may still show the plan-file
   guess, marked as coming from the plan file, with its commit hashes as today. The agent's own list always wins.
3. **Subagents.** The shared subagent model (M11ar) stays as it is; each translator feeds it everything its agent
   sends. Nothing is invented for agents that send nothing.
4. **Shells.** Every agent's commands reach the shared shell shape: foreground commands as tool rows that read the
   same in every agent (command, output, how it ended), background shells through the neutral
   `Event::ShellStarted` / `Event::ShellEnded` (`providers/mod.rs:740`) for every agent that has them — today only
   Claude feeds these.

## Non-goals

- Moving any agent to ACP, or removing a stream-json / app-server path (A, not picked; the ACP-default track stays as
  note 95 has it).
- Merging subagents and background shells into one list (Orca does; fuxx keeps two models — see Approaches).
- Cleaning up agy's conversation folders (`~/.gemini/antigravity-cli/brain/…`) — a separate question, out of the
  plan today (Scope, M11az: "Not in it: … agy").
- Artifacts.
- Any change to how the popover, lanes or shells view *look*, beyond the fallback's label.

## Anti-goals (failure even if it "works")

- A status the agent never sent: no ◐ or ✓ from guessing while the agent's own list is there.
- Agent-specific checks in generic code (memory: provider-specific code stays in provider files) — the door must not
  learn agent names.
- Breaking the subagent lanes (follow, stop, relay via Main) to fit the door.

## Approaches (decided)

- **A. One protocol** — every agent over ACP. Not picked: ACP carries a plan only if the agent sends one (Gemini,
  opencode and agy 1.5.20 send none over it), so per-agent code stays anyway; agy's subagent lanes get worse; Claude
  would depend on a third-party adapter; it reverses your Codex app-server call (2026-12-04).
- **B. One door inside fuxx** — **picked.** Keep each agent's best wire, close each translator's gaps, one shared
  shape per thing, one rule for the popover. Orca (stablyai/orca) does the same for plans:
  `src/shared/native-chat/input/task-lists/native-chat-task-list.ts` normalises `todowrite`, `update_plan` and
  `update_steps` into one task list. Orca does not read Claude's `TaskCreate` / `TaskUpdate` either.
- **Plan file:** drop it / **labelled fallback (picked)** / merge both by matching titles (fuzzy, works against
  trust).
- **Subagents + background shells:** one combined list like Orca's background-task roster / **two models, both fed by
  every agent (picked)**: the lanes already work, the problem is trust not placement, and a combined list belongs with
  M11bf (agent tabs calling each other) if ever.

## The shape

### Plans

- **One rule (the door):** per conversation, the latest list the agent sent replaces the previous one whole (as
  `Event::Todo` does today, `agent_conversation.rs:504`). The popover already prefers it (`agent_tab/mod.rs:6439`,
  `from_todos` before `from_checklist`); that stays.
- **Translators** (each in its own provider file):
  - **Claude stream-json:** keep `TodoWrite`; add `TaskCreate` (adds a task; its id comes from the tool result),
    `TaskUpdate` (changes one task's status / title by id, applied only when its result says it took effect),
    `TaskList` (replaces the list from the result's snapshot, which repairs a resumed session). The provider keeps the
    accumulated list and emits it whole. `claude-agent-acp`'s `tools.js` / `sdk-to-acp.js` does exactly this and is a
    reference for the result shapes.
  - **ACP:** read `plan_update` (its `plan.entries` when `plan.type` is `items`) and `plan_removed` (clears that plan)
    as well as the older `plan`. The plan-approval card's markdown plan is a different plan id
    (`PLAN_MODE_PLAN_ID` in the adapter) and keeps going to the card, not the list.
  - **Gemini:** read the `write_todos` tool call's list. **opencode:** read the `todowrite` tool call's list. (Both
    still show their tool row.)
  - **Codex:** unchanged.
  - **agy:** check 1.5.26 first (a recorded fixture, both paths). If it sends `update_steps` or ACP plan messages, read
    them; if not, agy stays on the fallback.
- **Subagents' lists (my call, from how Claude works):** Claude's Task tools keep **one list per session, shared by
  Main and its subagents** (the adapter says so in `plans.js`), so a lane's `TaskCreate` / `TaskUpdate` feeds the tab's
  one list. A subagent's own `TodoWrite` is its private scratch list and does not replace the tab's list.
- **When the fallback shows (my call):** once the agent has sent a list in a conversation, that conversation never
  falls back to the plan file again — after `plan_removed` or an empty list the popover is empty, and a finished list
  hides as today (`after_done`). A conversation with no list yet (a fresh one, or a resumed Claude session before its
  first `TaskList`) may show the labelled plan-file guess.
- **Statuses:** pending / in progress / done as today. A status fuxx doesn't know (Orca saw `skipped`, `failed`)
  reads as pending — builder's call whether to show it differently, without new UI.
- **Fallback label:** when the shown list comes from the plan file, the popover's header says so (wording: builder's
  call, short, in fuxx's voice — e.g. "Plan · from plan file").

### Subagents

- The M11ar model and its events are the door. Per agent: Claude ✓ (both paths); agy: its transcript follow on
  stream-json, the `<child>:<call>` grouping over ACP (as today); Codex, Gemini, opencode: check each recorded fixture
  for a subagent signal and read it if there is one, otherwise nothing.

### Shells

- **Foreground commands — filling gaps, no new look:** the shared reading exists already
  (`agent_activity_command.rs`, `read_command`; Claude and agy use it). The work is sending the commands that skip it
  through it: ACP `tool_call`s with kind `execute` (mapped only roughly today, `providers/acp/tools.rs:95`) and
  Codex's `commandExecution` items. Rows don't change how they look; they become the same as Claude's and agy's.
- **Background shells:** `ShellStarted` / `ShellEnded` from every agent that runs them. Claude ✓ today; for the others,
  check the fixtures for a background flag (Codex, agy, Gemini, opencode) and feed them where present. Stopping one
  stays a per-provider action (`Action::StopShell`); a provider that can't stop one says so.

#### Background shells, per agent (added 2026-12-13)

**Why it was added:** your report of 2026-12-11. A native Claude tab ran a command in the background; fuxx showed its
row as done (a green dot) and the turn as "Done", with no shells tab, no "running in the background" row and no end
banner, so you couldn't see it was still running. "its not just claude, we need to cover all others too" → research
→ "go" (the nine picks below) → "1 yes" (fold it into M11bj, not a milestone of its own), "2 no" (M11bj keeps its
place after M11bg). The evidence: [[Input - Background Shells Research]] (real runs of every agent and path,
2026-12-11; 13 recorded fixtures kept for the tests). Its file:line references are from before Arch 2b; recheck them.

**The rule for every agent (pick 3).** A call that is still running when its turn ends is a background shell. Today
`Conversation::settle()` marks every such row finished at the turn's end (`agent_conversation.rs` ~1441), which is
the green dot on agy's daemon commands and Codex as well. Instead, the row stays running, the shell is counted in the
shells tab, and the call's own later end (`ToolFinished`) ends it. No agent knowledge needed; it covers agy Native
(daemon), agy stream-json (daemon) and Codex at once. Agents that mark the call done at once (Claude Native, Gemini)
need their own signals, below.

| Agent and path | How fuxx learns start and end | ■ Stop | Pick |
|---|---|---|---|
| Claude, stream-json | today's `providers/claude/shells.rs` (`task_started` / `task_notification`) | ✓ `stop_task` (today) | unchanged |
| Claude, native | ask Claude's adapter for its raw messages at `session/new` (`_meta.claudeCode.emitRawSDKMessages`, filtered to `task_started`, `task_updated`, `task_notification`, `background_tasks_changed`); they arrive as `_claude/sdkMessage` and today's `shells.rs` reader reads them as they are | ✗ (no stop without posing as JetBrains AIR; the ■ isn't shown) | 1: raw messages, not AIR, not Zed's terminal extension |
| agy, stream-json | the rule above for the ACTIVE step; for a daemon, follow agy's transcript for its start, log file, end and wake reply, the same way agy's subagents are followed (note 93) | ✗ | 4: follow the transcript |
| agy, native | the rule above; the call's later `completed` carries `rawOutput.exit_code` | ✗ | 3 |
| Codex | the rule above; the item's later `item/completed` carries `exitCode`; the experimental `thread/backgroundTerminals/list` for what's running, `…/terminate` for ■ (fuxx already opts in to the experimental API) | ✓ | 2: yes, use them |
| Gemini | the call's "moved to background (PID: N)" text gives the PID and its log `~/.gemini/tmp/background-processes/background-<pid>.log`; the end is found by watching that PID; no exit code | ✗ (fuxx didn't start that process, so it doesn't kill it) | 5: show it, no stop |
| opencode | nothing: it has no background commands (its model detaches with `nohup … &`) | — | 6: nothing shown |
| any other agent | the rule above, if its calls stay running | ✗ unless it says it can | 3 |

**agy's late wake-up (pick 7, must fix).** After a daemon ends, agy sends its end and the model's reply outside any
prompt, with no `usage_update`. Today such a turn is ended only by Claude's `usage_update`
(`fuxx-acp/src/session/updates.rs` ~22–33, ~93–99), so the tab may keep "working" until your next message. M11bj
ends agy's own turn once its reply is complete; how "complete" is told (the call's end followed by the reply's last
chunk, or a short quiet spell after it) is settled against the recorded fixture `acp-agy-background-daemon.jsonl`
when the plan is written.

**Reopened chats (pick 9).** A shell that was still running when fuxx (or the agent's process) closed shows as
**stopped** in the reopened chat, not running and not done. (Claude's shells die with its process: the output file
ends in `[killed]`, and Claude says so in its own turn.)

**Not in it (pick 8):** live output of a background shell. Only Codex pushes it, and Claude's native adapter doesn't
stream a background shell's output in the version fuxx speaks (the Idea Pool entry is corrected). The popover keeps
showing a shell's last line from its file where there is one (Claude, agy, Gemini); Codex's shells show the last line
of the output it pushed. Also not in it: agy's non-daemon commands on stream-json, which keep the turn open until they
end (honest as it is), and any new look for the shells tab, popover or rows.

**Tests:** each reading test-first against its recorded fixture (`crates/fuxx-acp/tests/fixtures/acp-*-background*.jsonl`,
`crates/fuxx-codex/tests/fixtures/codex-background*.jsonl`, `crates/fuxx/src/providers/fixtures/agy-background*.jsonl`);
the rule's change to `settle()` with its own unit tests (a call running at turn end stays running; its later end ends
the shell; a cancelled turn still ends everything). You confirm on screen: per agent, a background command shows in
the shells tab while it runs and ends with its banner.

## Constraints

- Architecture rules (note 50): provider-specific code in the provider files; the shared shapes have one public door;
  files ≤ 800 lines (`claude.rs` is already 2,805 — the new Claude task code goes in its own file under
  `providers/claude/`, like `shells.rs`); tests in sibling files; `insta` / `proptest` where they fit.
- Every new translator reading is test-first against a **recorded fixture** from the real agent (versions as installed:
  Claude Code 2.1.x, `claude-agent-acp` 0.114.0, Codex 0.174.0, Gemini 0.72.0, opencode 1.19.6, agy 1.5.26). No
  made-up shapes where a recording is possible.
- No "ACP" in anything user-facing (memory).
- GUI behaviour (the popover filling live, the label) is confirmed on screen by you.

## Where it goes

M11bj, a milestone (4–7 tasks, built in the session, one review at the end). **Slot (my proposal, yours to change):**
right after Arch 2b, before M11bh — Arch 2 extracts the GPUI-free cores this door belongs in, and the popover bug is
one you hit daily. A plan change: Scope, Roadmap and the Progress Log get their entries when you approve.

- **The task plan is written when M11bj is next (my call)**, against the crate layout Arch 2b leaves, not today's
  paths — this design names today's files only to show where things are now.
- **Recordings first (my call):** the milestone's first task records the fixtures, run by the session with the agents
  you're logged into, using small prompts that make each agent keep a task list, start a subagent and run a background
  command (a few cents of quota per agent). Every reading task builds on those recordings.

## Left to the builder

- The names of the shared shapes and where the Claude task accumulator lives.
- How an unknown status reads (without new UI), and the fallback label's exact words.
- Task split and order inside the milestone.
