---
tags: [milestone, architecture]
---

# 117 - Milestone Arch 3d - Behind the Shell

**Status:** 🟡 **designed** 2026-12-26 on branch `arch3d-behind-the-shell` (your "gas mulai desain Arch 3d, lu yang pilih
aja") and approved ("oke gas, tulis plan terus langsung bangun Arch 3d"); being built on that branch.

- Design: `docs/superpowers/specs/2026-12-26-arch3d-behind-the-shell-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3d Plan - Behind the Shell]] (7 tasks)
- Before it: [[115 - Milestone Arch 3c - Shell Parts]] (and [[116 - Milestone 11bk - Agent Updates]] in between). Next: M11bf.

## What it is

What sits behind the shell. Each feature reads its own settings and has its own rows on the Settings page; "a status
changed" is one fact that whoever cares listens to, in place of two copies of the same long function; and each feature's
state leaves `Workspace` for a struct of its own. Nothing you see changes, and `sessions.json` stays byte for byte the same.

## My calls (your "lu yang pilih aja")

- **One milestone**, seven tasks; its three parts barely touch each other.
- One typed settings group per feature, as the UI kit already does; the kit and the app share one list, so it lives in
  `fuxx-ui`, not `fuxx-workspace` as the parent design had it.
- The Settings page's order stays one list in Preferences: a new switch is two places in place of about 13 edits.
- A small typed event bus that calls its listeners at once, in a fixed order, not GPUI's events, which arrive later.
  Its only event for now is "status changed".
- State moves, methods stay: `Workspace` goes from 116 fields to at most 70. Splitting its methods is Arch 4.
- In the log only: with several wrong settings, their warnings come feature by feature.

## Checklist

- [x] Design, builder-checked
- [x] Your word on the design
- [x] Plan
- [ ] Build
- [ ] One whole-branch review and its fixes
- [ ] Your check on the real Mac
