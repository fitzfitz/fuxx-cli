# M11bc Port Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user's build mode, AGENTS.md) to
> implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One chip on the status bar's right side counts every TCP port listening under fuxx; a click opens a popover
listing each with its process and tab, Open, go-to-tab, Stop and Force Stop.

**Architecture:** `fuxx_term::procs::listeners` reads `lsof -Fpn` into `(pid, port)` pairs; M11bb's background read
(`resources_watch::refresh_resources`) runs it after `resources::sample` over the sample's pids. Pure functions in
`status_bar/ports_rows.rs` turn listeners + the sample + the breakdown + the roots into one row per port and decide
whether Stop is offered and what it sends; `status_bar/ports_state.rs` holds the rows, the popover's open state and
each Stop's progress; `status_bar/ports_popover.rs` draws it. The old followed-terminal lookup goes.

**Tech Stack:** Rust, GPUI (pinned), `/usr/sbin/lsof`, `/bin/ps`, `kill(2)` (declared by hand in `fuxx-base`).

**Spec:** `docs/superpowers/specs/2026-12-24-port-manager-design.md`

## Global Constraints

- No new crates or dependencies; `kill(2)` declared by hand (as `crates/fuxx-base/src/proc.rs` does).
- `lsof -nP -iTCP -sTCP:LISTEN -a -p <pids> -Fpn`, capped at 2 s (`GIT_CAP`), exit 0 or 1 read, anything else failed.
- No timer of its own: the `lsof` rides M11bb's read (every `RESOURCES_REFRESH` = 5 s, window seen, status bar on,
  not frozen); a failed `lsof` keeps the last rows.
- One row per port; several holders → the topmost (its parent doesn't hold that port). Rows sorted by port.
- Chip words: `:3000` (one port), `3 ports` (several), none (no ports); count-only form `3` (narrow windows).
- Popover copy, verbatim: header `Ports`; buttons `Open`, `Stop`, `Stopping…`, `Force Stop`; empty
  `No ports are listening.`; helper tooltip `Part of <agent>: stopping it would break the agent.`; fuxx's own owner
  named `fuxx`; a tab as `<Workspace> › <Tab>`.
- Stop: `SIGINT` to the group when the pid is in a terminal tab's foreground group (`pgid == shell.tpgid`,
  `shell.tpgid != shell.pgid`, `tpgid != 0`) and no known agent is in that group; else `SIGTERM` to the pid. Force
  Stop (`SIGKILL` to the pid) only 5 s (`FORCE_AFTER`) after Stop with the port still listening. Every signal only
  after the pid's start time (`read_usage(pid).started`) equals the row's.
- No Stop on: the app, the service, a tab root, a known agent (`procs::is_known_agent`), a process in the same
  process group as an agent above it (an agent tab's root, or a known agent).
- Files ≤ 800 lines for new ones; an existing file may not grow > 50 lines net (`scripts/check-file-size.sh`).
- Tests in sibling `*_tests.rs` / `tests.rs` files; per-task gate `scripts/gate.sh`; no screenshot runs per task.
- Never write "ACP" in user-facing text. Commits as the repo's configured email, no AI trailer, files staged by name.

## Review Focus

1. A server on IPv4 and IPv6 (two `n` lines under one `p`) is one row, not two. → Task 1
   `listeners_one_per_pid_and_port`.
2. Stop clicked after the server ended and its pid went to another process: nothing is sent. → Task 4
   `stop_sends_nothing_to_another_process`.
3. The status bar switched off with the ports popover open: it closes and nothing is read. → Task 2
   `bar_off_closes_ports_popover`.
4. An agent's MCP server listening (same group as the agent) has no Stop; a dev server a turn started (its own
   session) has Stop. → Task 2 `stop_offered_rules`.
5. A row `Stopping…` whose port comes back under a new pid (a reloader restarting it) shows Stop again, not Force
   Stop. → Task 2 `stopping_forgets_a_new_process`.

---

### Task 1: Read the listeners; one way to send a signal

**Files:**
- Modify: `crates/fuxx-term/src/procs.rs` (add `Listener`, `parse_listeners`, `listeners`; the old `parse_lsof`,
  `read_lsof`, `listening_ports` stay until Task 3 removes their last caller)
