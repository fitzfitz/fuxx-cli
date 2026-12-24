# M11bb Resource Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user's build mode, AGENTS.md) to
> implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The status bar's left side becomes a gauge icon with fuxx's total memory and CPU; a click opens a popover
breaking it down by workspace, tab and process, with Activity Monitor's Energy Impact, go-to-tab and Sleep.

**Architecture:** A GPUI-free `fuxx_term::resources` module reads the process table (`procs::ps_table`), each of
fuxx's processes' footprint and CPU time (`proc_pid_rusage`, FFI by hand) and, only while the popover is open, `top`'s
`POWER`; pure functions group processes under roots (the app, the background service, terminals' shells, agents) into
a breakdown. The app samples every 5 s while the window is seen (`Workspace::resources`, a state like `Ports`), the
status bar draws the left side, a new `status_bar/` folder draws the popover.

**Tech Stack:** Rust, GPUI (pinned), libproc (`proc_pid_rusage`, `mach_timebase_info`), `/bin/ps`, `/usr/bin/top`,
serde (fuxx-wire), `insta`/`proptest`.

**Spec:** `docs/superpowers/specs/2026-12-24-resource-manager-design.md`

## Global Constraints

- No new crates or dependencies; FFI declared by hand as `crates/fuxx-term/src/process_cwd.rs` does (no `libc`).
- Memory is the physical footprint (`ri_phys_footprint`), never RSS; CPU % = Δ(user+system) / Δ(wall) × 100 (100% =
  one core), times converted from Mach units with `mach_timebase_info`; Energy is `top`'s `POWER`.
- `struct rusage_info_v2` (SDK, measured 2026-12-24): 160 bytes; `ri_user_time` at 16, `ri_system_time` at 24,
  `ri_phys_footprint` at 72; flavor `RUSAGE_INFO_V2 = 2`.
- No `top` while the popover is closed. Nothing read while the window can't be seen (`ports_seen`'s rule).
- Bar sample every 5 s (`RESOURCES_REFRESH`); `ps` capped at 2 s (as today); `top -l 2 -s 1` capped at 4 s, failed →
  `—` and a 30 s wait (`ENERGY_RETRY`).
- Formats: `411 MB` below 1 GB, `1.8 GB` from 1 GB (1 decimal; 1 GB = 1024³ bytes, 1 MB = 1024²); bar CPU a whole
  percent (`12%`); popover CPU one decimal (`3.1%`); Energy one decimal, `…` before its first answer, `—` failed.
- The bar text: `1.8 GB · 12%` (`SEPARATOR`). Short of room: CPU goes first, then memory; the icon always shows;
  before the first read, the icon alone.
- Foot line, verbatim: `Web pages run in macOS's own processes and aren't counted.` — only while a browser tab is open.
- Popover header text: `Resources`; columns `Memory`, `CPU`, `Energy`; the app's row is named `fuxx`.
- Files ≤ 800 lines for new ones; an existing file may not grow > 50 lines net (`scripts/check-file-size.sh`).
- Tests in sibling `*_tests.rs` / `tests.rs` files; per-task gate `scripts/gate.sh`; no screenshot runs per task.
- Never write "ACP" in user-facing text. Commits as the repo's configured email, no AI trailer, files staged by name.

## Review Focus

1. A pid reused by an unrelated process between samples: its CPU % must not come from the old process's time (a
   lower CPU time than before reads 0, not a huge or negative number). → Task 1 `cpu_resets_when_time_goes_back`.
2. A process whose parent died (reparented to launchd, ppid 1) mid-session: it leaves fuxx's total rather than
   staying counted. → Task 1 `orphan_reparented_to_launchd_is_not_counted`.
3. An older background service (no `pid` in `SessionInfo`): its terminals count under **fuxx**, never vanish, and the
   app asks for the list at most once per unknown session, not every sample. → Task 3
   `relist_once_per_unknown_session`.
4. The window hidden or the popover closed while `top` runs: the answer is dropped quietly and no new run starts. →
   Task 3 `energy_answer_after_close_is_dropped`.
5. A tab closed or a workspace removed while the popover is open: its row goes on the next sample; clicking a stale
   row does nothing (no panic). → Task 5 `stale_tab_row_click_is_ignored`.

---

### Task 1: `fuxx_term::resources` — the reads and the breakdown

