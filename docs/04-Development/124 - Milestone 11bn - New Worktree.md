---
tags: [milestone, git, sidebar]
---

# 124 - Milestone 11bn - New Worktree

**Status:** ⬜ **planned 2026-12-29, nothing built.** Waiting for your OK on the plan. Design approved 2026-12-28 ("setuju,
update scope dan roadmap, lanjut tulis plan M11bm"); the plan on your "lanjut tulis plan M11bn".

- Design: `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md` (Part 2); mockup `mockups/worktrees-tab.html`
- Plan: [[M11bn Plan - New Worktree]] (5 tasks)
- Before it: [[123 - Milestone 11bm - Worktrees Tab]]. After it: Browser 2.

## What it is

**+** in the Worktrees tab opens a small form: a name, the branch to start from, and what to open. Create makes
`.fuxx/worktrees/⟨name⟩` on a new branch, copies in what `.worktreeinclude` lists (such as `.env`), and opens the agent there.
If something fails, only what that attempt made goes away again.

## Calls I made in the plan

| Decided | Why |
|---|---|
| With only the main folder, its row stays and "One folder so far" stands under it (the mockup shows no row) | the row says who works there |
| `.env` in `.worktreeinclude` doesn't reach into `node_modules` or another wholly ignored folder, unless the line names it | Claude Code reads the file that way too |
| A failing `post-checkout` hook doesn't undo the worktree; you see what it said | git made all of it |
| A file that can't be copied does undo it, and says which | a worktree without its `.env` breaks later, without a word |
| The new tab takes the focus, as New agent does | the same door |
| No + in a bare repository | there is no project folder to put it in |

## Tasks

- [ ] 1. What is copied
- [ ] 2. Make one, or nothing
- [ ] 3. The form
- [ ] 4. Create, and what opens in it
- [ ] 5. In the real app, and closing
- [ ] Your word to merge and push
- [ ] Your check on the real Mac

## Checked before planning (2026-12-28 and 29)

In throwaway repositories: when git fails to make a worktree it takes the folder back but **leaves the new branch**; when a
hook fails, it leaves both, whole. So fuxx makes the branch itself, in a way that can only create, and knows it is its own to
take back. The rest is in the plan's table.
