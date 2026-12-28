# M11bl — Background work you can see Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** a quiet Claude tab really goes to sleep, and whatever still runs under an agent is seen: in the sidebar, in an
up-to-date list, and in the shells popover, where a click shows its output.

**Architecture:** the sleep rule (`idle/own.rs`) splits what it finds into work and the agent's own helpers, asking the
provider which is which. Claude's list of live tasks becomes one provider-neutral event the shell model follows. One
shared process read, alive only while a tab needs it, finds what a turn left behind. The tab says one number, how many
things still run, and the chrome words it.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), `serde_json`. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-28-background-work-design.md` (approved 2026-12-28).

**Starts when:** Arch 4b is merged to master. Branch `m11bl-background-work` off it then. Paths below are Arch 4b's.

## Global Constraints

- The limit is **10 quiet minutes** (your word, 2026-12-28; it was 5).
- Nothing is ended for being old. A command, server or watcher still running keeps its tab awake.
- Copy, exactly: `2 running` · `Also running` · `Git file monitor` · `Claude's own, doesn't keep this tab awake` ·
  `Open full log` · `Click a row to see its output` · `No output yet. This command may only write when it ends.` ·
  `It ended without any output.` · `Its output file is gone.` · `⟨Agent⟩ doesn't share this command's output.`
- The status underneath never changes: banners, unseen marks, `session.status`, `session.wait` and tab calls as today.
- No process or file is read while nothing needs it, and none on the UI thread. No command line goes to a log.
- Claude's details only under `providers/claude/`. Never "ACP" in user-facing words. Never run `fuxx` by name.
- New files ≤ 800 lines with a `//!` header, tests in sibling `*_tests.rs`. `agent_tab/mod.rs`, `sidebar.rs` and
  `workspace_agent.rs` gain only fields and calls into other files.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged
  by name.

## Review Focus

1. A hook or a short command still finishing as the turn ends must not flash `1 running` — Task 3,
   `a_process_seen_once_is_not_shown`.
2. A log of a gigabyte, or with broken UTF-8 or no line break, must open as fast as a small one — Task 5,
   `a_huge_or_broken_log_reads_only_its_end`.
3. A Claude too old to send its list must behave as today: nothing ends early — Task 2,
   `without_a_list_shells_end_as_before`.
4. A shell that runs the git monitor and something else is work, and keeps the tab awake — Task 1,
   `a_shell_with_more_than_the_git_monitor_is_work`.
5. The agent crashes, restarts or sleeps while a row is open: the row stays, with what it read, and nothing reads as running — Task 4,
   `an_asleep_or_ended_tab_says_nothing_runs`, and Task 5's scene `agent-shells-detail-gone`.

---

### Task 1: The facts, the git monitor, and 10 minutes

**Files:**
- Create: `crates/fuxx-agent/src/providers/fixtures/claude-background-moved.jsonl`, `claude-monitor.jsonl`;
  `crates/fuxx-acp/tests/fixtures/acp-claude-background-moved.jsonl`; `crates/fuxx-agent/src/providers/claude/helpers.rs`,
  `helpers_tests.rs`
- Modify: `crates/fuxx-agent/src/providers/mod.rs` (trait `Provider`), `providers/claude/mod.rs`;
  `crates/fuxx/src/agent_tab/idle/{own.rs,mod.rs,tests.rs}`; `crates/fuxx/src/agent_tab/update_hold.rs` (it asks the same rule)

