# Fold Motion Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The turn box and the Done card open and fold with motion and come into view, the Done card becomes a
folded-by-default accordion, a swipe in the turn box stays with the box, and the Files tree is slightly bigger.

**Architecture:** One pure module (`src/agent_unfold.rs`) holds the motion (`Unfold`), the reveal arithmetic
(`reveal_by`) and the wheel latch (`Latch`), tested in a sibling file. The agent tab keeps one `Unfold` per opening
thing (keyed like `tracks_open`), steps them each frame beside the glide (`latest_layer`), lays out only their rows
again, and scrolls the chat to follow an opening row's bottom. The Done card and the turn box draw their content at
`full height × shown`, clipped and faded.

**Tech Stack:** Rust, GPUI (pinned git dep), the app's ui-shots suite.

**Spec:** `docs/superpowers/specs/2026-12-08-fold-motion-design.md`

## Global Constraints

- Open ~200 ms eased out (`ease_out_cubic`), fold ~160 ms; Reduce Motion: instant (a zero-length `Unfold`).
- Only the opening/folding row is laid out again per frame; nothing else redraws for the motion.
- Reveal: scroll down just enough to show the opening row's bottom, never so far its top leaves the view.
- Done cards: every card starts folded; the header toggles; Review never toggles; opened: full-width hairline, then
  the files. Header 8 pt top/bottom, 10 pt sides; list 4 pt top/bottom; file rows 22 pt.
- Latch: a gesture is new at `TouchPhase::Started` or after 300 ms with no wheel event; `Ended` doesn't end it.
- Files tree only: rows 26, names 13, icons 14 (Git and Activity unchanged).
- Files ≤ 800 lines (`scripts/check-file-size.sh`); tests in sibling files; no new dependency.
- Per-task gate: `cargo test --bin fuxx` (with `TMPDIR=/tmp/` in this session: the ssh socket tests), both
  `cargo clippy --all-targets` runs (no new warnings in touched files), `cargo fmt --check`. Screenshots only at the end.

## Review Focus

1. **Folding while still opening** (a second click mid-motion): it must turn back from where it is, not jump. Test:
   `Unfold::fold` from a half-open `Unfold` starts at that `shown` (Task 1).
2. **A turn box taller than the view** (320 pt box in a short window): the reveal stops with the turn line at the
   top, never scrolls it away. Test: `reveal_by` caps at the row's top (Task 1).
3. **The box's content arriving mid-open** (a running turn's new step while it opens; its first layout reports the
   320 max): the height follows the new full height without a jump back. Covered by drawing `full × shown` every
   frame (Task 3); scene check in Task 5.
4. **A swipe that starts over the chat and moves onto the box**: it stays the chat's. Test: `Latch::route` with
   `over_box = false` first, then `over_box = true` in the same gesture → `Pass` (Task 1).
5. **The tab hidden or another view shown mid-motion**: no stuck half-open row; the motion completes on the next
   frame it's drawn (the step uses elapsed time). Test: `Unfold::shown` past its length is exactly 1.0 or 0.0 (Task 1).

---

### Task 1: The pure motion, reveal and latch

**Files:**
- Create: `src/agent_unfold.rs`, `src/agent_unfold_tests.rs`
- Modify: `src/main.rs` (the `mod` line, beside the other `agent_*` modules)

**Interfaces:**
- Produces:
  - `pub(crate) const OPEN_MS: u64 = 200; pub(crate) const FOLD_MS: u64 = 160; pub(crate) const LATCH_GAP: Duration = Duration::from_millis(300);`
  - `#[derive(Clone, Copy, Debug)] pub(crate) struct Unfold { opening: bool, since: Instant, from: f32, length: Duration }`
  - `Unfold::open(now: Instant, current: Option<&Unfold>, motion: bool) -> Unfold` and
    `Unfold::fold(now: Instant, current: Option<&Unfold>, motion: bool) -> Unfold` (`motion == false`: length 0)
  - `Unfold::shown(&self, now: Instant) -> f32` (0..=1, eased; exactly the end value once past `length`)
  - `Unfold::done(&self, now: Instant) -> bool`, `Unfold::opening(&self) -> bool`
  - `pub(crate) fn reveal_by(view: (f32, f32), row: (f32, f32)) -> f32` — (top, bottom) pairs in the same space;
    how far to scroll down (≥ 0): `min(row.1 - view.1, row.0 - view.0)` when the row's bottom is below the view, else 0
  - `#[derive(Clone, Copy, Debug, PartialEq, Eq)] pub(crate) enum Route { Scroll, Swallow, Pass }`
  - `#[derive(Default)] pub(crate) struct Latch { owner: Option<bool /* the box */>, last: Option<Instant> }`
  - `Latch::route(&mut self, over_box: bool, started: bool, now: Instant, box_can_move: bool) -> Route`

