# Fold motion: the turn box and the Done card (chore after M11ba, 2026-12-08)

## Intent

Your words: the turn's expand/collapse "doesn't push any scroll to view it in the box also no transition whatsoever";
the Done card "should be accordion as well with good transition and divider line between list of files and the
header … the padding is also too much"; a swipe in the turn box runs on into the chat when the box hits its end — "it
supposed to be stop scrolling when I hit bottom/top while scrolling … when I stop scrolling and continue scrolling …
the chat content should scroll"; "for the Done card by default folded".

Why: opening something should feel like it opens, show you what opened, and a scroll should go where it started.

## Goals

1. **One unfold motion** for both pieces: height 0 → its content's over ~200 ms eased out, the content fading in;
   folding runs it back (~160 ms) and folds at the end. Reduce Motion: instant.
2. **Opened → in view:** when what opened ends below the chat's visible bottom, the chat glides (the existing 220 ms
   glide) just far enough to show it, never past the point where its header line reaches the top.
3. **The Done card is an accordion, folded by default** (every card): the header line with a chevron toggles it;
   Review stays its own button (opens Changes, never toggles). Opened: a full-width hairline under the header, then
   the files. Tighter: header 8 pt top/bottom and 10 pt at the sides, the list 4 pt top/bottom, rows ~22 pt.
4. **Scroll latching in the turn box:** a gesture belongs to where it started. One that started scrolling the box
   stays with the box, stopping dead at its top or bottom (the rest of it and its momentum are dropped). A new gesture
   at the edge, going past it, scrolls the chat. A gesture is new at a trackpad's `Started` or after ~300 ms with no
   wheel events (a mouse wheel; momentum arrives as `Moved`, so `Ended` doesn't end it).

5. **The Files tree slightly bigger** (your words: "make the file tree on the right bar slighly bigger", added with
   "yes about the chore", 2026-12-08): its rows 24 → 26 pt, names 12 → 13 pt, icons 12 → 14 pt. Only the Files tree:
   the Git (Changes) and Activity tabs keep the sizes they share today (the 2026-11-22 match is undone for Files only,
   my call).

## Non-goals / anti-goals

- No change to what the turn box or the Done card show (rows, words, Review's action), only how they open, scroll and
  are spaced.
- Not animating every chat row: only the one row that opens or folds redraws per frame (the chat stays as cheap).
- No new dependency; no remembered open/folded state across restarts (the turn's stays as it is today).

## Constraints

- GPUI's list keeps each row's height until it's spliced: the opening row is laid out again each frame of the motion
  (`Pane::relayout`), and no other.
- The chat's glide (`agent_latest`'s `Glide`, `glide_from`, `glide_at`, `GLIDE_MS`) is reused, with a new target that
  reveals a row's bottom.
- macOS wheel phases (GPUI `gpui_macos/src/events.rs`): `Started` on finger down, `Ended` on lift, momentum as `Moved`.
- Architecture rules: the pure parts (the motion's progress and height, the reveal offset, the latching rule) are
  pure functions with tests in sibling files; files stay under 800 lines.

## Approaches

- **A. Height-and-fade motion on the one row, plus the existing glide (picked: one sensible way).** One shared
  `Unfold` (start time, opening or folding) per opened thing; its row's height is its content's × the eased progress,
  clipped, the content faded; the row is relaid each frame until done. Reveal reuses the glide.
- B. Fade only (GPUI `with_animation` on the content): cheap, but the row still jumps to full height at once, which is
  the jolt you named. Dropped.
- C. Animate the list's scroll offset instead of the height: the content still appears at once. Dropped.

## Decided

- Done cards start folded, all of them (your word). Open state per card for the run, in the tab (like `tracks_open`).
- The numbers above (~200 / ~160 ms, the paddings, ~300 ms gap) are my calls; tune on screen.
- Built (2026-12-08): the reveal follows the opening row each frame rather than a separate glide (the growth is
  already eased); an opening stays 3 frames after it lands so the chat measures its last height; a card's reveal
  keeps its header (not its reply's top) in view; one wheel gesture per chat, decided at its first move.

## Left to the builder

- Where `Unfold` lives (a small module shared by `agent_turn_box` and `agent_done_card`), its exact easing (the
  existing `ease_out_cubic`), and how the fold's end hands back to `refold`.
- The chevron for the Done card (the turn line's `ChevronDown`/`ChevronUp`, 12 pt, dim).
- Scenes: the Done card folded and opened (both themes), a mid-motion still, the reveal glide's end, the latching rule
  driven by wheel events.
