---
tags: [milestone, architecture]
---

# 114 - Milestone Arch 3b - Tab Registry

**Status:** 🟡 **merged to master 2026-12-26** (`ff8391c2`, your "1": merge locally), pushed and released in v0.17.0 (2026-12-26, your "push dan rilis").
Built and reviewed on branch `arch3b-workspace-shell` (see "Built"); waiting for your check on the Mac. Built with executing-plans, the gate after each task, one whole-branch review
at the end. Your words: "lanjut Arch 3b, lu yang
pilih aja rekomendasi, tapi, ambil keputusan terbaik. pastikan kita selalu mengutamakan scalability, performance dan
the best code architecture".

- Design: `docs/superpowers/specs/2026-12-25-arch3b-tab-registry-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3b Plan - Tab Registry]] (6 tasks)
- Before it: [[113 - Milestone Arch 3a - UI Kit]]. Next: [[115 - Milestone Arch 3c - Shell Parts]], then Arch 3d and M11bf.

## What it is

The new crate `fuxx-workspace` gets the shell's tab registry: one `TabItem` trait every tab kind implements, one handle
the workspace holds per tab, one question for what the chrome shows (title, icon, mark, tooltip) and one saved form. The terminal, browser, file and agent tabs move onto it; `TabKind` (44 files today) and
the four tab maps go; the layout model moves into the crate. Adding a tab kind becomes one file and one line. Nothing
you see changes, and `sessions.json` stays byte for byte the same.

## My calls (your "lu yang pilih aja")

- Phase 3's second half is two milestones: Arch 3b (tabs, the part M11bf needs) and Arch 3c (panels, overlays, status
  items, sessions, the event bus, the `Setting` trait with `Appearance` split by feature). Measured, all of it is ~3× a milestone.
- Zed's pattern: a trait on each tab view plus a type-erased handle (not one big enum, which would keep the shell
  naming every kind).
- The chrome asks each tab's kind for what it shows (title, icon, mark, tooltip) while drawing, reading the same
  state it reads today, never a view; no copy is kept, so nothing can go stale.
- The model keeps each tab's data, as today, but owned by its kind (a trait object instead of the closed enum), so
  saving stays a pure, fast model step and views are still made lazily from it.
- The event bus and the `Setting` trait wait for Arch 3c, where their first users move (no empty door).
- An unknown saved kind behaves as today (the file reads as absent).

## Checklist

- [x] Task 1 — baseline
- [x] Task 2 — the tab module, the saved form, the file tab
- [x] Task 3 — the browser tab
- [x] Task 4 — the agent tab
- [x] Task 5 — the chrome asks each kind; the gate rules (the terminal tab, `TabKind`'s end and the model's move went
  to Arch 3c: "My calls while building")
- [x] Task 6 — measure, screenshots, review, docs
- [ ] Your check on the real Mac

## My calls while building

All in the plan's ledger; the ones that change what Arch 3b is:

- **The terminal tab moves with `Session` in Arch 3c**, and with it the end of `TabKind` (now `Terminal(id) |
  Item(data)`), the layout model's move into the crate and the terminal's saved form through `SaveSink`. The terminal
  tab is the session (status, title, groups, placement, colour, saved state); moving it alone would split one owner in
  two.
- **No shared `TabEvent`**: the "shared" meanings carry each kind's own data; each kind keeps its event enum.
- **The `Setting` trait and its registry move to Arch 3c**, where `Appearance` splits (nothing to register in 3b).
- **The chrome asks, the kind answers**: what it shows and may do (`TabFacts`), what the kind does itself (`Kind`
  hooks `close`, `rename`, `busy`; `TabItem::on_shown`), what closing leaves (`TabItem::CLOSE`, decided at once).
- **The tab data stays in the model**, owned by its kind; saving stays a pure model step.

## Built (2026-12-26)

Commits `3a604b49`, `e9811248` (docs), `3fa17bce` (golden files), `56e0e0fa`, `a3601999`, `d46c53e7`, `b376c96a`
(file tab), `e07e971f`, `ad00ed39` (browser), `03678fa6` (agent), `5ff4968b`, `9a43a82b` (the chrome, gate rules),
then the fix pass `29cb92d2`.

- **`fuxx-workspace`** (layer 2; of fuxx's crates it uses only `fuxx-base`): `tab/` with `TabData` (the model's per-kind
  data, `serde_tab_data!`), `TabItem` (`KIND`, `CLOSE`, `render_policy`, `behind`, `on_shown`), `TabHandle` and
  `downcast`, `TabViews` (one view per drawn tab, keep-alive release), `TabRegistry<H>` with `Kind::new` and its
  hooks, `SavedTab` / `SaveSink`.
- **File, browser and agent tabs on it**: each kind's module registers itself (`register`), makes its view at the
  first frame that shows it, answers its facts; the four side tables and the file and browser view maps are gone
  (the workspace holds one map of tab views; the agent's slots stay as its own state until Arch 3c).
- **The chrome is kind-blind**: the tab bar, pane tab menu, palette, the right sidebar's follow and the pane render ask
  the registry; only the terminal's own arm stays (Arch 3c).
- **A fifth kind needs**: its own module, one `register` line in `workspace_tabs.rs`; no chrome file.
- **Gate rules** (`source_scan`): no kind's saved name compared with a tab's kind; the chrome names no kind's view,
  `KIND`, predicate, helper or state (one written exception: the agent's path drop, until 3c); `fuxx-workspace` lists no
  fuxx crate beyond the base and the kit.
- `sessions.json` reads and writes byte for byte as before (golden files from before any change).

Measured at `9a43a82b` against the start: tests 4232 (from 4205); a touch rebuild of `workspace.rs` 2.56 s vs 2.61 s,
of `file_tab/mod.rs` 2.47 s vs 2.54 s; files over 800 lines 70 (same). After the fix pass: gate green, suite
4233/4233, screenshots 481/481 with every part the same.

### Review and fixes

One whole-branch review (Opus): no Critical, one Important, five Minor; all fixed in the one fix pass, with a test
seen to fail first where one can exist:

- **Important:** Close Other Tabs still counted busy tabs through the agent by name, and a few chrome lines still named
  kinds (the palette's agent and file lists, the agent's browser close in the tab bar, the snow redraw); all now go
  through the kinds' answers, and the chrome rule is wider so they can't come back.
- **Important (re-graded):** two loaders had to stay in step (one missing a kind would read `sessions.json` as absent,
  then overwrite it): now one kinds table for restore and drawing. A closed agent tab's view waited for the next frame
  (with nothing drawn, its process outlived the close): closing now decides at once.
- **Minor:** `fuxx-workspace` asks for serde's field order itself; per-frame copies and lookups in the tab bar and
  pane render gone; stale names and two dead helpers removed. Kept (my call): an agent tab's facts copy its folder,
  and its snow reads the date per pane per frame (microseconds).

### Your check

Nothing should look or act differently. On the real Mac: open a file, a browser and an agent tab; close each with its
×, ⌘W and its menu (an agent at work asks first; Close Other Tabs counts it as busy); rename an agent tab from its
menu; Pop Out a browser tab; Open in Classic View on an agent with a conversation (greyed out before its first
message); click an agent tab waiting on a question (the keys land on its card); the right sidebar follows an agent
tab's folder; quit and reopen (every tab comes back as it was).

