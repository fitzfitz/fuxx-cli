---
tags: [milestone, git, sidebar]
---

# 123 - Milestone 11bm - The Worktrees Tab

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-29** (`6393f671`, your "yes, merge dan push"; built on your
"Browser 1 udah kelar dan merge ke master, udah bisa mulai M11bm"). Released in v0.18.0 (2026-12-29, your "langsung tag aja"). Waiting for your check (below). Your
words: "nambah tab baru lagi khusus untuk worktree yang dibuat di project yang lagi dibuka"; "khusus untuk project git aja";
"bisa dibuat accordion untuk 'in use' dan 'not in use'"; "setuju, update scope dan roadmap, lanjut tulis plan M11bm".

- Design: `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md` (Part 1); mockup `mockups/worktrees-tab.html`
- Plan: [[M11bm Plan - Worktrees Tab]] (6 tasks)
- Before it: [[122 - Milestone Browser 1 - Point, Box and Ask]]. Next: [[124 - Milestone 11bn - New Worktree]].
  Builds on [[112 - Milestone 11be - Disk Footprint]].

## What it is

A tab in the right sidebar, there only in a git project, lists every working folder of the project: which agent works in it,
and what it holds that the default branch doesn't. A finished one is deleted in two clicks, and work never is. Tabs opened in a
worktree stay in their project's group in the left sidebar.

## What was built

- **The tab**, after Changes, only in a git project: **In use** and **Not in use**, each folds (remembered per project). A row
  says the branch, who works there and how it goes, files and commits the default branch doesn't have, or its size.
- **An open row**: its tabs (a click goes there, in another window too), commits, files (a click opens the diff), New agent,
  Terminal, Delete….
- **Who is where** comes from the tab's own folder and from the lock Claude leaves on a worktree, so an agent that moves by
  itself, or a `claude` typed in a terminal, is found.
- **Delete and Clean up**: asked first, checked again at the click, one at a time. git does it and is never forced.
- **The left sidebar**: a worktree's tabs are in their project's group, with the branch on the second line.

It stays when: a tab or a live lock is there, a lock has a reason fuxx can't read, files aren't committed, a commit is on no
branch, git can't be read, **another worktree lies inside it, a rebase or merge is half done there, or git was told to
overlook a file there** (the last three came from the review).

### Seen in the real app

The dev build with its own home folder, throwaway repositories, Claude on Haiku. The window stayed hidden: **no real click was
made by hand and the real window was not looked at.** The pictures come from the scenes.

| What | Seen |
|---|---|
| Claude in an agent tab enters a worktree | its row moved about 3 s after the message was sent |
| `claude` typed in a terminal enters one | its row moved 13 s after git had it: within one pass |
| Claude killed | the lock reads as left behind, the worktree could be deleted |
| Delete: branch in `main` / with a commit of its own | folder and branch gone / folder gone, branch stays |
| Files, a lock of yours, a commit on no branch, a tab there, the main folder | each said why, nothing went |
| A file written between the question and the click | "has 1 file not committed", nothing went |
| Clean up | took the 4 with nothing to lose, left the 5 others |
| A worktree inside another; a paused rebase (after the fixes) | both stay, Clean up leaves them |
| 5 GB of ignored files (20,000) | gone in about 3 s; the panel went on, longest pause 0.09 s (0.12 s before it) |

git's own list agreed each time. **CPU, 12 worktrees, 5 minutes, dev build**, in % of one core:

| | fuxx | git and other programs it runs |
|---|---|---|
| The tab open | 4.0 | 7.0 |
| The tab closed | 1.3 | 4.3, from fuxx's other watchers; the tab itself read nothing |

Gate green, suite 4787/4787, screenshots 537/537.

### Review and fixes

One whole-branch review (Opus): **1 Critical**, 5 Important, 5 Minor. Fixed: the Critical, all Important and one Minor, each
with a test that fails without the fix.

- **Critical: a worktree inside another one was deleted with it**, with its uncommitted work, even locked: git says nothing when
  that folder is ignored, and `.claude/worktrees/` often is. The row even said "Nothing to lose".
- Work that `git status` doesn't show (a paused rebase's stash, files git was told to overlook) counted as nothing.
- A branch the question said would stay could go, when it was merged while you read the question.
- In a bare repository, deletes failed after the first one.
- A delete that stopped half way said nothing was deleted. Now it says what is left and shows it in Finder.
- In a submodule, New agent would have started inside git's own folder.

**Left as they are** (minor, your call):

- While a row says Deleting…, its file counts can still move.
- A delete that fails replaces the question you have open about another worktree.
- A delete that fails after you moved to another project is not said.
- With `persistent-sessions` on (off by default), a `claude` typed in a terminal reads as "In use outside fuxx".

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| Files git was told to overlook are looked for at the click, not on every pass | a row says "Nothing to lose", then the delete says why it stays |
| Another git clone kept in an ignored folder goes with the worktree | its unpushed work is lost |
| A folder that becomes a worktree while a tab is in it changes group at the next launch | the wrong group until then |
| Marks in the tab stand still; the left sidebar's move | less lively |
| What Clean up couldn't take is said once, at the end | you hear of it later |

### Your check

On the real Mac, with a build of master, in a project with a few worktrees:

1. ⌥⌘\, the Worktrees tab: is each agent on the right row, and does it look like the mockup, light and dark?
2. Ask Claude to work in a worktree: its row moves there by itself, and its tab stays in the project's group on the left.
3. Fold **In use** while an agent waits for you: its mark still shows.
4. Delete a finished one, then **Clean up…**. Read what the questions say: is it clear?
5. Try to delete one with changes: Show the changes opens the files.
6. New agent and Terminal in a worktree nobody uses.
7. Drag the sidebar narrow: the buttons go onto two lines.

## Tasks

- [x] 1. What git says, and what may go
- [x] 2. Who works where
- [x] 3. The tab
- [x] 4. Delete and Clean up
- [x] 5. Tabs stay with their project
- [x] 6. In the real app, and closing
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Checked before planning (2026-12-28)

In throwaway repositories: git itself removes a worktree with ignored files, and a detached one with commits of its own,
without a word; a linked worktree on the default branch would pass "all of it is in the default branch"; and git deletes a
branch another worktree has checked out when asked by `update-ref`. Each is a rule and a test in the plan.
