# Arch 4b — Terminal out Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the parts the terminal shares move down to the lower crates, and the terminal leaves the app crate as
`fuxx-terminal-ui`; nothing a user sees changes and nothing draws slower.

**Architecture:** seven tasks, each green on `scripts/gate.sh`. Tasks 1–3 send the shared parts down. Tasks 4–5 make the
crate: its settled parts, then the view, split by file. Task 6 gathers what needs the `Workspace` in `terminal_host/` and
adds the gate rules. Task 7 measures, reviews, fixes and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI (pinned rev, untouched), `alacritty_terminal`, CoreText through its C API.

**Spec:** `docs/superpowers/specs/2026-12-28-arch4b-terminal-out-design.md` (approved 2026-12-28).

## Global Constraints

- No behaviour change: no new look, key, message, setting or file format. `sessions.json` byte for byte. Full screenshot
  runs show **0 look different**.
- Moved code is unchanged but for paths and visibility; a commit that moves doesn't also improve. Moved tests keep their
  names and assertions. The test count only grows.
- A part goes down only with two future users. No trait or callback added to get code over a boundary. The door lists what
  others use; the rest is `pub(crate)`.
- The painting loops stay whole inside one crate. No trait object, event or copy where a call was.
- New files ≤ 800 lines with a `//!` header, tests in sibling `*_tests.rs`. No file in the app grows.
- No new outside dependency. Every commit builds and passes, with and without `ui-shots`. A scene's `sources` path changes
  in the commit that moves the file.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. Never "ACP" in user-facing words; never run
  `fuxx` by name. A fault found on the way goes in note 120, not into the code.

## Review Focus

1. A shortcut or palette row for a moved action (⌘C in a terminal, Copy Command, ⇧F10) must still act, in a release build
   too — Task 1, `every_action_the_app_binds_or_lists_is_registered`.
2. A font or size changed in Preferences while terminals, a file tab and the text box are open must reach all three, with
   one redraw — Task 2, `a_new_size_reaches_the_kit_and_redraws_once`.
3. A session file from v0.17.0 or older, with split terminals, must open the same — Task 4, the layout's own tests and the
   golden files, unchanged.
4. An SSH session that drops, fails early or logs out must be held, retried or closed as before — Task 3, the rules' tests
   moved whole.
5. A terminal in a program that takes the mouse or the alternate screen must get its clicks, scrolls and keys as before —
   Task 5, the view's own tests and the terminal scenes.

---

### Task 1: The baseline; the renumbering; the small shared parts down

**Files:**
- Create: `crates/fuxx-workspace/src/actions.rs`; `crates/fuxx-term/src/blocks/` gains the dragged block (+ its tests)
- Modify: `fuxx-term/src/status.rs`, `fuxx-base/src/clock.rs` (+ tests); in the app `terminal_view.rs`, `block_view.rs`,
  `workspace_menu.rs`, `workspace.rs`, `session_words.rs`, `activity.rs`, `main_tests.rs`, and every caller; the comments,
  rules and docs that say 4d for the shell

**Interfaces — Produces:**
- `fuxx_workspace::actions::{Copy, ShowMenu, SwitchBranch}`, named `terminal::Copy`, `context_menu::ShowMenu` and
  `workspace::SwitchBranch` as before.
- `fuxx_term::blocks::{BlockDrag, attachment_text, with_command}`; `fuxx_term::status::{urgency, rolled_up}`;
  `fuxx_base::clock::clock_hm(unix_secs: i64, utc_offset_secs: i64) -> String`.

- [ ] **Step 1:** baseline into the ledger: the gate and its test count, the full `scripts/ui-shots.sh`, `cargo xtask
  cycle`, the release binary (kept as `target/arch4b/base-fuxx` for Task 7) with its size and start time (median of 5
  `--version`), a touch rebuild (median of 3) of `terminal_view.rs`, `workspace.rs` and `fuxx-ui/src/components/mod.rs`.
- [ ] **Step 2:** `main_tests.rs`, `every_action_the_app_binds_or_lists_is_registered`: every action of `key_bindings()`
  and of the palette's commands is in `cx.all_action_names()`. PASS today; seen FAILING on an action left out of the
  registry (a hand-written `Action` impl planted in the bindings, then taken out). `the_browser_s_actions_are_registered`
  stays.
- [ ] **Step 3:** 4d → 4e where it means the shell: `browser_host/mod.rs`, `fuxx-browser-ui/src/lib.rs`,
  `feature_crates_tests.rs`, STRUCTURE.md, note 50. Commit.
- [ ] **Step 4:** the actions, one commit; the dragged block, urgency and the clock label, one commit, tests with them.
  `cargo test -p fuxx -p fuxx-term -p fuxx-base -p fuxx-workspace`: PASS.
