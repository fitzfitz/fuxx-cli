# M11bo — Status popovers Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** Resources, Ports and Network say what their numbers are out of, who is behind them and what matters, as one design.

**Architecture:** the numbers are made right first, in `fuxx-term`, apart from GPUI. Then one set of drawn parts
(`status_bar/popover/`) that Resources, Ports and Network each use in turn. Motion and keys come last, over all three at once.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), libproc and Mach calls declared by hand as `rusage.rs` does. No new
dependency.

**Spec:** `docs/superpowers/specs/2026-12-29-status-popovers-design.md`. **Looks:**
`mockups/{resources,ports,network}-popover.html`; sizes not written here are read from their CSS.

**Branch:** `m11bo-status-popovers`, on master with M11bn in it, in its own worktree with its own `target/`.

## Checked first (2026-12-29, this Mac: 10 cores, 24 GB; throwaway scripts, deleted)

| Question | Answer |
|---|---|
| Can macOS tell the CPU of programs that ended? | **Yes.** A real `cargo build` used 42.0 s (`wait4`, exact). Today's way sees 3.9 s, with new processes 11.2 s, with ended ones too **41.7 s**. So the fallback words on Other apps aren't needed. |
| Where is it? | `ri_child_user_time` and `ri_child_system_time`, offsets 96 and 104 of the `rusage_info_v2` fuxx already reads. |
| A process that ended but isn't collected yet (a zombie)? | `proc_pid_rusage` still answers for it. |
| Is a process new, or only new to fuxx? | `ri_proc_start_abstime` is in `mach_absolute_time` units: compare it with that clock at the last read. |
| Memory in use, as Activity Monitor counts it? | `host_statistics64(HOST_VM_INFO64)`: (internal − purgeable + wired + compressor) × page size = 17.6 GB. `top` said 23 GB, so it isn't the same figure. To be compared with Activity Monitor on screen in Task 7. |
| How do MCP servers look? | Each is a direct child of the agent **in the agent's process group**. What a turn runs, and a Chrome that a server opened, have groups of their own. |

## Global Constraints

- 440 pt wide, at most 60% of the window's height; the list scrolls, header, gauges and foot stay.
- Colours, exactly: dark `#5b8def` `#c9871f` `#1fa08f`, fuxx `#a371f7`; light `#1a56c9` `#b8720a` `#008c78`, fuxx `#8839ef`.
  Every other workspace is grey, other apps a fainter grey.
- **100% is the whole Mac**, in the popover and the bar. Under 1%: `<1%`; nothing: `0%`. Hover: `3.9 of 10 cores (388.7% in
  Activity Monitor)`.
