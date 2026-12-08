# Festive Snow Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In season (Dec 1 – Jan 6), snow falls behind every agent tab's chat and settles in a drift at the pane's
bottom, at 20 frames a second (30 at first; the user chose 20 after the measure), stopped whenever it can't be seen; a Festive switch and one constant turn it off.

**Architecture:** A pure module (`festive/snow.rs`: season, flakes, drift, clock, when to tick) and one GPUI view
(`festive/snow_view.rs`) painted on a canvas. The view is a **sibling** of the cached `AgentTab` in the pane (GPUI
dirties every ancestor of a notified view, `window.rs` `mark_view_dirty`), so a snow frame never re-renders the chat.
A timer loop like the breathing cursor's notifies only the snow view.

**Tech Stack:** Rust, GPUI (pinned rev `1d2a4b3`), no new crate.

**Spec:** `docs/superpowers/specs/2026-12-08-festive-snow-design.md` (approved 2026-12-08)

## Global Constraints

- Season: **Dec 1 to Jan 6** inclusive, the machine's local date; one constant.
- Setting: `festive = on|off`, **default on**; Settings → Appearance, group "Festive", row "Festive", note
  "Snow falls behind agent chats from Dec 1 to Jan 6."
- Pace: a tick every **50 ms** (33 at first: 3.8 CPU points over the 3-point limit; the user chose 20 fps, 2026-12-08); no tick while the window isn't active, the snow wasn't drawn last frame, out of
  season, the switch off, or `cx.reduce_motion()` (Animations off or macOS Reduce motion).
- Paused time doesn't count: flakes continue from where they stopped.
- Flakes: radius **1.5–3.5 px**, fall **20–50 px/s**, about **60 in a 1000 × 800 pane** (scaled by area).
- Drift: grows from 0 to **28 px** over the first **60 s** the snow is drawn, then holds.
- Still mode (reduce motion): one paint at the drift's full height, no timer.
- Removal: **the one line** is `festive::ON` (a `const`): `false` turns every entry point off (`showing`, so the
  agent tab paints its page colour again and `behind_snow` returns the tab alone).
- Snow never draws over messages, cards or the agent box (they keep their own fills, above it).
- UI screenshots never show snow unless a scene asks (shots get a fixed out-of-season date).
- fuxx's architecture rules: feature folder, one public door (`festive/mod.rs`), tests in a sibling file, files
  ≤ 800 lines; existing files over the cap grow ≤ 50 lines (`scripts/check-file-size.sh`).
- Per-task gate: `cargo test --bin fuxx`, `cargo clippy --all-targets`, `cargo clippy --all-targets --features
  ui-shots`, `cargo fmt --check`, `scripts/check-file-size.sh`.

## Review Focus

1. December itself: every existing agent screenshot scene must look as before (the shots' date is out of season);
   pinned by Task 4's `shots_are_out_of_season` test and the full agent scenes run in Task 5.
2. The Festive switch flipped while a tab shows: the agent tab's page colour must come back at once (the tab is
   cached); pinned by Task 4's `agent-festive-off` scene, which flips the setting after the snow drew.
3. A hidden tab, a closed tab, a split showing two agent tabs: the ticker stops for a snow view that wasn't drawn,
   and two visible views tick independently; pinned by Task 3's `ticks_only_while_drawn` test of `keeps_ticking`.
4. A pane resized smaller mid-fall: flakes outside the new bounds are clipped, never drawn over the tab bar; pinned
   by Task 1's `flakes_stay_in_bounds` across sizes.
5. A light theme: flakes must still show (pale grey-blue, not white); pinned by Task 1's `light_flakes_show`.

---

### Task 1: The pure snow module

**Files:**
- Create: `src/festive/mod.rs` (the door), `src/festive/snow.rs`, `src/festive/snow_tests.rs`
- Modify: `src/main.rs` (`mod festive;`)