**Interfaces (Produces):**
- `Provider::own_helper(&self, group: &[&str]) -> Option<&'static str>`: the name of the helper that a shell and
  everything under it (`group`: their command lines, the shell's first) are, when they are nothing else. Default `None`.
- In `own.rs`: `type HelperOf<'a> = &'a dyn Fn(&[&str]) -> Option<&'static str>`;
  `struct Left { work: Vec<u32>, helpers: Vec<&'static str> }`;
  `fn left_running(table: &[Proc], root: u32, baseline: &HashSet<u32>, helper_of: HelperOf) -> Left`.
  `may_sleep`, `sleepable` and `sleeps_on` take `helper_of` last and ask `left.work.is_empty()`. `new_descendants` stays
  for the baseline read.

- [x] **Step 1: Record the facts.** Start Claude as fuxx does (stream, then its adapter), on Haiku, in a scratch git repo
  under `target/m11bl-facts`. One short prompt each: a command moved to the background mid-run; a Monitor; anything that
  sends `ambient: true`. Save the first two as the fixtures above, with paths and names scrubbed as the others are. Write
  in note 121: Monitor's `task_type`; whether a moved command's result names its output file; where `ambient` shows and
  whether it has a process; the process tree with the git monitor, before and after Claude's process group is ended.
  Delete the scratch repo and its sessions. This spends a little of your Claude usage.
- [x] **Step 2: Stop if a fact differs from the spec** (above all: the git monitor outlives Claude). Change the spec,
  tell the user, then go on.
- [x] **Step 3: Write the failing tests.** In `idle/tests.rs`, on the tree of 2026-12-28 (adapter 10, `claude` 11 in
  group 10; the monitor's shell 40, git 41 and second shell 42 in group 40):

```rust
fn the_git_monitor_lets_it_sleep()
    // left_running(..).work == [] and .helpers == ["Git file monitor"]; may_sleep is true
fn a_shell_with_more_than_the_git_monitor_is_work()
    // the same plus 43 `node vite` under 40: work == [40, 41, 42, 43], helpers == []; may_sleep is false
fn a_dev_server_beside_the_git_monitor_keeps_it_awake()
    // plus 50 `/bin/zsh -c npm run dev` and 51 `node vite`: work == [50, 51], helpers == ["Git file monitor"]
fn another_agents_monitor_is_work()
    // helper_of = |_| None: work == [40, 41, 42]
fn the_limit_is_ten_minutes()
    // assert_eq!(IDLE_AFTER, Duration::from_secs(600)) (replaces the 300 at tests.rs:58)
```

  In `helpers_tests.rs`: `own_helper` is `Some("Git file monitor")` for the recorded group, `None` for an empty group,
  for `["/bin/zsh -c npm run dev"]`, and for the recorded group plus `node vite`.
- [x] **Step 4: Run them.** `cargo test -p fuxx idle::` and `cargo test -p fuxx-agent helpers` → FAIL (names missing).
- [x] **Step 5: Implement.** A group is one shell that hangs directly under the agent or one of its own processes, with
  all under it; zombies are skipped. Claude's rule: the group isn't empty, every line ends in
  ` fsmonitor--daemon run`, and at least one line's program is `git`. Helpers are named even when the baseline holds them.
  Set `IDLE_AFTER` to 10 minutes and correct every comment that says 5, the cache reason too: a resumed conversation still
  finds the provider's cache or pays for one uncached message.
- [x] **Step 6: Run them** → PASS, the older `idle` tests unchanged but for the new argument.
- [x] **Step 7: Gate, commit** `fix: Claude's git monitor no longer keeps a tab awake; a tab sleeps after 10 minutes (M11bl)`

### Task 2: The list matches what runs

**Files:**
- Modify: `crates/fuxx-agent/src/providers/event.rs`, `providers/claude/{shells.rs,translate.rs,shells_tests.rs}`,
  `providers/acp/shells.rs`, `providers/agy/shells.rs`, `agent_shells.rs`, `agent_shells_tests.rs`,
  `agent_conversation/{apply.rs,background.rs,background_tests.rs}`; `crates/fuxx/src/agent_tab/mod.rs` (`keep_ticking`)

**Interfaces (Produces):**
- `Event::ShellsLive(Vec<LiveTask>)`, `pub struct LiveTask { pub id: String, pub description: String, pub stop: bool }`:
  every background shell and Monitor live now, `ambient` ones and subagents left out.
- `Event::ShellStarted` gains `since: Option<Instant>` (`None`: now).
- `Shells::live(&mut self, tasks: Vec<LiveTask>, now: Instant) -> Vec<String>`: the calls of the shells it ended;
  `Shells::promote(&mut self, now: Instant) -> bool`; `pub const START_WAIT: Duration` = 2 s.

- [x] **Step 1: Write the failing tests.** In `agent_shells_tests.rs`:

```rust
fn a_shell_gone_from_the_list_reads_stopped()
    // start b1; live([b1]); live([]) → b1 ended Stopped, its call returned; a ShellEnded told before stays Done
fn a_shell_no_list_ever_named_is_left_alone()
    // start the turn-end rule's "toolu_1"; live([]) → still running
fn without_a_list_shells_end_as_before()
    // no live() at all: b1 runs until end(b1, Done)
fn a_listed_task_without_a_start_shows_after_two_seconds()
    // live([b2 "Watch CI"]) at t: rows(t + 1 s) is empty; promote(t + 2 s) is true; one row "Watch CI", empty command
fn its_start_then_fills_the_row_in()
    // start b2 after promote: one row, with its command
```

  In `shells_tests.rs`, on the fixtures: `background_shells_fixture` also yields `ShellsLive` with ids
  `[bgx0c802g]`, `[bgx0c802g, bscwsxv03]`, `[bgx0c802g]`, `[]` in that order;
  `a_command_moved_to_the_background_is_a_shell` (one `ShellStarted` with its command and `since: Some(_)`);
  `a_monitor_is_a_shell`; `an_ambient_task_is_left_out`; `a_foreground_bash_task_is_no_shell` stays green.
  In `background_tests.rs`: `the_list_ends_a_shell_without_a_banner` (the call's row stops running and
  `AgentTab::shell_ending` has nothing to say for `ShellsLive`).
- [x] **Step 2: Run them.** `cargo test -p fuxx-agent shells` and `… background` → FAIL.
- [x] **Step 3: Implement.** The Claude reader keeps every Bash and Monitor call's command until its result or end, and a
  foreground start's id, call, description and `Instant`; `task_updated` with `patch.is_backgrounded: true` tells it. Its
  later result tells it again with the output file; the row keeps its time and last line. `Shells` ends only ids an
  earlier list named. Both of Claude's paths read through the same `Shells`; the other providers pass `since: None`.
- [x] **Step 4:** `keep_ticking` runs while a listed task waits, and calls `promote` on each tick.
- [x] **Step 5: Run them** → PASS.
- [x] **Step 6: Gate, commit** `fix: the shells list follows Claude's own list of what runs (M11bl)`

### Task 3: What a turn left behind

**Files:**
- Create: `crates/fuxx/src/agent_tab/leftovers/{mod.rs,read.rs,tests.rs}`
- Modify: `crates/fuxx-term/src/procs.rs` and its tests; `crates/fuxx/src/agent_tab/{mod.rs,shells_view.rs,idle/mod.rs}`,
  `crates/fuxx/src/agent_box/menus.rs` (the shells menu's "empty" check)

**Interfaces:**
- Consumes: `left_running`, `Left`, `Provider::own_helper` (Task 1).
- Produces: `procs::ages() -> Option<HashMap<u32, Duration>>` (one `ps -A -o pid=,etime=` run, same cap and locale) over
  the pure `parse_ages(&str)`; `struct Leftover { pid: u32, command: String, started: Instant }`;
  `Leftovers::note(&mut self, left: &Left, table: &[Proc], ages: &HashMap<u32, Duration>, now: Instant) -> bool`
  (changed), `rows(&self) -> &[Leftover]`, `helpers(&self) -> &[&'static str]`, `clear(&mut self)`;
  `read::watch(tab: WeakEntity<AgentTab>, cx: &mut App)`, `READ_EVERY` = 5 s;
  `AgentTab::note_processes(&mut self, table, ages, cx) -> bool` (keep reading for me);
  `AgentTab::still_running(&self) -> usize`.

- [x] **Step 1: Write the failing tests.**

```rust
fn ages_read_every_form()            // "05" 5 s, "04:12" 252 s, "01:02:03" 3723 s, "01-09:57:33" 122253 s; junk skipped
fn a_process_seen_once_is_not_shown()        // first note(): rows empty; the same pid in the second: one row
fn one_row_for_a_whole_tree()        // zsh → npm → node: one row, command "npm run dev" (the first below that is no shell)
fn a_process_that_ended_leaves_its_row()
fn a_leftover_waits_for_the_listed_shells()  // still_running: 2 shells + 1 leftover → 2; 0 shells + 1 leftover → 1
fn nothing_is_counted_during_a_turn()        // Working, Waiting or a live subagent → 0
fn the_git_monitor_is_never_counted()        // helpers == ["Git file monitor"], still_running == 0, no pill
fn the_pill_counts_a_leftover()      // no shell: "0/1"; one done shell and a leftover: "1/2"; both peach
```

- [x] **Step 2: Run them.** `cargo test -p fuxx leftovers` and `cargo test -p fuxx-term procs` → FAIL.
- [x] **Step 3: Implement the model.** A row is a process of `Left::work` whose parent isn't in it.
- [x] **Step 4: Implement the read.** One app-wide loop holds weak tabs. It reads `ps_table` and `ages` once on the
  background executor, gives them to every tab, drops those that answer false, sleeps `READ_EVERY` and ends when none is
  left. While `WindowVisible` is false it doesn't read. A tab watches from the moment its turn and subagents are over,
  when its popover opens, and when the 10-minute check finds work. It keeps on while its helpers' first read
  (`baseline`) is missing, a process is seen, or the popover is open.
- [x] **Step 5:** A turn starting, the process ending and falling asleep all `clear` the leftovers.
- [x] **Step 6: Run them** → PASS.
- [x] **Step 7: Gate, commit** `feat: an agent tab knows what its last turn left running (M11bl)`

### Task 4: The words

**Files:**
- Modify: `crates/fuxx/src/agent_tab/{mod.rs,tab_item.rs,tab_item_tests.rs}`, `crates/fuxx/src/workspace_agent.rs` and
  its tests, `crates/fuxx/src/sidebar.rs` and its tests, `crates/fuxx/src/{tab_facts.rs,tab_bar.rs}`,
  `crates/fuxx/src/status_bar/{mod.rs,tests.rs}`

**Interfaces:**
- Consumes: `AgentTab::still_running` (Task 3).
- Produces: `AgentTabEvent::Running(usize)`, sent only when the number changes; `running: usize` on `AgentSlot`,
  `AgentLook` and `TabFacts` (0 everywhere else); `LineTwo::Running(usize)`; `StatusWord::StillRunning(usize)`;
  `row_winner(terminal: Option<(usize, Status)>, agents: &[(TabId, Status, usize)])`;
  `pub(crate) fn running_words(n: usize) -> String` in `tab_facts.rs`, the one place that makes `2 running`.

- [x] **Step 1: Write the failing tests.**

```rust
fn running_words_say_how_many()          // 1 → "1 running", 2 → "2 running"
fn line_two_says_what_still_runs()       // before Title and WhoWhere; after NotLive, Waiting and Note
fn a_tie_goes_to_the_tab_with_something_running()
    // (Idle terminal, Idle agent, 1) → the agent; (Done terminal, Idle agent, 1) → the terminal; 0 → as today
fn the_bar_says_what_still_runs()        // Done and Idle with 2 → "2 running", no age; Working and Waiting unchanged
fn the_tabs_tip_says_what_still_runs()
fn the_status_underneath_stays()         // slot.standing.status is Done with running 2; no Status event was sent
fn an_asleep_or_ended_tab_says_nothing_runs()
```

- [x] **Step 2: Run them.** `cargo test -p fuxx running` → FAIL.
- [x] **Step 3: Implement.** The sidebar keeps its ✓ for Done; an Idle row with something running gets the filled dot a
  running terminal has (`WorkspaceFacts::running`). The status pill's tip follows `status_word`.
- [x] **Step 4: Run them** → PASS.
- [x] **Step 5: Gate, commit** `feat: the sidebar says when a finished tab still has something running (M11bl)`

### Task 5: The details in the popover

**Files:**
- Create: `crates/fuxx/src/agent_tab/shells_view/{mod.rs,row.rs,detail.rs,detail_tests.rs}` (from `shells_view.rs`: the
  move is a commit of its own, nothing changed in it)
- Modify: `crates/fuxx-agent/src/agent_shells.rs` and its tests; `crates/fuxx/src/ui_shots/agent_shells.rs`

**Interfaces:**
- Consumes: `Leftovers::rows` and `helpers` (Task 3).
- Produces, in `agent_shells.rs`: `DETAIL_LINES` = 10, `DETAIL_BYTES: u64` = 16 KiB;
  `enum FileEnd { Gone, Empty, Text(String) }`, `fn read_end(path: &Path, bytes: u64) -> FileEnd`;
  `fn last_lines(tail: &str, n: usize) -> Vec<String>`;
  `enum Detail { Lines(Vec<String>), NothingYet, EndedEmpty, Gone, NotShared }`,
  `fn detail(shell: &Shell, end: Option<&FileEnd>) -> Detail`, `fn detail_words(d: &Detail, agent: &str) -> Option<String>`;
  `Shells::rows(&self, now: Instant, open: Option<&str>)` keeps the open row past `DROP_AFTER`.

- [x] **Step 1: Move** `shells_view.rs` into the folder, gate, commit `refactor: the shells popover is a folder (M11bl)`
- [x] **Step 2: Write the failing tests.**

```rust
fn a_huge_or_broken_log_reads_only_its_end()
    // a sparse 1 GB file ending "\nlast\n": Text of at most 16 KiB, last_lines(.., 1) == ["last"];
    // bytes [0xff, b'\n', b'o', b'k'] → ["\u{fffd}", "ok"]
fn the_last_ten_lines_without_colours()  // 12 lines, one coloured, one rewritten by \r → the last 10, plain; blank tail lines dropped
fn each_silence_has_its_words()
    // Empty + running → "No output yet. This command may only write when it ends."
    // Empty + ended → "It ended without any output."   Gone → "Its output file is gone."
    // no file, no last line → "Gemini doesn't share this command's output."
    // no file, last_line "step 2" → Lines(["step 2"]), no words
fn an_open_row_stays_after_two_minutes()
```

- [x] **Step 3: Run them.** `cargo test -p fuxx-agent agent_shells` → FAIL.
- [x] **Step 4: Implement the model** → PASS.
- [x] **Step 5: The popover.** A click opens or closes the row in place (`AgentTab::shell_open: Option<String>`, one at a
  time; closing the popover forgets it). The 1-second poll also reads the open row's `read_end`, and redraws while a time
  shown is running. The command wraps to 4 lines, the output box is mono. **Open full log** (only with `FileEnd::Text`)
  does what a row's click did. **Also running** lists the leftovers while no listed shell runs, then each helper dimmed
  with `Claude's own, doesn't keep this tab awake`; neither has ■. Height at most 60% of the window, then it scrolls. The
  footer's new words.
- [x] **Step 6: Scenes** in `ui_shots/agent_shells.rs`, both themes: `agent-shells-detail` (10 lines and Open full log),
  `agent-shells-detail-empty`, `agent-shells-detail-gone` (the agent ended with the row open), `agent-shells-also-running`
  (a leftover and the git monitor), `sidebar-still-running`. `agent-shells-popover` changes only in its footer.
- [x] **Step 7: Run the changed scenes** with `scripts/ui-shots.sh agent-shells` and `… sidebar-still-running`; look at
  each picture against the spec's sketch.
- [x] **Step 8: Gate, commit** `feat: a click on a shell shows its output in the popover (M11bl)`

### Task 6: The real app, the review, the docs

- [x] **Step 1: On this Mac, with a dev build** (its own settings and socket): the spec's on-screen list, items 1–6, as
  far as `ps`, the socket and screenshots can show. Item 1 must show `claude` and its git monitor both gone from `ps`.
- [x] **Step 2: Cost.** With the window idle and three finished tabs, `top -l 6 -s 5 -pid <pid>` before (master) and after:
  no `ps` child of fuxx's beyond the gauge's, CPU within its usual spread.
- [x] **Step 3:** The full `scripts/ui-shots.sh`: only the scenes named in Task 5, and any that show the words of Task 4,
  differ. List them in note 121.
- [x] **Step 4:** One whole-branch review on the most capable model, one fix pass (each fix test-first), the full
  screenshot run and the gate again.
- [x] **Step 5: Docs:** `11 - Features.md` (10 minutes, `2 running`, the popover), note 121 "Built" and "Your check",
  roadmap, tracker, Progress Log. Delete scratch files, pictures and servers this milestone made.
- [x] **Step 6: Commit** `docs: M11bl built and reviewed`. Merge, push and release wait for the user's word.
