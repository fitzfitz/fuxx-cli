# Idle Agent Tabs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** a finished agent tab does nothing and sends nothing: model, effort and mode picks wait for your next
message, and after 5 quiet minutes the agent's process is ended and the tab reads Idle until you send.

**Architecture:** one new file, `src/agent_idle.rs` (mounted in `agent_tab.rs` as `#[path] mod idle;`), owns the
quiet rule, the descendant check, the 5-minute timer, falling asleep and applying held changes. `agent_box::step_for`
gains "held" as the step for every change made outside a turn. Waking reuses the paused tab's path (`ResumeAsked` →
`check_holder_then_resume` → respawn on the conversation), with fuxx's own tabs added to the holder check.

**Tech Stack:** Rust, GPUI (pinned rev in Cargo.toml), the existing `procs::ps_table`.

**Spec:** `docs/superpowers/specs/2026-12-07-idle-agent-tabs-design.md`

## Global Constraints

- fuxx never sends a prompt, probe or warm-up to an agent on its own; Task 0 runs no prompt either.
- `IDLE_AFTER = 5 minutes`, one fixed value (your call: "go with 5 minutes").
- Changes during a turn keep today's rules (a mode mid-turn goes at once where the agent takes it).
- The tab's `Status` underneath never changes for sleeping: scripts (`session.status`, `session.wait`), the switcher,
  groups and the Activity log see what they see today. Only the shown word reads "Idle".
- Folder changes keep today's steps.
- Terminal tabs are out; scripts still can't send to agent tabs.
- No "ACP" in any user-facing text. Provider-specific code stays in provider files.
- Architecture rules: new logic in new files (an existing file grows ≤ 50 lines net, `scripts/check-file-size.sh`),
  tests in sibling files, one door per module.
- Per-task gate: `cargo test --bin fuxx`, `cargo clippy --all-targets`, `cargo clippy --all-targets --features
  ui-shots`, `cargo fmt --check`, `scripts/check-file-size.sh`. No screenshot scenes per task.

## Review focus

1. **A permission or question waiting when 5 minutes pass:** the tab never sleeps (it would lose the request) — Task 2
   test `waiting_for_you_is_never_quiet`.
2. **The process list can't be read at the 5-minute mark:** the tab stays awake and looks again 5 minutes later —
   Task 2 test `no_process_list_stays_awake`.
3. **A model picked mid-turn and a message typed mid-turn:** when the turn ends the change is applied first, then the
   held message goes to the agent as it now is — Task 1 test `held_change_goes_before_a_queued_message` (a State
   scene in Task 5 shows it on a tab).
4. **The same session open in another fuxx tab while this one sleeps:** sending says so and keeps the text, nothing
   starts — Task 4 test `another_fuxx_tab_holds_it`.
5. **Enter pressed twice on an asleep tab:** one start; the second message waits for the process and follows — Task 4
   test `a_second_send_while_waking_waits`.

---

### Task 0: Facts from the real agents (no prompt sent)

**Files:** create note `docs/04-Development/100 - Milestone 11ba - Idle Agent Tabs.md` (status, your words, the
checklist, a "Task 0" section); amend this plan where a fact changes it.

