# Turn box and Done card Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (this repo builds chores in the
> session). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** an opened "Worked for" turn shows its steps in one box (at most 320 pt, its own virtualized list, scrolling
inside the chat); a finished turn ends with a Done card in the chat instead of the Done line pinned above the box.

**Architecture:** both live in the agent tab's chat (`list()` over `Pane.list`). The box: the turn's head row draws
the line and, under it, a nested `list()` over a `ListState` kept per opened turn; the turn's other folding rows draw
nothing (as when folded). The card: a snapshot of the turn's ledger taken when the turn ends, drawn under the turn's
last row.

**Tech Stack:** Rust, GPUI (pinned rev `1d2a4b3`), the ui-shots harness.

**Spec:** the user's words and answers (2026-12-08), recorded in note 100's chore section "the turn box and the Done
card": item 2 "make this has a max height and make it scroll it if the content is more than the height" (320 pt;
"A with virtualized list inside"); item 3 "this should be at the end of the chat's final output, not floating like
this" (only Done; "a card like your example"; the sketch approved with "yes, go ahead").

## Global Constraints

- Box height: content height up to `TURN_BOX_MAX = 320.0` pt, then it scrolls.
- The wheel scrolls the box while it can move that way; at its top or bottom the chat scrolls (GPUI's `list` never
  stops a wheel event and bubble runs outer-first, so a capture-phase listener decides).
