---
tags: [milestone]
---

# 110 - Milestone 11bc - Port Manager

**Status:** 🟡 **in progress since 2026-12-24.** Designed and planned on branch `m11bc-port-manager`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut M11bc" → "A aja,
pilih best recommendations" (its own popover from the status bar's right side) → "oke gas, lanjut plan dan
inplementasi saja, lu yang ambil keputusan… fix jika ada leftover small sampai big, kelarin semua".

- Design: `docs/superpowers/specs/2026-12-24-port-manager-design.md` (builder-checked)
- Plan: [[M11bc Plan - Port Manager]] (5 tasks)
- Before it: [[109 - Milestone 11bb - Resource Manager]]. Scope: [[12 - Scope]] "Port manager".

## What it is

The status bar's right side: one chip for every TCP port listening under fuxx (`:3000`, `3 ports`), in every
workspace. A click opens a popover: each port with its process and `Workspace › Tab`, **Open**, a click on the tab's
name goes there, **Stop** (Ctrl-C for a terminal's foreground program, `SIGTERM` otherwise) and, 5 s later if it still
listens, **Force Stop**.

## My calls (your "lu yang ambil keputusan")

- Read beside M11bb's 5 s read: one `lsof` over fuxx's processes (≈60 ms), no timer of its own.
- One row per port; several holders → the topmost (stopping a worker only gets it restarted).
- No Stop on fuxx, its service, a tab's shell or agent, or an agent's own helpers (same process group as the agent):
  a dev server a turn started still gets Stop.
- Every signal only to the very process the row showed (its start time checked); `SIGKILL` only as Force Stop, a
  second click.
- Not listed: ports outside fuxx, UDP, an SSH host's ports, servers that left fuxx's tree.
- The followed terminal's port chips and their lookup go.

## Checklist

- [ ] Task 1 — read the listeners; one way to send a signal
- [ ] Task 2 — rows, Stop rules and the popover's state
- [ ] Task 3 — read with the resources; the one chip; the old lookup goes
- [ ] Task 4 — the popover: Open, go to the tab, Stop, Force Stop
- [ ] Task 5 — scenes, review, fixes, docs
- [ ] Your check on the real Mac (the design's "Testing")
