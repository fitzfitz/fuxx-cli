# Arch 4a — Browser out Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the parts features share move down to the lower crates, and Browser leaves the app crate as `fuxx-browser` and
`fuxx-browser-ui`; nothing a user sees changes.

**Architecture:** seven tasks, each green on `scripts/gate.sh`. Tasks 1–2 send the shared parts down. Task 3 makes the
window-free crate, Tasks 4–5 the UI crate, with what needs the `Workspace` left in `browser_host/`. Task 6 is the gate
rules and the recipe for 4b and 4c. Task 7 measures, reviews, fixes and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI and `gpui_platform` (pinned rev, untouched), objc2, `objc2-web-kit` 0.3.2.

**Spec:** `docs/superpowers/specs/2026-12-27-arch4a-browser-out-design.md` (approved 2026-12-27).

## Global Constraints

- No behaviour change: no new look, key, message, setting or file format. `sessions.json` byte for byte. Full screenshot
  runs show **0 look different**.
- Moved code is unchanged but for paths and visibility; a commit that moves doesn't also improve. Moved tests keep their
  names and assertions. The test count only grows.
- A part goes down only with two future users. No trait or callback added to get code over a boundary. No field made `pub`
  to save a method. The door lists what others use; the rest is `pub(crate)`.
- New files ≤ 800 lines with a `//!` header, tests in sibling `*_tests.rs`. No file in the app grows.
- No new outside dependency; `objc2-web-kit` and `gpui_platform` keep their version, rev and features.
- Every commit builds and passes, with and without `ui-shots`. A scene's `sources` path changes in the commit that moves
  the file.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. Never "ACP" in user-facing words; never run
  `fuxx` by name. A fault found on the way goes in note 119, not into the code.

## Review Focus

1. A page key pressed while the address field has the keyboard (⌘R, ⌘[) must reach the page, not fuxx's rename or pane
   keys — Task 5, `the_page_s_keys_come_last`.
2. A folder or program path with a `'`, a newline or nothing in it must be quoted as before in all six places — Task 1,
   `a_word_in_single_quotes_is_one_word`, and the six callers' own tests.
3. A layout saved by v0.17.0 with a browser tab, with and without an address, must open as before — Task 5,
   `a_browser_tab_saves_its_address_as_before` and the golden files.
4. A command running on a tab that is closed or popped out meanwhile must answer `browser closed` — Task 5: `TabPage`
   moves whole and still asks the `Workspace`; `a_command_without_a_browser_tab_errors_as_before`.
5. A browser action chosen from the palette or a menu must still do something — Task 5,
   `the_browser_s_actions_are_registered`.

---

### Task 1: The baseline; the small shared parts down

**Files:**
- Create: `xtask/src/cycle.rs` (+ `cycle_tests.rs`); `crates/fuxx-base/src/shell.rs` (+ tests);
  `crates/fuxx-wire/src/params.rs` (+ tests); in `crates/fuxx-ui/src/`: `components/{tip,easing,figures,color_dot,
  drag_cursor,strokes,folder_tab}.rs`
- Modify: `fuxx-ui/src/icons/mod.rs`, `fuxx-ui/src/marks/mod.rs`, `fuxx-ui/src/theme/tokens.rs`,
  `fuxx-plugins/src/shell.rs`; in the app `sidebar_toggle.rs`, `sidebar.rs`, `tab_bar.rs`, `agent_top.rs`,
  `agent_chat.rs`, `terminal_view.rs`, `card_view.rs`, `browser_tab.rs`, `workspace_api.rs`, `auto_open.rs`,
  `update_release.rs`, `help_commands.rs`, `block_view.rs`, `agent_tab/pills.rs`, and every caller
- Delete: `stroke_stamps.rs` (moved)

**Interfaces — Produces:**
- `cargo xtask cycle`: the app's top-level modules (a file or folder in `crates/fuxx/src`, without `main.rs`, tests and
  `ui_shots`), an edge where a code line names `crate::<module>`; prints the largest cycle's modules and lines, and its
  members. `largest_cycle(&[Module]) -> Vec<String>`, `Module { name: String, lines: usize, uses: BTreeSet<String> }`.