**Interfaces:**
- Produces (`crate::festive::snow`):
  - `pub const SEASON: ((u32, u32), (u32, u32)) = ((12, 1), (1, 6));`
  - `pub fn in_season(month: u32, day: u32) -> bool`
  - `pub fn today() -> (u32, u32)` — local month and day (`cli::local_utc_offset`, `activity::local_day`,
    `activity::civil_date`); under `feature = "ui-shots"` returns `(7, 1)` unless `ShotsDate` (Task 4) is set.
  - `pub struct Flake { pub x: f32, pub y: f32, pub r: f32, pub alpha: f32 }`
  - `pub fn flake_count(w: f32, h: f32) -> usize` — `(w * h / 800_000.0 * 60.0).round()`, clamped to 8..=160.
  - `pub fn flakes(w: f32, h: f32, t: f32) -> Vec<Flake>` — pure in (index, w, h, t); each flake's start, speed,
    size and sway from a hash of its index; `y` wraps from below the bottom back to above the top.
  - `pub const DRIFT_FULL: f32 = 28.0; pub const DRIFT_GROW_SECS: f32 = 60.0;`
  - `pub fn drift_height(t: f32) -> f32` — ease-out from 0 to `DRIFT_FULL`, held after.
  - `pub fn drift_outline(w: f32, height: f32) -> Vec<(f32, f32)>` — (x, height above the bottom) every 8 px
    from 0 to `w`, bumps from two summed sines, each between `0.6 * height` and `height`.
  - `pub fn flake_rgb(dark_page: bool) -> Rgb` — dark: `#F4F7FB`; light: `#B9C8DA`.
- `festive/mod.rs`: `pub const ON: bool = true;` with the comment "false removes festive snow everywhere", and
  `pub mod snow;` (Task 3 adds `snow_view`).

- [ ] **Step 1: Write the failing tests in `snow_tests.rs`**

