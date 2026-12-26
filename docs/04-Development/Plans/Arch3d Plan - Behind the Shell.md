# Arch 3d — behind the shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** each feature reads its own settings and describes its own rows, "a status changed" is one fact on a small bus,
and each feature's state is a struct of its own; nothing a user sees changes.

**Architecture:** seven tasks, each green on `scripts/gate.sh`. Tasks 1–3 are the settings: the trait and list in the
kit, then the app's groups, then the page's rows. Task 4 is the status fact and the bus. Tasks 5–6 move state off
`Workspace`. Task 7 measures, reviews, fixes and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI (pinned rev, untouched), `fuxx-base`, `fuxx-ui`, `fuxx-workspace`.

**Spec:** `docs/superpowers/specs/2026-12-26-arch3d-behind-the-shell-design.md`.

## Global Constraints

- No behaviour change: no new setting, key, default, look, message or file format. Only the order of warnings in the log
  may differ. The test count only grows, bar tests of a function that is gone, replaced by one that covers the same cases.
- Full screenshot runs show **0 look different**.
- `fuxx-workspace` lists only `fuxx-base` and `fuxx-ui` of fuxx's crates. No new dependency.
- New files ≤ 800 lines with a `//!` header, tests in sibling `*_tests.rs`; `workspace.rs`, `workspace_agent.rs`,
  `appearance.rs` and `preferences` end smaller than they started.
- Every commit builds and passes; a move commit carries only what the move needs to compile.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. Never "ACP" in user-facing words; never run
  `fuxx` by name. A fault found on the way goes in note 117, not into the code.

## Review Focus

1. The same settings file, saved again with nothing changed (or a plugin installed), must not redraw or measure
   anything, and must still show the plugin's new theme — Task 2, `loading_the_same_lines_twice_sets_nothing`, `settings-reload` scene.
2. A tab closed while the remote chat follows it must still tell the phone — Task 5, `the_remote_watch_outlives_the_slot`.
3. Attachments waiting for an agent tab whose view isn't made yet must survive a `sync` — Task 5,
   `chips_wait_for_a_tab_without_a_slot`.
4. A replayed history that ends Done must not mark, log or notify, but scripts still hear it — Task 4, `status-facts`.
5. "Commands as cards" with Command blocks off must show off, not click, and keep its own line — Task 3,
   `cards_need_blocks`.

---

### Task 1: The settings trait and list; the kit's settings on it

**Files:**
- Move: `crates/fuxx-ui/src/settings.rs` → `settings/mod.rs` (`Setting`, `SettingsList`, `SettingsRevision`),
  `settings_tests.rs` → `settings/tests.rs`; Create: `settings/row.rs` (Task 3 uses it)
- Modify: `components/cursor_prefs.rs`, `components/festive/mod.rs`, `platform/{reduce_motion,sounds}.rs`,
  `crates/fuxx-base/src/config.rs`; in the app `appearance.rs`, `composer.rs`, `terminal_view.rs`, `preferences.rs`,
  `prefs.rs`, the scenes `terminal`, `harness`, `agent_festive`, `agent_box`

**Interfaces — Produces:**
- `trait Setting: Global + Clone + PartialEq { const KEYS: &'static [&'static str]; fn from_entries(&[Entry]) -> (Self,
  Vec<String>); fn applied(&self, &mut App) {}; fn get(&App) -> &Self }`. `get` is the global as set; the kit's four
  keep their own `get`, which answers with the defaults before that.
- `SettingsList::{new(), with::<S>(self) -> Self, extend(self, SettingsList) -> Self, read(&self, &[Entry]) -> Loaded,
  keys(&self) -> Vec<&'static str>}`; `Loaded::{warnings(&self) -> &[String], install(self, &mut App) -> bool}` (true:
  something changed; every value is set before any `applied` runs).
- `set_changed<G: Global + PartialEq>(&mut App, G) -> bool`; `changed(&mut App)`: `SettingsRevision(u64)` up, windows
  redrawn once.
