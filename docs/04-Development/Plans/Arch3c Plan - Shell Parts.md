# Arch 3c — the shell's other parts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the terminal tab, the layout model, the overlays, the right sidebar's panels and the status bar's items all
plug into `fuxx-workspace`; no shell file names one of them; nothing a user sees changes.

**Architecture:** seven tasks, each green on `scripts/gate.sh`. Tasks 1–3 finish the tabs: modules without a feature
move first, then the terminal joins the registry and `TabKind` goes, then the model moves into the crate. Tasks 4–6 each
replace one closed enum (overlays, panels, status items) with a type in the crate, generic over the host, and move its
users. Task 7 measures, reviews, fixes and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI (pinned rev, untouched), serde + serde_json (`preserve_order`),
`fuxx-base`, `fuxx-ui`, `proptest` (dev, already in the workspace).

**Spec:** `docs/superpowers/specs/2026-12-26-arch3c-shell-parts-design.md`.

## Global Constraints

- No behaviour change: no new setting, key, look, message or file format; moved tests keep their names; the test count
  only grows.
- `sessions.json` is written byte-identical (golden tests); an unknown kind reads as absent.
- Full screenshot runs show **0 look different**.
- `fuxx-workspace` lists only `fuxx-base` and `fuxx-ui` of fuxx's crates; its `model/` names no GPUI type.
- New files ≤ 800 lines with a `//!` header, tests in sibling `*_tests.rs`; `workspace.rs`, `right_sidebar.rs` and
  `status_bar/mod.rs` end smaller than they started.
- Every commit builds and passes; a move commit carries only what the move needs to compile.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. Never "ACP" in user-facing words; never run
  `fuxx` by name. A fault found on the way goes in note 115, not into the code.

## Review Focus

1. A restore whose saved ids overlap the temporary layout's must show each tab its own view — Task 2,
   `a_restore_starts_with_no_views`.
2. The background service coming back must show the live terminal, not the dead one — Task 2,
   `seating_replaces_a_view_that_changed`.