- Modify: `crates/fuxx-term/src/procs_tests.rs`
- Modify: `crates/fuxx-base/src/proc.rs` (+ its tests) — `Signal`, `signal`, `signal_group`
- Modify: `crates/fuxx-agent/src/agent_process.rs` — use `fuxx_base::proc::signal_group` instead of its own `kill`
  declaration (one declaration of `kill` for the app's own crates)

**Interfaces:**
- Produces: `pub struct Listener { pub pid: u32, pub port: u16 }` (Clone, Copy, Debug, PartialEq, Eq, Hash);
  `pub fn parse_listeners(stdout: &str) -> Vec<Listener>` (sorted by port then pid, deduped);
  `pub fn listeners(pids: &[u32]) -> Option<Vec<Listener>>` (no pids → `Some(vec![])`, nothing run).
- Produces: `pub enum Signal { Interrupt, Terminate, Kill }` (2, 15, 9);
  `pub fn signal(pid: u32, sig: Signal) -> bool`; `pub fn signal_group(pgid: u32, sig: Signal) -> bool` (true: the
  kernel took it); pid/pgid 0 or 1 → false without a call (never the whole session or launchd).

- [ ] **Step 1: Failing tests** in `procs_tests.rs`:
  `listeners_one_per_pid_and_port` — `"p100\nf5\nn*:3000\nf6\nn[::]:3000\np200\nf7\nn127.0.0.1:5173\nf8\nn127.0.0.1:5173->127.0.0.1:61000\n"`
  → `[Listener{pid:100,port:3000}, Listener{pid:200,port:5173}]`;
  `listeners_two_pids_one_port` — two `p` blocks on `:8000` → two listeners, ordered by pid;
  `listeners_finds_a_real_server` — bind `std::net::TcpListener` on `127.0.0.1:0`, `listeners(&[std::process::id()])`
  contains `Listener { pid: own, port: bound }`.
  In fuxx-base: `signal_refuses_launchd_and_zero` — `signal(0, Terminate)`, `signal(1, Terminate)`,
  `signal_group(0, …)`, `signal_group(1, …)` all false; `signal_reaches_a_child` — spawn `/bin/sleep 30`,
  `signal(child.id(), Terminate)` true, `child.wait()` ends by signal 15.
- [ ] **Step 2: Run** `cargo test -p fuxx-term listeners && cargo test -p fuxx-base signal` — Expected: FAIL (missing).
- [ ] **Step 3: Implement** as the Interfaces say; `listeners` shares `lsof_command` and the exit-code rule with
  `listening_ports`. `agent_process.rs`'s group signals go through `fuxx_base::proc::signal_group` (its own `kill`
  extern and `SIGTERM`/`SIGKILL` consts go).
- [ ] **Step 4: Run** the same commands plus `cargo test -p fuxx-agent` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(procs): who listens on which port; one way to send a signal (M11bc)`.

### Task 2: Rows, Stop rules and the popover's state (pure)

**Files:**
- Create: `crates/fuxx/src/status_bar/ports_rows.rs`, `ports_rows_tests.rs`
- Create: `crates/fuxx/src/status_bar/ports_state.rs`, `ports_state_tests.rs`
- Modify: `crates/fuxx/src/status_bar/mod.rs` (declare the modules)

**Interfaces:**
- Consumes: Task 1's `Listener`; M11bb's `Sample`, `Breakdown<TabId>`, `Roots<TabId>`, `Owner`, `process_label`;
  `procs::is_known_agent`, `procs::program_name`.
- Produces (`ports_rows.rs`):
  `pub(crate) enum StopOffer { Yes, Root, Helper(String) }` (Helper: the agent's name);
  `pub(crate) struct PortRow { pub port: u16, pub pid: u32, pub started: u64, pub label: String, pub owner: Owner<TabId>, pub stop: StopOffer }`;
  `pub(crate) fn port_rows(listeners: &[Listener], sample: &Sample, b: &Breakdown<TabId>, roots: &Roots<TabId>, agent_roots: &[u32]) -> Vec<PortRow>`
  (one per port, the topmost holder; owner by the pid's place in `b`'s rows, `Owner::Fuxx` when not found; `started`
  from `sample.usage`; a listener whose pid has no usage is skipped);
  `pub(crate) fn stop_offer(procs: &[Proc], pid: u32, roots: &Roots<TabId>, agent_roots: &[u32]) -> StopOffer`;
  `pub(crate) enum StopSignal { Interrupt { pgid: u32 }, Terminate { pid: u32 } }`;
  `pub(crate) fn stop_signal(procs: &[Proc], pid: u32, shell: Option<u32>) -> Option<StopSignal>` (none: the pid
  isn't in `procs`);
  `pub(crate) fn chip_text(rows: &[PortRow]) -> Option<String>` (`:3000` / `3 ports` / none).
- Produces (`ports_state.rs`): `pub const FORCE_AFTER: Duration` (5 s);
  `pub(crate) enum RowAction { Stop, Stopping, ForceStop, None }`;
  `pub struct Ports { pub frozen: bool, pub chip_at: Rc<Cell<Option<Bounds<Pixels>>>>, … }` with
  `rows(&self) -> &[PortRow]`, `open()`, `set_open(bool)`, `wanted(&mut self, window_seen, bar_shown) -> bool` (as
  `Resources::wanted`: the bar off closes it), `take(&mut self, rows: Vec<PortRow>)` (a stopping entry whose port is
  gone, or now held by another pid/start, is forgotten), `stopped(&mut self, port, pid, started, now)`,
  `forced(&mut self, port)`, `action(&self, row: &PortRow, now) -> RowAction`;
  `#[cfg(feature = "ui-shots")] set_for_shots(rows, stopping: Vec<(u16, Instant)>)`.

