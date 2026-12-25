# Arch 3a — the UI kit (`fuxx-ui`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the app's shared GPUI pieces (theme, tokens, icons, marks, components, macOS platform) become the layer-2
crate `fuxx-ui`, with one popup, one list stepper and one substring matcher in place of the copies, and nothing a user
sees changed.

**Architecture:** seven tasks, each ending green on `scripts/gate.sh`. Task 1 records the baseline (fresh screenshot
references from master, timings) and makes the empty crate plus the foundation pieces it needs. Task 2 moves the theme
and makes it the kit's one global. Tasks 3–4 move the components and the platform pieces with the kit's own settings
globals. Tasks 5–6 merge the copies (popup; stepper and matcher) with gate rules so they can't return. Task 7 measures,
reviews, fixes and writes the docs. Move commits carry only the edits the move needs; logic in its own commits.

**Tech Stack:** Rust 2024, Cargo workspace, GPUI (pinned rev, untouched), objc2 (existing), `fuxx-base`, `fuxx-text`.

**Spec:** `docs/superpowers/specs/2026-12-25-arch3a-ui-kit-design.md` (parent:
`docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md`, phase 3).

## Global Constraints

- No behaviour change: no new setting, key, look or file format; moved tests keep their names; the test count only grows.
- The screenshot run against the refreshed references shows **0 look different** (spec "Screenshot proof").
- `fuxx-ui` names no feature and no `Appearance` field; the app reaches it only through `fuxx_ui::…` (its `lib.rs`).
- Layering: `fuxx-base`/`fuxx-text` (layers 0–1) never depend on `fuxx-ui`; GPUI only in `fuxx-ui` and the app
  (cargo-deny `wrappers`).
- New crate: `version.workspace = true`, the `[lints]` table of note 50 rule 12, `//!` header on every file, tests in
  sibling `*_tests.rs`, no code file over 800 lines.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name.
- Never "ACP" in user-facing words; never run `fuxx` by name; scratch via `fuxx_base::test_temp`.
- Build timings recorded, not a bar; a feature file's touch rebuild > 25% slower is a finding to explain.

## Review Focus

1. A theme change (Settings → Appearance, a plugin theme, light/dark follow) must redraw every view: the six
   `observe_global::<Appearance>` observers now also need the theme global — pinned by Task 2's
   `changing_the_theme_reaches_observers`.
2. A popup's dismissal must be exactly today's: right-click on the context menu's backdrop resends, the agent-box chip
   doesn't reopen on its own click, the branch switcher ignores clicks while busy — pinned by Task 5's `dismiss_*` tests.
3. Stepping on an empty list, from nothing chosen, and over a list whose only rows are headings must not panic or pick
   a heading — pinned by Task 6's `step_*` tests.
