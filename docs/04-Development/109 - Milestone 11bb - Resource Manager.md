---
tags: [milestone]
---

# 109 - Milestone 11bb - Resource Manager

**Status:** 🟡 **in progress since 2026-12-24.** Designed and planned on branch `m11bb-resource-manager`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "ayo mulai M11bb… kalo ga
[ada pertanyaan], lanjut aja, pilih best recommendations": the open points are my calls, listed below.

- Design: `docs/superpowers/specs/2026-12-24-resource-manager-design.md` (builder-checked)
- Plan: [[M11bb Plan - Resource Manager]] (6 tasks)
- Before it: [[108 - Milestone 11bi - Flying fuxx on Discord]]. Scope: [[12 - Scope]] "Resource manager".

## What it is

The status bar's left side (the followed terminal's mark, word, branch and folder) becomes a gauge icon with fuxx's
total memory and CPU (`1.8 GB · 12%`). A click opens a popover: fuxx itself, then each workspace, its tabs and (opened)
their processes, largest first, with Memory, CPU and Energy Impact. A tab's name goes to it; a finished agent tab that
M11ba would let sleep shows **Sleep**.

## My calls (your "pilih best recommendations")

- Numbers as Activity Monitor's: footprint, CPU % per core, `top`'s POWER for energy.
- `ps` + one kernel call per process every 5 s for the bar; `top` (≈0.9 s of system CPU per run) only while the
  popover is open.
- No stop/kill; the only action is Sleep, and only when M11ba's own rule allows it (nothing left running).
- Web pages (WebKit's processes, not fuxx's) aren't counted; a foot line says so while a browser tab is open.
- The background service now says each session's shell pid (`SessionInfo.pid`, optional; no protocol bump).
- An agent's classic view is its own terminal tab and keeps its own row.

## Checklist

- [ ] Task 1 — `fuxx_term::resources`: the reads and the breakdown
- [ ] Task 2 — the background service tells each session's shell pid
- [ ] Task 3 — the app samples: roots, cadence, energy while open
- [ ] Task 4 — the status bar's new left side
- [ ] Task 5 — the popover: rows, go to a tab, Sleep, the foot line
- [ ] Task 6 — screenshots, one review, one fix wave, docs
- [ ] Your check on the real Mac (the design's "Testing")