`season_edges` (`in_season(11, 30)` false, `(12, 1)` true, `(12, 31)` true, `(1, 1)` true, `(1, 6)` true, `(1, 7)`
false, `(7, 1)` false); `flakes_are_pure` (same w, h, t → equal vecs); `flakes_wrap` (for each index, a `t` one
fall period later gives the same `y` within 0.01); `flakes_stay_in_bounds` (for w, h in `[(300, 200), (1000, 800),
(2400, 1400)]` and t in `[0, 7.3, 120]`: `-r <= x <= w + r` and `-r <= y <= h + r`, `1.5 <= r <= 3.5`);
`count_scales` (`flake_count(1000, 800) == 60`, `(100, 100) == 8`, `(10_000, 10_000) == 160`); `drift_grows_then_holds`
(`drift_height(0.0) == 0.0`, `(60.0) == 28.0`, `(600.0) == 28.0`, non-decreasing over 0..60 in 1 s steps);
`drift_outline_fits` (all heights in `[0.6 * h, h]`, first x 0, last x `w`); `light_flakes_show` (`flake_rgb(false)
!= flake_rgb(true)` and the light one's luminance below 0.85).

- [ ] **Step 2: Run, expect them to fail to compile** — `cargo test --bin fuxx festive` → errors: module not found.
- [ ] **Step 3: Implement `snow.rs` and `mod.rs` as the Interfaces say.**
- [ ] **Step 4: Run** `cargo test --bin fuxx festive` → all pass; then the per-task gate.
- [ ] **Step 5: Commit** `git add src/festive src/main.rs` — "Chore after M11ba: festive snow, the pure part"

### Task 2: The Festive switch

**Files:**
- Modify: `src/appearance.rs` (field `pub festive: bool`, `festive_from_entries`, warnings chained like
  `agent_sweep`), `src/prefs.rs` (`pub fn festive_values(on: bool) -> Vec<String>`, like `agent_sweep_values`),
  `src/preferences.rs` (`OnOff::Festive`: key `"festive"`, label "Festive", the note from Global Constraints, search
  words `&["snow", "christmas", "holiday", "season"]`, a new Appearance group `Group { title: "Festive", rows:
  &[Switch(OnOff::Festive)] }` after "Cursor"), `src/palette_items.rs` (the settings count note gains "festive
  snow"), the existing preferences tests that list every switch.
- Modify: `src/festive/mod.rs` — `pub fn showing(cx: &App) -> bool` = `ON && cx.global::<Appearance>().festive &&
  snow::in_season(snow::today())`.

**Interfaces:**
- Consumes: `snow::in_season`, `snow::today` (Task 1).
- Produces: `Appearance::festive: bool`; `festive::showing(cx: &App) -> bool`.

- [ ] **Step 1: Failing tests** in `appearance`'s tests: `festive_reads` (`festive = off` → false; no line → true;
  `festive = on` → true; `festive = maybe` → true plus one warning naming `festive`); in `preferences`' tests:
  `OnOff::Festive.key() == "festive"`, its label "Festive", and the Appearance section listing it; update the
  tests that count or list every switch.
- [ ] **Step 2: Run** `cargo test --bin fuxx festive` → fail (no field, no variant).
- [ ] **Step 3: Implement** the Files list.
- [ ] **Step 4: Run** the per-task gate → pass.
- [ ] **Step 5: Commit** the files by name — "Chore after M11ba: the Festive switch"

### Task 3: The snow view and its clock

**Files:**
- Modify: `src/festive/snow.rs` (the clock and the tick rule), `src/festive/snow_tests.rs`
- Create: `src/festive/snow_view.rs`; `festive/mod.rs` adds `pub mod snow_view; pub use snow_view::SnowView;`

**Interfaces:**
- Produces (`snow.rs`):
  - `pub const TICK_MS: u64 = 50;` (33 at first, see Pace)
  - `pub struct Clock { elapsed: Duration, since: Option<Instant> }` with `pub fn new() -> Self` (stopped),
    `pub fn run(&mut self, now: Instant)`, `pub fn stop(&mut self, now: Instant)`, `pub fn secs(&self, now:
    Instant) -> f32`. Stopped time isn't counted.
  - `pub fn keeps_ticking(showing: bool, motion: bool, window_active: bool, drawn_since_last_tick: bool) -> bool`
    (all four true).
- Produces (`snow_view.rs`): `pub struct SnowView` (a GPUI view: `clock: Clock`, `ticking: bool`, `drawn:
  Rc<Cell<bool>>`); `impl Render`: when `!festive::showing(cx)` an empty `div()`; otherwise an absolutely filled
  `canvas` that paints the page colour (`Colors::of(theme).page`), then the drift (a filled path from
  `drift_outline(w, drift_height(t))`, colour `flake_rgb`), then each flake (`paint_quad` of a round square, the
  flake's alpha), and sets `drawn`. When motion is allowed (`!cx.reduce_motion()`) and `window.is_window_active()`
  it runs the clock and starts the ticker if not ticking; in still mode it paints at `t = DRIFT_GROW_SECS`. The
  ticker: `cx.spawn_in(window, …)` looping `cx.background_executor().timer(TICK_MS)`, each wake `keeps_ticking(…,
  drawn.replace(false))`, `cx.notify()` if so, else stop the clock, clear `ticking` and end (the pattern of
  `composer.rs` `breathe`). Under `feature = "ui-shots"`: `pub fn shot_at(&mut self, secs: f32)` freezes `t`.

- [ ] **Step 1: Failing tests:** `clock_pauses` (run at t0, stop at t0+2 s, run at t0+10 s, `secs(t0+11 s)` ≈ 3.0);
  `clock_starts_stopped` (`secs` 0 before `run`); `ticks_only_while_drawn` (`keeps_ticking(true, true, true,
  false)` false, and each of the four false → false, all true → true).
- [ ] **Step 2: Run** `cargo test --bin fuxx festive` → fail (no `Clock`).
- [ ] **Step 3: Implement** `Clock`, `keeps_ticking`, then `SnowView`.
- [ ] **Step 4: Run** the per-task gate → pass. (The view's painting is checked by Task 4's scenes and on screen.)
- [ ] **Step 5: Commit** — "Chore after M11ba: the snow view"

### Task 4: Snow behind the agent tab, and the scenes

**Files:**
- Modify: `src/agent_tab.rs` — field `snow: Entity<SnowView>` made in the constructor, `pub fn snow(&self) ->
  Entity<SnowView>`; the root's `.bg(hsla(c.page))` becomes `.when(!crate::festive::showing(cx), |d|
  d.bg(hsla(c.page)))`.
- Modify: `src/festive/mod.rs` — `pub fn behind_snow(snow: Entity<SnowView>, view: AnyElement, cx: &App) ->
  AnyElement`: `view` unchanged when `!showing(cx)`; else `div().relative().size_full()` with the snow view
  absolutely filling it first and `view` over it.
- Modify: `src/workspace.rs` (where `pane_agent_tab` is embedded with `.cached(size_full)`): build the cached
  element, then **one line**: `let view = crate::festive::behind_snow(agent.read(cx).snow(), view, cx);` with the
  comment "Festive snow: to take it out, set `festive::ON = false`" (the one line; removing this call alone would
  leave the tab's page colour off while in season).
- Modify: `src/festive/snow.rs` — `#[cfg(feature = "ui-shots")] pub struct ShotsDate(pub (u32, u32));` (a global
  `today()` reads).
