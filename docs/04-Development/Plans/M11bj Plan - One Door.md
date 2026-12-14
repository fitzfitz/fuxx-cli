# M11bj — One Door: plans, subagents, shells — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** every agent's task list, subagents and shell commands reach fuxx through one shared shape each, so the
Plan popover shows the agent's real list live (the plan-file guess only as a labelled fallback), and a command still
running when its turn ends shows as a background shell, for every agent.

**Architecture:** each agent keeps its wire; its translator (provider file, ACP profile hook or Codex client) turns
what it really sends into the existing neutral events (`Event::Todo`, the M11ar subagent events,
`Event::ShellStarted` / `ShellEnded`, plus a new `ShellLine`). Generic code gains one rule, in `fuxx-agent`'s
conversation: a call still running at its turn's end is a background shell (no ■), ended by the call's own later
end. Agents that know better (Claude, Codex, Gemini, agy's transcript) say so explicitly and the rule steps aside.
Recordings first; every reading is test-first against them.

**Tech Stack:** Rust 2024 (`fuxx-agent`, `fuxx-acp`, `fuxx-codex`, `fuxx` crates; `serde_json`; `insta`,
`proptest`), GPUI (pinned rev, untouched), the recorders `scripts/record-agent-fixture.py` and
`scripts/acp-probe.py` (stdlib Python).

**Spec:** `docs/superpowers/specs/2026-12-10-one-door-design.md`, with its evidence
[[Input - Background Shells Research]] (file:line references there predate Arch 2b–2c; the paths below are today's).

**Written 2026-12-14 against master after M11bg** (`4777bd63`). Where things are now: the conversation and shells in
`crates/fuxx-agent/src/agent_conversation/` and `agent_shells.rs`; the providers in `crates/fuxx-agent/src/providers/`;
the ACP session and per-agent profiles in `crates/fuxx-acp/src/{session,wire,profiles}/`; Codex in
`crates/fuxx-codex/src/session/`; the Plan popover in `crates/fuxx/src/agent_box/menus.rs` (`plan_popover`) fed by
`crates/fuxx/src/agent_tab/mod.rs` (~6440, `from_todos` before `from_checklist`); the shells tab in
`crates/fuxx/src/agent_tab/shells_view.rs`. Installed now: Claude Code 2.1.346, `claude-agent-acp` 0.114.0, Codex
0.174.0, Gemini 0.72.0, opencode 1.19.6, **agy 1.5.30** (the spec named 1.5.26; recorded as installed).

**Settled while writing (the spec left these to the plan):**
- **agy's late wake-up (pick 7):** the recorded `acp-agy-background-daemon.jsonl` ends the wake reply with a
  `usage_update` (line 17, after the call's `completed` and the last chunk), and `fuxx-acp`'s own-turn close
  (`session/updates.rs`, the `UsageUpdate` arm) is not Claude-gated. So the wake turn ends on that `usage_update`;
  Task 5 pins it with the fixture (and fixes it if the test shows otherwise). No timer.
- **Who owns ■ for a rule-made shell:** nobody — the rule makes shells with `stop: false`. Codex sends its own
  `ShellStarted { stop: true }` before its `TurnDone`, so the rule finds the call already a shell and steps aside.
- **The label:** the popover header reads **`Plan · from plan file`** when the list is the plan-file guess; `Plan`
  otherwise. **Unknown statuses** (`skipped`, `failed`, …) read as pending (○), as today's mappings already do.
- **ACP plan ids:** only the session's checklist feeds the list. Claude's adapter names it `"plan"`; `plan:<call>`
  (a subagent's TodoWrite) and `plan-mode` (the approval card's plan) are ignored by the list (a profile hook; other
  agents: any id).

## Global Constraints

- One door per thing: the UI reads only `Event::Todo`, the M11ar subagent events and `Event::ShellStarted` /
  `ShellEnded` / `ShellLine`. No agent names in generic code (`agent_conversation`, `agent_shells`, the ACP session,
  the adapter): agent knowledge lives in `providers/<agent>…`, `fuxx-acp/src/profiles/<agent>.rs` or `fuxx-codex`.
- The agent's own list always wins: once a conversation has an `Item::Todo` (even empty), the plan file is never
  shown for it. No ◐ or ✓ the agent didn't send.
- A subagent's own TodoWrite never replaces the tab's list (stream: `TodoWrite` with a `parent`; ACP: plan id
  `plan:<call>`). Claude's Task tools from any lane feed the one list.
- Every new reading is test-first against a **recorded fixture** from the real agent (versions above). No made-up
  shapes where a recording is possible; a hand-written line in a test only for an edge the recording can't show,
  named as such.
- Fixtures are scrubbed (`record-agent-fixture.py --scrub-file`): workdir → `/tmp/fx`, `$HOME` → `~`, user → `user`;
  no emails, no work-project names (grep the diff before every push). Recordings use small prompts and cheap models
  (haiku for Claude, `gemini-3.5-flash-lite` for Gemini).
- No new look: rows, the shells tab, its popover and the Plan popover keep their look; the only visible change is the
  header label above. No "ACP" in anything user-facing.
- Not in it (spec): live output of a background shell beyond Codex's pushed last line; agy's non-daemon stream
  commands (they keep the turn open, honest as it is); moving any agent to another wire; one combined
  subagents+shells list; a stop for Claude Native, agy or Gemini shells.
- Architecture rules (note 50): new logic in new files; existing files grow by at most 50 lines each
  (`scripts/check-file-size.sh`); files ≤ 800 lines; tests in sibling `*_tests.rs` / `tests.rs`; `//!` headers; one
  clock (`fuxx_base::clock`), one home (`fuxx_base::paths::home`), processes through `fuxx_base::proc`
  (`proc::alive` for a PID).
- Per-task gate: **`scripts/gate.sh`**; no screenshot scenes per task (the full `scripts/ui-shots.sh` at the end).
- Branch `m11bj-one-door` off master. Stage files by name, never `git add -A`. Tick this plan's boxes as each task
  lands. Commit messages `M11bj Task N: …`, no AI attribution lines.

## Review Focus

1. **A provider never sends a call's end** (a translator gap, a crash mid-call) — with the new rule the row would
   run on as a background shell. Expected: your Stop, the process ending, a pause and a reopened chat all end it
   (stopped); the tab is never left "working". Task 4 tests `a_stop_ends_the_turns_running_calls`,
   `a_lingering_call_is_stopped_when_the_process_ends`, `a_replayed_running_call_reads_stopped`.
2. **One call, two shells** — an agent's own `ShellStarted` for a call the rule already made a shell of (agy's
   transcript arrives after `result`), or the reverse. Expected: one shell per call, the explicit one kept. Task 4
   test `an_explicit_shell_replaces_the_rules_one_for_its_call`.
3. **`TaskUpdate` for a task fuxx never saw** (a resumed Claude session before its `TaskList`) — expected: no
   empty-titled row; the next `TaskList` repairs the list. Task 2 test `an_update_for_an_unknown_task_adds_nothing`.
4. **A `TaskUpdate` whose result says it didn't take** (`success: false`, "Task #N not found") — expected: the list
   unchanged. Task 2 test `a_refused_update_changes_nothing`.
5. **agy's wake turn with a `usage_update` mid-reply** — expected: the tab may read Done and then working again,
   but is never left working after the reply's last `usage_update`. Task 5 test
   `agy_wake_turn_never_stays_open`.

---

### Task 1: Recordings — what each agent sends today

The spec's "recordings first". Deliverable: the fixtures every later task reads, and a findings table that settles
each "if it sends one" question before any reading is written.

**Files:**
- Modify: `scripts/record-agent-fixture.py` (scenarios: claude `tasks`, `tasks-subagent`; agy `tasks`, `daemon`
  that also copies the conversation's main transcript next to `<out>` as `<out>-transcript.jsonl`)
- Create: `crates/fuxx-acp/tests/fixtures/steps/tasks-{claude,gemini,opencode,agy}.json`,
  `steps/subagent-{gemini,opencode}.json` (initialize exactly as fuxx sends it, incl. the `plan` capability, then
  `session/new`, one prompt)
- Create (fixtures, scrubbed):
  - `crates/fuxx-agent/src/providers/fixtures/claude-tasks.jsonl`, `claude-tasks-subagent.jsonl`,
    `agy-tasks.jsonl`, `agy-background-daemon-transcript.jsonl`
  - `crates/fuxx-acp/tests/fixtures/acp-claude-tasks.jsonl`, `acp-gemini-tasks.jsonl`, `acp-opencode-tasks.jsonl`,
    `acp-agy-tasks.jsonl`, `acp-gemini-subagent.jsonl`, `acp-opencode-subagent.jsonl`
  - `crates/fuxx-codex/tests/fixtures/codex-subagent.jsonl` (and `codex-plan.jsonl` only if `codex-rich.jsonl` has no
    `turn/plan/updated`)
- Create: `crates/fuxx-agent/src/providers/fixtures_tests.rs` (wired from `providers/mod.rs` under `#[cfg(test)]`)
- Create: `docs/04-Development/106 - Milestone 11bj - One Door.md` (the milestone note, with the findings table)

**Interfaces:**
- Produces: the fixture files above (later tasks name them), and the findings table with one row per agent/path and
  columns *task list sent (shape)*, *subagent signal (shape)*, *background flag*. Later tasks' conditional steps read
  that table.

- [x] **Step 1: Write the failing test** `fixtures_are_recorded_and_scrubbed` in `providers/fixtures_tests.rs`: for
  each fixture path above (a `const RECORDED: &[&str]`, relative to the workspace root via
  `env!("CARGO_MANIFEST_DIR")`), the file exists, every non-empty line parses as JSON, and none contains `/Users/`,
  `/private/var/` or an email address (`@` followed by a letter and a `.` in the same word).
- [x] **Step 2: Run it** — `cargo test -p fuxx-agent fixtures_are_recorded` → FAIL (files missing).
- [x] **Step 3: Record.** Each run in a fresh temp dir (never the repo), the prompt asking the agent to keep a
  three-item task list and tick it off while doing three trivial steps (and, for the subagent runs, to hand one step
  to a subagent; for agy `daemon`, to start `echo start; sleep 25; echo done` as a background daemon and wait for
  it). Claude's Task tools are deferred in 2.1.x: the prompt names `TaskCreate` / `TaskUpdate` / `TaskList` so the
  model loads them; `tasks-subagent` has a subagent call `TaskUpdate` and keep its own `TodoWrite`. Put each raw file
  through `--scrub-file`, trim to the lines that matter (keep the order), save under the names above.
- [x] **Step 4: Run the test** → PASS. Then write the findings table into note 106 (new, frontmatter as note 105,
  status "building"): per agent/path what came (e.g. *Gemini: `tool_call` title `write_todos`, `rawInput.todos[]`
  `{description, status}`*), quoting fixture line numbers. For agy 1.5.30, say plainly whether `update_steps`
  or ACP `plan` / `plan_update` came on each path.
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; `git add` the script, steps files, fixtures, the test,
  `providers/mod.rs`, note 106;
  `git commit -m "M11bj Task 1: recordings of each agent's task lists, subagents and agy's daemon transcript"`.

---

### Task 2: Plans — Claude (both paths), ACP plan operations, the fallback label

**Files:**
- Create: `crates/fuxx-agent/src/providers/claude/tasks.rs`, `claude/tasks_tests.rs`
- Modify: `crates/fuxx-agent/src/providers/claude/translate.rs` (the `tool_use` arm ~214 and the `tool_result` loop
  ~264), `claude/mod.rs` (the module)
- Modify: `crates/fuxx-acp/src/wire/updates.rs` (`SessionUpdate::PlanUpdate`, `PlanRemoved`),
  `crates/fuxx-acp/src/session/updates.rs` (their arms), `crates/fuxx-acp/src/profiles/mod.rs` (hook),
  `profiles/claude.rs`
- Create: `crates/fuxx-acp/tests/plans.rs`
- Modify: `crates/fuxx/src/plan_progress.rs` (`header_title`), `plan_progress_tests.rs`,
  `crates/fuxx/src/agent_tab/mod.rs` (~6456: keep where the list came from), `crates/fuxx/src/agent_box/menus.rs`
  (`plan_popover`'s header), one scene beside the plan scenes in `crates/fuxx/src/ui_shots/agent_activity.rs`

**Interfaces:**
- Produces:
  - `claude::tasks::Tasks` (`#[derive(Default)]`, `pub(super)`):
    `fn call(&mut self, id: &str, name: &str, input: &Value) -> bool` (true for `TaskCreate` / `TaskUpdate` /
    `TaskList`: held for its result);
    `fn result(&mut self, call: &str, structured: Option<&Value>, text: &str) -> Option<Vec<TodoItem>>` (the whole
    list after applying it; `None` when nothing changed). Ordered by creation; an `in_progress` task shows its
    `activeForm` when it has one (as the adapter's `taskStateToPlanEntries`).
  - `fuxx_acp::AcpProfile::checklist_plan(&self, plan_id: &str) -> bool` (default `true`; Claude: `plan_id == "plan"`).
  - `plan_progress::header_title(from_file: bool) -> &'static str` → `"Plan · from plan file"` / `"Plan"`.
  - `AgentTab::plan_from_file: bool` (set with `plan`; read by `plan_popover`).
- Consumes: `fixtures/claude-tasks.jsonl`, `claude-tasks-subagent.jsonl`, `acp-claude-tasks.jsonl` (Task 1).

- [x] **Step 1: Write the failing tests**
  - `claude/tasks_tests.rs` (results as `claude-agent-acp` 0.114.0's `tools.js` reads them: structured
    `{task:{id,subject}}` / `{success,taskId,updatedFields}` / `{tasks:[{id,subject,status}]}`, else the texts
    `Task #N created successfully: <subject>`, `#N [status] <subject>` lines, `No tasks found`, `Task #N not found`):
    `create_then_update_ticks_the_task`; `an_update_for_an_unknown_task_adds_nothing`;
    `a_refused_update_changes_nothing` (`success: false`, and the text `Task #9 not found`);
    `status_deleted_removes_the_task`; `task_list_replaces_the_list_whole` (a resumed session: empty before, a
    `TaskList` result with 3 → those 3 in order); `an_unknown_status_reads_pending` (proptest over status strings
    not in {pending, in_progress, completed} → `TodoState::Pending`); `in_progress_shows_its_active_form`.
  - In `claude/tests.rs`: `claude_tasks_fixture_feeds_one_list` — the recorded run through the translator: the last
    `Event::Todo` equals the run's final list (titles and states from the fixture), and every Task call still has
    its tool row (`ToolStarted` count unchanged); `a_subagents_task_update_feeds_the_tabs_list` and
    `a_subagents_todowrite_is_its_own` (from `claude-tasks-subagent.jsonl`: no `Event::Todo` from a `TodoWrite`
    with a `parent`).
  - `crates/fuxx-acp/tests/plans.rs`: `plan_update_items_is_the_list` (`acp-claude-tasks.jsonl` → `AcpEvent::Plan`
    with the fixture's entries); `plan_removed_clears_it` (→ `AcpEvent::Plan(vec![])`); `the_older_plan_still_reads`;
    `a_subagents_and_the_approval_plan_are_not_the_list` (a Claude-profile client: `plan:toolu_x` and `plan-mode`
    give no `AcpEvent::Plan`; hand-written lines — one recording can't show both).
  - `plan_progress_tests.rs`: `header_names_the_plan_file` — `header_title(true) == "Plan · from plan file"`,
    `header_title(false) == "Plan"`.
- [x] **Step 2: Run them** — `cargo test -p fuxx-agent claude::tasks`, `cargo test -p fuxx-acp --test plans`,
  `cargo test -p fuxx plan_progress` → FAIL (no `Tasks`, no arms, no `header_title`).
- [x] **Step 3: Implement.** `Tasks` as the interface says (the translator keeps one in its state next to
  `shells`). In `translate.rs` a `TodoWrite` with `parent.is_some()` emits nothing; the Task tools go through
  `tasks.call`, and their `tool_result` (the user message's `tool_use_result` as `structured`, the content text as
  `text`) through `tasks.result`, emitting `Event::Todo(list)` when `Some`. ACP: `PlanUpdate { plan }` with
  `plan.type == "items"` and `profile.checklist_plan(plan_id)` → `AcpEvent::Plan(entries)`; `PlanRemoved { plan_id }`
  for the checklist → `AcpEvent::Plan(vec![])`; anything else ignored. The tab sets
  `plan_from_file = todos.is_none() && !tasks.is_empty()` where it sets `plan`; `plan_popover` passes
  `header_title(self.plan_from_file)` to `popover::header`. Add the scene `agent-plan-from-file` (a tab with no todo
  list and a plan file).
- [x] **Step 4: Run the tests** → PASS; then `cargo test --workspace`.
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; stage the files above by name;
  `git commit -m "M11bj Task 2: Claude's Task tools and ACP plan operations feed the plan; the plan-file guess is labelled"`.

---

### Task 3: The other agents' lists and lanes — Gemini, opencode, agy, Codex

**Files:**
- Modify: `crates/fuxx-acp/src/profiles/mod.rs` (hook), `profiles/gemini.rs`, `profiles/opencode.rs`,
  `profiles/agy.rs` (only if Task 1 found an agy list), `crates/fuxx-acp/src/session/updates.rs` (the `tool()` path
  asks the hook)
- Modify: `crates/fuxx-acp/tests/plans.rs`; create `crates/fuxx-acp/tests/subagents_more.rs`
- Modify (only per Task 1's table): `crates/fuxx-agent/src/providers/agy/translate.rs` → new `agy/steps.rs` for
  stream `update_steps`; `crates/fuxx-codex/src/session/items.rs` → new `session/collab.rs` for
  `collabAgentToolCall` (in Codex 0.174.0's schema: `tool`, `status`, `prompt`, `model`, `senderThreadId`,
  `receiverThreadIds`, `agentsStates`); `crates/fuxx-codex/tests/subagents.rs`

**Interfaces:**
- Produces: `fuxx_acp::AcpProfile::todo_list(&self, call: &ToolCall) -> Option<Vec<PlanEntry>>` (default `None`):
  the list a task-list tool call carries; the session emits `AcpEvent::Plan(list)` right after the call's own
  `ToolStarted` / `ToolUpdated` (the row stays).
- Consumes: `acp-gemini-tasks.jsonl`, `acp-opencode-tasks.jsonl`, `acp-agy-tasks.jsonl`, `agy-tasks.jsonl`,
  `acp-*-subagent.jsonl`, `codex-subagent.jsonl`, the findings table (Task 1).

- [x] **Step 1: Write the failing tests**
  - `plans.rs`: `gemini_write_todos_is_the_list`, `opencode_todowrite_is_the_list` — each fixture through a client
    with that agent's real profile (`fuxx_acp::profiles::gemini::PROFILE`, `…opencode::PROFILE`): the last
    `AcpEvent::Plan` equals the run's final list; the tool's `ToolStarted` is still there.
  - agy, **if** the table shows a list on a path: `agy_<path>_steps_are_the_list` the same way (stream in
    `providers/agy/tests.rs`, ACP in `plans.rs`); **if not**, `agy_sends_no_list` asserting no `Event::Todo` /
    `AcpEvent::Plan` from either fixture, so a later agy that starts sending one is noticed.
  - `subagents_more.rs` / `fuxx-codex/tests/subagents.rs`, for each of Codex, Gemini, opencode **whose row in the
    table shows a subagent signal**: `<agent>_subagent_gets_a_lane` — the fixture gives `SubagentStarted` (label and
    task from the fixture) and its end, with steps under the lane when the recording carries the child's own
    updates. For each **without** one: `<agent>_sends_no_subagent_signal` (no subagent events).
- [x] **Step 2: Run them** → the reading tests FAIL; the "sends none" tests pass at once (they pin today).
- [x] **Step 3: Implement** the hook for Gemini (`write_todos`) and opencode (`todowrite`), reading the list from the
  call's `raw_input` as the fixture shows it, statuses through `PlanState::parse` (unknown → pending); and the
  subagent readings found in Task 1, onto the events the ACP path already uses (`AcpEvent::SubagentStarted` /
  `SubagentTask` / its end; Codex in its own `collab.rs`).
- [x] **Step 4: Run the tests** → PASS; `cargo test --workspace`.
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; stage by name;
  `git commit -m "M11bj Task 3: Gemini's and opencode's task lists; agy's and the others' lanes where they send them"`.

---

### Task 4: Shells — one command reading, and the turn-end rule

**Files:**
- Modify: `crates/fuxx-agent/src/providers/event.rs` (`ShellStarted` gains `stop: bool`, `pid: Option<u32>`; new
  `Event::ShellLine`), `crates/fuxx-agent/src/agent_shells.rs` (`Shell.stop`, `Shell.pid`, `by_call`, `start`
  dedup), every `ShellStarted` builder (`claude/shells.rs`, the ui_shots scenes)
- Create: `crates/fuxx-agent/src/agent_conversation/background.rs`, `agent_conversation/background_tests.rs`
- Modify: `agent_conversation/apply.rs` (`turn_done`, `tool_finished`, the `ShellLine` arm),
  `agent_conversation/lanes.rs` (`settle` leaves a call with a running shell), `agent_conversation/mod.rs` (`past`
  stops replayed calls)
- Modify: `crates/fuxx-agent/src/agent_activity.rs` (one command reading for every provider),
  `crates/fuxx-agent/src/providers/acp/tools.rs` (`activity` for `ToolKind::Execute`),
  `crates/fuxx-agent/src/providers/claude/activity.rs` (`bash_activity` uses the shared one)
- Modify: `crates/fuxx/src/agent_tab/shells_view.rs` (■ only when `shell.stop`; `shell_ending` also on the
  `ToolFinished` that ends a rule-made shell), `crates/fuxx/src/agent_tab/mod.rs` (~4224: `stop_asked` with
  `Action::Interrupt`)

**Interfaces:**
- Produces:
  - `Event::ShellStarted { id, call, description, command, output, stop: bool, pid: Option<u32> }`;
    `Event::ShellLine { id: String, line: String }`.
  - `agent_shells::Shell { …, stop: bool, pid: Option<u32> }`; `Shells::by_call(&self, call: &str) -> Option<&Shell>`;
    `Shells::start` replaces a shell with the same `id` **or the same `call`**.
  - `Conversation::stop_asked(&mut self)` (you pressed Stop: this turn's still-running calls end with it).
  - `agent_activity::command_activity(command: &str, said: Option<String>) -> (Activity, bool)` (the activity, and
    whether a pipe hides its exit): the one reading for Claude's Bash, `fallback`'s `ToolDetail::Command`, ACP's
    `execute` calls and Codex's `commandExecution` (Codex arrives as ACP events).
- Consumes: `agent_activity_command::read_command` (unchanged).

- [x] **Step 1: Write the failing tests** (`background_tests.rs`, unless named elsewhere)
  - `a_call_running_at_turn_end_stays_running` — `ToolStarted c1` (detail `Command("sleep 30")`), `TurnDone ok` →
    the row still `running`, `shells().counts() == (0, 1)`, the shell's `call == "c1"`, `stop == false`,
    `command == "sleep 30"`, and `status()` is not working.
  - `its_later_end_ends_the_shell` — then `ToolFinished c1 ok` → row done, shell ended `Done`; with `ok: false` →
    `Failed`.
  - `a_stop_ends_the_turns_running_calls` — `stop_asked()`, then `TurnDone` → no shell, the row not running.
  - `a_lingering_call_is_stopped_when_the_process_ends` — a rule-made shell, then `process_ended(Some(0), "")` →
    shell ended `Stopped`, row not running.
  - `a_replayed_running_call_reads_stopped` — `past(...)` with a call that never ended → a shell ended `Stopped` for
    it, nothing counted as running.
  - `an_explicit_shell_replaces_the_rules_one_for_its_call` — rule shell for `c1`, then
    `ShellStarted { id: "t-9", call: "c1", stop: true, … }` → one shell, id `t-9`, `stop`; and the reverse order
    (explicit before `TurnDone`) → one shell.
  - `a_lanes_running_call_is_not_a_shell` — a call under a live lane at `TurnDone` → no shell (lanes unchanged).
  - `shell_line_sets_the_last_line`.
  - In `providers/acp/tests`: `an_execute_call_reads_like_claudes_bash` — an ACP `execute` call with
    `rawInput.command = "cargo test -p fuxx-agent"` gives the same `Activity` (kind, derived, check) as
    `claude::activity::call_started("Bash", …)` for that command.
- [x] **Step 2: Run them** — `cargo test -p fuxx-agent background` and the ACP test → FAIL.
- [x] **Step 3: Implement.** In `background.rs`: `pub fn stop_asked`; `pub(super) fn keep_running_calls(&mut self)`,
  called by `turn_done` before `settle()` when the turn was not stopped: each `Item::Tool { running: true }` not
  under a live lane and with no shell yet becomes `Shell { id: <call id>, call, description: <row summary>,
  command: <ToolDetail::Command, else the summary>, output: None, stop: false, pid: None, … }`;
  `pub(super) fn stop_replayed_calls`, called at the end of `past` (each still-running call: a shell started and
  ended `Stopped`). `settle()` leaves a `Tool` row running while `shells.by_call(id)` runs; `process_ended` /
  `process_gone` / `paused` already stop the shells first (`shells_gone`), so their rows settle. `tool_finished`
  ends the call's running shell (`ok` → `Done`, else `Failed`). `stop_asked` is cleared at `TurnDone`. The tab draws
  ■ only when `shell.stop`; `shell_ending` returns the shell id for a `ToolFinished` whose call has a running shell,
  so the banner fires.
- [x] **Step 4: Run the tests** → PASS; `cargo test --workspace` (the existing shells tests and scenes updated for
  the new fields: Claude's `ShellStarted` says `stop: true`, `pid: None`).
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; stage by name;
  `git commit -m "M11bj Task 4: a call running at its turn's end is a background shell; one command reading for every agent"`.

---

### Task 5: Background shells per agent, then the end

**Files:**
- `fuxx-acp`: `src/event/mod.rs` (`AcpEvent::ShellStarted` / `ShellEnded` / `ShellLine` / `AgentSignal`,
  `fuxx_acp::ShellEnd`, `AcpAction::StopShell`), `src/profiles/mod.rs` (hooks), `profiles/claude.rs`,
  `profiles/gemini.rs`, `src/session/lifecycle.rs` (the hook's `_meta` merged into `session/new` and
  `session/load`), `src/session/updates.rs` (asks the hooks), new `tests/shells.rs`
- `fuxx-codex`: new `src/session/background.rs` (`items.rs` calls it), the stop as `terminate`, new
  `tests/background.rs`
- `fuxx-agent`: `providers/acp/adapter.rs` (the shell events; `AgentSignal` to the agent's reader),
  `providers/acp/actions.rs` (`StopShell` → `AcpAction::StopShell`), `providers/acp/native_agents.rs` (Claude's
  reader), `providers/claude/shells.rs` (implements `ShellSignals`), new `providers/agy/shells.rs` and
  `agy/shells_tests.rs`, `providers/agy/translate.rs` (`main_line` hands it the transcript lines)
- `fuxx`: new `crates/fuxx/src/agent_tab/shell_pids.rs` and its sibling tests (Gemini's PID watch),
  `agent_tab/mod.rs` (its module)
- Docs: note 106, `docs/04-Development/40 - Roadmap.md`, `docs/06-Progress-Log/60 - Progress Log.md`, this plan's
  boxes

**Interfaces:**
- Produces:
  - `AcpProfile::session_meta(&self) -> Option<Value>` (default `None`; Claude:
    `{"claudeCode":{"emitRawSDKMessages":[{"type":"system","subtype":"task_started"},{"type":"system","subtype":"task_updated"},{"type":"system","subtype":"task_notification"},{"type":"system","subtype":"background_tasks_changed"}]}}`,
    the filter shape `claude-agent-acp` 0.114.0's `shouldEmitRawMessage` reads).
  - `AcpProfile::passes_on(&self, method: &str) -> bool` (default `false`; Claude: `"_claude/sdkMessage"`) →
    `AcpEvent::AgentSignal { message: String }` (the params' `message` as JSON text, like `raw_input`).
  - `AcpProfile::background_shell(&self, call: &ToolCall, output: &str) -> Option<BackgroundShell>` (default `None`;
    Gemini: `Command moved to background (PID: N)` →
    `BackgroundShell { pid: N, log: <session home>/tmp/background-processes/background-N.log }`) →
    `AcpEvent::ShellStarted { id: "pid-N", call, command, description, output: Some(log), stop: false, pid: Some(N) }`.
  - `fuxx_agent::providers::acp::ShellSignals` (trait): `fn call(&mut self, id: &str, input: &Value)`,
    `fn signal(&mut self, message: &Value) -> Vec<Event>`, `fn result(&mut self, call: &str, text: &str) -> Option<Event>`;
    `claude::shells::Shells` implements it over its own `call` / `started` / `ended` / `result`.
  - Codex: `ShellStarted { id: <processId>, stop: true, … }` at `turn/completed` for each command item still
    running; `ShellLine` from such an item's `item/commandExecution/outputDelta`; `ShellEnded` at its later
    `item/completed` (`Stopped` when fuxx asked to terminate it, `Failed` on a non-zero `exitCode`, else `Done`);
    `AcpAction::StopShell { id }` → `thread/backgroundTerminals/terminate {threadId, processId}`.
  - `agy::shells::DaemonShells`: reads main-transcript lines; emits `ShellStarted { id: "<conv>/task-N", call: <the
    run_command step's id>, output: Some(<task-N.log>), stop: false }`; at its `finished` system message,
    `ToolFinished` (the step never gets a `DONE` on stdout) and `ShellEnded`; the wake reply as `MessageDone`, then
    `TurnDone { ok: true }`.
- Consumes: Task 4's events and `Shells`; fixtures `acp-claude-background-raw.jsonl`, `acp-claude-background.jsonl`,
  `acp-agy-background-daemon.jsonl`, `acp-gemini-background.jsonl`, `acp-opencode-background.jsonl`,
  `codex-background.jsonl`, `codex-background-stop.jsonl`, `agy-background-daemon.jsonl` and
  `agy-background-daemon-transcript.jsonl`.

- [x] **Step 1: Write the failing tests**
  - `fuxx-acp/tests/shells.rs`: `claude_asks_for_its_raw_messages` (a Claude-profile client's `session/new` line
    carries the `session_meta` above, merged with the instructions `_meta`; `session/load` too);
    `claude_raw_messages_pass_on` (`acp-claude-background-raw.jsonl` → one `AgentSignal` per `_claude/sdkMessage`);
    `gemini_background_call_is_a_shell` (`acp-gemini-background.jsonl` → `ShellStarted` with the fixture's PID,
    `stop: false`, the log under the session home); `opencode_has_no_shells` (`acp-opencode-background.jsonl` →
    none); `agy_wake_turn_never_stays_open` (`acp-agy-background-daemon.jsonl`: the call's later `completed` gives
    `ToolFinished` ok, the wake reply's chunks, then exactly one `TurnDone`; with a hand-written `usage_update`
    inserted mid-reply, the last event is still a `TurnDone`).
  - `fuxx-agent` adapter tests: `claude_native_background_is_a_shell` — `acp-claude-background-raw.jsonl` through the
    Claude native provider: `ShellStarted` (`stop: false`, the output file from the call's result text), then
    `ShellEnded Done`.
  - `fuxx-codex/tests/background.rs`: `a_running_command_at_turn_end_is_a_stoppable_shell`
    (`codex-background.jsonl`: `ShellStarted { id: <processId>, stop: true }` before the `TurnDone`, `ShellLine`s,
    then `ShellEnded Done` at the late `item/completed`); `stop_terminates_it` (`codex-background-stop.jsonl`:
    `AcpAction::StopShell` writes `thread/backgroundTerminals/terminate` with the thread and process ids; the end
    reads `Stopped`).
  - `providers/agy/shells_tests.rs`: `agy_daemon_shell_from_the_transcript` (the two daemon fixtures through the
    translator and `Conversation::apply`: the rule's shell for the step replaced by `<conv>/task-N`, its end, the
    wake reply, and the conversation not left busy).
  - `agent_tab/shell_pids` tests: `a_gone_pid_ends_the_shell` — the pure part
    `fn ended_pids(shells: &Shells, alive: impl Fn(u32) -> bool) -> Vec<String>`: only running shells with a `pid`
    that isn't alive.
- [x] **Step 2: Run them** → FAIL (the agy wake test may pass at once: it pins what the plan settled).
- [x] **Step 3: Implement** the interfaces above. The PID watch: while any running shell has a `pid`, every
  `shells_view::POLL_EVERY` on the background executor, `fuxx_base::proc::alive`; an ended one goes through the
  tab's own provider-event path as `Event::ShellEnded { end: Done }` (Gemini gives no exit code), so the banner
  fires. No ■ for agy, Gemini or Claude Native (`stop: false`).
- [x] **Step 4: Run the tests** → PASS; `cargo test --workspace`.
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; stage by name;
  `git commit -m "M11bj Task 5: background shells for Claude Native, Codex, Gemini and agy's daemons"`.
- [x] **Step 6: The end** (AGENTS.md "How a milestone is built"): the full `scripts/ui-shots.sh`; one whole-branch
  review on the most capable model against the spec and this plan; one fix wave; a short re-check; `ui-shots.sh`
  again. Then note 106 (what was built, the findings table, your on-screen checks: per agent, a task list filling
  live in the Plan popover; `Plan · from plan file` on a tab with no list; per agent, a background command in the
  shells tab while it runs and its end banner; ■ only on Claude stream-json and Codex), the Roadmap entry (✅ when
  your checks pass), the Progress Log entry, every box here ticked. `cargo clean` if `du -sh target` is over 30 GB.
  Commit `docs: M11bj built, reviewed, fixed (note 106, Roadmap, Progress Log, plan)`.