- `fuxx_base::shell::sh_quote(&str) -> String`. `update_release::sh_quote(&Path)` and `zsh_quote` keep their names and call it.
- `fuxx_wire::params::{opt_str, required_str}`, signatures as today.
- `fuxx_ui::components::{tip::{Tip, tip_box, tip_wraps, TIP_MAX}, easing::{ease_out_cubic, FLASH_MS, FLASH_HOLD,
  flash_strength}, figures::tabular, color_dot::color_dot, drag_cursor::hold_closed_hand, strokes::{cubic, along, dot_alpha,
  paint, OVERLAP}, folder_tab::{TAB_STEP, paint_tab_step, paint_tab_step_left, fit_words, and the sizes the terminal's
  composer and the agent box both read}}`.
- `fuxx_ui::icons::{glyph(Icon, Rgb) -> Div, glyph_sized(Icon, Rgb, f32) -> Div}` (`footer_glyph` before); `Glyph` goes.
- `fuxx_ui::marks::{MARK_SLOT, mark_slot, mark_size}`; `fuxx_ui::theme::tokens::size::TOOLBAR` (34.0, `BAR` before).

- [ ] **Step 1:** baseline into the ledger: the gate, the full `scripts/ui-shots.sh`, the test count, the release binary's
  size, startup (median of 5, the way Arch 3a measured), a touch rebuild (median of 3) of `browser_tab.rs`, `workspace.rs`
  and `fuxx-ui/src/components/mod.rs`.
- [ ] **Step 2:** `cycle_tests.rs`: `two_modules_that_use_each_other_are_a_cycle`, `a_chain_is_none`,
  `the_largest_wins_by_lines`, `a_comment_or_a_test_file_makes_no_edge`. Expected: FAIL (not defined). Build it: PASS. Run it;
  the figure is the baseline goal 5 compares with.
- [ ] **Step 3:** `shell_tests.rs`, `a_word_in_single_quotes_is_one_word`: `""` → `''`, `a b` → `'a b'`, `it's` →
  `'it'\''s'`, `a\nb` in quotes with the newline kept. Expected: FAIL. Write it; the six call it; their own tests: PASS,
  unchanged.
- [ ] **Step 4:** the request readers to `fuxx-wire` with the two assertions groups of `workspace_api_tests` that are about them.
- [ ] **Step 5:** the kit's parts, one commit per group (tip and glyph; easing, figures, dot, marks' slot; hand, strokes,
  folder tab, toolbar), each with its tests. `cargo test -p fuxx-ui -p fuxx`: PASS after each.
- [ ] **Step 6:** `scripts/gate.sh`; `scripts/ui-shots.sh --changed <baseline commit>`: PASS, 0 look different.

### Task 2: The bigger shared parts down

**Files:**
- Create in `crates/fuxx-ui/src/`: `components/{pick_rows,panel_kit,text_select}.rs`, `marks/mark_view.rs`,
  `platform/{png,web_answer}.rs`, each with its tests
- Modify: `crates/fuxx-ui/Cargo.toml` (+ `fuxx-git`, objc2 features `NSBitmapImageRep`, `NSImageRep`, `NSDictionary`), `palette.rs`,
  `changes_panel.rs`, `md_preview.rs`, `chrome_cache.rs`, `browser.rs`, `mermaid_render.rs`, `agent_tab/paste.rs`, callers
- Delete: `panel_kit.rs`, `chat_select.rs`, `mark_view.rs` (moved)

**Interfaces — Produces:**
- `components::pick_rows::{PANEL_WIDTH, list_max_height, item_row, item_frame, name_cell, highlighted}`.
- `components::panel_kit`: today's items; it owns the sizes `GIT_NAME` and `GIT_SMALL` were (12.0, 11.0), and
  `changes_panel` reads them from it.
- `components::text_select::{TextSelect (ChatSelect before), SelectableText, Key, Pos, Sel, Links, selected_text, word_at,
  hit, nearest, wash, link_at, link_under}`.
- `marks::mark_view::{MarkClock, MarkView}`; with `ui-shots`, `drawn() -> u64` and `reset_drawn()`, which `chrome_cache`'s
  `get(Counted::Mark)` and `reset()` go through.
- `platform::png::{png_size, png_bytes, png_from_data}`; `platform::web_answer::{CLOSED, within, didnt_answer,
  exception_message}`.

- [ ] **Step 1:** the picker's rows and the panel kit, tests with them. `cargo test -p fuxx-ui -p fuxx`: PASS. Commit.
- [ ] **Step 2:** text selection: the move, then the rename in a commit of its own. PASS.
- [ ] **Step 3:** the moving mark. The `chrome-cache` and mark scenes by name: PASS with the same counts.
- [ ] **Step 4:** PNG and web answers, `within`'s tests with them; `Slot`, `Unanswered` and `evaluate` stay with the browser.
- [ ] **Step 5:** `scripts/gate.sh`; `scripts/ui-shots.sh --changed <Task 1's last commit>`: PASS, 0 look different.