- [ ] **Step 1:** For each of Claude 2.1.x (stream-json and `claude-agent-acp`), agy (`agy acp`), Codex (`codex
  app-server`), Gemini (ACP), opencode (`opencode acp`): start the process as fuxx does in a scratch folder under
  `target/m11ba-facts/` with your login, let it sit 10 minutes without a prompt, and record: its child processes right
  after start (`ps -o pid,ppid,command`), network connections while quiet (`lsof -i -p`), files it writes, and its
  usage/status read before and after (each agent's own status read; none sends a prompt).
- [ ] **Step 2:** For each, start it again on an existing conversation of yours (resume, `session/load`,
  `thread/resume`) without sending: usage before and after; whether resume works in fuxx's mode at all.
- [ ] **Step 3:** Each agent's documented prompt-cache window; Claude's `--prompt-suggestions`: when its call happens.
- [ ] **Step 4:** Write the facts into note 100's Task 0 section. If an agent can't resume, it gets no Idle
  (`Provider::sleeps() -> bool`, default true, in that provider's file — add it to Task 3 then). If a cache window is
  far from 5 minutes, stop and ask before going on.
- [ ] **Step 5: Commit** `M11ba: Task 0 facts` (note 100, this plan if amended).

### Task 1: Held changes

**Files:**
- Modify: `src/agent_box.rs` (`Step`, `step_for`, its test table `step_for_covers_every_case`)
- Create: `src/agent_idle.rs` (mounted from `src/agent_tab.rs` as `#[path = "agent_idle.rs"] mod idle;`)
- Modify: `src/agent_tab.rs` (`apply_changes`, `send`, `settle_waiting` call into `idle`)
- Test: `src/agent_idle_tests.rs` (`#[cfg(test)] #[path = "agent_idle_tests.rs"] mod tests;` in `agent_idle.rs`)

**Interfaces:**
- Produces: `Step::Held` (replaces `Step::AfterTurn`; both push to `AgentTab::waiting`);
  `step_for(applies, running, spoken, working, mid_turn, sending: bool) -> Step`;
  `AgentTab::apply_held(&mut self, cx)` in `agent_idle.rs` — applies `waiting` with `sending = true`.

- [ ] **Step 1: Write the failing tests.** In `step_for_covers_every_case`, add the `sending` column: every row
  today's table has keeps its step with `sending = true` (`AfterTurn` rows become `Held`); with `sending = false`:
  `(Live, true, true, working=false, mid_turn=false) → Held`, `(Restart, true, true, false, false) → Held`,
  `(Live, true, false, false, false) → Held` (before the first message too), `(Live, true, true, true, true) → Live`
  (a mode mid-turn), `(NextConversation, _, true, _, _) → NextStart`. In `agent_idle_tests.rs`:
  `held_change_goes_before_a_queued_message` — `send_order(waiting: usize, queued: usize) -> Vec<&'static str>`
  returns `["apply", "flush"]` when both are non-zero, `["flush"]` with nothing waiting, `[]` with nothing queued.
- [ ] **Step 2: Run** `cargo test --bin fuxx step_for_covers_every_case` and `… held_change` — Expected: FAIL (no
  `sending` parameter, no `send_order`).
- [ ] **Step 3: Implement.** `step_for` gains `sending`; outside a turn and not sending, `Live` and `RestartNow` become
  `Held` (a mid-turn mode stays `Live`; `NextConversation` stays `NextStart`). `apply_changes(changes, sending, cx)`;
  `choose` passes `false`; Folder changes pass `true`. `send` calls `apply_held` before `holds(cx)` (a restart then
  holds the message as today). `settle_waiting` no longer applies `waiting` at a turn's end; it calls `apply_held`
  only when `queued` isn't empty, before `flush_queued` (`send_order` is that decision, pure). Shared commands that
  write to the agent go through `send`/`flush_queued`, so they apply held changes too — check each path in
  `agent_shared.rs` and route any direct write through `apply_held`.
- [ ] **Step 4: Run** the gate — Expected: all pass.
- [ ] **Step 5: Commit** `M11ba: held changes`.

### Task 2: The quiet rule and the agent's own processes

**Files:** Modify `src/agent_idle.rs`; Test `src/agent_idle_tests.rs`.

**Interfaces:**
- Produces: `IDLE_AFTER: Duration = Duration::from_secs(5 * 60)`;
  `struct Busy { turn: bool, waiting: bool, lanes: bool, tools: bool, shells: bool, queued: bool, held_shared: bool,
  starting: bool }` and `fn quiet(b: &Busy) -> bool` (all false);
  `fn new_descendants(table: &[Proc], root: u32, baseline: &HashSet<u32>) -> Vec<u32>` (live, non-zombie
  descendants of `root` by `ppid`, not in `baseline`);
  `fn may_sleep(table: Option<&[Proc]>, root: u32, baseline: &HashSet<u32>) -> bool` (None → false).

- [ ] **Step 1: Write the failing tests:** `waiting_for_you_is_never_quiet` (each `Busy` field alone set → not quiet;
  all clear → quiet); `a_process_the_agent_started_keeps_it_awake` (root 10 with children 11 (baseline, an MCP
  server) and 12 → 13 (a dev server and its child) → `new_descendants == [12, 13]`; 12 a zombie → `[13]`);
  `no_process_list_stays_awake` (`may_sleep(None, ..) == false`; a table with only baseline children → true).
- [ ] **Step 2: Run** `cargo test --bin fuxx agent_idle` — Expected: FAIL (undefined).
- [ ] **Step 3: Implement** in `agent_idle.rs`; `AgentTab::busy(&self) -> Busy` from the tab's own state (`working()`,
  a pending permission or ask, live lanes, `running_tools`, `shells_running()`, `queued`, a held `/new`/`/compact`
  (`fresh`), `booting`/`ending`/a restart in flight).
- [ ] **Step 4: Run** the gate — Expected: all pass.
- [ ] **Step 5: Commit** `M11ba: the quiet rule`.

### Task 3: Falling asleep, and the word Idle

**Files:** Modify `src/agent_idle.rs`, `src/agent_tab.rs` (fields, the `after_change` hook, `AgentTabEvent::Asleep`),
`src/workspace_agent.rs` (`AgentSlot::asleep`, `AgentSlot::shown_status()`), the word sites: `src/agent_tab.rs`
(`status_word` → the pill), `src/sidebar.rs`, `src/tab_bar.rs`, `src/status_bar.rs`; Test `src/agent_idle_tests.rs`.

**Interfaces:**
- Consumes: Task 2's `quiet`, `may_sleep`, `IDLE_AFTER`.
- Produces: `AgentTab::asleep(&self) -> bool`; `AgentTabEvent::Asleep(bool)`; `AgentSlot { asleep: bool, .. }` and
  `AgentSlot::shown_status(&self) -> Status` (`Status::Idle` when asleep, else `status`); `fn shown(status: Status,
  asleep: bool) -> Status` (pure, in `agent_idle.rs`).

- [ ] **Step 1: Write the failing tests:** `asleep_reads_idle` (`shown(Done, true) == Idle`, `shown(Done, false) ==
  Done`, `shown(Working, true) == Working` — never shown asleep while busy, a guard); `the_pill_says_idle_asleep`
  (`agent_top::pill(shown(Done, true), false, &theme).word == "Idle"`).
- [ ] **Step 2: Run** `cargo test --bin fuxx asleep_reads_idle` and `… the_pill_says_idle` — Expected: FAIL.
- [ ] **Step 3: Implement.** On every `after_change`: quiet, a process running, not asleep, no timer → arm a timer of
  `IDLE_AFTER` (`idle_timer: Option<Task<()>>`, dropped when no longer quiet). On firing: the process list off the UI
  thread (`procs::ps_table`), then `may_sleep` with the process's pid and the `baseline` read when `Event::Started`
  arrived (its descendants then, read off the UI thread too) — false → arm again; true and still quiet → `fall_asleep`:
  end the process as `pause_for_classic` does (`end_process`, no exit row; held changes stay held, not turned into
  start settings yet), set `asleep`, emit `Asleep(true)`, no row in the conversation. The Workspace stores it on the
  slot; the word sites (pill, sidebar row, tab bar word, status bar) read `shown_status()`; marks, the Done pop,
  notifications, scripts, switcher, groups and Activity keep `status`.
- [ ] **Step 4: Run** the gate — Expected: all pass.
- [ ] **Step 5: Commit** `M11ba: idle after 5 quiet minutes`.

### Task 4: Waking on your message

**Files:** Modify `src/agent_idle.rs`, `src/agent_tab.rs` (`send`, `resume_after_classic`), `src/workspace_agent.rs`
(`after_classic`, `check_holder_then_resume`); Test `src/agent_idle_tests.rs`, `src/workspace_agent.rs`'s test
module for `after_classic`.

**Interfaces:**
- Consumes: Task 3's `asleep`, `Asleep`; Task 1's `apply_held`.
- Produces: `after_classic(stopped: bool, held: bool) -> AfterClassic` (`stopped` = paused or asleep);
  `fn other_tab_holds(open: &[(TabId, String)], tab: TabId, id: &str) -> bool` (pure, `agent_idle.rs`);
  `fuxx_tab_notice(label: &str) -> String` = `"{label} is open on this conversation in another fuxx tab — close it
  there first"`; `enum Wake { Check, Queue, Send }` and `fn wake_step(asleep: bool, waking: bool) -> Wake`.

- [ ] **Step 1: Write the failing tests:** `another_fuxx_tab_holds_it` (`other_tab_holds(&[(t1, "s"), (t2, "s")], t1,
  "s") == true`; only `(t1, "s")` → false; `(t2, "x")` → false) and the notice's exact words;
  `a_second_send_while_waking_waits` (`wake_step(true, false) == Check`, `(true, true) == Queue`, `(false, _) ==
  Send`); `after_classic` rows with `stopped`.
- [ ] **Step 2: Run** `cargo test --bin fuxx another_fuxx_tab`, `… second_send`, `… after_classic` — Expected: FAIL.
- [ ] **Step 3: Implement.** `send` on an asleep tab: `wake_step` → `Check` emits `ResumeAsked(text)` (as paused does)
  and marks `waking`; `Queue` pushes to `queued`. `check_holder_then_resume` also looks across every window's agent
  tabs (their conversation ids with tab ids) and answers Held with `fuxx_tab_notice` when another tab shows the id.
  `resume_after_classic`'s Respawn for an asleep tab: `start_with_waiting(true)` (held changes become start settings,
  each leaving its "Switched to …" line), clear `asleep` (emit `Asleep(false)`), `spawn_process(conversation_id())`
  (none: a new conversation, as a fresh tab), then send, then the queued. A failed start keeps the text in the box as
  a failed start does today; `waking` clears on any answer. "Open in classic view" on an asleep tab: clear `asleep`,
  then pause as today.