**Files:**
- Create: `crates/fuxx-term/src/resources/mod.rs` (the public door: types, `sample`, re-exports)
- Create: `crates/fuxx-term/src/resources/rusage.rs` (FFI: `proc_pid_rusage`, `mach_timebase_info`)
- Create: `crates/fuxx-term/src/resources/energy.rs` (`top` run + `parse_top`)
- Create: `crates/fuxx-term/src/resources/tree.rs` (pure: roots → breakdown, CPU deltas, formats, labels)
- Create: `crates/fuxx-term/src/resources/tests.rs`, `crates/fuxx-term/src/resources/fixtures/top.txt` (real
  `top -l 2 -s 1 -stats pid,power` output from this Mac, both samples)
- Modify: `crates/fuxx-term/src/lib.rs` (`pub mod resources;`), `crates/fuxx-term/Cargo.toml` (`proptest` dev-dep,
  `{ workspace = true }`)

**Interfaces:**
- Produces:
  - `pub struct Usage { pub footprint: u64 /* bytes */, pub cpu_ns: u64 }`
  - `pub fn read_usage(pid: u32) -> Option<Usage>` (`None` when gone or not ours)
  - `pub fn energy(pids: &[u32]) -> Option<HashMap<u32, f32>>` (blocks ≤ 4 s; empty `pids` → `Some(empty)`, nothing
    run); `pub fn parse_top(out: &str) -> HashMap<u32, f32>` (the rows after the **last** `PID` header line)
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)] pub enum Owner<T> { Fuxx, Tab(T) }`
  - `pub struct Roots<T> { pub app: u32, pub service: Option<u32>, pub tabs: Vec<(u32, T)> }`
  - `pub struct Sample { pub at: Instant, pub procs: Vec<Proc>, pub usage: HashMap<u32, Usage> }`
  - `pub fn sample(app: u32, service: Option<u32>) -> Option<Sample>` (one `procs::ps_table`, then `read_usage` for the
    app, the service and all their descendants; blocks)
  - `pub struct Row { pub pid: u32, pub name: String, pub footprint: u64, pub cpu: f32 }`
  - `pub struct Breakdown<T> { pub total: (u64, f32), pub owners: Vec<(Owner<T>, (u64, f32), Vec<Row>)> }` (owners
    and rows largest footprint first)
  - `pub fn breakdown<T: Clone + Eq + Hash>(now: &Sample, before: Option<&Sample>, roots: &Roots<T>) -> Breakdown<T>`
  - `pub fn cpu_percent(now: (u64, Instant), before: Option<(u64, Instant)>) -> f32`
  - `pub fn memory_text(bytes: u64) -> String`
  - `pub fn process_label(args: &str) -> String`: `procs::program_name(args)`; for a known agent, that alone; else
    plus a space and the first non-flag argument's most telling path part — its last component, skipping
    `index.*`, `cli.*`, `main.*` files and `dist`, `build`, `bin`, `lib`, `src` folders (none left: the name alone).

- [ ] **Step 1: Write the failing tests** (`resources/tests.rs`), on hand-built `Vec<Proc>` + usage maps:
  - `descendants_belong_to_nearest_root`: app 100 → agent 200 (root, tab A) → `node mcp` 300 → `sh` 400; service 500
    → shell 600 (root, tab B) → `cargo` 700; app → `git` 800. Owner of 200, 300, 400 = `Tab(A)`; 600, 700 = `Tab(B)`;
    100, 500, 800 = `Fuxx`.
  - `unknown_service_shell_counts_under_fuxx`: service 500 → shell 600, no root for 600 → 600 under `Fuxx`.
  - `zombie_counts_nothing`: a `Z` child adds 0 bytes and no row.
  - `orphan_reparented_to_launchd_is_not_counted` (Review Focus 2): ppid 1, not a root → in no owner, not in total.
  - `parts_sum_to_total` (`proptest`, random trees ≤ 40 procs): Σ owners' footprint == total.0; each counted pid in
    exactly one owner's rows.
  - `cpu_from_two_reads`: 500 ms of CPU over 1 s wall → `50.0`; no `before` → `0.0`.
  - `cpu_resets_when_time_goes_back` (Review Focus 1): now 10 ns < before 900 ns → `0.0`.
  - `memory_text_formats`: `0` → `"0 MB"`, `431_000_000` → `"411 MB"`, `1_932_735_283` → `"1.8 GB"`.
  - `process_label_names`: `"node /x/y/context7-mcp/dist/index.js --stdio"` → `"node context7-mcp"`; `"/bin/zsh -l"`
    → `"zsh"`; `"node /u/lib/node_modules/@anthropic-ai/claude-code/cli.js"` → `"claude"`; `"cargo test -p fuxx"` →
    `"cargo test"`.
  - `parse_top_reads_last_sample`: the fixture → the second sample's pid/power pairs only.
  - `rusage_reads_self`: `read_usage(std::process::id())` → footprint > 1 MiB, `cpu_ns` > 0; and
    `size_of::<RusageInfoV2>() == 160` with the offsets above (`std::mem::offset_of!`).
- [ ] **Step 2: Run** `cargo test -p fuxx-term resources` — expected: FAIL (module missing).
- [ ] **Step 3: Implement** the four files. `breakdown`: children by ppid from the `ps` table; DFS from `app` and
  `service` with owner `Fuxx`, switching owner on entering a root pid; zombies skipped. CPU from `before`'s usage for
  the same pid. `energy`: `/usr/bin/top -l 2 -s 1 -stats pid,power` plus `-pid N` per pid, through
  `fuxx_base::proc::run_capped_outcome` (cap 4 s).
- [ ] **Step 4: Run** `cargo test -p fuxx-term resources` — PASS; then `scripts/gate.sh` green.
- [ ] **Step 5: Commit** `feat(resources): footprint, CPU and energy of fuxx's processes, grouped by owner (M11bb)`