- Card only for a turn that ended while this tab watched (the ledger exists then); a turn only restored gets none.
- Card: header "✓ Done · 9:02 · 2 files changed +41 −7" (+ the checks' words when checks ran); a row per changed file
  (the popover's `file_row`: click opens the diff tab, ⌥-click the file); a **Review** button opening the right
  sidebar's Changes panel. No changed file: the header line only, no border.
- The pinned status row no longer shows Done in Main (the card says it); Working / Waiting / stopping stay as today.
- No work-project names or paths anywhere (fixtures use fuxx-cli's own paths: `src/api.rs`, …).
- No new file over 800 lines; an existing file grows by at most 50 (`scripts/check-file-size.sh`).

## Review Focus

- A live turn opened while it works: rows are added and change inside the box; the box's list must grow and relayout
  (mirror every outer splice of a boxed row into the box) — scene: open a working turn, add a step, the new row shows.
- A turn folded, opened, folded again: the box's `ListState` dropped on fold, rebuilt on open; no stale rows.
- Things arriving after a turn ended (a notice, a late message): the card moves to the turn's new last row (old row
  spliced too) — unit test on `turn_ends`.
- The next message sent: the earlier turn keeps its card; the new turn has none until it ends — scene step.
- A lane's view: no card and no box (turns fold in Main only) — unchanged by construction (`turns` empty in lanes).

---

### Task 1: `turn_ends` — where each turn's card goes

**Files:** Modify `src/agent_turns.rs` (+ its tests).

**Interfaces — Produces:** `pub fn turn_ends(kinds: &[Kind]) -> Vec<(usize, usize)>` — for each `Kind::You` row (not
`Plan`), `(you_row, last_row)` where `last_row` is the row before the next `You` (or the last row), only when
`last_row > you_row`.

- [ ] Test `turn_ends_pairs_each_message_with_its_last_row`: kinds `[You, Agent, Tool, Agent, You, Agent, Other]` →
  `[(0, 3), (4, 6)]`; `[You]` → `[]`; a `Plan` inside a turn doesn't split it: `[You, Tool, Plan, Tool, Agent]` →
  `[(0, 4)]`.
- [ ] Run `cargo test --bin fuxx agent_turns` → fails (no fn). Implement. Passes.

### Task 2: the Done card

**Files:** Create `src/agent_done_card.rs` (`#[path]` module of `agent_tab`, like `agent_turn_fold.rs`); modify
`src/agent_tab.rs` (field `done_cards: HashMap<usize, Ledger>`, `card_rows` on `Pane`), `src/agent_turn_fold.rs`
(`note_turn_times` takes the snapshot; `refold` fills `card_rows` and splices rows whose card changed),
`src/agent_rows.rs` (append the card under a card row), `src/agent_ledger_view.rs` (`file_row` → `pub(super)`),
`src/agent_tab.rs::status_line_shown` (Done → false in Main when a card exists for the latest turn), scenes in
`src/ui_shots/agent_activity.rs`.

**Interfaces — Produces:** `AgentTab::done_card(&self, you: usize, look: &Look, cx) -> Option<AnyElement>`; marked
parts `done-card`, `done-review`, `done-file:<path>` for scenes; `shot_done_card(&self) -> Option<String>` (the
header words).

- [ ] Scene `agent-done-card` (new; `ledger_turn(false)` + `TurnDone`): the status row is gone (`status-line` not
  drawn), `done-card` is drawn under the last message, its header starts with "Done" and says "4 files changed",
  rows for `src/api.rs` … ; a click on `done-file:src/api.rs` asks for its diff (`AgentTabEvent::OpenDiff`), a click
  on `done-review` asks for Changes (new `AgentTabEvent::OpenChanges`, the workspace calls
  `show_right_panel(Panel::Changes)` and opens the sidebar). Then send "And the docs": the card stays, the live row
  is back above the box.
- [ ] Run it (`scripts/ui-shots.sh agent-done-card`) → fails. Implement. Passes.
- [ ] Update `agent-ledger-done` (assert the card, not the strip) and `agent-ledger-popover` (open the popover from
  a turn still working: drop its `TurnDone`).
- [ ] Unit test (sibling `src/agent_done_card_tests.rs`): a turn ended with a ledger stores a card keyed by its
  message; one ended with no ledger stores none.

### Task 3: the turn box

**Files:** Create `src/agent_turn_box.rs` (module of `agent_tab`); modify `src/agent_turn_fold.rs` (an opened turn's
rows `head+1..tail` are `Mark::Hidden` too; `Pane.boxes: HashMap<usize, ListState>` keyed by your message's item, made
on open, dropped on fold), `src/agent_rows.rs` (the head row draws line + box), `src/agent_tab.rs` (one
`Pane::touch(k)` that splices outer row `k` and, when `k` is in an opened turn's box, that box's row and the head
row; every `pane.list.splice(k..k + 1, 1)` site uses it).

**Interfaces — Produces:** `const TURN_BOX_MAX: f32 = 320.0`; `AgentTab::turn_box(&self, fold: &TurnFold, look) ->
AnyElement` — `list(state, |j| item_row(head + j))` with `ListSizingBehavior::Infer`, `max_h(TURN_BOX_MAX)`, the
rail's hairline on its left; a `canvas` hitbox + capture-phase `ScrollWheelEvent` listener: when over the box and
`scroll_px_offset_for_scrollbar` can move toward the wheel, `scroll_by` the box and `stop_propagation`; else let it
through. Marked part `turn-box`.

- [ ] Scene `agent-turn-box` (new, 12 steps like the user's picture): open the turn → `turn-box` height == 320;
  wheel over the box scrolls the box (its first row moves) and not the chat (`logical_scroll_top` unchanged); at the
  box's end, the wheel scrolls the chat. A short turn (2 steps) → the box is its content's height (< 320).
- [ ] Run → fails. Implement. Passes. `agent-turn-fold` still passes (its asserts read `turn-head` and `tool-row`).
- [ ] Review-focus step in the scene: a working turn opened, one more step given → it shows in the box.

### Task 4: docs, scenes, gate, commit

- [ ] Note 100: a chore section "the turn box and the Done card" (your words, what changed, on-screen check items
  12–13); Progress Log entry + snapshot line.
- [ ] Affected scenes: `scripts/ui-shots.sh agent-turn agent-ledger agent-done` (references rewritten for the
  scenes whose look changed on purpose, with `--update-refs`).
- [ ] Gate: `cargo test --bin fuxx`, `cargo test --bin fuxx --features ui-shots ui_shots`, both clippy runs,
  `cargo fmt --check`, `scripts/check-file-size.sh`, `scripts/prune-target.sh`.
- [ ] Grep the staged diff for work names; commit by name; push.
