---
tags: [milestone]
---

# 111 - Milestone 11bd - Network Monitor

**Status:** 🟡 **in progress since 2026-12-25.** Designed and planned on branch `m11bd-network-monitor`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut M11bd" → "lu yang
pilih aja, ambil keputusan terbaik".

- Design: `docs/superpowers/specs/2026-12-25-network-monitor-design.md` (builder-checked)
- Plan: [[M11bd Plan - Network Monitor]] (5 tasks)
- Before it: [[110 - Milestone 11bc - Port Manager]]. Scope: [[12 - Scope]] "Network monitor".

## What it is

The resources popover (the status bar's gauge) gets a second view, `Network`: fuxx and each workspace and tab with
its connections now and what fuxx has seen it send and receive; a tab opens to its hosts (the address, its name when
it has one), the ones moving now in the text colour.

## My calls (your "lu yang pilih aja")

- A view inside the resources popover, not a new chip or a sidebar tab: the same tree, order and go-to-tab.
- `nettop` with M11bb's 5 s read (~60 ms, no root); totals added up by fuxx read to read, since `nettop` forgets a
  closed connection. A lower bound, and the foot line says so.
- Hosts by their reverse name when there is one (Anthropic's address has none: it shows as its address), asked once
  through macOS's own resolver.
- A host stays listed while connected or 5 minutes after it last moved; its bytes stay in its tab's totals.
- Not shown: UDP/QUIC, loopback (a local proxy too), what a connection carries; nothing is blocked.

## Checklist

- [ ] Task 1 — read the flows; bytes and names
- [ ] Task 2 — the ledger
- [ ] Task 3 — read with the resources; names
- [ ] Task 4 — the network rows, on a shared walk
- [ ] Task 5 — the Network view; scenes, review, fixes, docs
- [ ] Your check on the real Mac (the design's "Testing")