- `kit_settings() -> SettingsList` (`Festive`, `CursorPrefs`, `Motion`, `SoundPrefs`).
- `CursorPrefs { shape, glow, glide: bool, follows_status: bool, fun: CursorFun }`; `CursorFun` moves there.
- `fuxx_base::config::{switch_values(on: bool, default: bool) -> Vec<String>, choice_values<T: PartialEq + Copy>(T,
  default: T, fn(T) -> &'static str) -> Vec<String>}`: nothing for the default.

- [ ] **Step 1:** baseline into the ledger: full `scripts/ui-shots.sh`, the test count, `Workspace`'s fields, a touch rebuild
  (median of 3) of `appearance.rs` and `workspace.rs`.
- [ ] **Step 2:** the recording, against today's code: `settings_read_as_recorded` in `appearance_tests.rs` writes, for every
  key, its value and warnings from no line, a valid one, an empty one, a wrong one, and wrong after valid, and compares with
  `crates/fuxx/tests/settings-recorded.txt`. Expected: PASS today; it stays as it is through Task 2.
- [ ] **Step 3:** kit tests: `a_list_reads_each_setting_and_its_warnings`, `loading_the_same_lines_twice_sets_nothing`,
  `only_what_changed_is_set`, `applied_runs_after_all_are_set`, `no_key_is_read_twice`, `the_default_writes_no_line`.
  Expected: FAIL (not defined).
- [ ] **Step 4:** build it; the kit's four implement `Setting`; the cursor keys move; `KitPrefs` goes. Run `cargo test -p
  fuxx-ui -p fuxx-base`, step 2's. Expected: PASS.
- [ ] **Step 5:** `scripts/gate.sh`: PASS. Commit `refactor: one settings list for the kit's settings (Arch 3d)`.

### Task 2: The app's groups; the settings file; `Appearance` keeps the look

**Files:**
- Create: `crates/fuxx/src/settings_file.rs` (+ tests), `agent_settings.rs`, `browser_settings.rs`,
  `window_settings.rs`, `session_settings.rs` (each + tests where it has a rule)
- Modify: `appearance.rs`, `main.rs`, every reader (the 40 files), the observers in `workspace.rs`, `composer.rs`,
  `terminal_view.rs`, `file_tab/mod.rs`, `preferences.rs`, `source_scan_tests.rs`, the scenes that build an `Appearance`

**Interfaces — Consumes** Task 1's list. **Produces:**
- `AgentSettings { sweep, suggestions, protocol, updates, sessions_keep }`, `PresetSettings { presets, added }`,
  `BrowserSettings { address_bar, keep_data, open_links_in }` (with `OpenLinksIn`), `TerminalSettings { command_blocks,
  shell_cards }`, `FileSettings { wrap }`, `SessionSettings { restore, persistent }`, `ScriptingSettings { on }`,
  `WindowSettings { status_bar, confirm_close }`, `UpdateSettings { check }`, `UsagePingSettings { on }`,
  `TempFilesSettings { keep }`, `PluginSettings { values }`, each `Setting`.
- `settings_file::{SettingsFile { path: Option<PathBuf> } (a global), app_settings() -> SettingsList, load(&mut App),
  reload(&mut App), apply(&mut App, key: &str, values: &[String])}`.
- `Appearance { font, font_size, font_settings, theme_name, user_theme_dir, plugin_folders, plugin_themes }:
  PartialEq`.