3. Closing the last terminal must end its shell at once — Task 2, `removing_a_session_drops_its_view_now`.
4. An SSH reconnect while you type in a box must not take the keyboard — Task 2, `seating_never_focuses`, and by hand.
5. Opening one overlay from another (a tab menu's Rename, the palette from a row menu) must leave only the new one, with
   the keyboard in it — Task 4, `opening_replaces_what_was_open`, and the overlay scenes.

---

### Task 1: Baseline; the modules with no feature move

**Files:**
- Move: `crates/fuxx/src/split_tree.rs`, `drag_gap.rs` (+ `_tests.rs`) → `crates/fuxx-workspace/src/model/`
- Split: `crates/fuxx/src/groups.rs` → `crates/fuxx-workspace/src/model/groups.rs` (`GroupKey`, `key`, `collapsed_keys`,
  `group_label`, `insert_index`, `Row`, `rows`) and `crates/fuxx/src/session_words.rs` (`workspace_name`, `extra_title`,
  `urgency`, `rolled_up`, `NEW_WORKSPACE_NAME`), each with its tests
- Create: `crates/fuxx-workspace/src/model/mod.rs`; Modify: its `Cargo.toml` (`fuxx-ui`), every user's `use`

**Interfaces:** Produces `fuxx_workspace::model::{split_tree, drag_gap, groups}`, items unchanged.

- [x] **Step 1:** baseline into the ledger: full `scripts/ui-shots.sh`, the test count, a touch rebuild (median of 3) of
  `workspace.rs` and `right_sidebar.rs`, files over 800 (`cargo xtask tidy`).
- [x] **Step 2:** the moves; `TabId`, `WorkspaceId` come from `fuxx_base::ids`. Run `cargo test -p fuxx-workspace model`.
  Expected: PASS, the moved tests under their old names.
- [x] **Step 3:** `scripts/gate.sh`: PASS. Commit `refactor: split tree, drag gaps and groups move to fuxx-workspace
  (Arch 3c)`.

### Task 2: The terminal tab; `TabKind` goes; the drag type

**Files:**
- Create: `crates/fuxx/src/terminal_tab_item.rs` (+ tests: `TerminalData`, `impl TabItem for TerminalView`, `register`,
  its facts), `crates/fuxx/src/terminal_layout.rs` (+ tests: the terminal rules over `Model`),
  `crates/fuxx/src/workspace_seats.rs` (+ tests), `crates/fuxx-workspace/src/drag.rs`
- Modify: `crates/fuxx-workspace/src/tab/{data,item,handle,registry,saved,views}.rs`, `layout_model.rs`, `restore.rs`,
  `adopt.rs`, `workspace.rs`, `workspace_tabs.rs`, `workspace_ssh.rs`, `workspace_daemon.rs`, `tab_bar.rs`,
  `tab_facts.rs`, `pane_tab_menu.rs`, `palette.rs`, `right_sidebar.rs`, `sidebar.rs`, `status_bar/*`, `new_tab_menu.rs`,
  the three other kinds' data files, `agent_tab/pills.rs`, `source_scan_tests.rs`, the scenes that name `TabKind`
- Delete: `crates/fuxx/src/tab_kinds.rs`

**Interfaces:**
- `TabData::save(&self, &mut SaveSink) -> Option<Fields>`; `TabData::unique(&self) -> bool` (default false).
- `TabItem::placed(&mut self, split: bool, cx: &mut Context<Self>) -> bool` (default false; `TabHandle::placed(&self,
  split, &mut App) -> bool`).
- `Kind::new(name, load, make_view, facts)` (made) and `Kind::seated(name, reads: fn(&Fields) -> bool, facts)`;
  `Kind::takes_paths(fn(&mut H, TabId, PathDrop, &mut Window, &mut Context<H>))`; `TabRegistry::reads(kind, &Fields) ->
  bool`.
- `TabViews::{seat(tab, Box<dyn TabHandle>) -> bool (false: that very view was there), clear()}`.
- `fuxx_workspace::drag::{DraggedPath { path: PathBuf, is_dir: bool }, PathDrag { paths: Vec<DraggedPath> }, PathDrop {
  Tree(Vec<DraggedPath>), External(Vec<PathBuf>) }}`.
- `Tab { id: TabId, data: Box<dyn TabData> }`; `Model::{new_workspace, split, add_tab, set_data}` take `Box<dyn TabData>`;
  `Model::to_saved(&self, &mut SaveSink)`; `Model::from_saved(&[SavedWorkspace], Option<usize>, &mut dyn FnMut(&SavedTab)
  -> Option<Box<dyn TabData>>)`; `Model::append_workspace(Box<dyn TabData>)` (at the end, the focus kept).
- `terminal_layout`: `terminal_of(&Tab) -> Option<u64>`, and with `&Model` first: `terminals`, `terminal_tab`, `rollup`,
  `shown_group_of`; with `&mut Model` first: `reconcile`, `regroup`; `from_state`, `from_old`; `SavedIndex(HashMap<u64,
  usize>)` (the sink's slot). Arguments and results as the methods have today.
- `Workspace::{seat_terminals(&mut self), remove_session(&mut self, index) -> Option<Session>}`.

- [x] **Step 1:** golden files against today's code: `left_out.json` (a terminal with no saved session between two files:
  saved without it, the shown tab still right) and `untabbed.json` (a started session in no tab: a last workspace,
  the focus where it was). Tests `golden_a_terminal_without_a_session_is_left_out`,
  `golden_an_untabbed_session_gets_a_workspace`. Expected: PASS today.
- [x] **Step 2:** crate tests, a fake seated kind beside the fake made one: `a_tab_may_save_nothing`,
  `a_unique_kind_is_shown_once`, `reads_answers_for_made_and_seated_kinds`, `seating_replaces_a_view_that_changed`,
  `seating_the_same_view_changes_nothing`, `a_cleared_map_holds_no_view`. Expected: FAIL (not defined). Build; PASS.
- [x] **Step 3:** app tests: `terminal_facts_say_what_the_bar_said` (title, tooltip with the program's own title, mark,
  scope, follow), `removing_a_session_drops_its_view_now` (a weak handle upgrades to none before any `sync`),
  `a_restore_starts_with_no_views`, `seating_never_focuses`. Where `Workspace` can't be made in a test, the rule is
  tested on `TabViews` and held in the app by a `source_scan` rule: `sessions.remove` appears only in
  `remove_session`, and `set_model` calls `tab_views.clear()`. Expected: FAIL.
- [x] **Step 4:** the terminal on the registry; its rules and the agent's out of the model, tests with them; `TabKind`,
  `TerminalFacts`, `tab_kinds.rs` gone. Run the golden tests, `cargo test -p fuxx terminal_layout`, step 3's. PASS.
- [x] **Step 5:** the drag type and `takes_paths`; `CHROME_MAY` goes from `source_scan_tests.rs`. Expected: the rule passes
  with no exception.
- [x] **Step 6:** `scripts/gate.sh`, then `scripts/ui-shots.sh --changed <task 1's commit>`: PASS, 0 look different.
  Commits: `refactor: the terminal tab on the registry; TabKind goes (Arch 3c)`, `refactor: a shell drag type for paths
  (Arch 3c)`.

### Task 3: The layout model into the crate

**Files:**
- Move: `crates/fuxx/src/layout_model.rs` (+ tests) → `crates/fuxx-workspace/src/model/`: `mod.rs` (types, reading),
  `ops.rs` (open, split, close, move, select), `order.rs` (pins, groups, display order), `saved.rs` (saved form),
  tests split alike
- Modify: every user's `use` (`crate::layout_model::` → `fuxx_workspace::model::`), `source_scan_tests.rs`

**Interfaces:** Consumes Task 2's `Model`. Produces `fuxx_workspace::model::{Model, Workspace, Pane, Tab, Opened, Closed,
TabDrop, Placed, SavedWorkspace, SavedPane, SAVED_VERSION, …}`, items unchanged.

- [x] **Step 1:** the move commit, then the split into files. Run `cargo test -p fuxx-workspace model` and the golden tests.
  Expected: PASS; moved plus kept tests equal the count before.
- [x] **Step 2:** scan rule `no_gpui_in_the_model` (no `gpui` in `fuxx-workspace/src/model/`), seen failing on a planted
  line. `scripts/gate.sh`: PASS. Commit `refactor: the layout model moves to fuxx-workspace (Arch 3c)`.

### Task 4: Overlays: one slot

**Files:**
- Create: `crates/fuxx-workspace/src/overlay/{mod.rs, slot.rs, slot_tests.rs}`
- Modify: `workspace.rs` (13 fields → `overlay: OverlaySlot<Workspace>`; `Overlay`, `close_overlays` go; root render),
  `pane_browser.rs` (`Overlays` → `open`, `new_menu`, `suggestions`), `palette.rs`, `host_picker.rs`,
  `workspace_ssh.rs`, `workspace_browser.rs`, `branch_switcher.rs`, `tab_menu.rs`, `pane_tab_menu.rs`,
  `new_tab_menu.rs`, `workspace_menu.rs`, `title_area.rs`, `help_panel.rs`, `welcome.rs`, `sidebar.rs`, `tab_bar.rs`,
  `workspace_{agent,daemon,accounts,tabs}.rs`, `usage_ping/notice.rs`, the scenes; Create `preferences_overlay.rs`,
  `rename_box.rs` (their code out of `workspace.rs`)

**Interfaces:**
- `trait Overlay<H>` as in the spec: `CLOSES_WITH_FOCUS`, `render`, `stands`, `keeps_keyboard(&self, Refocus, &Window,
  &App) -> Option<FocusHandle>`, `take_close`; `enum Refocus { Any, TabClosed }`.
- `OverlaySlot<H>`: `open<T: Overlay<H>>(T)`, `get<T>() -> Option<&T>`, `get_mut<T>() -> Option<&mut T>`, `take<T>() ->
  Option<T>`, `is<T>() -> bool`, `is_open() -> bool`, `close()`, `close_with_focus()`, `drop_fallen(&H)` through
  `stands_fn`, and `render_fn() -> Option<RenderFn<H>>`, `close_fn() -> Option<CloseFn<H>>` (copied out, then called with
  the host).

- [ ] **Step 1:** crate tests: `opening_replaces_what_was_open`, `take_gives_back_only_its_own_type`,
  `closing_with_focus_spares_the_boxes`, `an_overlay_about_something_gone_falls`, `keeps_keyboard_defaults_to_no`,
  `the_render_function_is_the_open_ones`. Expected: FAIL. Build the slot. PASS.
- [ ] **Step 2:** all 13 onto it, one at a time, building between; each opens as: `close`, build, focus, `open`. A box's
  late event compares its entity with the slot's, as today.
- [ ] **Step 3:** scan rule `the_root_render_names_no_overlay` over `Workspace::render`, `focus_active` and the session
  close; seen failing on a planted line.
- [ ] **Step 4:** `scripts/gate.sh`, `scripts/ui-shots.sh --changed <task 3's commit>`: PASS, 0 look different. Commits:
  `feat(workspace): one slot for the open overlay (Arch 3c)`, `refactor: every overlay in the slot (Arch 3c)`.

