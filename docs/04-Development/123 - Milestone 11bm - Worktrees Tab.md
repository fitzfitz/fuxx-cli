---
tags: [milestone, git, sidebar]
---

# 123 - Milestone 11bm - The Worktrees Tab

**Status:** ⬜ **planned 2026-12-28, nothing built; waiting for your OK on the plan.** It starts after Browser 1 is merged. Your
words: "nambah tab baru lagi khusus untuk worktree yang dibuat di project yang lagi dibuka"; "khusus untuk project git aja";
"bisa dibuat accordion untuk 'in use' dan 'not in use'"; "setuju, update scope dan roadmap, lanjut tulis plan M11bm".

- Design: `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md` (Part 1); mockup `mockups/worktrees-tab.html`
- Plan: [[M11bm Plan - Worktrees Tab]] (6 tasks)
- Before it: [[122 - Milestone Browser 1 - Point, Box and Ask]]. Next: M11bn (make a worktree and start an agent in it).
  Builds on [[112 - Milestone 11be - Disk Footprint]].

## What it is

A tab in the right sidebar, there only in a git project, lists every working folder of the project: which agent works in it,
and what it holds that the default branch doesn't. A finished one is deleted in two clicks, and work never is. Tabs opened in a
worktree stay in their project's group in the left sidebar.

## Tasks

- [ ] 1. What git says, and what may go
- [ ] 2. Who works where
- [ ] 3. The tab
- [ ] 4. Delete and Clean up
- [ ] 5. Tabs stay with their project
- [ ] 6. In the real app, and closing

## Checked before planning (2026-12-28)

In throwaway repositories: git itself removes a worktree with ignored files, and a detached one with commits of its own,
without a word; a linked worktree on the default branch would pass "all of it is in the default branch"; and git deletes a
branch another worktree has checked out when asked by `update-ref`. Each is a rule and a test in the plan.
