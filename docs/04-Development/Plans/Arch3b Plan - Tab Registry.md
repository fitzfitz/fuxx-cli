# Arch 3b — the shell's tab registry (`fuxx-workspace`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the four tab kinds (terminal, browser, file, agent) sit behind one `TabItem` trait and one registry in the
new layer-2 crate `fuxx-workspace`; `TabKind` and the four tab maps are gone; nothing a user sees changes.

**Architecture:** six tasks, each ending green on `scripts/gate.sh`. Task 1 records the baseline and makes the crate
with the `Setting` trait and its registry. Task 2 builds the tab module (trait, handle, slots, facts, saved form,
registry) with byte-identical `sessions.json` golden tests, puts the shell's generic questions on it and moves the file
tab. Tasks 3–5 move the browser, agent and terminal tabs; Task 5 removes `TabKind`, moves the layout model into the
crate and adds the scan rules. Task 6 measures, reviews, fixes and writes the docs. During Tasks 2–4 `TabKind` keeps
the not-yet-moved kinds and gains one transitional variant, `TabKind::Item(&'static str)`, for moved ones.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI (pinned rev, untouched: `AnyView`, `Entity::downcast`,
`cx.subscribe`), serde + serde_json (`preserve_order` already on by feature unification), `fuxx-base`, `fuxx-ui`,
`fuxx-wire` (`Status`).

**Spec:** `docs/superpowers/specs/2026-12-25-arch3b-tab-registry-design.md` (parent:
`docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md`, phase 3).

## Global Constraints

- No behaviour change: no new setting, key, look or file format; moved tests keep their names; the test count only grows.
- `sessions.json` is written byte-identical (golden tests, Task 2); a file with a kind this build doesn't know reads as
  absent, as today.
- The screenshot run shows **0 look different** against `tests/ui-shots-ref/` (refreshed at Arch 3a's merge).
- `fuxx-workspace` depends on `fuxx-base`, `fuxx-ui`, `fuxx-wire`, `gpui`, `serde`, `serde_json` only; it names no tab
  kind, no app type, no `fuxx-term`/`fuxx-agent`/`fuxx-git` type.
- The chrome never reads a tab view during render: it asks the registry for each tab's facts, which each kind answers
  from the state it reads today (spec "The tab's data and the tab trait").
- New crate: `version.workspace = true`, the `[lints]` table of note 50 rule 12, `//!` header on every file, tests in
  sibling `*_tests.rs`, no new file over 800 lines; an existing file grows ≤ 50 lines in the milestone.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name.
- Never "ACP" in user-facing words; never run `fuxx` by name; scratch via `fuxx_base::test_temp`.
- Build timings recorded, not a bar; a feature file's touch rebuild > 25% slower is a finding to explain.

## Review Focus

1. A tab saved before its view was ever made (restored into a workspace you never opened, or opened by a script
   without a window) must keep every saved field — pinned by Task 2's `a_never_drawn_tab_saves_its_data_unchanged`.
2. A terminal or agent tab whose status changes while another pane is focused must show the new mark, tooltip and
   close-confirm text at once — pinned by Task 4's
   `agent_status_change_shows_in_facts`, Task 5's `terminal_status_change_shows_in_facts`.
3. A closed browser tab must keep its pages alive until the browser code lets them go (reopen, the daemon reset) —
   pinned by Task 3's `keep_alive_close_keeps_the_view_until_released`.
4. A restore where a terminal's session didn't come back, or a started session no tab shows, must repair exactly as
   today (the moved `reconcile` / `from_saved` tests, Task 5, same names).
5. A file with every kind and every optional field (preview on, side by side, an agent's classic terminal and account,
   a version-1 file) must save byte for byte as before — pinned by Task 2's `golden_sessions_round_trip_*`.

---

### Task 1: Baseline, the crate, `Setting`

**Files:**
- Create: `crates/fuxx-workspace/Cargo.toml`, `crates/fuxx-workspace/src/lib.rs`, `src/settings.rs`,
  `src/settings_tests.rs`
- Create: `crates/fuxx-base/src/setting.rs`, `setting_tests.rs`; Modify: `crates/fuxx-base/src/lib.rs`,
  `crates/fuxx-base/src/config.rs` (`pub use crate::setting::Setting;`)
- Modify: `crates/fuxx-ui/src/settings.rs` (export the install rule), the kit's four settings (festive, cursor,
  motion, sounds) implement `Setting`
