---
tags: [milestone, architecture]
---

# 115 - Milestone Arch 3c - Shell Parts

**Status:** 🟨 **building** on branch `arch3c-shell-parts` (design approved 2026-12-26, your "oke gas, tulis plan terus
langsung bangun Arch 3c"). Your words: "gas mulai desain Arch 3c, lu yang pilih aja".

- Design: `docs/superpowers/specs/2026-12-26-arch3c-shell-parts-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3c Plan - Shell Parts]] (7 tasks)
- Before it: [[114 - Milestone Arch 3b - Tab Registry]]. Next: Arch 3d (behind the shell), then M11bf.

## What it is

The rest of what the shell shows becomes open lists, as Arch 3b did for tabs. The terminal tab joins the registry and
`TabKind` goes; the layout model moves into `fuxx-workspace`; the 13 overlays share one slot; the right sidebar's panels
and the status bar's items are lists a feature adds itself to. Nothing you see changes, and `sessions.json` stays byte
for byte the same.

## My calls (your "lu yang pilih aja")

- **What was left for 3c is about two milestones**, so it splits: Arch 3c is what the shell shows, Arch 3d what sits
  behind it (`Appearance` by feature with the `Setting` trait, one status fact as the event bus's first event, the
  per-kind state off `Workspace`).
- Lists of plain function records plus one slot for the one open overlay, not a view per panel and menu: the same
  drawing and caching as today.
- No `Session` trait: since 3b the shell asks a tab for its facts, so the trait would have no caller.
- One function puts terminals' views in their tabs, on every path (open, reconnect, restore, the background service
  coming back), and it never moves the keyboard.
- The status bar keeps its order of giving way, checked against today's rule by a random test before that rule goes.

## Checklist

- [x] Design, builder-checked
- [x] Your word on the design
- [x] Plan
- [ ] Task 1 — baseline; split tree, drag gaps, group keys into the crate
- [ ] Task 2 — the terminal tab; `TabKind` goes; the drag type
- [ ] Task 3 — the layout model into the crate
- [ ] Task 4 — overlays: one slot
- [ ] Task 5 — panels: a list; the Files panel in its own folder
- [ ] Task 6 — status items: a list and one fit rule
- [ ] Task 7 — measure, screenshots, review, docs
- [ ] Your check on the real Mac
