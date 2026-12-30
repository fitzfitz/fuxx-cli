# The status in the bottom row: implementation plan

> **For agentic workers:** built in this session with superpowers:executing-plans (AGENTS.md, "Superpowers workflow"). Steps use checkbox syntax.

**Goal:** one 36 pt row along the window's bottom, outside the card: the sidebar's buttons and the status, no lines, the usage as rings.

**Architecture:** the body (sidebar and card) takes the window's whole height. The card stops 36 pt short of it, the sidebar's footer is 36 pt
tall, and the status is laid over what is left, from the sidebar's edge to the window's. `fit` stays the one rule for a narrow room.

**Tech stack:** Rust, GPUI (the pinned rev). No new crate.

**Spec:** `docs/superpowers/specs/2026-12-30-status-in-the-bottom-row-design.md`

## Global constraints

- Row 36 pt; card 8 pt from the window's top and right; footer 48 pt with its line and 8 pt under the card when Status Bar is off.
- Ring: grey, yellow from 70 %, red from 90 % (`agent_top::band`). No numbers in the row.
- Gives way: version 10, "ports" 20, CPU 40, rings to one 50, memory 60, last ring 70. The gauge, the ports' number and Update always show.
- No painted paths (each costs a whole-window pass): the ring is quads, through `strokes`.
- Popovers keep their content.

## Review focus

1. A window narrower than the row needs (330 pt, sidebar 180): nothing overlaps, Update is still there → Task 1, `update` forms.
2. The sidebar at its widest, resized while the status shows → Task 1, `row_room`.
3. ⌘\ pressed again half way through the slide: the status starts from where it is → Task 3, `parts`.
4. An agent at 0 %, at 100 % and still being read → Task 2, `arc_of`.
5. Status Bar turned off and on while running: footer, + menu and 🔔's list are where they were → Task 1, `footer_height`.

---

### Task 1: the row

**Files:** `fuxx-ui/src/theme/tokens.rs`; `fuxx/src/{workspace,sidebar,title_area,sidebar_toggle}.rs`; `fuxx/src/status_bar/{mod,left_end,update_item,usage_popover}.rs`,
`status_bar/popover/frame.rs`; tests beside them; the scenes that measure from the window's bottom.

**Produces:**
- `tokens::size::BOTTOM_ROW: f32 = 36.0` in place of `STATUS_BAR`.
- `status_bar::status_bar_room(cx) -> f32`: `BOTTOM_ROW`, or 0 with the bar off. `status_bar::under_card(cx) -> f32`: `BOTTOM_ROW`, or `CARD_INSET`.
- `sidebar::footer_height(bar: bool) -> f32`: `BOTTOM_ROW`, or `FOOTER` (48).
- `title_area::popover_anchor(sidebar_width, viewport_height, foot)` and `list_room(viewport_height, foot)`: `foot` is the footer's height.
  `band_list_room` keeps its `bar`.
- `Workspace::sidebar_shown(&self) -> f32`: 1 shown, 0 hidden, between while it slides.
- `status_bar::row_room(window_width, sidebar_width, shown) -> f32`: what `fit` gets.
- `update_item::forms(wide, narrow, icon)`.

- [ ] Tests, failing first:
  - `footer_height(true) == 36`, `footer_height(false) == 48`.
  - `popover_anchor(260, 600, 36).1 == 600 - 36 - 4`; with 48: `600 - 48 - 4`.
  - `row_room(1000, 290, 1.0) == 1000 - 290 - PAD - PAD_END - SLACK`; `(…, 0.0)` without the 290; never below 0.
  - `the_update_pill_ends_as_its_icon`: short of everything, forms `[2, 1, 3, 2]`; the pill's icon only after the last ring has gone.
- [ ] The card's bottom, the footer (no line, `rows fade` of 16 pt over the list's end) and the status at `left = shown * sidebar width`.
- [ ] Every status popover opens 4 pt above the row, as the footer's do: the items are as tall as the row, their lit ground 24 pt.
- [ ] The scenes' measures from the window's bottom follow; gate; commit.

### Task 2: the rings

**Files:** create `fuxx-ui/src/components/ring.rs` and `ring_tests.rs`; `strokes.rs` takes `arc` from `fuxx/src/agent_sweep.rs`; `status_bar/usage_item.rs`.

**Produces:** `ring::arc_of(used: u8) -> Option<(f32, f32)>` (from, to in radians, clockwise from the top); `ring::ring(used: Option<u8>, look: RingLook)`;
`usage_item::forms(all, one)`.

- [ ] Tests, failing first: `arc_of(0) == None`; 25 is a quarter turn from the top; 100 and 255 are one whole turn; `ring_ink` at 69 is
  `text_dim`, 70 and 89 caution, 90 critical; forms `[until(50, all), until(70, one), gone]`.
- [ ] 18 pt ring, 10 pt logo, 6 pt between rings. Still reading: the track alone.
- [ ] Scene `status-bar-usage`: no percent; a pixel on each ring's first quarter has its band's colour. Gate; commit.

### Task 3: the sidebar hidden, and the narrow window

**Files:** `status_bar/mod.rs`, `ui_shots/status_bar.rs`.

**Produces:** `status_bar::parts(shown: f32) -> (f32, f32)`: how much of the free room stands before the left items, and after them.

- [ ] Tests, failing first: `parts(1.0) == (1.0, 0.0)`, `parts(0.0) == (0.0, 1.0)`, and they always add up to 1.
- [ ] Scenes: `status-row-hidden` (the gauge at `PAD` from the window's left, the rings at its right end), `status-row-shown` (all of it in the
  right half, New, 🔔 and ⚙ centred on the same line), `status-row-narrowest` (330 pt: the update's icon whole, no overlap).
- [ ] Gate; the full `scripts/ui-shots.sh --all-themes`; one review of the branch; one fix pass; the pictures renewed; note 126 and the
  Progress Log; commit.
