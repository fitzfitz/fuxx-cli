---
tags: [milestone, architecture]
---

# 120 - Milestone Arch 4b - Terminal Out

**Status:** 🟡 **merged to master and pushed 2026-12-28** (your "yes go, merge and push") as `39f586de`, released in v0.18.0 (2026-12-29, your "langsung tag aja"):
waiting for your check on the Mac. Built, reviewed and measured the same day. Designed and approved the same day. Your words: "gas,
split it, write the terminal design", "approved, write the plan and build it".

- Design: `docs/superpowers/specs/2026-12-28-arch4b-terminal-out-design.md`; parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4)
- Before it: [[119 - Milestone Arch 4a - Browser Out]], whose recipe it follows. Next: Arch 4c (files).

## What it is

The terminal leaves the app crate for one of its own, `fuxx-terminal-ui`. First the parts it shares go down: the font, the
letter size and the cursor's drawing to the UI kit; Copy and two more actions to the shell's crate; the rules for dropped
SSH sessions to `fuxx-term`. After that, files and agent tabs need nothing from the terminal. Nothing you see changes.

## My calls

- **Phase 4 is five milestones** (your split): 4a Browser, 4b terminal, 4c files, 4d agent tabs, 4e the shell. What older
  notes call 4c (agent tabs) is 4d, and what they call 4d (the shell) is 4e.
- `TerminalView` is divided by file and stays one type; its two longest functions are divided too, a commit each.
- The font becomes a setting of its own in the kit; themes and plugin folders stay in the app.
- The background service's code and the Activity panel stay in the app until 4e: they are the shell's.
- Every action gets a test that it is registered, before the first one moves.
- Speed is measured with the benchmark before and after, five runs each. It opens a fuxx of its own in front, so I ask you
  before each round.

## Built (2026-12-28)

- **`fuxx-terminal-ui`**, the second feature crate: the view (a file per subject, `screen.rs` its canvas), the painting
  (`paint/`), finished commands as cards (`cards/`), command blocks, settings, what the layout keeps, the ⇧⌘S host picker.
- **The kit** took the font (`typeface/`), a cell's size and the text cursor. **The shell's crate** took Copy, the menu key
  and Switch Branch. **`fuxx-term`** took the rules of a dropped SSH session and the login environment.
- **`terminal_host/`** in the app: 864 lines that need the `Workspace` (limit 900), until 4e.
- **The two longest functions are divided:** a card column is now a card, a composer and a column (`paint/cards/`); a frame
  is laid out and painted by a type of its own (`Screen`). Three functions stay over the 100-line lint, each with its
  reason beside it (reading one frame of cards, the hover chip, the composer's pills).
- **One table of rules** for every feature crate (`FEATURES`); six planted faults each made the right rule fail. A feature
  crate without its entry fails too.
- **Every action the app binds or lists is registered**, tested; also run on a release build.

Measured, the commit before against this branch:

| What | Before | After |
|---|---|---|
| The app's largest circle of modules (`cargo xtask cycle`) | 81 of 136, 107,667 lines | 77 of 126, 102,837 lines |
| Rebuild after touching the terminal's view | 2.8 s | 2.7 s |
| Rebuild after touching `workspace.rs` | 2.5 s | 2.4 s |
| Rebuild after touching the kit | 3.2 s | 3.2 s |
| Release binary | 54.9 MB | 55.5 MB |
| The program loading (it refuses an unknown command) | 3.9 ms | 3.9 ms |

Rebuilds are **not** faster: the differences are noise. The binary grew 1.0%; my guess, as in 4a, is that code split over
crates is shared less.

Gate green, suite 4479/4479 (4477 before), screenshots 507/507 with all 857 pictures the same.

### Benchmark

Run 2026-12-28 on your word: the old and the new build in turns, five runs each. **No measurable slowdown:** every median
of the new build is inside the old build's lowest to highest. Median (lowest–highest):

| Load | Before | After |
|---|---|---|
| Finished cards in view, one line changing (`cpu_cards`, CPU) | 1.90% (1.73–1.96) | 1.90% (1.73–2.20) |
| Cards on, a line every half second (`cpu_working`, CPU) | 1.56% (1.37–1.83) | 1.70% (1.50–1.83) |
| The same, cards off (`cpu_screen`, CPU) | 2.50% (2.20–2.96) | 2.50% (2.40–2.73) |
| At the prompt (`cpu_base`, CPU) | 3.63% (2.97–3.73) | 3.56% (3.23–3.79) |
| Printing 100 MB (`tput`) | 0.553 s (0.532–0.570) | 0.555 s (0.547–0.568) |
| Printing 200,000 coloured lines (`tput`) | 0.187 s (0.183–0.190) | 0.186 s (0.167–0.187) |

`cpu_working`'s median is 0.13 of a percentage point higher. The five pairs disagree (two higher, two lower, one the
same), so it reads as noise; runs of one build differ by up to half a point, so a smaller change than that would not show.