- [ ] **Step 4: Run** the gate — Expected: all pass.
- [ ] **Step 5: Commit** `M11ba: waking on your message`.

### Task 5: Scenes, the milestone end, docs

**Files:** create `src/ui_shots/agent_idle.rs` (registered in `mod.rs`, `registry.rs` and ORDER); modify note 100,
`docs/04-Development/40 - Roadmap.md`, `docs/06-Progress-Log/60 - Progress Log.md`, `docs/01-Overview/11 - Features.md`.

- [ ] **Step 1:** Scenes, both themes: `agent-idle` (an asleep Claude tab: the pill and sidebar row read Idle, the box
  shows a held model and effort) and `agent-idle-held` (State: a model picked mid-turn and a message typed mid-turn;
  at the turn's end the change is applied, then the message goes). Run `scripts/ui-shots.sh agent-idle --png`; look at
  both.
- [ ] **Step 2:** The milestone end: full `scripts/ui-shots.sh`; the whole-branch review (most capable model; this
  plan's Review focus verbatim); one fix wave; the full screenshot run again.
- [ ] **Step 3: Docs:** note 100 (what was built, the rulings, the spec's on-screen check), Roadmap status, Progress
  Log entry, a Features line. Commit `M11ba: scenes and docs`; merge to master; push on your word.