- Create: `src/ui_shots/agent_festive.rs`; modify `src/ui_shots/mod.rs` and `registry.rs` (register both scenes).

**Interfaces:**
- Consumes: `SnowView`, `SnowView::shot_at` (Task 3); `festive::showing` (Task 2).
- Produces: `AgentTab::snow()`; `festive::behind_snow`; scenes `agent-festive-snow` (`Kind::Visual`,
  `Themes::Both`) and `agent-festive-off` (`Kind::State`).

- [ ] **Step 1: Failing tests:** in `snow_tests.rs`, `#[cfg(feature = "ui-shots")] shots_are_out_of_season`
  (`today()` without `ShotsDate` is `(7, 1)`, so `in_season` is false). The scenes: `agent-festive-snow` sets
  `ShotsDate((12, 24))`, opens a Claude tab beside a terminal (like `agent-idle`), feeds one exchange, `shot_at(30.0)`,
  and asserts the snow view was drawn and the agent tab's root has no background; `agent-festive-off` draws with
  `ShotsDate((12, 24))`, then sets `festive = off` through the shots' settings home and `appearance::reload`, draws
  again and asserts the snow view drew nothing and the tab's root paints the page colour again.
- [ ] **Step 2: Run** `scripts/ui-shots.sh agent-festive` → fail (scenes unknown, then assertions).
- [ ] **Step 3: Implement** the Files list.
- [ ] **Step 4: Run** `scripts/ui-shots.sh --png agent-festive` and look at both themes' PNGs: flakes behind the
  chat, none over the messages or the agent box, the drift along the bottom behind the box. Then the per-task gate.
- [ ] **Step 5: Commit** — "Chore after M11ba: snow behind the agent tab"

### Task 5: Measure, the screenshots, the review, the docs

**Files:**
- Modify: `scripts/bench/run.py` — a `cpu_snow` phase: as `cpu_base`, but the scratch HOME's settings hold
  `festive = on` or `off` (`--tag on|off`) and its saved layout (the file `restore` reads) opens one agent tab in
  front; the bench's date must be in season (it is, in December; outside it the phase refuses with a message).
- Modify: `docs/04-Development/100 - Milestone 11ba - Idle Agent Tabs.md` (a "Chore after M11ba: festive snow"
  section: what it is, the measure, the on-screen checks), `docs/06-Progress-Log/60 - Progress Log.md` (an entry
  and the snapshot line).

- [ ] **Step 1: Measure:** 5 runs each of `cpu_snow --tag on` and `--tag off`, interleaved; the medians in the note.
  Expected: under 3 percentage points apart. If not, stop and tell the user before going on.
- [ ] **Step 2: Screenshots:** every agent scene (`scripts/ui-shots.sh agent`) → passed as before (Review Focus 1),
  plus the two new scenes.
- [ ] **Step 3: Review:** one whole-branch review on the most capable model, with this plan's Review Focus; one fix
  wave, each fix test-first.
- [ ] **Step 4: Docs:** note 100's chore section with these on-screen checks: (1) snow falls behind an agent chat,
  never over text or the box; (2) the drift sits along the bottom behind the box and stops growing after a minute;
  (3) switching to another app stops it, coming back resumes without a jump; (4) a hidden tab's snow stops;
  (5) Settings → Appearance → Festive off removes it at once and the page colour is right; (6) a light theme's
  flakes show; (7) Animations off shows a still snowy scene. Progress Log entry.
- [ ] **Step 5: Commit** the files by name — "Chore after M11ba: festive snow, measured and documented"