### Task 5: Panels: a list; the Files panel in its own folder

**Files:**
- Move: `crates/fuxx/src/right_sidebar.rs` → `right_sidebar/{mod.rs, follow.rs, strip.rs}`; its Files panel →
  `files_panel/{mod.rs, state.rs, rows.rs, refresh.rs, tests.rs}`; the shared sizes and header pieces → `panel_kit.rs`
- Create: `crates/fuxx-workspace/src/panel/{mod.rs, list_tests.rs}`, `crates/fuxx/src/workspace_panels.rs` (the list)
- Modify: `changes_panel.rs`, `activity_panel.rs`, `right_sidebar_agents.rs`, `commit_line.rs`, `workspace.rs`,
  `files_menu.rs`, `workspace_agent.rs`, the scenes

**Interfaces:**
- `PanelKind<H>` with the spec's fields, built by `PanelKind::new(key, label, icon, render)` and setters `shown_when`,
  `goes_stale`, `looks`, `refreshes`, `prepares`, `holds_keys`; `PanelRoom { ui: UiColors, width: f32 }`.
- `PanelList<H>`: `new(Vec<PanelKind<H>>)`, `shown(&H) -> impl Iterator<Item = &PanelKind<H>>`, `chosen(key: &str, &H) ->
  &PanelKind<H>` (the first when it isn't shown), `known(Option<&str>) -> &'static str` (the first when unknown), `all()`.
- `Workspace::{show_right_panel, open_right_panel, right_panel_works}` take a panel's key (`files_panel::KEY`, …).

- [ ] **Step 1:** the split as a pure move commit; `cargo test -p fuxx right_sidebar files_panel`: PASS.
- [ ] **Step 2:** crate tests: `a_panel_not_shown_gives_the_first`, `an_unknown_key_gives_the_first`,
  `only_the_chosen_panel_refreshes_and_every_panel_looks`, `strip_order_is_registration_order`. FAIL, build, PASS.
- [ ] **Step 3:** the four panels onto it; `Panel` goes; its tests keep their names against the list (`shown_as`, `from_key`
  cases). Scan rule `the_sidebar_frame_names_no_panel` over `right_sidebar/`, seen failing first.
- [ ] **Step 4:** `scripts/gate.sh`, `scripts/ui-shots.sh --changed <task 4's commit>`: PASS, 0 look different. Commits:
  `refactor: the Files panel in its own folder (Arch 3c)`, `refactor: the right sidebar's panels are a list (Arch 3c)`.

### Task 6: Status items: a list and one fit rule

**Files:**
- Create: `crates/fuxx-workspace/src/status/{mod.rs, fit.rs, fit_tests.rs}`, `crates/fuxx/src/status_bar/{resources_item.rs,
  usage_item.rs, ports_item.rs, update_item.rs}`
- Modify: `status_bar/mod.rs` (the bar), `status_bar/tests.rs`, `workspace.rs` (Escape), `ui_shots/status_bar.rs`

**Interfaces:**
- `Form { width: f32, gives_way: Option<u32> }`, `Side { Left, Right }`, `StatusPiece<H>` as in the spec, `StatusItem<H> {
  piece, popover: Option<Popover<H>> }`, `Popover<H> { is_open: fn(&H) -> bool, close: fn(&mut H) }`.
- `fit(pieces: &[(Side, &[Form])], gap: f32, room: f32) -> Vec<usize>`: each piece's form; a 0-wide form takes no gap; at
  least `gap` between the sides.

- [ ] **Step 1:** crate tests: `everything_fits_shows_the_widest`, `the_lowest_number_gives_way_first`,
  `a_form_without_a_number_never_goes`, `a_hidden_form_takes_no_gap`. FAIL, build, PASS.
- [ ] **Step 2:** in the app, `proptest` `fit_gives_way_as_the_old_rule` (widths 0–400 with the narrower form never wider,
  usage there or not, ports pinned or not, room 0–1600): `fit` over the four items' forms equals `fit_status_bar`.
  Expected: PASS before the bar is switched.
- [ ] **Step 3:** the four items; the bar draws the list; Escape closes the open popovers through it. Scan rule
  `the_status_bar_names_no_item`, seen failing first.
- [ ] **Step 4:** `scripts/gate.sh`, `scripts/ui-shots.sh --changed <task 5's commit>`: PASS, 0 look different. Commits:
  `feat(workspace): status items and one fit rule (Arch 3c)`, `refactor: the status bar draws a list (Arch 3c)`.

### Task 7: Measure, screenshots, review, docs

- [ ] **Step 1:** delete `fit_status_bar`, `Measured`, `Shown` and the oracle test (its fixed cases stay, against `fit`).
  Measure as in Task 1; write what a new overlay, panel and status item each need, checked against the code.
- [ ] **Step 2:** the full `scripts/ui-shots.sh`: 0 look different.
- [ ] **Step 3:** one whole-branch review on the most capable model; one fix pass, each fix with a test seen to fail first
  where one can exist; the gate and the full screenshots again.
- [ ] **Step 4:** docs: note 115, the Roadmap, the Progress Log, STRUCTURE.md, note 50's architecture rules (the overlay,
  panel and status doors). Commit `docs: Arch 3c built and reviewed`.

## Ledger
