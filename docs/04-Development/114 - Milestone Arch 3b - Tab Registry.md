---
tags: [milestone, architecture]
---

# 114 - Milestone Arch 3b - Tab Registry

**Status:** 🟡 **in progress since 2026-12-25.** Designed and planned on branch `arch3b-workspace-shell`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut Arch 3b, lu yang
pilih aja rekomendasi, tapi, ambil keputusan terbaik. pastikan kita selalu mengutamakan scalability, performance dan
the best code architecture".

- Design: `docs/superpowers/specs/2026-12-25-arch3b-tab-registry-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3b Plan - Tab Registry]] (6 tasks)
- Before it: [[113 - Milestone Arch 3a - UI Kit]]. Next: Arch 3c (the rest of the shell), then M11bf.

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

- [ ] Task 1 — baseline
- [ ] Task 2 — the tab module, the saved form, the file tab
- [ ] Task 3 — the browser tab
- [ ] Task 4 — the agent tab
- [ ] Task 5 — the terminal tab; `TabKind` goes; the model moves; the gate rules
- [ ] Task 6 — measure, screenshots, review, docs
- [ ] Your check on the real Mac
