---
tags: [milestone]
---

# 112 - Milestone 11be - Disk Footprint

**Status:** 🟡 **in progress since 2026-12-25.** Designed and planned on branch `m11be-disk-footprint`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut M11be" → "lu yang
pilih aja, ambil keputusan terbaik".

- Design: `docs/superpowers/specs/2026-12-25-disk-footprint-design.md` (builder-checked)
- Plan: [[M11be Plan - Disk Footprint]] (5 tasks)
- Before it: [[111 - Milestone 11bd - Network Monitor]]. Scope: [[12 - Scope]] "Disk footprint".

## What it is

Settings gets a **Storage** page: what fuxx and its agents keep on this Mac, largest first. fuxx's own places (temp
files, downloaded updates, plugins, browser data, logs, the rest), each agent's folders (opening to their largest
parts and the sessions fuxx started), and each open project's Claude sessions and worktrees; Show in Finder on every
row, Clean on what fuxx made.

## My calls (your "lu yang pilih aja")

- A Settings section, not a popover view or a chip: a measure takes a few seconds, and Clean already lives in
  Settings. The "Temp files" group moves there from General.
- Clean only on what fuxx made and remakes (temp folders, downloaded updates); the sessions fuxx started through
  M11az's list ("Manage →"). An agent's own data (Antigravity's scratch, Claude's logs) and worktrees are shown with
  Show in Finder, never deleted by fuxx: they can hold your work.
- Measured once when the page is first shown, off the UI thread; "Measure again" on demand. Space on disk, links not
  followed, no folder counted twice.
- Projects: the git top level of every folder an open workspace has; Claude's sessions by exact path.

## Checklist

- [ ] Task 1 — measuring on disk; worktrees
- [ ] Task 2 — the places
- [ ] Task 3 — the measure and the rows
- [ ] Task 4 — the Settings page
- [ ] Task 5 — scenes, review, fixes, docs
- [ ] Your check on the real Mac (the design's "Testing")