### Task 3: `fuxx-browser`

**Files:**
- Create: `crates/fuxx-browser/{Cargo.toml, src/lib.rs}` (dependencies `fuxx-base`, `fuxx-wire`, `serde`, `serde_json`)
- Move: `browser_js.rs` → `src/scripts.rs`, `browser_url.rs` → `src/address.rs`, `auto_open.rs` → `src/open_shims.rs`,
  their tests beside them; from `workspace_browser.rs` → `src/command.rs`
- Modify: `cli.rs`, `main.rs`, `workspace.rs`, `accounts/services/signin.rs`, `agent_tab/`, `link_route.rs`,
  `browser_history.rs`, `source_scan_tests.rs` (the page's Tab key path), the workspace manifest

**Interfaces — Produces:** `fuxx_browser::{scripts, address, open_shims, command}`, their items as today;
`command::{BrowserCommand, BrowserCommand::parse(method: &str, p: &Value) -> Result<Self, ApiError>, action_answer(&Value) ->
Result<(), String>, screenshot_file(dir: &Path, session: u64, ms: u64) -> PathBuf}`; `wait_params` and `screenshot_path` private.

- [ ] **Step 1:** the crate with the three moved files. `cargo test -p fuxx-browser`: PASS, the moved tests by name.
- [ ] **Step 2:** `command.rs` with `wait_needs_text_or_selector`, `browser_methods_take_their_params`,
  `a_screenshot_goes_where_asked_or_to_a_temp_file`, `page_actions_answer_ok_or_their_error`. PASS.
- [ ] **Step 3:** `cargo deny check bans` with GPUI planted in the new manifest: FAIL; taken out: PASS.
- [ ] **Step 4:** `scripts/gate.sh`: PASS. Commit `refactor: the browser's window-free part is its own crate (Arch 4a)`.

### Task 4: `fuxx-browser-ui`: settings, history, page, window, pane

**Files:**
- Create: `crates/fuxx-browser-ui/{Cargo.toml, src/lib.rs}`; `gpui_platform` into `[workspace.dependencies]`;
  `deny.toml` (+ `fuxx-browser-ui` in GPUI's wrappers)
- Move: `browser_settings.rs` → `src/settings.rs`; `browser_history.rs` → `src/history.rs`; `browser.rs` → `src/page/{mod.rs
  (Page, PageState, PageEvent), answers.rs (Slot, Unanswered, evaluate), data.rs (data_store, forget_saved_data), delegate.rs}`
  and `src/window/{mod.rs (Browser), keys.rs (the window's class, FrontOrder, WindowKey), look.rs (BarLook, bar_look)}`;
  `browser/bar.rs` → `src/window/bar/`; `browser/probe.rs` → `src/window/probe/` (split); `pane_browser.rs` → `src/pane.rs`
- Stays: `pane_browser/probe.rs` → `crates/fuxx/src/browser_host/probe/` (split)

**Interfaces — Produces:** `fuxx_browser_ui::{settings::{BrowserSettings, OpenLinksIn, OPEN_LINKS, ADDRESS_BAR, KEEP_DATA},
history::{BrowserHistory, Visit, suggest, search_label, enter_target, read_file, history_path}, page::{Page, PageState,
PageEvent, settled, forget_saved_data}, window::{Browser, BarLook, bar_look, probe}, pane::{PaneWebView, NativeWindow,
Showing, Overlays, page_hidden, native_frame}}`; feature `ui-shots`, turned on by the app's.

- [ ] **Step 1:** manifests, settings and history. `settings_read_as_recorded`, `the_page_lists_as_recorded`: PASS, their recorded
  files untouched. Commit.
- [ ] **Step 2:** page and window, split as above, `the_bar_follows_the_theme_and_the_setting` and
  `a_page_settles_once_it_stops_loading` with them. `target/debug/fuxx __browser-probe`: the same lines as before the task
  (saved in Step 1). Commit.
- [ ] **Step 3:** pane; the pane self-test into `browser_host/probe/`. `target/debug/fuxx __pane-browser-probe`: the same
  lines as before. Commit.
- [ ] **Step 4:** `scripts/gate.sh`; the scenes that name a moved file: PASS, 0 look different.

### Task 5: `fuxx-browser-ui`: tab, address box, links, state; `browser_host/`

**Files:**
- Move into the crate: `browser_tab.rs` → `src/tab/{mod.rs, bar.rs (drawing), suggest.rs, zoom.rs, data.rs (BrowserData, its
  TabItem, is_browser, browser_of, BROWSER_TITLE)}`; `AddressBox` → `src/address_box.rs`; `link_route.rs`'s rules and
  `link_opens.rs` → `src/links/{mod.rs, opens.rs}`; `browser_tabs_state.rs`, `Browsers`, `BrowserWindow`, and `popped_title`,
  `tick_interval`, `nothing_left`, `quits_after_closing`, `should_wipe`, `BrowserPlace`, `browser_place` → `src/state/`
- Create in the app: `browser_host/{mod.rs, pages.rs, commands.rs (browser_request, TabPage, no_browser), links.rs
  (link_open, open_link, caller_tab), tab_item.rs (register, make_view, facts, browser_facts, close_browser_tab, agent_place)}`
- Delete: every `browser*`, `workspace_browser*`, `link_*`, `pane_browser*` file left in `crates/fuxx/src`

**Interfaces — Produces:** `fuxx_browser_ui::{tab::{BrowserTab, BrowserTabEvent, BarState, BrowserData, BROWSER_TITLE, saved
(behind `test-support`), page_bindings() -> Vec<KeyBinding>, and the actions}, address_box::{AddressBox, AddressBoxEvent},
links::{LinkPlace, LinkFrom, LinkOpens, link_place, focus_before, keep_focus, may_open, same_url, SPLIT_BELOW}, state::{BrowserTabs,
Browsers, …}}`; `browser_host::tab_item::register(&mut TabRegistry<Workspace>)`.

- [ ] **Step 1:** tests, in the app: `the_page_s_keys_come_last` (the tail of `key_bindings()` is `page_bindings()`, by keys,
  context and action name), `the_browser_s_actions_are_registered` (every action of the browser tab is in a test app's
  action names). Expected: PASS today; both hold through the move. Seen failing once each with a binding moved and a name
  misspelt.
- [ ] **Step 2:** the tab and its data. The golden layout files and `a_browser_tab_saves_its_address_as_before`: PASS,
  untouched. Commit.
- [ ] **Step 3:** links, state, address box. Tests that build a layout get a stand-in kind (`Other(u64)`, `"other"`,
  through `serde_tab_data!`) in the crate's `tests_kit.rs`; names and assertions as they were. Commit.
- [ ] **Step 4:** what is left into `browser_host/`; `browser_host/mod.rs` says what it is and that 4d empties it. At most
  1,100 lines without `probe/`. Both self-tests: the same lines as before. Commit.
- [ ] **Step 5:** `scripts/gate.sh`; `scripts/ui-shots.sh --changed <Task 4's last commit>`: PASS, 0 look different.

### Task 6: The gate rules; the recipe

**Files:** Modify `crates/fuxx/src/source_scan_tests.rs`, `STRUCTURE.md`, note 119.

- [ ] **Step 1:** each rule written, then seen failing on a planted line, then passing:
  - `no_feature_crate_uses_another`: a manifest `fuxx-*-ui` (not `fuxx-ui`) lists no other `fuxx-*-ui` but the kit, and not
    `fuxx`.
  - `only_these_name_the_browser_crate`: the app files that may name `fuxx_browser_ui`, exactly (a listed file that
    doesn't name it fails too); no agent, file, terminal or git file among them.
  - `shell_quoting_is_written_once`: the `'\''` replacement only in `fuxx-base/src/shell.rs`.
  - `no_browser_code_outside_its_host`: no app file named `browser*`, `workspace_browser*`, `pane_browser*`, `link_*` or
    `auto_open*`.
- [ ] **Step 2:** the recipe in note 119, as it was really done; STRUCTURE.md's browser and kit lines.
- [ ] **Step 3:** `scripts/gate.sh`: PASS. Commit `test: gate rules for feature crates (Arch 4a)`.

### Task 7: Measure, review, fix, docs

- [ ] **Step 1:** Task 1 Step 1's figures again, side by side in note 119, `cargo xtask cycle` too; each goal of the spec
  checked with its command.
- [ ] **Step 2:** the full `scripts/ui-shots.sh`: PASS, 0 look different. Both self-tests.
- [ ] **Step 3:** one whole-branch review on the most capable model; re-grade; one fix pass (each fix's test seen failing
  first); the gate and the full screenshots again.
- [ ] **Step 4:** note 119 "Built" and "Your check"; Roadmap, Plan Tracker, Progress Log. Commit. Merge and push wait for
  the user's word.