- [ ] **Step 5:** `scripts/gate.sh`: PASS.

### Task 2: The font, the cell and the cursor to the kit

**Files:**
- Create in `crates/fuxx-ui/src/`: `typeface/{mod.rs, bundled.rs}` (+ tests), `components/cell_metrics.rs`,
  `components/text_cursor/{mod.rs (settings, look), motion.rs, paint.rs}` (+ tests)
- Modify: `appearance.rs`, `settings_file.rs`, `terminal_view.rs`, `composer.rs`, `file_tab/`, `agent_box/`, `agent_tab/`,
  `preferences/`, the other readers of `Appearance`'s font
- Delete: `fonts.rs` (moved)

**Interfaces — Produces:**
- `fuxx_ui::typeface::{Typeface { font: Font, size: f32, settings: FontSettings }, FontSettings, from_entries, gpui_font,
  register_bundled_fonts, DEFAULT_SIZE, SYMBOLS_FAMILY}`; `Typeface: Global + Clone + PartialEq`, `Typeface::get(&App) ->
  &Typeface`, `Typeface::read(cx: &App, entries: &[Entry]) -> Typeface`.
- `fuxx_ui::components::cell_metrics::CellMetrics { font, font_size, cell_width, line_height }`,
  `CellMetrics::measure(&Typeface, &Window) -> Self`.
- `fuxx_ui::components::text_cursor::{CursorSettings, CursorLook, CursorMotion, breath_redraw, breath_sleep,
  paint_cursor_under, paint_cursor_over}`, signatures as today; `cursor_cells` and `CursorLook::outline` public too, for the
  fixed screen.
- `Appearance` keeps `theme_name`, `user_theme_dir`, `plugin_folders`, `plugin_themes`.

- [ ] **Step 1:** `fonts.rs` moves whole, its tests with it. Commit.
- [ ] **Step 2:** `settings_file_tests.rs`, `a_new_size_reaches_the_kit_and_redraws_once`: with the settings file loaded, a
  `font-size` line changes; after `reload`, `Typeface::get(cx).size` is the new one, `SettingsRevision` rose by exactly 1;
  a second `reload` with nothing changed raises it by 0. Expected: FAIL (no `Typeface`). Then `Typeface`, set just before
  `Appearance`; the readers follow; the file tab watches `Typeface`. PASS. Commit.
- [ ] **Step 3:** `CellMetrics`, then the cursor, a commit each, tests with them. PASS.
- [ ] **Step 4:** `scripts/gate.sh`; `scripts/ui-shots.sh --changed <Task 1's last commit>`: PASS, 0 look different.

### Task 3: The SSH rules and the login environment to `fuxx-term`

**Files:**
- Create: `crates/fuxx-term/src/{ssh_session.rs, login_env.rs}` (+ tests)
- Modify: `workspace_ssh.rs`, `workspace_daemon.rs`, `workspace.rs`, `agent_catalog.rs`, `agent_detect.rs`,
  `agent_tab/mod.rs`

**Interfaces — Produces:**
- `fuxx_term::ssh_session::{ExitAction, Held, on_exit, reconnect_delay, disconnect_banner, held_line, held_screen, was_up,
  drop_is_news, session_target, argv_for, ssh_program, ssh_refusal}` and the constants they own, signatures as today.
- `fuxx_term::login_env::{login_env, login_env_read, capture_login_env, parse_env}`.
- `Place`, `Disconnected`, `check_restored` and `checked_launches` stay in the app.

- [ ] **Step 1:** the login environment, tests with it. `cargo test -p fuxx-term login_env`: PASS. Commit.
- [ ] **Step 2:** the SSH rules, tests with them (those that need `Launch` stay). PASS. Commit.
- [ ] **Step 3:** `scripts/gate.sh`: PASS.

### Task 4: `fuxx-terminal-ui`: settings, blocks, cards, layout, host picker

**Files:**
- Create: `crates/fuxx-terminal-ui/{Cargo.toml, src/lib.rs}`; the workspace manifest and `deny.toml` name it
- Move: `terminal_settings.rs` → `src/settings.rs`; `block_view.rs` → `src/blocks.rs`; `card_view.rs` → `src/cards/{mod.rs
  (the column, its items and folds), cache.rs, layout.rs (sizes, placing, crop), state.rs (CardsState, hits)}`;
  `host_picker.rs` → `src/host_picker.rs`; `terminal_layout.rs` → `src/layout.rs`, but `from_state`, `from_old`,
  `from_saved`, `saved_focus` and `SavedFocus` → the app's `terminal_host/restore.rs`; tests beside each