- [ ] **Step 1: Failing tests.** `ports_rows_tests.rs` over a small table (app 1, service 2, a terminal shell 10 with
  `npm` 11 / `node` 12 in group 11 = the shell's tpgid, an agent tab root 20 (`claude-agent-acp`) with `claude` 21
  and an MCP `python3` 22 in group 20, and a turn's `node` 23 in its own group 23, under 21):
  `one_row_per_port_topmost_holder` (11 and 12 both on :3000 → one row, pid 11);
  `rows_sorted_with_owners` (a fuxx row for a pid of the app's, tab rows by breakdown, labels via `process_label`);
  `stop_offered_rules` — 1, 2, 10, 20 → `Root`; 21 → `Helper("claude")`; 22 → `Helper("claude")`; 23 → `Yes`;
  12 → `Yes`; a `claude` run in terminal 10 (pid 30, group 30 = tpgid) with a child MCP 31 in group 30 → 31
  `Helper("claude")`;
  `stop_signal_foreground_is_ctrl_c` (12 → `Interrupt { pgid: 11 }`); `stop_signal_background_is_term` (23 →
  `Terminate { pid: 23 }`; a background job of shell 10 in its own group → `Terminate`); `stop_signal_gone_is_none`;
  `chip_text_words` (`[]` → None, one → `":3000"`, three → `"3 ports"`).
  `ports_state_tests.rs`: `stop_then_force_after_five_seconds` (`stopped` at t0 → `Stopping` at t0+4 s,
  `ForceStop` at t0+5 s; after `forced` → `Stopping`); `stopping_forgets_a_gone_port`;
  `stopping_forgets_a_new_process` (same port, new pid → `Stop`); `root_and_helper_rows_have_no_action`;
  `bar_off_closes_ports_popover` (`wanted(true, false)` → false and `open()` false).
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx ports_` — Expected: FAIL (missing).
- [ ] **Step 3: Implement.** `stop_offer`: Root when the pid is the app, the service or a tab root; Helper when the
  pid is a known agent itself, or an ancestor (walking `ppid` up to a root) is an agent (`agent_roots`, or
  `is_known_agent(program_name(args))`) with the same `pgid` as the pid; else Yes. `stop_signal`: the rule in Global
  Constraints, "no known agent in that group" over `procs`.
- [ ] **Step 4: Run** the same — Expected: PASS.
- [ ] **Step 5: Commit** `feat(status-bar): port rows, Stop rules and the popover's state (M11bc)`.

### Task 3: Read the ports with the resources; the one chip; the old lookup goes

**Files:**
- Modify: `crates/fuxx/src/status_bar/resources_watch.rs` (run `listeners` in the read; `take` the rows; the
  `wanted` gate covers both popovers; redraw when the chip's words change or the ports popover is open)
- Modify: `crates/fuxx/src/status_bar/mod.rs` (the chip: `PortsShown { Full, Count, None }`, `Measured.ports_full`,
  `ports_count`; icon + words, a click toggles the popover, `chip_at` canvas; remove the old `Ports`, `port_chips`,
  `MAX_CHIPS`, `ports_collapsed`, `ports_wait`, `PORTS_*`, `all_ports_tip`, `BarFacts.ports`, `open_port` (moves to
  Task 4's popover as `open_port_for`))
- Modify: `crates/fuxx/src/workspace.rs` (field `ports: Ports` is the new state; remove `ports_subject`, `ports_seen`,
  `ports_wanted`, `refresh_ports`, `tick_ports` and their calls; Esc closes the ports popover; `for_shots` freezes it)
- Modify: `crates/fuxx-term/src/procs.rs` (remove `parse_lsof`, `read_lsof`, `listening_ports` and their tests)
- Create: `assets/icons/lucide/ethernet-port.svg` (lucide-static v0.460.0, the header comment as `gauge.svg`);
  `icons.rs` `EthernetPort`
- Modify: `crates/fuxx/src/status_bar/tests.rs` (fit tests for the new chip)

**Interfaces:**
- Consumes: Task 1 `listeners`; Task 2 `port_rows`, `Ports`, `chip_text`.
- Produces: `Workspace::toggle_ports(&mut self, cx)`; `fit_status_bar` with `PortsShown::{Full, Count, None}` at the
  old ports steps (Collapsed → Count; None last).

- [ ] **Step 1: Failing tests** in `status_bar/tests.rs`: `fit_drops_ports_to_count_then_none` (room shrinking: Full
  → Count at the old "collapse" step → None last). In `ports_state_tests.rs`: `take_while_closed_keeps_rows`.
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx status_bar` — Expected: FAIL.
- [ ] **Step 3: Implement.** In the read's background job: the sample's pids (`sample.usage` keys) to
  `procs::listeners`; on the UI side, after `resources.take`, `port_rows` from the new sample, breakdown and
  `resource_roots` (agent roots = the agent tabs' pids); a failed `lsof` keeps the rows. `resources_seen` also runs
  `self.ports.wanted(seen, bar)`; the chip toggles the ports popover and closes the resources one (one popover at a
  time; the gauge's click closes the ports one). Remove the dead code listed.
- [ ] **Step 4: Run** `scripts/gate.sh` — Expected: PASS (a scene's source path that moved is fixed here; scenes'
  content in Task 5).
- [ ] **Step 5: Commit** `feat(status-bar): one chip counts every port under fuxx; the followed terminal's lookup goes (M11bc)`.

### Task 4: The popover — rows, Open, go to the tab, Stop, Force Stop

**Files:**
- Create: `crates/fuxx/src/status_bar/ports_popover.rs` (render + handlers), `ports_stop.rs` (the pure check before a
  signal) + `ports_stop_tests.rs`
- Modify: `crates/fuxx/src/status_bar/resources_popover.rs` (share the tab-name, go-to-tab and panel frame with the
  second user: extract, don't copy)

**Interfaces:**
- Consumes: Task 2's rows/state/`stop_signal`; Task 1's `signal`/`signal_group`; M11bb `read_usage`.
- Produces: `pub(crate) fn same_process(started: u64, now: Option<Usage>) -> bool` (ports_stop.rs);
  `Workspace::ports_popover(ui, window_h, cx) -> AnyElement`, `stop_port(port, force, cx)`,
  `open_port_for(port, owner, window, cx)`.

- [ ] **Step 1: Failing test** in `ports_stop_tests.rs`: `stop_sends_nothing_to_another_process`
  (`same_process(5, Some(Usage{started: 6,..}))` false; `None` false; equal true).
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx ports_stop` — Expected: FAIL.
- [ ] **Step 3: Implement.** Stop click: off the UI thread `ps_table()` and `read_usage(pid)`; not `same_process` →
  nothing (the next read refreshes); else `stop_signal` with the row's terminal shell (its terminal tab's root) or
  none, and send it; on the UI thread `ports.stopped(port, pid, started, now)` and a `FORCE_AFTER` timer that
  redraws the status bar part. Force Stop: the same check, `signal(pid, Kill)`, `ports.forced(port)`. Open:
  `open_port_for` — the port's tab's workspace and pane (`model.locate`); fuxx's own → the focused workspace's
  focused pane; then `browser_in`. A tab name: go to the tab. Rows: port, label, owner, Open, the `RowAction`
  button; Helper rows the helper tooltip; Root rows nothing. Long texts end in `…` with a tooltip. Empty: the empty
  copy. The panel above the chip, right-aligned, scrolling past the window's height; Esc and a click outside close it.
- [ ] **Step 4: Run** `scripts/gate.sh` — Expected: PASS.
- [ ] **Step 5: Commit** `feat(status-bar): the ports popover — Open, go to the tab, Stop, Force Stop (M11bc)`.

### Task 5: Scenes, the full screenshot run, review, docs

**Files:**
- Create: `crates/fuxx/src/ui_shots/ports.rs` (scene `ports` × 2 themes: four rows — a terminal's `Stop`, an agent's
  helper without, a `Stopping…`, a `Force Stop` — and the chip's click, Esc, a click outside)
- Modify: `crates/fuxx/src/ui_shots/{registry.rs, mod.rs, status_bar.rs, chrome.rs}` (the old chips' scenes: the one
  chip; the live-port scene reads through the resources read)
- Docs: note `110 - Milestone 11bc - Port Manager.md`, Roadmap, Scope, Features, Progress Log

- [ ] **Step 1:** Scenes written; `scripts/ui-shots.sh ports`, `status-bar`, `chrome` — Expected: PASS.
- [ ] **Step 2:** Full `scripts/ui-shots.sh` — Expected: all pass.
- [ ] **Step 3:** Whole-branch review (most capable model), one fix pass (each finding RED→GREEN), the minors fixed
  too (your "fix jika ada leftover small sampai big"), the full screenshot run again.
- [ ] **Step 4:** Docs; commit `docs: M11bc built and reviewed`.
