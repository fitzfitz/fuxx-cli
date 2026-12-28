---
tags: [milestone, status-bar]
---

# 125 - Milestone 11bo - Status Popovers

**Status:** ⬜ **design approved 2026-12-29 (your "setuju, commit lalu lanjut tulis plan M11bo"), planned the same day, nothing
built.** [[M11bo Plan - Status Popovers]] (7 tasks) waits for your OK. M11bn is merged, so nothing else is in the way.

- Design: `docs/superpowers/specs/2026-12-29-status-popovers-design.md`
- Mockups: `mockups/resources-popover.html`, `mockups/ports-popover.html`, `mockups/network-popover.html`
- Before it: [[124 - Milestone 11bn - New Worktree]]. After it: Browser 2. Scope: [[12 - Scope]] "Resources, Ports and
  Network, redrawn".
- It redraws [[109 - Milestone 11bb - Resource Manager]], [[110 - Milestone 11bc - Port Manager]] and
  [[111 - Milestone 11bd - Network Monitor]].

## What it is

One milestone for all three (your "1 milestone ngerjain ketiganya langsung"):

- **Resources** says what its numbers are out of: a cell per core and per GB, with other apps in grey. 100% is the whole Mac.
  Energy goes.
- **Ports** moves to the left of the status bar and stays there, at 0 too, with a new list and an empty state.
- **Network** shows what moves now: the last two minutes as bars, and Anthropic by its name.
- All three: titles that fold, workspace colours, quiet tabs in one line.

## Checklist

- [x] Your word on the written design
- [x] Plan ([[M11bo Plan - Status Popovers]], 7 tasks)
- [ ] Your OK on the plan
- [ ] Build, review, one fix wave
- [ ] Your check on the real Mac
