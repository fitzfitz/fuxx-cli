# Arch 3a — the UI kit (`fuxx-ui`) — design

Status: **written 2026-12-25**, builder-checked (its four questions settled below as my calls, "Builder check"). Your words: "lanjut Arch 3a" → "lu yang pilih aja, ambil keputusan terbaik. pastikan
kita selalu mengutamakan scalability, performance dan the best code architecture". Every open point below is my call,
marked "Call:". The parent design is `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3,
"The shell"); this one settles its first half. In [[40 - Roadmap]] as **Arch 3a**, after M11be.

## Why

The parent design's phase 3 has two halves. Arch 3a builds the bottom one: **`crates/fuxx-ui`**, the layer-2 crate
every GPUI view in fuxx draws with (theme, tokens, icons, the shared components, the macOS platform pieces), with
**one** anchored popup, **one** list stepper and **one** list filter in place of the copies counted on 2026-12-09 and
re-counted today. Arch 3b then builds `fuxx-workspace` (traits, registries, bus, `Setting`) on top of it; the order is
forced, since `fuxx-workspace` draws with `fuxx-ui`.

Call (approach A, of two): the kit first, the shell second. The other order (the `TabItem` registry first, inside the
app, then both crates) moves most code twice and leaves the kit's duplicates for the features to copy again.

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots, same settings file, same
keys. This is the parent design's rule and holds here without exception.

## How the three priorities shape it

- **Architecture:** the kit names no feature and no `Appearance` field. What it needs from settings it owns as small
  typed globals that the app writes (the shape Arch 3b's `Setting` trait formalises). Every piece goes through the
  crate's one door (`lib.rs`).
- **Scalability:** a new popup, list or filter is a call into the kit with options, not a copy; a new theme reader
  writes `cx.theme()`, not a path through the app's settings struct.
- **Performance:** no behaviour change means no new work per frame. The stepper and the filter are pure functions
  over slices (no allocation per step); the theme read is a borrow of one global (as today). The crate split must not
  slow builds: touch-one-file rebuild timings are measured before and after (parent design, "Measure, don't assume").

## What it looks like today (measured 2026-12-25)

- The app crate: ~260k lines. The kit's candidates and what ties them to the app:

| Module (lines) | Ties into the app |
|---|---|
| `theme` (1,129), `ui_tokens` (419), `tab_color` (100) | none outside themselves |
| `icons` (207), `hover_delay` (99), `caret_blink` (149), `native_notify` (395), `undo_history` (89) | none |
| `menu_row` (74), `overlay_panel` (73, holds `filter_box`), `scrollbar` (254), `status_mark` (319) | `terminal_view::hsla` (a colour conversion), `cursor_look`, `name_input` |
| `name_input` (921, the one text field), `cursor_look` (346) | `Appearance` (theme, `CursorShapeSetting`), `terminal_view::hsla` |
| `logos` (157), `file_icons` (321) | `Appearance.theme` (tone, dark or light) |
| `reduce_motion` (199), `sounds` (355) | `Appearance.animations`, `Appearance.sound_on/sound_links` |
| `app_icon` (32), `drag_out` (267) | `native_notify`; `md_preview::link_target` |
| `festive` (527) | `Appearance.theme`, `agent_tab::Colors`, `activity::local_day`, `terminal_view::hsla` |

- `Appearance` is read 213 times; **93 of them only for `.theme`**.
- The daemon's run-loop slice (`fuxx-term/src/daemon/mod.rs:394`, objc2, GPUI-free) waits since Arch 2b for "platform
  code" to have a home.
- **Popups:** 17 kinds (about 28 call sites) anchored or placed by hand (context menu, tab menus ×2, new-tab menu, notifications, the
  sidebar's New menu, ten agent-box menus through `menu_frame_at`, the effort side panel, three status-bar popovers,
  the Preview outline, the font menu, the address suggestions, five top panels). Each picks its anchor and its dismissal
  itself.
- **Stepping:** 13 copies: wrap (`host_picker::move_selection`, used by 3; `new_tab_menu::step`; welcome) or clamp
  (context menu, folder picker, file tree, slash/@ lists, sections, tool modal, rewind, ask), one with a "past the end
  is none" rule (address suggestions); some skip rows (headings, separators, disabled, "… N more"); some scroll the
  choice into view.
- **Filtering:** matching is already shared (`fuxx_text::fuzzy`: `fuzzy`, `fuzzy_path`, `loose`); what's copied is
  the plain substring test (host picker, file tree, help shortcuts, help commands: each lowercases every row on every
  keystroke) and the "rank, keep the choice by key" glue around it.

## The target

```
crates/fuxx-ui/                 layer 2 · GPUI · names no feature, no Appearance field
├── src/lib.rs                  the one door: theme, icons, marks, components, platform; `init(cx)`
├── theme/      Theme · UiColors · tokens · tab colours · hsla · the ActiveTheme global + `cx.theme()`
├── icons/      Icon (lucide) · Logo art · file icons
├── marks/      the status mark (what a session is doing)
├── components/ menu row · overlay shell · filter box · text input (+ undo) · cursor look · caret blink ·
│               hover delay · scrollbar · popup (placement + dismissal) · list stepper · festive snow
└── platform/   banners (UserNotifications) · app icon · reduce motion · sounds · drag out
```

- Call: `fuxx-ui` holds the **only** theme global. `Appearance.theme` goes; its 93 readers read `cx.theme()`
  (`ActiveTheme`, Zed's shape); the places that set a theme set it through `fuxx_ui::theme::set` (one writer). Two
  copies of the theme would be a second source of truth; this removes the first.
- Call: settings the kit needs (`animations`, the sound switches and links, the cursor shape) are typed globals the
  kit owns (`Motion`, `SoundPrefs`, `CursorShape`). Like the theme, **their `Appearance` fields go** (one source of
  truth): their ~24 readers in the app read the kit's globals, the app writes them when its settings load or change,
  and the scenes that set `a.animations`/`a.cursor_style` set the kit's global instead.
- Call: **a kit module owns the parsing of its own keys** (`theme`, `background`, `chrome-canvas`, `selection-*`;
  `sound-*`): `theme::resolve` and the sound keys move with their modules and read the entries from `fuxx_base::config`
  (the generic `switch_from_entries` moves there too). This is the shape Arch 3b's `Setting` trait wraps (each crate
  owns its keys), so nothing moves twice. The app keeps where the file is, the plugin themes' listing (it passes their
  text in), and the Settings pages.
- Call: the run-loop slice goes to **`fuxx-base::platform`**, not `fuxx-ui`: the daemon is GPUI-free and layer 1 may
  not depend on layer 2. GPUI-free platform code lives in the foundation, GPUI platform code in the kit. This closes
  Arch 2b's deferred item at its root.
- Call: the web view (`pane_browser`, the WK helpers `mermaid_render` takes from `browser`) stays with the browser
  feature for Arch 4. It is tied to browser state (`crate::browser`), and pulling it apart is the browser crate's job;
  noted in the milestone as a deliberate deferral, not a leftover.
- Call: `mark_view` stays in the app (it uses `chrome_cache`, which uses the workspace: Arch 3b).
- Ties cut by moving a value, not a dependency: `hsla` moves into the kit (`terminal_view` re-imports it); `festive`
  takes the agent colours as an argument and its "local day" from `fuxx_base::clock`; `drag_out` takes the link
  resolver as an argument (a closure or a small trait object, builder's choice); `logos`/`file_icons` read
  `cx.theme()`.

### The popup

One `fuxx_ui::popup` that owns **where** a popup sits and **when** it closes; what's inside stays the caller's.

- `Placement`: `At { point, flip }` (the context menu's flip-then-snap), `Corner { of: Bounds, corner, offset }`
  (agent-box menus, status-bar popovers, Preview outline, font menu, suggestions), `TopCentre { top }` (the five top
  panels), `Fixed { left, bottom }` (the sidebar's New menu). Plus `snap` (4 or 8 pt) and `priority` (the effort
  panel's 1).
- `Dismiss`: `Backdrop { buttons: Left | LeftAndRight, resend_right }` (the window-wide catcher; the context menu
  resends a right press after 2 frames), or `PressOutside { except: Vec<Bounds> }` (chip, gauge, strip, outline
  button, effort panel). `escape: bool`, `on_blur: bool`, a `busy` guard (the branch switcher), and the
  "don't reopen on the same click" stamp (`chip_closed_at`) as a kit helper.
- Every one of the 17 kinds moves onto it, each with today's options.
- Call: tooltips, the Graph panel's hover card, the file tab's mark tip and the ask bar aren't popups (nothing to
  dismiss) but are anchored the same way: they use the same `Placement` with no `Dismiss`. So `anchored(` appears only
  in the kit, which is what lets the gate keep it there.

### The list stepper

One pure `fuxx_ui::components::list::step(current: Option<usize>, len, delta, rule) -> Option<usize>` plus
`StepRule { ends: Wrap | Clamp | NoneAtEnds, from_none: First | Last | ByDirection, selectable: Option<&[usize]> }`,
and a `keep_by_key` helper for refilters. Call: the find bar's next/previous match (`file_tab::step`, the same
wrap-by-direction rule with `%`) is a 14th copy and moves too (palette, branch switcher, host picker keep the chosen row's key; the rest
go back to the top). Scrolling the choice into view stays the caller's (it owns the scroll handle). All 13 copies
move onto it with their current rule. No new keys (no list binds Home/End/PageUp/PageDown today; none is added).

### The list filter

- The matcher stays in `fuxx_text::fuzzy` (GPUI-free, layer 1): it gains `Needle` (the query lowercased once, then
  `contains`/`prefix` tests that don't allocate per row). Host picker, file tree, help shortcuts and help commands
  move onto it. Call: matching belongs with the other matchers, not in the GPUI kit.
- The filter **box** (`overlay_panel::filter_box`, the input row) moves into the kit as is.
- Ranking stays with each caller (it is a real difference: score, kept order, frecency, sections, caps).

## Goals

1. `crates/fuxx-ui` exists, builds and tests alone (`cargo test -p fuxx-ui`), is in cargo-deny's GPUI `wrappers`, has
   the new-crate `[lints]` table, and no file over 800 lines of code.
2. The modules above live there; the app reaches them only through `fuxx_ui::…`. No `crate::theme`, `crate::icons`
   (…) left in the app.
3. `Appearance` has no `theme` field; `cx.theme()` everywhere.
4. One popup, one stepper, one substring matcher; the counts above go to 1 each, checked by `source_scan` rules so they
   cannot return: `anchored(` outside `fuxx-ui` fails; index stepping (`rem_euclid(` or `% ` on a list length,
   `saturating_sub(1)`/`min(last)` beside an up/down action) outside the kit fails, with a short written allowlist for
   the unrelated `rem_euclid` uses (dates, activity, snow, tokens, the CLI, the graph's lanes).
5. Run-loop slice in `fuxx-base::platform`; `fuxx-term` no longer names `NSRunLoop`.

## Non-goals and anti-goals

- No behaviour change, no new setting, no new key, no look change. Anti-goal: a popup that now closes on a click it
  used to ignore, or a list that now wraps where it clamped.
- Not `fuxx-workspace`, the traits, the bus or `Setting` (Arch 3b).
- Not the web view, `mark_view`, `chrome_cache`, fonts loading (later phases).
- No GPUI upgrade, no new runtime dependency.

## Constraints

- Runs alone: no other branch in flight (checked 2026-12-25: only `master`).
- Every commit builds and passes (bisectable); a move commit carries only the edits the move needs; logic changes
  (the popup, the stepper, the theme global) in their own commits.
- The gate (`scripts/gate.sh`) per task; the full `scripts/ui-shots.sh` at the end, before and after the review.
- **Screenshot proof:** the references in `tests/ui-shots-ref/` are stale (393 parts "look different" today, from
  milestones since 2026-12-14). Call: the first task refreshes them **from master** (`--update-refs`), committed alone,
  so the branch's run must show **0 look different**; any difference is a failure to explain and fix (parent design).
- Measure, don't assume: `cargo build --timings` and a touch-one-file rebuild (`theme.rs`, a feature file) before and
  after, recorded in the milestone note. Call: **recorded, not a pass/fail bar** (as Arch 2c): a kit file's rebuild
  now builds the kit and then the app. A feature file's rebuild more than 25% slower is a finding to explain (and fix
  if it has a cause, e.g. a generic that should be `dyn`).

## Testing

- Moved tests keep their names; the count only grows. New unit tests: `step` (wrap, clamp, none-at-ends, from none,
  selectable, empty list), `keep_by_key`, `Needle` (case, empty, non-ASCII), `Placement` maths (flip, snap, corner
  offsets) as pure functions; `ActiveTheme` set/read.
- Each moved popup keeps its scene; the scenes are the proof that placement and dismissal didn't move.
- Your check on the Mac (GUI, can't be seen from here): right-click menus, tab menus, the new-tab menu, ⌘K, the
  branch switcher, the status-bar popovers, the agent box's chips, a theme switch.

## Builder check (2026-12-25)

A fresh reader asked four things; all settled above as my calls: the kit's other settings leave `Appearance` too;
`anchored(` and index stepping are kept in the kit by scan rules (tooltips use `Placement`; the find bar's step is in);
a kit module parses its own keys; build timings are recorded, with a 25% line that makes a finding.

## Left to the builder

Module names inside the kit (within the tree above), how `drag_out` takes its resolver, the source-scan rule's exact
patterns, the order of moves inside a task.