- Modify: root `Cargo.toml` (`[workspace.dependencies] fuxx-workspace`), `deny.toml` (`wrappers` += `fuxx-workspace`),
  `crates/fuxx/Cargo.toml`, `crates/fuxx/src/appearance.rs` (load through the registry)

**Interfaces:**
- Produces: `fuxx_base::config::Setting { const KEYS: &'static [&'static str]; fn from_entries(entries: &[Entry]) ->
  (Self, Vec<String>); }` (`Sized + PartialEq + 'static`).
- Produces: `fuxx_ui::settings::set_changed<G: Global + PartialEq>(cx: &mut App, value: G) -> bool` made public (it
  exists, private) as the one install rule.
- Produces: `fuxx_workspace::settings::{register::<S: Setting + Global>(cx: &mut App), load(entries: &[Entry], cx:
  &mut App) -> Vec<String>}`: `load` parses every registered setting in registration order, installs each with
  `set_changed`, and calls `cx.refresh_windows()` once if any changed.

- [ ] **Step 1:** baseline: `scripts/ui-shots.sh` on the branch's first commit. Expected: 0 look different. Measure the
  test count, a touch rebuild (median of 3) of `crates/fuxx/src/workspace.rs` and `crates/fuxx/src/file_tab/mod.rs`,
  and files over 800 (`cargo xtask tidy`); write them into the ledger.
- [ ] **Step 2:** tests first: `setting_tests.rs` `a_setting_reads_its_keys` (a fake two-key setting: last valid entry
  wins, a bad value warns and keeps the default); `settings_tests.rs` `load_installs_every_registered_setting`,
  `load_keeps_registration_order_for_warnings`, `load_is_quiet_when_nothing_changed` (no window refresh counted).
  Run `cargo test -p fuxx-base setting` and `cargo test -p fuxx-workspace`. Expected: FAIL (nothing defined).