4. A filter query with capitals or non-ASCII letters must match as today (`Ä` vs `ä`, Turkish dotted I unchanged from
   today's `to_lowercase`) — pinned by Task 6's `needle_*` tests.
5. The background service (daemon) must still pump its run loop after the move to `fuxx-base` — pinned by Task 1's
   `run_loop_slice_returns_after_the_slice`.

---

### Task 1: Baseline, the crate, the foundation pieces

**Files:**
- Modify: `tests/ui-shots-ref/*` (refreshed from master, its own commit, first)
- Create: `crates/fuxx-ui/Cargo.toml`, `crates/fuxx-ui/src/lib.rs`
- Modify: root `Cargo.toml` (`[workspace.dependencies] fuxx-ui`), `deny.toml` (`wrappers` += `fuxx-ui`),
  `crates/fuxx/Cargo.toml`, `crates/fuxx/src/source_scan_tests.rs` (scan covers `crates/fuxx-ui`)
- Create: `crates/fuxx-base/src/platform.rs`, `platform_tests.rs`; Modify: `crates/fuxx-base/src/lib.rs`,
  `crates/fuxx-base/Cargo.toml` (objc2 under `cfg(target_os = "macos")`), `crates/fuxx-term/src/daemon/mod.rs`,
  `crates/fuxx-term/Cargo.toml` (drop `NSRunLoop`/`NSDate` features if unused)
- Modify: `crates/fuxx-base/src/config.rs` (+ tests) and `crates/fuxx/src/appearance.rs` (`switch_from_entries` moves)

**Interfaces:**
- Produces: `fuxx_base::platform::run_loop_slice(slice: std::time::Duration)`;
  `fuxx_base::config::switch_from_entries(entries: &[Entry], key: &str, default: bool) -> (bool, Vec<String>)` (the setting and a warning per invalid value)
  (today's signature and return, unchanged); crate `fuxx-ui` with `pub fn init(cx: &mut gpui::App)` (empty for now).

- [ ] **Step 1:** on master's tree (this branch has no code yet), `scripts/ui-shots.sh --update-refs`, then a second
  plain run. Expected: `0 look different` on the second run (the scenes are deterministic). Commit the references alone:
  `test(ui-shots): references refreshed from master (Arch 3a baseline)`.
- [ ] **Step 2:** record the baseline in the ledger: test count (`scripts/gate.sh` test summary), `cargo build
  --timings` total, touch-one-file rebuild of `crates/fuxx/src/theme.rs` and `crates/fuxx/src/agent_tab/mod.rs`
  (three runs each, median).
- [ ] **Step 3: failing tests:** in `platform_tests.rs`, `run_loop_slice_returns_after_the_slice` (a 20 ms slice
  returns in ≥ 20 ms and < 500 ms); move `switch_from_entries`' tests into `config_tests.rs` under their names.
  Run `cargo test -p fuxx-base platform config`. Expected: FAIL (not defined).
- [ ] **Step 4:** move `run_loop_slice` (`fuxx-term/src/daemon/mod.rs:394`) and `switch_from_entries` (with its
  helper, if any) into `fuxx-base`; callers import them. Run: `cargo test -p fuxx-base -p fuxx-term`. Expected: PASS.
- [ ] **Step 5:** create `fuxx-ui` (lib door, `init`, lints, deny `wrappers`), the app depends on it and calls
  `fuxx_ui::init(cx)` first in its init order. Run: `scripts/gate.sh`. Expected: all PASS (deny included).
- [ ] **Step 6: commit** `feat(base): the run-loop slice and the switch reader in the foundation (Arch 3a)` and
  `feat(ui): the fuxx-ui crate (Arch 3a)`.

### Task 2: The theme, one global

**Files:**
- Move: `crates/fuxx/src/{theme,ui_tokens,tab_color}.rs` (+ `*_tests.rs`, `theme_code_tests.rs`) →
  `crates/fuxx-ui/src/theme/` (split `theme.rs` under 800: `colors`, `resolve`, `builtin`, `mod`)
- Move: `hsla` from `crates/fuxx/src/terminal_view.rs:3039` → `crates/fuxx-ui/src/theme/`
- Create: `crates/fuxx-ui/src/theme/active.rs` (+ `active_tests.rs`)
- Modify: `crates/fuxx/src/appearance.rs` (field `theme` removed), its 93 `.theme` readers, the 6
  `observe_global::<Appearance>` sites, `ui_shots` `shot_appearance`

**Interfaces:**
- Consumes: Task 1's crate.
- Produces: `fuxx_ui::theme::{Theme, UiColors, hsla, resolve, ActiveTheme, set_theme, GlobalTheme}`;
  `pub trait ActiveTheme { fn theme(&self) -> &Theme; }` implemented for `gpui::App`;
  `pub fn set_theme(cx: &mut App, theme: Theme)` (the one writer; GPUI notifies `observe_global::<GlobalTheme>`).
  Plugin themes: `resolve` takes the plugin theme texts as an argument (the app lists them).

- [ ] **Step 1: failing tests** in `active_tests.rs`: `the_theme_set_is_the_theme_read` (set a light theme, `cx.theme()`
  is it), `changing_the_theme_reaches_observers` (an entity observing `GlobalTheme` sees one call per `set_theme`).
  Run `cargo test -p fuxx-ui theme`. Expected: FAIL.
- [ ] **Step 2:** move commit: the three modules and `hsla` into `fuxx-ui/src/theme/` with their tests (paths only).
  Run `cargo test -p fuxx-ui`. Expected: moved tests PASS, the two new FAIL.
- [ ] **Step 3:** `active.rs` (`GlobalTheme(Theme)`, `ActiveTheme`, `set_theme`). Expected: PASS.
- [ ] **Step 4:** logic commit in the app: `Appearance.theme` removed; every reader → `cx.theme()` (or `&Theme`
  passed in where no `App` is at hand); every place that built `Appearance` with a theme calls `set_theme`; the six
  observers also observe `GlobalTheme`; scenes set the theme with `set_theme`. Run `scripts/gate.sh`. Expected: PASS;
  `grep -rn 'Appearance>()\s*\.theme' crates/fuxx/src` empty.
- [ ] **Step 5: commit** `refactor(ui): the theme moves to fuxx-ui (Arch 3a)` then
  `refactor(theme): one theme global, read through cx.theme() (Arch 3a)`.

### Task 3: The components

**Files:**
- Move to `crates/fuxx-ui/src/icons/`: `icons.rs`, `logos.rs` (`LogoArt`), `file_icons/`
- Move to `crates/fuxx-ui/src/marks/`: `status_mark.rs`
- Move to `crates/fuxx-ui/src/components/`: `menu_row.rs`, `overlay_panel.rs` (with `filter_box`), `scrollbar.rs`,
  `hover_delay.rs`, `caret_blink.rs`, `name_input.rs` (split under 800) + `undo_history.rs`, `festive/`
- Modify: their callers in `crates/fuxx/src` (paths), `assets` lookup if icons load by path

**Interfaces:**
- Consumes: Task 2's `ActiveTheme`, `hsla`.
- Produces: `fuxx_ui::{icons::{Icon, LogoArt, file_icon}, marks::StatusMark, components::{menu_row, overlay_shell,
  filter_box, NameInput, ScrollbarState, HoverDelay, CaretBlink, snow}}` — the items keep today's names and
  signatures except: `festive::snow` takes `agent_colors: SnowColors` (the two colours it reads from
  `agent_tab::Colors` today) and reads the local day from `fuxx_base::clock`.

- [ ] **Step 1: failing test** in `crates/fuxx-ui/src/components/festive/snow_tests.rs`:
  `snow_falls_on_the_local_day` (the date rule `activity::local_day` gave, now from `fuxx_base::clock`, same days
  in and out as today's tests). Expected: FAIL (not defined).
- [ ] **Step 2:** move commits per group (icons, marks, components), each green on `cargo test -p fuxx-ui` and
  `cargo test -p fuxx --bin fuxx`.
- [ ] **Step 3:** the festive cut (`SnowColors`, the clock); `local_day` moves to `fuxx_base::clock` if the app's
  `activity` still needs it (both read it there). Expected: PASS.
- [ ] **Step 4:** `scripts/gate.sh`. Expected: PASS; `grep -rn 'crate::\(icons\|logos\|menu_row\|overlay_panel\|scrollbar\|hover_delay\|caret_blink\|name_input\|undo_history\|status_mark\|festive\|file_icons\)\b' crates/fuxx/src` empty.
- [ ] **Step 5: commit** `refactor(ui): icons, marks and components move to fuxx-ui (Arch 3a)` (+ the festive cut
  as its own commit).

### Task 4: The kit's settings and the platform

**Files:**
- Create: `crates/fuxx-ui/src/settings.rs` (+ tests): `Motion`, `SoundPrefs`, `CursorShape` globals and their
  key parsing
- Move to `crates/fuxx-ui/src/components/`: `cursor_look.rs`
- Move to `crates/fuxx-ui/src/platform/`: `native_notify.rs`, `app_icon.rs`, `reduce_motion.rs`, `sounds.rs`,
  `drag_out.rs`
- Modify: `crates/fuxx/src/appearance.rs` (fields `animations`, `cursor_style`, `sound_on`, `sound_links` removed;
  their parsing moves to the kit), their ~24 readers, `ui_shots/chrome_parts.rs`, `ui_shots/agent_box.rs` and every
  scene that sets them

**Interfaces:**
- Consumes: Task 1's `switch_from_entries`; Task 3's components.
- Produces: `fuxx_ui::settings::{Motion { animations: bool }, SoundPrefs { on: [bool; SOUNDS], links: [String; SOUNDS] },
  CursorShape (today's CursorShapeSetting, renamed), load(entries: &[Entry], cx: &mut App)}` — `load` parses the kit's
  keys and sets the three globals; the app calls it wherever it rebuilt `Appearance` from entries.
  `fuxx_ui::platform::drag_out::start(…, resolve: &dyn Fn(&str) -> Option<LinkTarget>)` — the link resolver passed in
  (`LinkTarget` moves with it; `md_preview` builds it).

- [ ] **Step 1: failing tests** in `settings_tests.rs`: `the_kit_reads_its_keys` (entries with `animations = off`,
  `sound-enter = off`, `cursor-style = bar` set the three globals as `Appearance` read them before; the same key
  names), `missing_keys_keep_the_defaults`. Expected: FAIL.
- [ ] **Step 2:** move commits (cursor look, platform modules) with their tests; `drag_out` takes the resolver.
  Expected: moved tests PASS.
- [ ] **Step 3:** `settings.rs`; logic commit: the four fields leave `Appearance`, readers read the kit's globals,
  scenes set them. Run `scripts/gate.sh`. Expected: PASS; `grep -rn '\.\(animations\|cursor_style\|sound_on\|sound_links\)\b' crates/fuxx/src | grep Appearance` empty.
- [ ] **Step 4: commit** `refactor(ui): platform pieces move to fuxx-ui (Arch 3a)` and
  `refactor(ui): the kit owns its settings (motion, sounds, cursor) (Arch 3a)`.

### Task 5: One popup

**Files:**
- Create: `crates/fuxx-ui/src/components/popup/{mod,placement,dismiss}.rs` (+ `placement_tests.rs`, `dismiss_tests.rs`)
- Modify: every popup site in the spec's list (context menu `workspace_menu.rs:491`, `tab_menu.rs:485`,
  `pane_tab_menu.rs:322`, `new_tab_menu.rs:1462`, `title_area.rs:341`, `sidebar.rs:2744`, `agent_box/menus.rs:39`
  and `:1118`, `agent_tab/popover.rs:167`, `status_bar/mod.rs:686`, `status_bar/ports_popover.rs:73`,
  `resources_popover.rs:92`, `file_tab/preview.rs:1105`, `preferences.rs:1594`, `browser_tab.rs:947`, `top_panel`
  `workspace.rs:4630` and its five users) and the anchored non-popups (`changes_panel.rs:1796`, `right_sidebar.rs:403`,
  `file_tab/mod.rs:8489`, `file_tab/ask.rs`, `graph_panel.rs:756`)
- Modify: `crates/fuxx/src/source_scan_tests.rs` (rule)

**Interfaces:**
- Produces: `fuxx_ui::popup::{Placement, Corner, Dismiss, Buttons, popup, placed, origin, ClosedAt}`:
  - `pub enum Placement { At { point: Point<Pixels>, flip: bool }, Corner { of: Bounds<Pixels>, corner: Corner,
    offset: Point<Pixels> }, TopCentre { top: Pixels }, Fixed { left: Pixels, bottom: Pixels } }` with
    `snap: Pixels` and `priority: usize` on a `Placed { placement, snap, priority }` builder.
  - `pub fn origin(p: &Placed, size: Size<Pixels>, window: Size<Pixels>) -> Point<Pixels>` (pure: flip, snap).
  - `pub enum Dismiss { Backdrop { buttons: Buttons, resend_right: bool }, PressOutside { except: Vec<Bounds<Pixels>> } }`
    plus `escape: bool`, `on_blur: bool`, `busy: bool` on a `Closing` builder; `on_close: impl Fn(&mut Window, &mut App)`.
  - `pub fn popup(placed: Placed, closing: Closing, content: impl IntoElement) -> impl IntoElement` and
    `pub fn placed(placed: Placed, content: impl IntoElement) -> impl IntoElement` (no dismissal: tooltips).
  - `ClosedAt` — the "don't reopen on the same click" stamp (`chip_closed_at` today): `stamp()`, `just_closed() -> bool`.

- [ ] **Step 1: failing tests:** `placement_tests.rs` — `at_flips_up_and_left_near_the_edges`,
  `snap_keeps_8pt_from_the_window`, `corner_offsets_each_corner`, `top_centre_is_48pt_down` (values from today's
  `context_menu::place`, `menu_frame_at`, `above_bar`, `top_panel`); `dismiss_tests.rs` — `dismiss_backdrop_left_only`,
  `dismiss_right_press_is_resent`, `dismiss_press_inside_an_exception_stays_open`, `dismiss_busy_ignores_presses`,
  `closed_at_suppresses_the_reopening_click`. Expected: FAIL.
- [ ] **Step 2:** the popup module (pure `origin` and the dismissal decision as functions the views call). Expected: PASS.
- [ ] **Step 3:** each site onto `popup`/`placed`, one commit per group (menus; agent box; status bar; panels and
  tooltips), each green on the app's tests and its scenes (`scripts/ui-shots.sh <scene>` for the group's scenes).
- [ ] **Step 4:** scan rule `no_anchored_outside_the_kit` (fails on `anchored(` under `crates/` outside
  `crates/fuxx-ui`); watch it fail on a planted line, then pass. Run `scripts/gate.sh`. Expected: PASS.
- [ ] **Step 5: commit** `feat(ui): one popup (placement and dismissal) (Arch 3a)`, then
  `refactor: every popup and anchored tip on fuxx-ui's popup (Arch 3a)` (per group).

### Task 6: One stepper, one matcher

**Files:**
- Create: `crates/fuxx-ui/src/components/list.rs` (+ `list_tests.rs`)
- Modify: `crates/fuxx-text/src/fuzzy.rs` (+ tests): `Needle`
- Modify (stepping): `host_picker.rs:71` (+ `palette.rs:598`, `branch_switcher.rs:1081`), `new_tab_menu.rs:473`,
  `context_menu.rs:266`, `folder_picker.rs`, `file_tree.rs:478`, `agent_tab/mod.rs:4843` and `:4958`,
  `browser_tab.rs:625`, `welcome_items.rs:72`, `preferences.rs:321`, `agent_tool_modal.rs:212`,
  `agent_tab/rewind.rs:243`, `agent_ask.rs:233`, `file_tab/mod.rs:459`; refilter keep-by-key in `palette.rs:557`,
  `branch_switcher.rs:1065`, `host_picker.rs:198`
- Modify (matching): `host_picker.rs:52`, `file_tree.rs:575,681`, `help_shortcuts.rs:326`, `help_commands.rs:153`
- Modify: `source_scan_tests.rs` (stepping rule + allowlist)

**Interfaces:**
- Produces: `fuxx_ui::list::{step, StepRule, Ends, FromNone, keep_by_key}`:
  `pub enum Ends { Wrap, Clamp, NoneAtEnds }`, `pub enum FromNone { First, Last, ByDirection }`,
  `pub struct StepRule<'a> { pub ends: Ends, pub from_none: FromNone, pub selectable: Option<&'a [usize]> }`,
  `pub fn step(current: Option<usize>, len: usize, delta: i32, rule: &StepRule) -> Option<usize>`,
  `pub fn keep_by_key<K: PartialEq>(chosen: Option<&K>, keys: impl Iterator<Item = K>) -> usize` (index of the kept
  key, else 0).
  `fuxx_text::fuzzy::Needle` — `new(query: &str)`, `is_empty()`, `in_text(&self, hay: &str) -> bool` (case-insensitive
  substring as `to_lowercase` today), `starts(&self, hay: &str) -> bool`.

- [ ] **Step 1: failing tests** in `list_tests.rs`: `step_wraps_both_ends`, `step_clamps_both_ends`,
  `step_none_past_the_ends`, `step_from_none_first_last_or_by_direction`, `step_over_selectable_skips_headings`,
  `step_on_an_empty_list_is_none`, `step_when_nothing_is_selectable_is_none`, `keep_by_key_finds_the_chosen_row`,
  `keep_by_key_falls_back_to_the_top`; in fuzzy's tests: `needle_ignores_case`, `needle_empty_matches_all`,
  `needle_non_ascii_lowercases_as_today` (`"ÄBC"` in `"xäbcx"`), `needle_starts`. Expected: FAIL.
- [ ] **Step 2:** `list.rs`, `Needle` (lowercase the query once; compare row by row with `char::to_lowercase` per
  char, no `String` per row). Expected: PASS.
- [ ] **Step 3:** every stepping copy onto `step` with its current rule (the table in the spec); every substring
  filter onto `Needle`; one commit per group, green each.
- [ ] **Step 4:** scan rule `no_index_stepping_outside_the_kit` with the allowlist (dates, activity, snow, tokens, the
  CLI, the graph's lanes); planted line fails, then passes. `scripts/gate.sh`. Expected: PASS.
- [ ] **Step 5: commit** `feat(ui): one list stepper; feat(text): a needle for plain filters (Arch 3a)`, then
  `refactor: every list steps and filters through them (Arch 3a)`.

### Task 7: Measure, screenshots, review, docs

- [ ] **Step 1:** the timings again (Task 1 Step 2's commands); `cargo xtask tidy` count; test count. Expected: count ≥
  baseline; tidy files over 800 not more than before.
- [ ] **Step 2:** full `scripts/ui-shots.sh`. Expected: all passed, **0 look different**; any difference explained and
  fixed before the review.
- [ ] **Step 3:** the whole-branch review (Opus) on the review package, the spec and this plan's Review Focus; one fix
  pass, each fix RED→GREEN; full screenshots again.
- [ ] **Step 4:** docs: note `113 - Milestone Arch 3a - UI Kit.md` (built, measured, review and fixes, your check),
  Roadmap, Progress Log, STRUCTURE.md's map for `fuxx-ui`, note 50's rule 13 (the popup, stepper and needle doors).
  Commit `docs: Arch 3a built and reviewed`.