- [ ] **Step 1:** tests: `every_key_is_read_once` (the 27 app keys and the kit's, listed in the test),
  `added_agents_are_told_once_set`. Expected: FAIL.
- [ ] **Step 2:** the groups and their readers, a group at a time. `settings_read_as_recorded` reads through
  `app_settings()` now, the recorded file untouched. Expected: PASS.
- [ ] **Step 3:** the observers per the spec's table; the scene `settings-reload`: an unrelated switch measures no file tab
  (a counter for scenes), a font size does, the same lines set nothing. Seen failing with the old observer.
- [ ] **Step 4:** scan rules `settings_file_names_no_key` and `a_key_is_read_in_one_file`, each seen failing on a planted
  line. `scripts/gate.sh`; `scripts/ui-shots.sh --changed <Task 1's commit>`: PASS, 0 look different. Commit
  `refactor: each feature reads its own settings (Arch 3d)`.

### Task 3: The settings page's rows

**Files:**
- Move: `preferences.rs` → `preferences/{mod.rs (the view), pages.rs (sections, groups, palette list), rows.rs (drawing a
  row, switch, choice, buttons), own_rows.rs, theme_tiles.rs, font_menu.rs, preview.rs (the sample screen)}`,
  `preferences_tests.rs` → `preferences/tests.rs`
- Create: rows beside each group; Delete: `prefs.rs` (theme, font and size choices → `preferences/choices.rs`)

**Interfaces — Produces** (in `fuxx_ui::settings::row`):
- `SettingRow { key, label, explanation, palette_name: Option<&str>, words: &[&str], control: RowControl }`, all `&'static`;
  `RowControl::{Switch(Switch { on: fn(&App) -> bool, default: bool, write: fn(bool) -> Vec<String>, enabled: fn(&App) ->
  bool, turned: fn(bool, &mut App) }), Choice(Choice { labels, current: fn(&App) -> usize, write: fn(usize) ->
  Vec<String> })}`; const makers `SettingRow::switch(key, default, label, explanation, on)` and `::choice(..)` with const
  setters `.named(..)`, `.found_by(..)`, `.needs(..)`, `.then(..)`.
- In the app: `Row::{Set(&'static SettingRow), Own(&'static OwnRow)}`; `OwnRow { label, explanation, palette_name, words:
  fn() -> Vec<&'static str>, shape: OwnShape }`; `OwnShape::{Beside(fn(&PreferencesView, UiColors,
  &Context<PreferencesView>) -> AnyElement), Whole(..same..)}`.

- [ ] **Step 1:** the recording, against today's code: `the_page_lists_as_recorded` writes every section, group, row,
  explanation, palette name, words, and for a switch both written values, to `crates/fuxx/tests/settings-page.txt`.
  Expected: PASS today.
- [ ] **Step 2:** the move into a folder, alone. `cargo test -p fuxx preferences`: PASS. Commit.
- [ ] **Step 3:** tests `the_default_writes_no_line_in_every_row`, `cards_need_blocks`, `every_row_has_its_own_key`.
  Expected: FAIL. Then the rows; `Control`, `OnOff` and `prefs.rs` go. Step 1's: PASS, unchanged.
- [ ] **Step 4:** a new switch for real: add one, note each file touched, remove it; the count goes in note 117.
- [ ] **Step 5:** `scripts/gate.sh`; the Preferences, palette and file-tab scenes: PASS, 0 look different. Commit
  `refactor: each feature describes its own settings rows (Arch 3d)`.

### Task 4: One "status changed"

**Files:**
- Create: `crates/fuxx-workspace/src/events/{mod.rs, tests.rs}`; `crates/fuxx/src/status_change/{mod.rs, listeners.rs,
  notice.rs, tests.rs}`; `crates/fuxx/src/ui_shots/status_facts.rs`
- Modify: `workspace.rs`, `workspace_agent.rs`, `workspace_command.rs`, `workspace_api.rs` (the scenes' hook in
  `emit_agent`), every reader of `status_since`, `since`, `pop`; `source_scan_tests.rs`

**Interfaces — Produces:**
- `EventBus<H>::{new(), on::<E: 'static>(self, fn(&mut H, &E, &mut Context<H>)) -> Self, tell::<E>(&self, &mut H, &E,
  &mut Context<H>)}`.
- `Standing { status: Status, since: Instant, pop: Option<(u64, Instant)> }`; `Standing::turn(&mut self, new: Status,
  pop: Option<u64>, now: Instant) -> Turn { from, to, lasted, worked }`; `Turn::changed()`.
- `StatusChanged` and `News::{Told, Quiet, Replayed}` as in the spec; `Workspace::report_status(StatusChanged-to-be)`.
- `Noticed { terminal: Option<u64>, tab: Option<TabId>, who: Option<String>, fallback: String }`;
  `Workspace::tell_notice(&Noticed, Status, &notifier::Words, banner: bool, cx)`.

- [ ] **Step 1:** `emit_agent` keeps its line for scenes as `emit` does. The scene `status-facts`: a terminal and an agent
  tab over all 16 status pairs × looking or not × told, quiet, replayed; events, 🔔 entries, banners, Activity lines and
  marks compared with `crates/fuxx/tests/status-facts.txt`. Expected: PASS on today's functions. Commit.
- [ ] **Step 2:** tests: bus `listeners_run_at_once_in_order`, `a_fact_reaches_only_its_own_listeners`; `Standing`
  `a_turn_says_how_long_it_lasted_and_worked`, `the_same_status_is_no_change`, `done_pops_once`; listeners
  `each_listener_skips_what_isnt_news_to_it`. Expected: FAIL. Build them; PASS.
- [ ] **Step 3:** the terminal onto the fact; `status-facts`. The agent tab; again. One notification path; again.
  Expected each time: PASS, the recorded file untouched.
- [ ] **Step 4:** scan rule `a_status_is_told_in_one_place` (`Event::StatusChanged` and `Event::Notification` built in one
  function each; `notify` the written exception), seen failing. `scripts/gate.sh`: PASS. Commit
  `refactor: one status-changed fact on a bus (Arch 3d)`.

### Task 5: `AgentTabs` and the + menu's state

**Files:** Create `crates/fuxx/src/agent_tabs.rs` (+ tests); modify `workspace.rs`, `workspace_{agent,sessions,accounts,
daemon,api,flying,panels,menu}.rs`, `new_tab_menu.rs`, `welcome.rs`, `sidebar.rs`, and the other readers of `agents`.

**Interfaces — Produces:** `AgentTabs` (private fields): `slot(TabId) -> Option<&AgentSlot>`, `slot_mut`, `slots() -> impl
Iterator<Item = (TabId, &AgentSlot)>`, `keep(&mut self, is_agent: impl Fn(&TabId) -> bool)`, `clear(&mut self)`, and a
named method per table for what its users do today; `MenuAgents { found, frozen, history_loading }`.

- [ ] **Step 1:** tests, on the struct alone: `chips_wait_for_a_tab_without_a_slot`, `a_closed_tab_is_told_once`,
  `keep_lets_go_of_every_table` (one entry per table for a tab that stays and one that went), `ending_everything_tells_no_closed_ids`. In the
  scan: `the_remote_watch_outlives_the_slot` (`sync` names no `flying`). Expected: FAIL.
- [ ] **Step 2:** move the fields and their users. PASS; `scripts/gate.sh`; the agent, menu, sidebar and remote scenes:
  0 look different. Commit `refactor: agent tabs keep their own state (Arch 3d)`.

### Task 6: The other features' state

**Files:** Create `browser_tabs_state.rs`, `link_opens.rs`, `scripting_state.rs`, `service_state.rs`, `marks_state.rs`;
modify `programs.rs`, `status_bar/usage_item.rs`, `workspace*.rs` and the readers.

**Interfaces — Produces:** `BrowserTabs`, `LinkOpens`, `Scripting`, `ServiceState`, `Marks`, `UsageItem`, and `Programs`
grown by the last seen folders and agents, one field each on `Workspace`.

- [ ] **Step 1:** scan rule `workspace_stays_small` (at most 70 fields). Expected: FAIL (about 100).
- [ ] **Step 2:** a struct at a time, `cargo test -p fuxx` after each, a commit after each two or three. Expected: PASS.
- [ ] **Step 3:** `scripts/gate.sh`: PASS, the rule with it. Commit `refactor: each feature's state off Workspace (Arch 3d)`.

### Task 7: Measure, review, docs

- [ ] **Step 1:** `scripts/gate.sh`, the full `scripts/ui-shots.sh`: 0 look different. The baseline's figures again.
- [ ] **Step 2:** one whole-branch review (Opus) with the spec, this plan, Review Focus and the rulings. One fix pass, each
  fix seen failing first. Gate and full screenshots again.
- [ ] **Step 3:** note 50 rule 13 (settings, events, state), `STRUCTURE.md`, note 117, Roadmap, Progress Log. Clean up:
  `target/arch3d`, screenshots, the plan's workspace. Commit `docs: Arch 3d built and reviewed`.
