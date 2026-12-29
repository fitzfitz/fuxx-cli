---
tags: [milestone, git, sidebar]
---

# 124 - Milestone 11bn - New Worktree

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-29** (`6e087cc8`, your "yes, merge dan push"; built on your
"sesuai, commit dan push, lanjut bangun M11bn"). Released in v0.18.0 (2026-12-29, your "langsung tag aja"). Waiting for your check (below). Design approved 2026-12-28 ("setuju, update
scope dan roadmap, lanjut tulis plan M11bm"); the plan on your "lanjut tulis plan M11bn".

- Design: `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md` (Part 2); mockup `mockups/worktrees-tab.html`
- Plan: [[M11bn Plan - New Worktree]] (5 tasks)
- Before it: [[123 - Milestone 11bm - Worktrees Tab]]. After it: Browser 2.

## What it is

**+** in the Worktrees tab opens a small form: a name, the branch to start from, and what to open. Create makes
`.fuxx/worktrees/⟨name⟩` on a new branch, copies in what `.worktreeinclude` lists (such as `.env`), and opens the agent there.
If something fails, only what that attempt made goes away again.

## What was built

- **+** in the tab's header opens the form: **Name**, **From** (the default branch first), **Open** (the agents you have,
  Terminal, Nothing). Enter or Create makes it; Escape closes it. Each project keeps its own form, with what you typed.
- **While git works** the form says Creating…, the rest of fuxx goes on, and no half-made row is shown or can be deleted.
- **What opens** goes in the pane that had the focus, in the project's group on the left from the start. Nothing opens the new
  row instead.
- **A project with only its main folder** says "One folder so far" and what a worktree is for, with the same button.
- **All or nothing:** a failure takes back what the attempt made, and only that. If git keeps something, the form says what is
  left and where.

### Seen in the real app

The dev build with its own home folder, throwaway repositories, Claude on Haiku. The window stayed hidden: **no real click was
made by hand and the real window was not looked at.** The pictures come from the scenes. This was **before the review's
fixes**; those were checked by tests on real git repositories, not in the app again.

| What | Seen |
|---|---|
| Create with Claude | it works in the new folder and reads `.env`; Files, Changes and the branch are right |
| Terminal, from another branch | a shell there, at that branch's commit |
| Nothing | a "Nothing to lose" row, opened |
| `.worktreeinclude` with `.env` and `.env.local` | both copied, `node_modules/x/.env` not; the main folder shows no change |
| A taken name | "A branch has this name", the keyboard back in Name |
| A `post-checkout` hook that fails | the worktree stays, and you read what the hook said |
| A checkout that fails | git's words and "Nothing was made."; no branch and no folder left |
| Deleting it from the tab | folder and branch gone |
| 50,000 files (205 MB) | made in 3.7 s; the panel went on, longest pause 0.04 s |

Gate green, suite 4845/4845, screenshots 545/545. Three full screenshot runs each had one odd one out, a different one each
time, and each of them passes alone: the form's own caret (it blinked; it stands still in the pictures now), `files-mocha`, and
two agent-tab scenes that compare two moments (`agent-tracks-running`, `agent-tab-cached-current`). The last three are outside
this milestone and wobble when the Mac is busy.

### Review and fixes

One whole-branch review (Opus): 0 Critical, 4 Important, 5 Minor. Fixed: all Important and four Minor, each with a test that
fails without the fix.

- **`.env` was copied where the new branch doesn't ignore it** (an older branch, or a `.gitignore` you haven't committed): the
  next `git add` there would have taken it along. Now it isn't copied, and you are told.
- A hook that leaves something running (a watcher) kept the form at Creating… until that ended.
- A look at another project threw away the name you had typed.
- "git gave no answer" went away with the next letter and left a dead Create. Now it stays, and Create asks git again. A big
  project gets more time to answer.
- A project whose git folder is elsewhere (`--separate-git-dir`) could make none.
- Two windows making the same name: the one refused showed the other's half-made row.
- A failure could remove a worktree someone else had just put in the same place.
- When only the branch was left behind, the form pointed at a folder that wasn't there.

**Left as it is** (minor, your call): From lists every branch, without a search field; with thousands of branches on origin it
is long and slow.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| One worktree is made at a time in a window | in another project, Create waits until the first is done |
| The new tab takes the focus, even after a long create | it interrupts what you are typing |
| A pane closed meanwhile: the tab opens in the focused one | not where you asked |
| fuxx quit while git works: what is made so far stays | a worktree without its `.env`, to delete from the tab |
| The line in `.git/info/exclude` and an empty `feat/` folder stay after a failure | nothing shows; `feat` then reads "is there already" |
| Linked files are copied as files, linked folders aren't | "Not copied: …" says so |
| `.fuxx` being a link to elsewhere isn't handled | "git gave no answer" |
| From and Open need the mouse, Name and Create don't | no keyboard way to another branch |
| At most two files are named, then "and 3 more" | the rest you look up |

### Your check

On the real Mac, with a build of master, in a git project:

1. The Worktrees tab, **+**: does the form look like the mockup, light and dark?
2. A name, Enter: Claude starts in the new worktree, its tab in the project's group on the left.
3. A `.worktreeinclude` with `.env` in it: the hint names it, and the new folder has it.
4. The same name again: it is said under the field.
5. Type a name, go to another project and back: the name is still there.
6. Delete the new one from the tab.
7. A project with no worktrees yet: "One folder so far" and its button.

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

- [x] 1. What is copied
- [x] 2. Make one, or nothing
- [x] 3. The form
- [x] 4. Create, and what opens in it
- [x] 5. In the real app, and closing
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Checked before planning (2026-12-28 and 29)

In throwaway repositories: when git fails to make a worktree it takes the folder back but **leaves the new branch**; when a
hook fails, it leaves both, whole. So fuxx makes the branch itself, in a way that can only create, and knows it is its own to
take back. The rest is in the plan's table.