A run counted only with its window in front all the time and no key or mouse touched; the others were thrown away and
repeated. That `cpu_cards` draws finished cards was checked by sampling the running app: it makes the finished cards'
hover areas there, and never under `cpu_working`. There is no picture (this session may not record the screen).

### Review and fixes

One whole-branch review (Opus), which compared every function that differs with its old self: ready to merge, no
Critical, no Important, five Minor. All five are fixed:

- The benchmark's "cards" load never drew a finished card (its loop ran before the first prompt). `cpu_cards` types
  commands at the prompt first; `cpu_screen` is the same work with cards off.
- The pane's padding rule sat with the cards, so a change to it would not have picked the plain terminal's scenes. It is in
  `paint/` now, which they name.
- The crate's door was too wide: `cards` and `blocks` are private, and the scenes read their sizes through `scenes`. The
  compiler then found eight names passed on for nobody.
- The test for arrow glyphs read two of the cards' files; it reads the folder now (seen failing on a planted arrow the old
  list missed).
- STRUCTURE.md and four comments named files that are gone.

### Your check

Nothing should look or act differently. On the real Mac, with a build of this branch:

1. Your saved terminals and splits come back as they were.
2. In a terminal: type, ⌘C and ⌘V, scroll, select, ⇧F10, ⌘-click a link and a file path.
3. Run a few commands: cards, their fold rows and buttons; then the same with "Shell cards" off (bars and hover chip).
4. `vim` or `htop`: the mouse, the wheel and leaving it again.
5. Change the font and its size in Preferences with a terminal, a file tab and an agent's box open: all three follow.
6. An SSH workspace: open one with ⇧⌘S, cut the network, let it reconnect.

## Found on the way (not fixed here; your call)

- **One picture differed once.** `file-tab-md-reader-narrow-mocha` looked slightly different (0.045) in one of three full
  runs, then came out the same in nine repeats and in the last full run. Nothing on this branch changes what it draws. The
  scene clicks through several modes, so I suspect timing under load; I have not proven it.

## Known for 4e

The sidebar, status bar and menus use the terminal's layout rules, and the shell's crate may name no feature.

## Checklist

- [x] Design written, checked by a fresh reader
- [x] Your word on the design ("approved, write the plan and build it")
- [x] Plan: [[Arch4b Plan - Terminal Out]] (7 tasks)
- [x] Built, reviewed
- [x] Benchmark, old against new: no measurable slowdown
- [ ] Your check on the Mac

## Every call I made while building

In the order made, each with what it costs if it was wrong.

- **Before Task 1:** the benchmark runs once at the end, old and new builds in turns, not in two rounds — same conditions for both, and one ask for the screen — cost if wrong: a slowdown is found late.
- **Task 1:** the baseline gate and full screenshots are ac3ddfc9's (4477 passed; 507 passed, 857 same) — `crates/`, tests and assets are byte-identical since — cost if wrong: a scene that broke on its own meanwhile is blamed on this branch.
- **Task 1:** the base release binary comes from a clean worktree (target/arch4b/base-src), the first one had my first edits in it.
- **Task 3:** the login environment and the SSH rules go in one commit, not two - one script moved both and their users overlap - cost if wrong: a coarser history.
- **Task 4:** cards got a fifth file, frame.rs (what one frame paints), and the tests of renumber stay with the restore half since they read a file back - cards/mod.rs would hold two jobs otherwise - cost if wrong: a file to fold in.
- **Task 5:** the chip's element sits in view/chip.rs, not paint/ — it calls the view's own handlers, and paint must not know the view — a later reader looks one folder over.
- **Task 5:** extra files view/cursor.rs (the breath's timer, the sparks) and view/screen.rs (the canvas as a type, Screen) beside the planned ones; paint/cards is a folder (mod, card, composer) — each is one subject and under 330 lines — three more files.
- **Task 5:** PLACEHOLDER lives in paint/cards; BlockMarks and GutterPaint in paint/grid.rs — they are what that painter takes and answers — none.
- **Task 5:** paint/lines.rs's own mix is dropped for the kit's (it only clamped t; every caller's alpha is 0.35..=1) — one rule — a caller passing t outside 0..1 would get a wrong colour.
- **Task 6:** FEATURES is one table (name, named_in, host, files) and no_feature_crate_uses_another also checks every feature crate has its entry — a crate without rules would pass silently — one more thing to fill in for 4c.
- **Final:** the review's five minors are all fixed, not deferred — you want a milestone closed without leftovers — cost if wrong: none, small edits under the same checks
- **Final:** the scenes get the crate's sizes through a `scenes` module that only exists for them — the alternative was a door open for everyone — cost if wrong: a value changed in two lines instead of one
- **Final:** the benchmark ran only while nobody touched the Mac, and threw away any run that was touched — the first try lost its window to other apps — cost if wrong: none, only a longer wait
- **Final:** `cpu_working`'s +0.13 point is taken as noise, not chased — it is inside the old build's range, as the plan asks, and the pairs disagree — cost if wrong: a very small slowdown ships