### Task 2: The background service tells each session's shell pid

**Files:**
- Modify: `crates/fuxx-wire/src/daemon.rs` (`SessionInfo.pid`), `crates/fuxx-wire/src/daemon_tests.rs`
- Modify: `crates/fuxx-term/src/daemon_session.rs` (keep the child's pid at spawn; `info()` sends it)
- Modify: the other `SessionInfo { … }` literals (`crates/fuxx/src/adopt_tests.rs`, `crates/fuxx-term/src/daemon/
  tests.rs`, `crates/fuxx-term/src/terminal/daemon_tests.rs`): add `pid: None`

**Interfaces:**
- Produces: `SessionInfo { …, #[serde(default, skip_serializing_if = "Option::is_none")] pub pid: Option<u32> }`

- [ ] **Step 1: Failing tests:** `session_info_without_pid_decodes` (a `SessionInfo` encoded without the field →
  `pid == None`); `session_info_pid_round_trips` (`Some(4242)`); in `daemon/tests.rs`,
  `listed_session_has_its_shell_pid` (a started session's `List` entry has `pid == Some(p)`, `p` alive).
- [ ] **Step 2: Run** `cargo test -p fuxx-wire session_info && cargo test -p fuxx-term listed_session` — FAIL.
- [ ] **Step 3: Implement**: the field; the session keeps `child.process_id()` from `spawn_command`; `info()` sets it.
- [ ] **Step 4: Run** the two commands — PASS; `scripts/gate.sh` green.
- [ ] **Step 5: Commit** `feat(daemon): a session's entry says its shell's pid (M11bb)`

### Task 3: The app samples — roots, cadence, energy while open

**Files:**
- Move: `crates/fuxx/src/status_bar.rs` → `crates/fuxx/src/status_bar/mod.rs` and `status_bar_tests.rs` →
  `status_bar/tests.rs` with `git mv` (judged against their old size)
- Create: `crates/fuxx/src/status_bar/resources_state.rs`, `…/resources_state_tests.rs`
- Modify: `crates/fuxx/src/workspace.rs` (field `resources: Resources`, the refresh loop beside the ports' one),
  `crates/fuxx/src/workspace_daemon.rs` (keep `service_pids: HashMap<u64, u32>` by daemon session id from each
  `list()`; relist on request), `crates/fuxx/src/agent_tab/idle/mod.rs` (`agent_pid` → `pub(crate)`)

**Interfaces:**
- Consumes: Task 1's `sample`, `breakdown`, `energy`, `Roots`, `Owner`, `Breakdown`; Task 2's `SessionInfo.pid`.
- Produces:
  - `pub type TabKey = crate::layout_model::TabId;`
  - `pub enum EnergyShown { Pending, Failed, Ready(HashMap<u32, f32>) }`
  - `pub struct Resources` with `shown(&self) -> Option<&Breakdown<TabKey>>`, `sample(&self) -> Option<&Sample>`,
    `energy(&self) -> &EnergyShown`, `open(&self) -> bool`, `set_open(&mut self, open: bool)` (closing resets energy
    to `Pending`), `due(&self, now: Instant) -> bool`, `take(&mut self, sample: Sample, roots: &Roots<TabKey>)`,
    `energy_due(&self, now: Instant) -> bool`, `take_energy(&mut self, found: Option<HashMap<u32, f32>>, now:
    Instant)`, `set_for_shots(&mut self, b: Breakdown<TabKey>, energy: EnergyShown)`
  - `pub const RESOURCES_REFRESH: Duration = Duration::from_secs(5); pub const ENERGY_RETRY: Duration =
    Duration::from_secs(30);`
  - `pub fn unknown_sessions(asked: &HashSet<u64>, service_ids: &[u64], pids: &HashMap<u64, u32>) -> Vec<u64>`
  - `Workspace::resource_roots(&self, cx: &App) -> Roots<TabKey>`: app = `std::process::id()`; service = the
    connected daemon client's `pid()`; tabs = each local terminal's `working_folder().1`, each service terminal's
    `service_pids[daemon_id()]`, both by `model.terminal_tab(id)`, and each agent slot's `view.read(cx).agent_pid()`
    by its tab id.

- [ ] **Step 1: Failing tests** (`resources_state_tests.rs`): `due_every_five_seconds`; `energy_only_while_open`;
  `energy_failed_waits_thirty_seconds`; `energy_answer_after_close_is_dropped` (Review Focus 4: `set_open(false)`
  then `take_energy(Some(..))` → `Pending`); `relist_once_per_unknown_session` (Review Focus 3: an id already in
  `asked` is not returned again); `order_holds_within_ten_percent` (owners A 100 MB, B 95 MB; then B 105 MB → still
  A, B; then B 111 MB → B, A; the same rule for a tab's rows).
- [ ] **Step 2: Run** `cargo test -p fuxx resources_state` — FAIL.
- [ ] **Step 3: Implement** the state (the 10% rule in `take`, against the previous order), the loop in
  `workspace.rs` (as the ports' refresh: when `ports_seen` and `due`, `background_spawn(sample)` then `take`; when
  `open && energy_due && ports_seen`, `background_spawn(energy(pids))` then `take_energy`; one of each at a time),
  and the relist (`client.list()` off the UI thread for `unknown_sessions`, results into `service_pids`).
- [ ] **Step 4: Run** `cargo test -p fuxx resources_state` — PASS; `scripts/gate.sh` green.
- [ ] **Step 5: Commit** `feat(status-bar): sample fuxx's processes every 5 s while seen, energy while open (M11bb)`

### Task 4: The status bar's new left side

**Files:**
- Modify: `crates/fuxx/src/status_bar/mod.rs` (left side replaced; `Measured`/`Shown`/`fit_status_bar` lose the
  word, branch and folder and gain the resources' widths; whatever becomes unused removed), `status_bar/tests.rs`,
  `crates/fuxx/src/icons.rs` (`Gauge => "lucide/gauge.svg"`, already in `assets/icons/lucide/`),
  `crates/fuxx/src/ui_shots/status_bar.rs` (scene updated)

**Interfaces:**
- Consumes: Task 3's `Resources::shown`, Task 1's `memory_text`.
- Produces: `pub enum ResourcesShown { Full, MemoryOnly, IconOnly }` (a field of `Shown`); `pub fn bar_text(total:
  Option<(u64, f32)>, shown: ResourcesShown) -> Option<String>`; the left element's id `"status-resources"`;
  `Workspace::toggle_resources(&mut self, cx: &mut Context<Self>)`.

- [ ] **Step 1: Failing tests:** `bar_text_full` (`Some((1_932_735_283, 12.4))` → `"1.8 GB · 12%"`);
  `bar_text_memory_only` (→ `"1.8 GB"`); `bar_text_icon_only` (→ `None`); `no_read_yet_icon_only` (`None` total →
  `None`); `fit_drops_cpu_then_memory` (room for all / short by the CPU's width / short by both → `Full`,
  `MemoryOnly`, `IconOnly`; the right side's own order unchanged). The old word, branch and folder tests go with
  their code.
- [ ] **Step 2: Run** `cargo test -p fuxx status_bar` — FAIL.
- [ ] **Step 3: Implement** the left side (gauge 12 px in `text_dim`, the text in `TEXT` with tabular figures, `PAD`
  at the left), the fitting, `toggle_resources` (`resources.set_open(!open)`, `cx.notify()`); the `status-bar` scene
  shows a set total.
- [ ] **Step 4: Run** `cargo test -p fuxx status_bar` — PASS; `scripts/gate.sh` green (clippy finds dead code).
- [ ] **Step 5: Commit** `feat(status-bar): the left side shows fuxx's memory and CPU (M11bb)`

### Task 5: The popover — rows, go to a tab, Sleep, the foot line

**Files:**
- Create: `crates/fuxx/src/status_bar/resources_popover.rs` (render), `…/resources_rows.rs` (pure: breakdown, names,
  opened set → flat rows), `…/resources_rows_tests.rs`
- Modify: `crates/fuxx/src/agent_tab/idle/mod.rs` (+ its tests): `pub(crate) fn can_sleep_now(&self, table: &[Proc])
  -> bool` (the timer's exact rule: a pid, not paused, not asleep, `quiet(&self.busy())`, baseline known for this pid,
  `may_sleep`) and `pub(crate) fn sleep_now(&mut self, table: &[Proc], cx: &mut Context<Self>) -> bool` (calls
  `fall_asleep` only when `can_sleep_now`)
- Create: `crates/fuxx/src/ui_shots/resources.rs`; Modify: `crates/fuxx/src/ui_shots/registry.rs` (scene `resources`)

**Interfaces:**
- Consumes: Tasks 1, 3, 4.
- Produces: `pub enum PopRow { App { total: (u64, f32) }, Workspace { id: WorkspaceId, name: String, open: bool,
  total: (u64, f32) }, Tab { id: TabId, name: SharedString, open: bool, sleep: bool, total: (u64, f32), pids:
  Vec<u32> }, Process(Row), Foot }`; `pub fn pop_rows(b: &Breakdown<TabId>, model: &LayoutModel, name: impl Fn(TabId)
  -> SharedString, toggled: &HashSet<OpenKey>, browsers: bool, sleepy: &HashSet<TabId>) -> Vec<PopRow>`
  (`enum OpenKey { Workspace(WorkspaceId), Tab(TabId) }`; workspaces open unless toggled, tabs closed unless toggled
  — one set of toggled keys); `Workspace::go_to_resources_tab(&mut self, tab: TabId, window, cx) -> bool`.

- [ ] **Step 1: Failing tests:** `rows_in_order` (App first; workspaces largest first, each listing every tab even at
  0 MB, tabs largest first; a tab's processes only when opened); `workspace_toggled_hides_its_tabs`;
  `foot_only_with_a_browser_tab`; `sleep_only_for_sleepy_tabs`; `stale_tab_row_click_is_ignored` (Review Focus 5: a
  `TabId` not in the model → `go_to_resources_tab` returns false, via a pure `fn locate_tab(model, tab) ->
  Option<(WorkspaceId, PaneId)>` test); in the idle tests `can_sleep_now_false_with_a_leftover_process`,
  `can_sleep_now_false_before_baseline`, `can_sleep_now_true_when_quiet_and_own_only`.
- [ ] **Step 2: Run** `cargo test -p fuxx resources_rows && cargo test -p fuxx idle` — FAIL.
- [ ] **Step 3: Implement**: the popover anchored above `"status-resources"`, left edges aligned, max 60% of the
  window's height then scrolling, the usage popover's panel and light hover; closes on a second click, Esc or a press
  outside; a tab's name → `go_to_resources_tab` (its workspace first, `select_tab`) then closes; `▸` toggles; Sleep
  (on hover, when `sleepy`) calls `sleep_now` with the latest sample's `procs`; the Energy cell from `EnergyShown`
  (summed over the owner's pids). `sleepy` is recomputed on each sample. Scene `resources`: two workspaces, an opened
  agent tab with MCP children, energy pending and filled, the foot line, Sleep shown — × 2 themes.
- [ ] **Step 4: Run** the two commands — PASS; `scripts/gate.sh` green.
- [ ] **Step 5: Commit** `feat(status-bar): the resources popover — workspaces, tabs, processes, energy, Sleep (M11bb)`

### Task 6: Screenshots, one review, one fix wave, docs

- [ ] **Step 1:** `scripts/ui-shots.sh` (full): every scene passes; look at `status-bar` and `resources` in both
  themes.
- [ ] **Step 2:** One whole-branch review on the most capable model (`superpowers:requesting-code-review`: the
  branch's diff from `master`, this plan, the spec).
- [ ] **Step 3:** One fix pass for Critical and Important, each with a test seen to fail first; `scripts/gate.sh`.
- [ ] **Step 4:** `scripts/ui-shots.sh` again.
- [ ] **Step 5:** Docs: note 109 (checklist, Built, Review and fixes, Your check), Roadmap, Scope (the open question
  answered: Sleep only), Features, Progress Log. Commit `docs: M11bb built and reviewed`.
- [ ] **Step 6:** Your check on the real Mac (spec "Testing"), then merge to master.
