---
tags: [milestone]
---

# 109 - Milestone 11bb - Resource Manager

**Status:** 🟡 **merged to master and pushed 2026-12-24 (your "merge ke master", "push tapi jangan rilis dulu");
your check on the Mac still open.** Released in v0.17.0 (2026-12-26, your "push dan rilis"). Tasks 1–5 built on branch
`m11bb-resource-manager` with the gate after each; one whole-branch review (Opus), one fix pass, the full screenshot
run again. Your words: "ayo mulai M11bb… kalo ga [ada pertanyaan], lanjut aja, pilih best recommendations": the open
points are my calls, listed below.

> **Redrawn in M11bo (2026-12-29):** its popover, its numbers and the energy figure are as [[125 - Milestone 11bo - Status Popovers]] says now.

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
  popover is open, every 5 s (your call after the review).
- No stop/kill; the only action is Sleep, and only when M11ba's own rule allows it (nothing left running).
- Web pages (WebKit's processes, not fuxx's) aren't counted; a foot line says so while a browser tab is open.
- The background service now says each session's shell pid (`SessionInfo.pid`, optional; no protocol bump).
- An agent's classic view is its own terminal tab and keeps its own row.

## Checklist

- [x] Task 1 — `fuxx_term::resources`: the reads and the breakdown
- [x] Task 2 — the background service tells each session's shell pid
- [x] Task 3 — the app samples: roots, cadence, energy while open
- [x] Task 4 — the status bar's new left side
- [x] Task 5 — the popover: rows, go to a tab, Sleep, the foot line
- [x] Task 6 — screenshots, one review, one fix wave, docs
- [ ] Your check on the real Mac (below)

## Built (2026-12-24)

Commits `a34bfb45` (Task 1), `ef472c80` (2), `ccb368e5` (3), `483c0d72` (4), `64913a58` (5), `ee728f7b` and
`34028799` (6: a nanoseconds test, the status bar's scenes), then the fix pass `1c208040` and, after your word, the
Energy cadence and the minors `7fa6e6aa`.

- **`fuxx_term::resources`** (GPUI-free): each process's footprint and CPU time from the kernel (`proc_pid_rusage`,
  declared by hand; Mach units turned into nanoseconds), `ps` for the tree, `top`'s POWER for Energy Impact (4 s cap);
  the breakdown groups every process under fuxx, a terminal tab or an agent tab, CPU % from two reads.
- **The background service** says each session's shell pid (`SessionInfo.pid`, optional, JSON; no protocol bump), asked
  once per terminal the app doesn't know yet.
- **The app** reads every 5 s while the window is seen and the status bar is on; `top` every 5 s, only while the
  popover is open. After the window was hidden, the first read is only a base and the next comes a second later (no
  long average shown as CPU). A read redraws the status bar alone, not the rest of the chrome.
- **The status bar's left side** is a gauge and `1.8 GB · 12%`; narrow windows drop the CPU, then the words. The old
  left side (mark, word, branch, folder) and its code are gone.
- **The popover**: fuxx, then each workspace (open) with its terminal and agent tabs (closed) and, opened, their
  processes; Memory, CPU, Energy; rows hold their order within 10%; a tab's name goes to it; Sleep on a finished agent
  tab M11ba would let sleep; the foot line while a browser tab is open. Esc or a click outside closes it.
- **Not listed:** a workspace with only browser tabs (its pages aren't fuxx's processes).
- Scenes: `status-bar` reworked, `resources` and `resources-energy` new (both themes; `resources-energy` went with M11bo).

### Review and fixes

One whole-branch review (Opus): no Critical, 3 Important, 6 Minor; I graded one Minor up to Important (a failed relist).
All four fixed in one pass, each test seen to fail first:

- The reads ignored Settings' status bar switch, and the popover could stay open with the bar off (so `top` kept
  running): the bar off now stops the reads and closes the popover.
- Workspace rows could swap on every read when close in size: they now hold their order within 10%, like tabs and
  processes.
- Sleep decided on a process list up to 5 s old: it now reads the list afresh and decides by the 5-minute timer's own
  rule (one shared function).
- A failed ask to the background service was never repeated (that terminal stayed counted under fuxx until a restart):
  the next read asks again.

After your "iya buat tiap 5 detik aja, minor juga fix dulu" (2026-12-24), `7fa6e6aa`, each test seen to fail first:

- `top` runs every 5 s while the popover is open, not back to back (≈45% of a core before).
- A reused pid isn't taken for the same process: CPU % compares reads only with the same start time
  (`ri_proc_start_abstime`, offset 80 checked against the SDK).
- After the window was hidden (over 10 s since the last read), the read is only a base: the shown numbers stay and the
  next read comes a second later, so CPU isn't a long average.
- A read draws the status bar's cached part alone (scene `resources-redraw`: the sidebar and title aren't drawn).
- A test that an older app reads a session entry with a field it doesn't know (`pid`).

### Your check

On the real Mac: the bar's total against Activity Monitor's for the same processes (fuxx, `fuxx daemon`, `claude`);
open the popover, open a tab's row, click a tab's name; Sleep on a finished agent tab; the status bar switched off in
Settings and back on; fuxx's own CPU at rest no higher than before.