**Interfaces — Produces:** `fuxx_terminal_ui::{settings, layout, host_picker, blocks (what the scenes read), cards
(likewise)}`, items as today; `layout::{KIND, TerminalData, SavedIndex, TerminalLayout, reads, session_of,
saved_terminal, terminal_in, terminal_of, to_saved, renumber}`.

- [ ] **Step 1:** the crate with settings and the host picker. `cargo test -p fuxx-terminal-ui`: PASS. Commit.
- [ ] **Step 2:** `cargo deny check bans` without the new wrapper line: FAIL; with it: PASS.
- [ ] **Step 3:** blocks and cards, `inset` with them. PASS. Commit.
- [ ] **Step 4:** the layout and its restore half. The golden session files: PASS, unchanged. Commit.
- [ ] **Step 5:** `scripts/gate.sh`: PASS.

### Task 5: `fuxx-terminal-ui`: the view and its painting

**Files:**
- Move: `terminal_view.rs` → `src/actions.rs`, `src/view/{mod, backend, events, keys, mouse, scroll, blocks, cards, render,
  shots}.rs`, `src/paint/{mod, grid, lines, cards, chip, fixed_screen}.rs`; its tests beside what they test;
  `agent_tab/pills.rs`'s `typed_paths` and `shell_escaped` (+ their tests) → `src/view/dropped.rs`; the `TabItem` impl of
  `terminal_tab_item.rs` → `src/view/tab.rs`

**Interfaces — Produces:** `fuxx_terminal_ui::{view::{TerminalView, TerminalEvent, PLACEHOLDER}, actions::{Paste,
ScrollPageUp, ScrollPageDown, PrevCommand, NextCommand, CopyCommandOutput, CopyCommand, CopyCommandAndOutput,
RerunCommand}, paint::paint_fixed_screen}`; with `ui-shots`, the `shot_*` readers.

- [ ] **Step 1:** the split inside the app first (a folder `terminal_view/`), each file ≤ 800 lines. `cargo test -p fuxx`:
  PASS. Commit.
- [ ] **Step 2:** the folder leaves for the crate; paths and visibility only. Long functions carry an `expect` with its
  reason. `scripts/ui-shots.sh --changed`: PASS, 0 look different. Commit.
- [ ] **Step 3:** `paint_cards` (487 lines) divided into its steps, in the same order. The card scenes: 0 look different.
  Commit.
- [ ] **Step 4:** `render` (342) likewise. The terminal scenes: 0 look different. Commit.
- [ ] **Step 5:** the test of Task 1 with `--release`: PASS. `scripts/gate.sh`: PASS.

### Task 6: `terminal_host/`, the gate rules, STRUCTURE.md

**Files:**
- Move: `terminal_tab_item.rs` → `terminal_host/tab_item.rs`; `workspace_seats.rs` → `seats.rs`; `workspace_command.rs` →
  `command.rs`; `workspace_ssh.rs` → `ssh.rs`; beside `restore.rs`, their tests with them
- Modify: `feature_crates_tests.rs`, `source_scan_tests.rs` (the seats' paths), STRUCTURE.md, note 119's recipe

- [ ] **Step 1:** the folder, ≤ 900 lines without tests. PASS. Commit.
- [ ] **Step 2:** `feature_crates_tests.rs`: the browser's four rules take a list of features, so the terminal's are the same
  code: `only_these_name_a_feature_s_crate`, `nobody_passes_a_feature_s_crate_on`, `no_feature_code_outside_its_host`. Each
  seen FAILING on a planted fault for the terminal, then PASS. No file tab, agent tab, agent box or text box file is on
  the terminal's list. Commit.
- [ ] **Step 3:** STRUCTURE.md; the recipe's corrections. `scripts/gate.sh`: PASS. Commit.

### Task 7: Measure, review, fix, docs

- [ ] **Step 1:** the full `scripts/ui-shots.sh`: every scene passes, 0 look different. The cycle, rebuilds, start and
  binary size beside the baseline.
- [ ] **Step 2:** one whole-branch review (Opus) with this plan, the spec, Review Focus and the rulings.
- [ ] **Step 3:** one fix pass, each fix's test failing first; the gate; the full screenshots again.
- [ ] **Step 4:** ask for the screen, once: the benchmark, the kept build and the new one in turns, five runs each of
  `tput`, `cpu_working` (cards on, and with `shell-cards = off`) and `cpu_base`. A median outside the old build's lowest to
  highest, on the bad side, is explained and fixed.
- [ ] **Step 5:** note 120 ("Built", figures, "Your check"), Roadmap, Tracker, Progress Log. Commit. Clean up.