- Copy, exactly: `3 listening` · `13 connections` · `Reading…` · `The app and its background service` (fuxx's second line) ·
  `Mostly X` · `Mostly X and Y` · `Quiet` · `Finished` · `Asleep` · `Sleep` · `Go to tab` · `App` · `Background service` ·
  `MCP servers` · `Other apps` · `1 quiet tab` / `2 quiet tabs` · `Fold quiet tabs` · `4 quiet workspaces` · `Fold quiet
  workspaces` · `0 ports` · `1 port` · `3 ports` · `Open` · `Stop` · `Stopping…` · `Force Stop` · `Part of Claude` · `No ports
  are listening` · `Start a dev server in any tab and it shows up here, ready to open.` · `No connection now` · `nothing now`
  · `2 open` · `closed` · `Closed tabs` · `Nothing sent or received yet` · `Counted since fuxx opened, without web pages in
  browser tabs.` · `Web pages in browser tabs run in macOS's own processes, so they count as other apps.`
- Quiet tab: Resources under 1% of the Mac and under 100 MB; Network no connection now and under 1 MB in all. Quiet workspace:
  every tab quiet; Network no connection now and under 5 MB in all.
- The 5 s read is the only clock. Nothing is read while the window is hidden. A read redraws the status bar alone
  (`resources-redraw`). fuxx's CPU at rest must not go up.
- M11bc's rules for Open and Stop, and M11ba's for Sleep, don't change: their tests stay as they are.
- Names of agents and their addresses come from the provider's files. No "ACP" in user-facing words. Never run `fuxx` by name.
- Files ≤ 800 lines with a `//!` header and "Must not", tests in sibling `*_tests.rs`. `ui_shots/status_bar.rs` doesn't grow.
- Test and scene data are made up: no real project, person or host of anybody's.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name.

## Review Focus

1. The background service is found late, or a program moves into fuxx's tree with hours of CPU behind it: no spike, it counts from
   that read on — Task 1, `an_old_process_new_to_fuxx_is_only_a_base`.
2. A process leaves fuxx's tree but goes on (a server that detaches itself): nobody's time drops for it — Task 1,
   `one_that_moved_away_takes_nothing_back`.
3. A tab that hovers around 1%, or around 100 MB: it doesn't hop in and out of "2 quiet tabs" at every read — Task 2,
   `quiet_needs_ten_percent_under`.
4. One `nettop` fails: the next read comes over 10 s after the last good one, and the two minutes of bars stay — Task 5,
   `a_failed_read_keeps_the_bars`.
5. A tab or workspace closes while the popover is open, or under the keyboard's cursor: no colour moves, no crash, the cursor
   goes to the nearest row — Task 3, `a_closed_workspace_frees_no_colour_while_open`; Task 6, `the_cursor_survives_its_row`.

## Files

```
crates/fuxx-term/src/resources/
  spent.rs      CPU time between two reads: running, new and ended processes
  mac.rs        the Mac's own CPU time and memory in use
  programs.rs   a program's name, and processes as programs
  (energy.rs, fixtures/top.txt: deleted)
crates/fuxx-term/src/network/
  history.rs    the last 24 reads, per owner
crates/fuxx-agent/src/providers/
  addresses.rs  address ranges with a name; claude/addresses.rs holds Anthropic's
crates/fuxx-ui/src/components/fold_group.rs   gives out `fold_room`, its sliding part
crates/fuxx-workspace/src/status/
  cells.rs      a gauge's step, its fill, a row's cells
  spaces.rs     which workspaces have a colour
  order.rs      `steady` (moved here), and what counts as quiet
crates/fuxx/src/status_bar/popover/
  mod.rs        the door;  state.rs  folded, opened, sorting, colours, pointed at
  frame.rs      panel, header, scrolling list, foot, empty state
  gauge.rs      a gauge's head and its cells;  bars.rs  Network's bars
  rows.rs       the title that folds, a tab's row, the quiet line, a small row
  keys.rs       the keyboard's cursor
```

`resources_popover.rs`, `network_popover.rs` and `ports_popover.rs` keep only what is their own.

---

### Task 1: The right numbers, and Energy goes

**Files:** Create `resources/{spent,mac}.rs` (+ `spent_tests.rs`, `mac_tests.rs`). Delete `resources/energy.rs` and its
fixture. Modify `resources/{mod,rusage,tree,tests}.rs`,
`status_bar/{resources_state,resources_watch,resources_rows,resources_popover,resources_item}.rs` and their tests,
`ui_shots/{resources,network,status_bar}.rs`.

**Interfaces (Produces):**

```rust
pub struct Usage { pub footprint: u64, pub cpu_ns: u64, pub children_ns: u64, pub started: u64 }
pub struct Sample { pub at: Instant, pub mark: u64 /* mach_absolute_time */, pub procs: Vec<Proc>, pub usage: HashMap<u32, Usage>,
    pub elsewhere: HashSet<u32> /* in `known`, out of fuxx's tree now, still running */, pub mac: Option<MacRead> }
/// `known`: the last sample's pids and their starts.
pub fn sample(app: u32, service: Option<u32>, known: &HashMap<u32, u64>) -> Option<Sample>;
// spent.rs: CPU ns each process of `now` answers for since `before`: its own, and that of ended ones it had started.
pub(super) struct Spent { pub own: u64, pub ended: u64 }
pub(super) fn spent(now: &Sample, before: &Sample) -> HashMap<u32, Spent>;
pub struct Row { pub pid: u32, pub name: String, pub footprint: u64, pub cpu: f32 /* both parts */, pub ended: f32 /* of it, ended programs' */ }
// mac.rs
pub struct MacRead { pub cores: u32, pub ticks: [u32; 4] /* user, system, idle, nice */, pub memory_used: u64, pub memory_total: u64 }
pub fn read_mac() -> Option<MacRead>;
/// What the whole Mac uses: `cpu` in % of one core, as `Cost`.
pub struct MacUse { pub cores: u32, pub cpu: f32, pub memory_used: u64, pub memory_total: u64 }
pub fn mac_use(now: &MacRead, before: &MacRead) -> MacUse;
pub struct Breakdown<T> { pub total: Cost, pub owners: Vec<OwnerCost<T>>, pub mac: Option<MacUse> }
impl<T> Breakdown<T> { pub fn other_apps(&self) -> Option<Cost>; }   // the Mac's less fuxx's, never below zero
pub fn cpu_text(cpu: f32, cores: u32) -> String;                     // "72%", "<1%", "0%"
```

- [x] **Step 1: Failing tests, `spent`,** on made-up samples: `a_new_process_counts_all_its_time` (started after
  `before.mark`); `an_old_process_new_to_fuxx_is_only_a_base` (its children's time too);
  `an_ended_one_counts_through_its_parent` (last seen at 2 s, the parent's children +5 s: the parent answers for 3 s, 5 s in
  all with what was counted before); `one_that_came_and_went_between_reads`; `a_parent_that_ended_too` (its time and its
  children's come off the nearest one still running); `a_zombie_keeps_its_time` until its parent has it;
  `one_that_moved_away_takes_nothing_back`; `a_reused_pid_is_another_process`. A `proptest` over random trees that start, end
  and collect: the sum of `spent` over all reads equals the CPU time handed out, never more.
- [x] **Step 2: Failing tests, the Mac:** `mac_use` from ticks 1000 apart on 10 cores with 280 idle → 720.0; `ticks_wrap` (a
  counter past `u32::MAX`); `other_apps_is_never_negative`; `read_mac` on this Mac gives cores = `available_parallelism`, 0 <
  used ≤ total; `check_layout` also pins offsets 96 and 104. `cpu_text`: 720.0/10 → `72%`, 4.0/10 → `<1%`, 0.0 → `0%`, 9.96/10
  → `1%`.
- [x] **Step 3: Failing test, real processes:** a shell that runs a busy loop in a child, waits for it, and stays: from two
  `sample`s around it `breakdown` counts within 10% of what `getrusage` says for it.
- [x] **Step 4: Run** `cargo test -p fuxx-term resources` → FAIL.
- [x] **Step 5: Implement.** An ended process's last `cpu_ns + children_ns` comes off its nearest running ancestor's growth in
  `children_ns`, floored at 0. The ended time is in that ancestor's `Row.cpu`, so rows still add up to their owner *(my call:
  a finished `rustc` never seen has no name to give; `cargo` answers for it, and the hover says "with programs it ran that
  have ended")*.
- [x] **Step 6: The state.** The first read of all is a base like a stale one, the next comes `AFTER_BASE` later *(my call:
  else the gauge would say 0% for 5 s)*. The bar's words become `12.1 GB · 72%` through `cpu_text`.
- [x] **Step 7: Take Energy out:** the column, `EnergyShown`, `energy_due`/`ask_energy`/`take_energy`, `ENERGY_RETRY`,
  `TOP_CAP`, their tests and what `resources-energy` left in the scenes. `grep -rin energy crates` finds nothing.
- [x] **Step 8: Run** `cargo test -p fuxx-term resources` and `cargo test -p fuxx status_bar` → PASS. **Step 9: Gate, commit**
  `feat: fuxx's CPU out of the whole Mac, short programs too (M11bo)`.

### Task 2: What the popovers say, worked out

**Files:** Create `resources/programs.rs`, `fuxx-workspace/src/status/{cells,spaces,order}.rs`, each with its tests. Modify
`resources/mod.rs`, `fuxx-workspace/src/status/mod.rs`, `resources_state.rs` (`steady` moves out).

**Interfaces (Produces):**

```rust
// programs.rs
pub struct Program { pub name: String, pub count: usize, pub cost: Cost, pub processes: Vec<(u32, String)> /* pid, process_label */,
    pub ended: bool /* some of its CPU is programs' it ran that have ended */ }
pub fn program_label(args: &str) -> String;
pub fn programs(rows: &[Row], procs: &[Proc]) -> Vec<Program>;                       // largest CPU first; the caller sorts for its view
pub fn fuxx_programs(rows: &[Row], procs: &[Proc], service: Option<u32>) -> Vec<Program>;   // "App", "Background service"
// cells.rs
pub fn memory_step(total: u64) -> u64;                                               // bytes a cell stands for
pub struct Gauge { pub cells: usize, pub step: f64 }
/// Each cell's parts from the left, as (which of `parts`, share of the cell). Stops at the last cell.
pub fn fill(gauge: &Gauge, parts: &[f64]) -> Vec<Vec<(usize, f32)>>;
pub fn row_cells(value: f64, step: f64) -> Vec<f32>;                                 // each 0..=1, at most 12
// spaces.rs
pub struct Spaces<K>([Option<K>; 3]);
pub fn assign<K: Copy + Eq>(prev: &Spaces<K>, ranked: &[K]) -> Spaces<K>;            // ranked: most CPU, then memory
impl<K: Copy + Eq> Spaces<K> { pub fn of(&self, k: K) -> Option<usize>; }
// order.rs
pub fn steady<T, K: PartialEq>(prev: &[K], items: &mut [T], key: impl Fn(&T) -> K, size: impl Fn(&T) -> f64);
/// Every (value, limit) under its limit; one not quiet before only at 10% under it.
pub fn quiet(was: bool, values: &[(f64, f64)]) -> bool;
```

- [x] **Step 1: Failing tests, names.** `rustc --crate-name x` → `rustc`; `node /p/node_modules/.bin/next dev` → `next dev`;
  `node /p/node_modules/.bin/tsc --watch` → `tsc --watch`; `python3 -m http.server 8080` → `python http.server`; `/bin/zsh -l`
  → `zsh`; `cargo test -p x` → `cargo test`; `clang a.o` → `clang`; `npm exec @scope/some-mcp@latest --key v` → `some-mcp`,
  with nothing of `--key v`; `/Applications/Google Chrome.app/…/Google Chrome Helper.app/…` → `Google Chrome`; a `Python.app`
  inside a `.framework` → the script's name.
- [x] **Step 2: Failing tests, groups.** Three `rustc` → one, `count` 3, costs summed; `npx_gives_way_to_what_it_runs` (its
  cost goes with it); five servers under `claude` in its process group, each `npm exec` + `node` → `MCP servers`, `count`
  **5**; what a turn started (a group of its own) isn't one; a Chrome opened by a server is `Google Chrome`; the programs'
  costs add up to the rows'.
- [x] **Step 3: Failing tests, the rest.** `memory_step`: 8, 24, 32 GB → 1 GB; 36, 64 → 2; 96, 128 → 4; 192, 256 → 8; 512 → 16
  *(my call: the spec stops at 8, but no more than 32 cells wins)*. `fill`: 7.2 of 10 with parts 3.9/2.1/0.4/0.8 → 8 cells
  touched, shares right; more than full stops at the last cell. `row_cells`: 3.89 → 4 cells, the last 0.89; 3.05 → 3; 0.09 →
  none; 40 → 12. `assign`: one that still belongs keeps its place, a new one takes the free one, a fourth has none.
  `quiet_needs_ten_percent_under`. A `proptest`: `fill`'s shares sum to `min(sum(parts), cells × step)`.
- [x] **Step 4: Run** `cargo test -p fuxx-term programs` and `cargo test -p fuxx-workspace status` → FAIL.
- [x] **Step 5: Implement.** How a program is recognised, in this order:
  1. An MCP server: a direct child of a known agent, in the agent's process group, other than `caffeinate`; with all below it
     in that group.
  2. A macOS app: the first `X.app/Contents/` in the program's path, unless a `.framework/` stands before it.
  3. A runner (`npm exec`, `npx`, `pnpm exec`, `bunx`) with a child: that child's program. With none: the package's name.
  4. An interpreter (`node`, `bun`, `deno`, `python*`, `ruby`) with a script or `-m`: the script's telling part.
  5. Else the program's name. For 4 and 5 the next word joins in when it is a plain subcommand (`[a-z][a-z:-]*`, up to 12
     letters) or `--watch`.

  Same name, same program. `process_label` stays for hovers.
- [x] **Step 6: Run** → PASS. **Step 7: Gate, commit** `feat: programs, cells, colours and order for the popovers (M11bo)`.

### Task 3: The shared parts, and Resources

**Files:** Create `status_bar/popover/{mod,state,frame,gauge,rows}.rs` (+ `state_tests.rs`). Modify
`fuxx-ui/src/theme/{colors,chrome}.rs` and its snapshot, `fold_group.rs`,
`status_bar/{mod,resources_state,resources_rows,resources_popover,resources_watch}.rs` and tests,
`ui_shots/{resources,registry}.rs`.

**Interfaces:** Consumes Tasks 1 and 2. Produces:

```rust
// fuxx-ui: UiColors gains
pub struct SpaceColors { pub three: [Rgb; 3], pub fuxx: Rgb, pub grey: Rgb, pub other: Rgb, pub empty: Rgb }   // `spaces`
pub fn fold_room(id: impl Into<ElementId>, open: bool, turned: Option<u64>, height: f32, rows: Vec<AnyElement>) -> Option<AnyElement>;
// popover/state.rs
pub(crate) enum Fold { Fuxx, Workspace(WorkspaceId), Tab(TabId), QuietTabs(WorkspaceId), QuietWorkspaces }   // was OpenKey
pub(crate) struct Folds { toggled: HashSet<Fold>, turned: HashMap<Fold, u64> }      // `is_open`, `toggle`; workspaces start open
pub(crate) enum Sort { First, Second }                                              // CPU | Memory, Sent | Received
pub(crate) struct Shades { spaces: Spaces<WorkspaceId>, pointed: Option<WorkspaceId>, fresh: bool }
// popover/{frame,gauge,rows}.rs
pub(super) fn frame(f: Frame, ui: UiColors, window_h: f32) -> Stateful<Div>;         // Frame { id, header, gauges, list, foot }
pub(super) fn cells(gauge: &Gauge, parts: &[Part], pointed: Option<usize>, ui: &UiColors) -> Div;   // Part { color, value, name }
pub(super) fn title(t: Title, ui: UiColors, ..) -> Stateful<Div>;                    // Title { fold, color, name, open, turned, end }
pub(super) fn tab_row(t: TabRow, ui: UiColors, ..) -> Stateful<Div>;                 // TabRow { tab, tile, name, second, meter, figures, sleep, open }
pub(super) fn quiet_line(text: String, fold: Fold, end: Option<AnyElement>, ui: UiColors, ..) -> Stateful<Div>;
```

- [x] **Step 1: Failing tests, state and rows.** `three_get_a_colour_when_a_popover_opens` and only then (CPU in whole % of
  the Mac, then memory); opened before the first read: at that read; `a_closed_workspace_frees_no_colour_while_open`; the same
  colours in Network and Ports; each view keeps its own sorting; a new sorting starts from largest first, then `steady`; fuxx
  is last. Rows: 2 quiet tabs → one line, and open → the tabs and `Fold quiet tabs`; one quiet workspace keeps its title, two
  make a line with their sums; a `sleepy` tab is never quiet; second lines: `Asleep` before `Finished` before `Quiet` before
  `Mostly …`; the second program only from a quarter of the first. Sorted by memory, a tab under 1% CPU says `Mostly …` (the
  mockup's).
- [x] **Step 2: Failing test, colours:** on every theme the three, fuxx's and the grey are ≥ 3:1 on the panel; other apps' and
  the empty cell's differ from each other and from the panel by ≥ 1.2.
- [x] **Step 3: Run** `cargo test -p fuxx status_bar` and `cargo test -p fuxx-ui theme` → FAIL.
- [x] **Step 4: Implement the state and rows,** then the parts, drawn to the mockup: header 38, gauge figure 24 pt, cells 26
  high (gap 3, 2 above 14 cells), title 32, tab row 44, tile 28, small row 26. `fold_group` uses `fold_room` itself and its
  pictures don't change.
- [x] **Step 5: Resources' own.** Two gauges; a click sorts. Pointing at a title or a tab's row dims the other parts in the
  gauges to 30%. **Go to tab** stands in the cells' place while the pointer is on the row; figures and Sleep don't move.
  Hovers: a CPU figure, a gauge's part (its name), a program (its processes and ids). A folded title carries figures and
  cells, a single tab's open title none. The foot only while a browser tab is open.
- [x] **Step 6: Scenes,** both themes, 3 workspaces with colours, one grey, two quiet: `resources`, `resources-tab` (a tab
  opened, `rustc ×3`, `MCP servers ×5`), `resources-folded`, `resources-memory`, `resources-still` (nothing busy),
  `resources-pointed` (Go to tab, the others dim). `resources-redraw` stays. Look at each beside the mockup.
- [x] **Step 7: Run** the tests and these scenes, and `worktrees-*` for the fold → PASS. **Step 8: Gate, commit** `feat:
  Resources redrawn (M11bo)`.

### Task 4: Ports, on the left and always there

**Files:** Modify `status_bar/{mod,ports_item,ports_rows,ports_state,ports_popover,ports_watch}.rs`, their tests and
`tests.rs`, `popover/frame.rs` (the empty state), `ui_shots/{ports,status_bar,registry}.rs`.

**Interfaces:** Consumes `frame`, `title`, `Folds`, `Shades`, `program_label`. Produces:

```rust
pub(crate) fn chip_text(count: Option<usize>) -> Option<String>;       // None: not read yet, the icon alone
impl Ports { pub(crate) fn rows(&self) -> Option<&[PortRow]>; }        // None until the first read; `folds: Folds` of its own
pub(crate) struct PortGroup { pub workspace: Option<WorkspaceId> /* none: fuxx */, pub rows: Vec<PortRow> }
pub(crate) fn port_groups(rows: &[PortRow], model: &Model) -> Vec<PortGroup>;   // the sidebar's order, fuxx last, ports by number
pub(super) fn empty(art: AnyElement, title: &'static str, line: Option<&'static str>, ui: UiColors) -> Div;
```

- [x] **Step 1: Failing tests.** `chip_text`: None → none, 0/1/3 → `0 ports`/`1 port`/`3 ports`; the first `lsof` failing
  keeps it at None, a later one keeps the last rows; `ports_never_leave_the_bar` (at every width from 0 up its form is at
  least icon and number); it is second on the left; the order of giving way for the rest is as today; `port_groups` by number,
  a port whose tab just closed goes with fuxx. Labels go through `program_label` (`python http.server`).
- [x] **Step 2: Run** `cargo test -p fuxx status_bar` → FAIL.
- [x] **Step 3: Implement.** `Side::Left`, second in `ITEMS`; forms `until(20, full)`, `stays(count)`; `Anchor::BottomLeft`;
  the module's header says so.
- [x] **Step 4: Draw it** to the mockup: row 46, socket 56 × 32 with four pins (3 × 5) under the number in the workspace's
  colour, the program, under it the tab with its logo (a click goes there); Open with a border, Stop quiet, the last button's
  place 98 wide. `Stopping…` with the pins blinking (still with Reduce Motion); Force Stop in `menu_danger`. `Part of Claude`,
  its hover `Stopping it would break the agent`. A folded title says its ports, `3000, 5173`. Empty: the unplugged cable as an
  SVG in the kit's icons.
- [x] **Step 5: Scenes:** `ports` (both), `ports-empty` (both), `ports-folded`, `ports-stopping` (Stopping… and Force Stop),
  `ports-count`, `ports-open`; `status-bar-ports` shows `0 ports`, `status-bar-narrow` the icon and `3`. Look at each beside
  the mockup.
- [x] **Step 6: Run** the tests, with `ports_stop_tests` and M11bc's Stop tests untouched, and the scenes → PASS. **Step 7:
  Gate, commit** `feat: Ports redrawn, on the left and always there (M11bo)`.

### Task 5: Network, and what moves now

**Files:** Create `network/history.rs`, `providers/addresses.rs`, `providers/claude/addresses.rs`, `popover/bars.rs`, each
with tests. Modify `network/{mod,ledger}.rs`, `status_bar/network_{state,rows,watch,popover}.rs` and tests,
`ui_shots/{network,registry}.rs`.

**Interfaces (Produces):**

```rust
// history.rs
pub const READS: usize = 24;
pub struct Read<T> { pub secs: f32, pub moved: HashMap<Owner<T>, Traffic>, pub closed: Traffic }
impl<T> Ledger<T> {
    pub fn missed(&mut self, now: Instant);                       // a read that failed: no bar, and no gap
    pub fn close(&mut self, keep: impl Fn(&Owner<T>) -> bool);    // was `retain`: totals and bars go to `closed`, hosts are forgotten
    pub fn reads(&self) -> &VecDeque<Read<T>>;
    pub fn closed(&self) -> Traffic;
    pub fn total(&self) -> Traffic;                               // every owner and the closed ones
}
pub fn rate_text(bytes_per_sec: f64) -> String;                   // "2.1 MB/s", "340 KB/s", "nothing now" under 1 KB/s
// providers/addresses.rs
pub struct AddressRange { pub base: IpAddr, pub bits: u8 }
pub fn address_name(ip: IpAddr) -> Option<&'static str>;          // asks each provider's list
// network_rows.rs
pub(crate) struct HostRow { pub name: String, pub addresses: Vec<IpAddr>, pub line: NetLine }
```

- [x] **Step 1: Failing tests, bars.** The first read is a base, no bar; a bar is what moved ÷ the seconds since the last good
  read; the 25th pushes out the first; `a_gap_starts_the_bars_over` (over 10 s since the last read or try) while totals go on;
  `a_failed_read_keeps_the_bars`; `a_closed_tab_stays_in_the_total` with its bars under `closed`; a total never goes down over
  random reads and closings (`proptest`).
- [x] **Step 2: Failing tests, names.** First and last address of `160.79.104.0/23`, `153.61.224.0/22`, `2607:6bc0::/48` →
  `Anthropic`, the ones just outside → none; `::ffff:160.79.104.10` too; no name is looked up for them; two of its addresses
  and one reverse name → two rows, the first summed. `bytes_text`: 99.9 MB → `99.9 MB`, 100 MB → `100 MB`, 949.4 MB → `949
  MB`, 1 GB → `1.0 GB`.
- [x] **Step 3: Failing tests, rows.** Second line: names of hosts connected now, largest first by the sorting, else `No
  connection now`; quiet tab and workspace limits (a workspace at 5 MB isn't); `Closed tabs` above fuxx only once there are
  any; **the rows add up to the gauges**; `2 open`, `closed`; empty when there is no total and no connection.
- [x] **Step 4: Run** `cargo test -p fuxx-term network`, `cargo test -p fuxx-agent addresses`, `cargo test -p fuxx
  status_bar::network` → FAIL.
- [x] **Step 5: Implement,** then draw it to the mockup: gauges the same size as Resources' (switching moves nothing), 24 bars
  34 high, stacked by workspace, each gauge on its own scale; rows with 12 small bars 18 high on one shared scale, none where
  nothing moved; heads Sent and Received; addresses on hover; the foot, its hover `A connection shorter than 5 seconds can be
  missed, and connections to this Mac itself aren't counted.` Empty: a Mac, a globe, nothing between them.
- [x] **Step 6: Scenes:** `resources-network` (both), `resources-network-tab`, `resources-network-folded`,
  `resources-network-received`, `resources-network-still`, `resources-network-empty` (both). Look at each beside the mockup.
- [x] **Step 7: Run** → PASS. **Step 8: Gate, commit** `feat: Network redrawn, with what moves now (M11bo)`.

### Task 6: Motion and the keyboard

**Files:** Create `popover/keys.rs` (+ `keys_tests.rs`). Modify `popover/{mod,state,gauge,bars,rows}.rs`, the three popovers,
`status_bar/mod.rs`, `ui_shots/{resources,registry}.rs`.

**Interfaces (Produces):**

```rust
pub(crate) enum Spot { Sort(Sort), Fold(Fold), Port(u16) }      // what the cursor can stand on, in drawn order
pub(crate) enum Does { Move(i32), Press, Open(bool), GoToTab, Close }
pub(crate) fn does(keystroke: &Keystroke) -> Option<Does>;      // ↑ ↓, ↩ and space, → and ←, ⌘↩, esc
pub(crate) fn settle(cursor: Option<Spot>, before: &[Spot], now: &[Spot]) -> Option<Spot>;
```

- [x] **Step 1: Failing tests.** `the_cursor_survives_its_row` (its tab closed: the next row, else the one before; all gone:
  none); ↓ at the end stays; ← on an opened tab closes it, on a closed one goes to its title; `⌘↩` on a tab goes to it, on a
  title does nothing; every `Fold` drawn is a `Spot`.
- [x] **Step 2: Run** `cargo test -p fuxx status_bar::popover` → FAIL.
- [x] **Step 3: Keys.** An open popover takes the keyboard and gives it back when it closes, as New agent's menu does, through
  `list::step` with `CLAMP`. The row under the cursor looks pointed at (Go to tab in place) and scrolls into view.
- [x] **Step 4: Motion.** Cells rise once per opening (0.5 s, 14 ms apart, only while `Shades::fresh`), not on switching views
  or on a read. Folds slide through `fold_room`. Network's bars glide to a new read in 0.5 s. All through `with_animation`,
  which stands still with Reduce Motion or `animations` off.
- [x] **Step 5: Scenes:** `resources-keys` (the cursor on a tab); one that counts frames: a popover open and settled asks for
  none until the next read, a closed one never does; with `animations` off the first frame is the last.
- [x] **Step 6: Run** → PASS. **Step 7: Gate, commit** `feat: the popovers move, and take the keyboard (M11bo)`.

### Task 7: In the real app, and closing

> Done the light way you chose: idle runs of 2 minutes, one review, one fix pass. Memory against Activity Monitor is on your list.

- [x] **Step 1: Cost.** A hidden dev build with its own home folder, two shells, popovers closed: its CPU time over 5 minutes,
  master's build and this one, three times each in turn. Not higher, or it is found and fixed.
- [x] **Step 2: Against the truth.** In that build a real `cargo build` in a tab: fuxx's CPU, averaged over the build, against
  `/usr/bin/time -l` and against `top` for the same processes over a minute (within 10 points of 100). Other apps with another
  program busy. Memory in use against Activity Monitor is on your list.
- [x] **Step 3: By hand there:** a dev server started, opened, stopped, one that needs Force Stop; a tab closed with its
  popover open; `nettop` with a real agent (Claude on Haiku), Anthropic by name.
- [x] **Step 4:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model, given this plan's Review
  Focus; one fix wave; the full screenshot run again.
- [x] **Step 5: Docs.** Note 125 (what was built, what was seen, "Your check": the spec's last list), Roadmap, Scope ("Built
  …"), [[11 - Features]], `STRUCTURE.md`, Plan Tracker, Progress Log; notes 109–111 point here. Pictures, sessions and
  throwaway projects deleted.
- [x] **Step 6: Gate, commit** `docs: M11bo built`. Merge and push on your word.
