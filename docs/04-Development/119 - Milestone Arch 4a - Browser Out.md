---
tags: [milestone, architecture]
---

# 119 - Milestone Arch 4a - Browser Out

**Status:** 🟡 **being built since 2026-12-27** (design approved the same day: "approved"). Branch `arch4a-browser-out`. Your
words: "mantap? start design", "oke gas" (option 1: features first, the shell last).

- Design: `docs/superpowers/specs/2026-12-27-arch4a-browser-out-design.md`; parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4)
- Plan: [[Arch4a Plan - Browser Out]] (7 tasks)
- Before it: [[118 - Milestone 11bf - Agent Tab Calls]]. Next: Arch 4b (files and terminal).

## What it is

The first feature leaves the app crate. The small parts features share (the tooltip, the panels' sizes, selectable text,
…) go down to the UI kit; then Browser moves into two crates, one without a window (`fuxx-browser`: page scripts,
addresses, the open shims) and one with (`fuxx-browser-ui`). Nothing you see changes.

## My calls

- **Phase 4 is four milestones**, not two or three: 4a shared parts and Browser, 4b files and terminal, 4c agent tabs,
  4d `Workspace`, Git and the small screens.
- **Browser is two crates**: the command line, agent tabs and terminals need its window-free part.
- What Browser does to the workspace waits in one folder, `browser_host/`, until 4d.
- Running a page command stays in the app until 4d: moving it now would change what a command sees on a tab just closed.
- The right-click menu, the font and the cursor's painting wait for 4b, where they must be redesigned anyway.

## Checklist

- [x] Design
- [x] Builder check (8 findings, settled as my calls in the design)
- [x] Your word on the design
- [x] Plan
- [ ] Built, reviewed
- [ ] Your check on the real Mac