- [ ] **Step 3:** the crate (Cargo.toml as Arch 3a's `fuxx-ui`: lints table, `version.workspace`), the trait, the
  registry; the kit's four settings implement `Setting` (their existing `from_entries` bodies); `appearance::load`
  installs them through `fuxx_workspace::settings::load` instead of `KitPrefs`' four parts. Warnings: the same lines in
  the same order (the existing `appearance` tests pin it). Run the step-2 tests. Expected: PASS.
- [ ] **Step 4:** `scripts/gate.sh`. Expected: PASS. Commit `feat(workspace): the fuxx-workspace crate and the Setting
  trait (Arch 3b)`.

### Task 2: The tab module, the saved form, the file tab

**Files:**
- Create: `crates/fuxx-workspace/src/tab/{mod.rs, item.rs, handle.rs, slots.rs, facts.rs, saved.rs, registry.rs}` with
  `*_tests.rs` siblings
- Create: `crates/fuxx/src/file_tab/tab_item.rs` (`impl TabItem for FileTab`, the file kind's `init`, its facts
  builder, its saved struct), `crates/fuxx/src/tab_kinds.rs` (each not-yet-moved kind's saved struct and the
  transitional conversions; deleted in Task 5), `crates/fuxx/src/golden_sessions_tests.rs` + fixtures under
  `crates/fuxx/src/fixtures/sessions/`
- Modify: `crates/fuxx/src/layout_model.rs` (`SavedTab` → the crate's; `TabKind::File` → `TabKind::Item`; the file
  rules `open_file`, `preview_file`, `set_file_mode` and `md_previews`/`side_by_sides` move to the file kind),
  `workspace.rs` (`tabs: TabSlots`; `render_panes`, `focus_active`, `sync` through handles), `tab_bar.rs`
  (`pane_bar_tabs`, `close_tab` through facts and handles), `pane_tab_menu.rs` (`enabled` from facts),
  `palette.rs` (`focused_kind` from facts), `right_sidebar.rs` (`Follow::of` from facts), `restore.rs`, `main.rs`
  (the file kind's `init`)

**Interfaces:**
- Produces (model side, no GPUI): `trait TabData: Any + Debug + Send + 'static { fn kind(&self) -> &'static str; fn
  save(&self, sink: &mut SaveSink) -> serde_json::Map<String, Value>; fn clone_box(&self) -> Box<dyn TabData>; fn
  eq_dyn(&self, other: &dyn TabData) -> bool; }`; `fn data_as<T: TabData>(d: &dyn TabData) -> Option<&T>`;
  `Model::set_data(tab, Box<dyn TabData>)` (where `set_kind` runs today).
- Produces (view side): `trait TabItem: Render + Focusable + EventEmitter<TabEvent> + 'static { const KIND: &'static
  str; fn render_policy(&self) -> RenderPolicy { RenderPolicy::Cached } fn behind(&self, cx: &App) -> Option<AnyView>
  { None } fn on_close(&mut self, cx: &mut Context<Self>) -> Close { Close::Drop } }` (`behind`: a view drawn under
  the tab's own, the agent's festive snow).
- Produces: `trait TabHandle { fn kind(&self) -> &'static str; fn view(&self) -> AnyView; fn focus_handle(&self, cx:
  &App) -> FocusHandle; fn render_policy(&self, cx: &App) ->
  RenderPolicy; fn behind(&self, cx: &App) -> Option<AnyView>; fn close(&self, cx: &mut App) -> Close; fn
  as_any(&self) -> &dyn Any; }`, implemented for `Entity<T: TabItem>`; `fn downcast<T: TabItem>(h: &dyn TabHandle) ->
  Option<Entity<T>>`.
- Produces: `enum RenderPolicy { Cached, Live }` (a pane resplit this frame renders `Live` whatever the kind: today's
  terminal rule, kind-blind); `enum Close { Drop, KeepAlive }`.
- Produces: `enum TabEvent { Close, OpenLink(..), OpenFile(..), ContextMenu(..), Activate }` with the
  payloads the kinds' events carry today (the builder matches them).
- Produces: `struct TabViews` (by `TabId`: `insert`, `get`, `remove`, `missing(model) -> Vec<TabId>` for the
  first-render step, `kept` for `Close::KeepAlive` handles and `release_kept(kind)`).
- Produces: `struct TabFacts` with every field today's chrome reads (title, the program's own title, tooltip extras,
  icon, status, since, asleep, busy, palette scope, follow, the pane-menu flags; the builder names them), computed at
  render through the registry, never stored; `enum Follow { Folder(PathBuf),
  Terminal(u64), Keep }`; `TabIcon` moves here with kind-blind variants (a kit icon, a file logo, a badge with an
  optional logo image).
- Produces: `struct SavedTab { kind: String, #[serde(flatten)] data: Map<String, Value> }`, `struct SaveSink` (a type
  map: `slot::<T: Default + 'static>() -> &mut T`, `take::<T>() -> Option<T>`).
- Produces: `TabRegistry<H: 'static>` (a global per host; the app's host is `Workspace`): `register(kind, load:
  fn(&Map) -> Option<Box<dyn TabData>>, make_view: fn(&mut H, TabId, &dyn TabData, &mut Window, &mut Context<H>) ->
  Box<dyn TabHandle>, facts: fn(&H, TabId, &dyn TabData, &App) -> TabFacts)`, `load`, `make_view`, `facts`, `knows`.

- [ ] **Step 1:** golden tests first, against today's code: fixtures `every_kind.json` (a terminal, a browser with and
  without a URL, a file plain / preview / side by side / each mode, an agent with every optional field incl.
  `classic` and `account`), `version_1.json`, `unknown_kind.json`; tests `golden_sessions_round_trip_every_kind`,
  `golden_sessions_round_trip_version_1`, `golden_unknown_kind_reads_as_absent` (decode → `None`). Run them. Expected:
  PASS today (they pin current bytes); they must stay green through Task 5.
- [ ] **Step 2:** the crate's tests with a fake kind: `registry_loads_and_makes_a_view`, `a_never_drawn_tab_saves_its_data_unchanged`,
  `saved_tab_writes_kind_first_then_the_kinds_fields`, `keep_alive_close_holds_the_handle_until_released`,
  `resplit_pane_renders_live`, `registry_answers_facts_by_kind`. Run `cargo test -p fuxx-workspace tab`.
  Expected: FAIL (nothing defined).
- [ ] **Step 3:** build the tab module; make the tests pass.
- [ ] **Step 4:** the app: `SavedTab` becomes the crate's (the four kinds' saved structs: the file kind's in
  `file_tab/tab_item.rs`, the others in `tab_kinds.rs`); `Workspace.tab_views: TabViews`; the first-render step makes
  missing views through the registry (`ensure_file_tabs` becomes the generic `make_missing_views`); the chrome
  asks `TabRegistry::facts` for every kind (the not-yet-moved kinds answer through functions in `tab_kinds.rs`, from
  today's `Session`, `AgentSlot`, `browser_titles`).
- [ ] **Step 5:** the file tab moves: `impl TabItem for FileTab` (`KIND = "file"`), its events' shared meanings go out
  as `TabEvent` (`Close`, `OpenFile`, `OpenLink`, `ContextMenu`), its own (`Mode`, `Preview`,
  `SideBySide`, `Ask`) stay `FileTabEvent`; `file_tabs` goes; the file rules and their tests move to the file kind
  (same test names). Run `cargo test -p fuxx file_tab` and the golden tests. Expected: PASS.
- [ ] **Step 6:** `scripts/gate.sh`. Expected: PASS. Commits: `feat(workspace): the tab trait, slots, facts and saved
  form (Arch 3b)`, `refactor: the chrome reads tab facts; the file tab on TabItem (Arch 3b)`.

### Task 3: The browser tab

**Files:**
- Create: `crates/fuxx/src/browser_tab_item.rs` (`impl TabItem for BrowserTab`, init, facts builder, saved struct)
- Modify: `browser_tab.rs` (events), `workspace_browser.rs` (`browser_tabs`, `browser_titles`, `closed_browser_tabs`
  go; `ensure_browser_tabs` keeps only `ensure_page`), `workspace.rs`, `workspace_daemon.rs` (the reset releases kept
  handles), `new_tab_menu.rs`, `adopt.rs`, `tab_kinds.rs`

**Interfaces:**
- Consumes: Task 2's trait, slots, facts, registry. Produces: `BrowserTab::KIND = "browser"`;
  `render_policy() -> RenderPolicy::Live`; `on_close() -> Close::KeepAlive`.

- [ ] **Step 1:** tests first: `keep_alive_close_keeps_the_view_until_released` (a closed browser tab's view lives in
  `kept` until `close_browser_pages`), `browser_url_change_updates_its_data` (a page change writes the URL into the tab's data with `set_data`). Run. Expected: FAIL.
- [ ] **Step 2:** the move: `BrowserTabEvent::Changed` stays the browser's own (its handler updates the title the facts read and
  the URL in the tab's data), `Clicked` too; the `set_kind` URL sync becomes `set_data`; pop out and page updates stay browser code
  (downcast there). Run the step-1 tests and `cargo test -p fuxx browser`. Expected: PASS.
- [ ] **Step 3:** `scripts/gate.sh`, then `scripts/ui-shots.sh --changed <task 2's last commit>`. Expected: PASS, 0 look
  different. Commit `refactor: the browser tab on TabItem (Arch 3b)`.

### Task 4: The agent tab

**Files:**
- Create: `crates/fuxx/src/agent_tab/tab_item.rs` (`impl TabItem for AgentTab`, init, facts builder, saved struct
  with `classic` and `account`)
- Modify: `agent_tab/mod.rs` (events), `workspace_agent.rs` (`agents` → the slots plus the agent's own index:
  `AgentSlot` keeps what is not chrome — id `aN`, provider, attachable, activity, asleep; its label, badge, logo,
  status, since, question become facts), `workspace_flying.rs`, `workspace_api.rs`, `workspace_sessions.rs`,
  `right_sidebar_agents.rs`, `layout_model.rs` (`agent_classics`, `agent_accounts` move to the agent's saved data),
  `tab_kinds.rs`

**Interfaces:**
- Consumes: Tasks 2–3. Produces: `AgentTab::KIND = "agent"`; `behind()` returns the festive snow view; a typed helper
  for the panels until Arch 3c: `Workspace::agent_tabs_in(ws: WorkspaceId) -> impl Iterator<Item = (TabId,
  &AgentSlot)>` (replaces `Model::agent_tabs`).

- [ ] **Step 1:** tests first: `agent_status_change_shows_in_facts` (`set_agent_status` while another pane is focused
  changes the tab's facts: mark, since, busy), `agent_classic_and_account_save_from_the_tab`. Run.
  Expected: FAIL.
- [ ] **Step 2:** the move: the shared meanings go out as `TabEvent`; the others stay `AgentTabEvent` (`Fork`,
  `LogIn`, …) on the agent's own subscription; its facts function reads `AgentSlot` and `fork_origins`. Run the step-1 tests and `cargo test -p fuxx agent`. Expected: PASS.
- [ ] **Step 3:** `scripts/gate.sh`, then `scripts/ui-shots.sh --changed <task 3's commit>`. Expected: PASS, 0 look
  different. Commit `refactor: the agent tab on TabItem (Arch 3b)`.

### Task 5: The terminal tab; `TabKind` goes; the model moves; the gate rules

**Files:**
- Create: `crates/fuxx/src/terminal_tab_item.rs` (`impl TabItem for TerminalView`, init, facts builder, saved
  struct, the `sessions` list through `SaveSink`), `crates/fuxx/src/terminal_layout.rs` + `_tests.rs` (the terminal
  model rules with their tests, same names: `terminals`, `terminal_tab`, `reconcile`, `rollup`, `regroup`,
  `own_group`, the untabbed-session step of `from_saved`, `from_old`; a tab ↔ session id index)
- Move: `layout_model.rs`, `split_tree.rs`, `drag_gap.rs`, `groups.rs` and their tests →
  `crates/fuxx-workspace/src/model/` (move commit first, then the edits)
- Delete: `crates/fuxx/src/tab_kinds.rs`
- Modify: `terminal_view.rs` (events), `workspace.rs` (`sessions` keeps the sidebar and scripting state; its chrome
  half becomes facts), `workspace_daemon.rs`, `workspace_ssh.rs`, `workspace_api.rs`, `sidebar.rs`, `switcher.rs`,
  `status_bar/*`, `right_sidebar.rs`, `graph_panel.rs`, `welcome.rs`, `tab_menu.rs`, `adopt.rs`, `restore.rs`,
  `source_scan_tests.rs`, `scripts/ui-shots.sh` SHARED list if it names moved files

**Interfaces:**
- Consumes: Tasks 2–4. Produces: `TerminalView::KIND = "terminal"`; the model's `Tab { id: TabId, kind: &'static str }`
  and kind-blind `Model::tabs_of(ws: WorkspaceId, kind: &str) -> impl Iterator<Item = TabId>`; typed terminal helpers
  for the panels until Arch 3c (`Workspace::terminals_in`, `terminal_of_tab`, `tab_of_terminal`).

- [ ] **Step 1:** tests first: `terminal_status_change_shows_in_facts`, `sessions_list_keeps_the_session_order` (the
  sink writes `sessions` in the session list's order, not tab order). Run. Expected: FAIL.
- [ ] **Step 2:** the terminal tab moves; `TerminalEvent`'s shared meanings (`OpenLink`, `OpenFile`,
  `ContextMenu`) go out as `TabEvent`, the rest stay (status and title keep updating `Session`, which the facts read); the terminal rules move to
  `terminal_layout.rs` with their tests; `TabKind` and the transitional variant are deleted; `tab_kinds.rs` goes.
- [ ] **Step 3:** the model moves into `fuxx-workspace/src/model/` (a move commit carrying only path edits, then the
  edits: no `fuxx-term`, `fuxx-agent` or `AccountId` in it).
- [ ] **Step 4:** scan rules in `source_scan_tests.rs`, each watched failing on a planted line first:
  `no_tab_kind_string_compared` (a `"terminal" | "browser" | "file" | "agent"` literal next to `.kind` or `kind()`
  anywhere), `no_kind_in_the_chrome` (the chrome files — `tab_bar.rs`, `pane_tab_menu.rs`, `palette.rs`'s scope check,
  `right_sidebar.rs`'s follow, the pane render module — name no `TerminalView`, `BrowserTab`, `FileTab`, `AgentTab`
  and no `::KIND`), `no_app_crate_in_the_workspace` (`crates/fuxx-workspace/Cargo.toml` lists no `fuxx` and no feature
  core). Run `cargo test -p fuxx source_scan` and the golden tests. Expected: PASS.
- [ ] **Step 5:** `scripts/gate.sh`. Expected: PASS. Commits: `refactor: the terminal tab on TabItem; TabKind goes (Arch
  3b)`, `refactor: the layout model moves to fuxx-workspace (Arch 3b)` (+ its edit commit), `test: scan rules for the
  tab registry (Arch 3b)`.

### Task 6: Measure, screenshots, review, docs

- [ ] **Step 1:** measures as in Task 1 step 1, plus "a new kind needs": write down, against the code, every file a
  hypothetical fifth kind touches (expected: its own `impl TabItem` file and one `init` call in `main.rs`).
- [ ] **Step 2:** `scripts/ui-shots.sh` (full). Expected: 0 look different.
- [ ] **Step 3:** one whole-branch review (most capable model), one fix pass (each fix RED → GREEN), the full screenshot
  run again.
- [ ] **Step 4:** docs: note `114 - Milestone Arch 3b - Tab Registry.md` (built, measured, review and fixes, your
  check), Roadmap (Arch 3b built; Arch 3c added before M11bf), Progress Log, STRUCTURE.md's map for `fuxx-workspace`,
  note 50 rule 13 (the tab and setting doors). Commit `docs: Arch 3b built and reviewed`.