- [ ] **Step 1: Write the failing tests** in `src/agent_unfold_tests.rs`:
  - `opens_eased_and_lands_on_one`: `shown` at 0 is 0.0, rises monotonically over `OPEN_MS`, is exactly 1.0 at and
    after it; `done` true from then.
  - `folds_back_from_where_it_was` (Review Focus 1): an `open` at t0, `fold` at t0+100 ms starts at the open's
    `shown(t0+100)` and reaches exactly 0.0 by `FOLD_MS` later.
  - `no_motion_is_instant`: `open(now, None, false).shown(now) == 1.0`, `fold(...false)` → 0.0, both `done(now)`.
  - `reveal_shows_the_bottom_but_keeps_the_top` (Review Focus 2): view (0,600): row (500,700) → 100; row (100,900) →
    100 (capped at its top); row (100,500) → 0; row (-50,700) → 0.
  - `a_gesture_stays_where_it_started`: box owner — routes `Scroll` while it can move, then `Swallow` at the edge for
    events < 300 ms apart; a `started` event at the edge → `Pass`; after a 300 ms gap with `started == false` at the
    edge → `Pass`; a new gesture over the box that can move → `Scroll`.
  - `a_gesture_from_the_chat_stays_the_chats` (Review Focus 4): first event `over_box = false` → `Pass`, next events
    of the gesture `over_box = true`, `box_can_move = true` → `Pass`.
- [ ] **Step 2:** `TMPDIR=/tmp/ cargo test --bin fuxx agent_unfold` — fails to compile (module missing).
- [ ] **Step 3: Implement** the interfaces above in `src/agent_unfold.rs` (`ease_out_cubic` from `crate::agent_top`;
  `fold` eases too; a `Latch` gesture is new when `started` or `last` is None or `now - last >= LATCH_GAP`, owner =
  `over_box && box_can_move`; `last = now` on every call).
- [ ] **Step 4:** the same command passes; the per-task gate passes.
- [ ] **Step 5: Commit** `Chore after M11ba: the fold motion's pure parts (unfold, reveal, latch)`.

### Task 2: Stepping unfolds in the agent tab, and the reveal

**Files:**
- Create: `src/agent_unfolds.rs` (an `agent_tab` submodule: `#[path = "agent_unfolds.rs"] mod unfolds;` in
  `src/agent_tab.rs` beside `turn_box`)
- Modify: `src/agent_tab.rs` (field `unfolds: HashMap<String, crate::agent_unfold::Unfold>`, made empty in `new`),
  `src/agent_latest.rs:130` (call the step beside `glide_step`)

**Interfaces:**
- Consumes: Task 1's `Unfold`, `reveal_by`.
- Produces (on `AgentTab`, in `agent_unfolds.rs`):
  - `pub(super) fn unfold_start(&mut self, key: String, opening: bool, cx: &mut Context<Self>)` — `Unfold::open/fold`
    from the current one for `key`, motion = `!cx.reduce_motion()`; notifies.
  - `pub(super) fn unfold_shown(&self, key: &str) -> Option<f32>` — None when `key` has no motion running.
  - `pub(super) fn unfold_step(&mut self, window: &mut Window, cx: &mut Context<Self>)` — for each running unfold:
    lays its row out again (`Pane::relayout` on the row whose turn line or Done card has that key: `turn:{you}` /
    `done:{you}`), and while opening scrolls the chat by `reveal_by(viewport, row bounds)` (`ListState::bounds_for_item`,
    `scroll_by`); finished folds call the fold's end (`fold_tracks` for `turn:`, `done_open.remove` for `done:`, Task 4)
    and drop the entry; `window.request_animation_frame()` while any runs.
- [ ] **Step 1: Write the failing test** in `src/agent_unfold_tests.rs`: `the_key_names_its_row` — a pure
  `pub(crate) fn unfold_key(kind: UnfoldKind, you: usize) -> String` with `enum UnfoldKind { Turn, Done }` gives
  `"turn:7"` / `"done:7"` (the turn's must equal `agent_turn_fold`'s `key(you)`; make that `key` call this).
- [ ] **Step 2:** run it, fails.
- [ ] **Step 3:** implement `unfold_key` in `agent_unfold.rs`, the three `AgentTab` methods above, the field, and the
  call in `latest_layer`.
- [ ] **Step 4:** the gate passes.
- [ ] **Step 5: Commit** `Chore after M11ba: unfolds stepped in the agent tab, the opening row kept in view`.

### Task 3: The turn box opens and folds with motion; the swipe latch

**Files:**
- Modify: `src/agent_turn_fold.rs` (`turn_line`'s click), `src/agent_turn_box.rs` (height × shown, opacity, the latch;
  a `latches: HashMap<usize, Rc<RefCell<Latch>>>` on `Pane` kept in `keep_boxes` beside `boxes`, the field added where
  `boxes` is declared)

**Interfaces:**
- Consumes: `unfold_start`, `unfold_shown` (Task 2), `Latch`, `Route` (Task 1).
- [ ] **Step 1:** the turn line's click: opening → `toggle_tracks_open(key)` then `unfold_start(key, true)`; folding →
  `unfold_start(key, false)` only (the fold itself happens at the motion's end, Task 2). A click during a fold reopens
  from where it is.
- [ ] **Step 2:** `turn_box`: the box's drawn height is `box_height(state) × unfold_shown(key).unwrap_or(1.0)`, the
  rows clipped (`overflow_hidden`) and at that opacity; no change once no motion runs.
- [ ] **Step 3:** the wheel handler: registered for every wheel event in the capture phase (not only over the box);
  `route(hitbox.should_handle_scroll(window), e.touch_phase == TouchPhase::Started, Instant::now(), can_move)` where
  `can_move` is whether the box can move that way; `Scroll` → today's scroll + `stop_propagation`; `Swallow` →
  `stop_propagation` only; `Pass` → nothing.
- [ ] **Step 4:** the gate passes (the pure parts carry the tests; the drawing is checked in Task 5).
- [ ] **Step 5: Commit** `Chore after M11ba: the turn box unfolds, comes into view, and keeps its swipe`.

### Task 4: The Done card accordion

**Files:**
- Modify: `src/agent_done_card.rs`, `src/agent_done_card_tests.rs`, `src/agent_tab.rs` (field
  `done_open: HashSet<usize>`, by your message's item)

**Interfaces:**
- Consumes: `unfold_key(UnfoldKind::Done, you)`, `unfold_start`, `unfold_shown`.
- Produces: `pub(super) const CARD_ROW: f32 = 22.0; const HEAD_Y: f32 = 8.0; const HEAD_X: f32 = 10.0; const LIST_Y: f32 = 4.0;`
  and `pub(super) fn list_height(files: usize) -> f32` (`files × CARD_ROW + 2 × LIST_Y`; 0 for no files).
- [ ] **Step 1: Write the failing test** in `src/agent_done_card_tests.rs`: `the_list_is_its_rows_and_padding` —
  `list_height(3) == 74.0`, `list_height(0) == 0.0` (no files: no list, no hairline).
- [ ] **Step 2:** run it, fails.
- [ ] **Step 3:** the card: folded (not in `done_open`, no motion) = the header row alone (HEAD_Y/HEAD_X padding) with a
  12 pt dim `ChevronDown` after the words; a click on the header (not Review: it keeps its own click and stops
  propagation) inserts into `done_open` and `unfold_start(key, true)`, or folds with `unfold_start(key, false)`
  (`done_open.remove` at the motion's end, Task 2). Opened: `ChevronUp`, a full-width 1 pt `panel_border` hairline,
  the file rows at `CARD_ROW` in a `LIST_Y`-padded list, drawn at `list_height × shown`, clipped, faded. A card with
  no files has no chevron and doesn't toggle.
- [ ] **Step 4:** the gate passes.
- [ ] **Step 5: Commit** `Chore after M11ba: the Done card folds, opens with motion, tighter`.

### Task 5: The Files tree bigger; scenes; docs

**Files:**
- Modify: `src/right_sidebar.rs` (new `FILE_ROW: f32 = 26.0`, `FILE_NAME: f32 = 13.0`, `FILE_ICON: f32 = 14.0` used at the
  Files tree's sites: the file and new-entry rows' height, name size and icon box, `row_place`'s row step; `ROW`,
  `NAME`, `ICON` stay for the others), its size test (`assert_eq!((FILE_ROW, FILE_NAME, FILE_ICON), (26.0, 13.0, 14.0))`)
- Modify scenes: `src/ui_shots/right_sidebar.rs` (Files row checks to `FILE_ROW`), `src/ui_shots/agent_turn_end.rs`
  and the other Done card scenes (folded by default: the header alone; a click opens it: the hairline and the files),
  `src/ui_shots/agent_turn_clicks.rs` (opening a turn near the chat's end: after the motion, the box's bottom is within
  the view and the turn line still in it; a mid-motion frame's box shorter than its full height), and a latch check
  (wheel events with `TouchPhase::Moved` over the box past its end leave the chat's offset unchanged; a `Started` one
  at the end moves the chat)
- Modify docs: note 100 (a chore section with its on-screen checks), the Progress Log entry, the spec's "Decided"
  (the reveal follows the opening row each frame rather than a separate glide: the growth is already eased)

- [ ] **Step 1:** Files sizes + their test; the gate passes.
- [ ] **Step 2:** the scenes above; `scripts/ui-shots.sh` (full run) passes but the known `agent-tab-wide`.
- [ ] **Step 3:** one whole-branch review on the most capable model, one fix wave, the full screenshot run again.
- [ ] **Step 4:** docs; commit `Chore after M11ba: the Files tree bigger; fold motion scenes and docs`; push (chores go
  straight to master).
