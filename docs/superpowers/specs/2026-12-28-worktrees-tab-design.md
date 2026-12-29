# The Worktrees tab: design

Status: **approved 2026-12-28** (your "setuju, update scope dan roadmap, lanjut tulis plan M11bm"). You asked for the whole
proposal at once, so every choice below was mine, approved with it, unless it quotes you. Plan of part 1:
[[M11bm Plan - Worktrees Tab]].
Mockup: `mockups/worktrees-tab.html` (open it in a browser; click the rows; Latte and Mocha).

## Why

Your words (2026-12-28):

- "gw kebayang untuk nambahin sub tab di tab changes, atau mungkin kita nambah tab baru lagi khusus untuk worktree yang
  dibuat di project yang lagi dibuka" (a sub-tab in Changes, or a new tab only for the worktrees made in the open project)
- "tapi khusus untuk project git aja" (for git projects only)
- "langsung usulin desain lengkapnya aja dan mockupnya" (propose the whole design and the mockup)
- "mockupnya gw suka, tapi listnya bisa kita percantik lagi dan bisa dibuat accordion untuk 'in use' dan 'not in use'"
  (I like the mockup, but the list can look better, with an accordion for In use and Not in use)

My reading of the need: several agents work on one project at once, each in its own folder. Today you ask in chat
whether two sessions collide, whether a branch reached master, and for a finished worktree to be deleted. The tab
answers those three at a glance.

## What happens today

| You want | Today |
|---|---|
| See the project's worktrees | Settings → Storage lists them by size, with Show in Finder (M11be) |
| Know which agent works in which | Nowhere. A Claude tab that moves into a worktree by itself keeps its first folder in fuxx |
| See what a worktree holds | Changes follows the focused tab's folder, one folder at a time |
| Make or delete one | Ask an agent, or type git commands |
| Keep its tabs together | The sidebar groups by exact folder, so a tab opened in a worktree gets a group of its own |

## What success looks like

- One look says how many folders the project has, who is in each, and which hold work master doesn't have.
- A finished worktree goes in two clicks, and you never wonder whether something was lost.
- Starting a second agent on the same project without a collision takes a name and Enter.

**It fails if** fuxx ever deletes work that exists nowhere else, or if the tab makes a big repository slow.

## Part 1 (M11bm): see, go to, delete

### The tab

- A new tab in the right sidebar: Files · Changes · **Worktrees** · Activity · Agents.
- It is there only when the followed folder is in a git repository on this Mac. Otherwise it is absent, as Agents is
  without an agent tab, and Files stands in. SSH workspaces don't have it.
- From inside a worktree it shows the same list: always the whole project.

### Two sections that fold

- **In use** (a fuxx tab is open there, or a live lock holds it) and **Not in use**. Each is one soft rounded group, its
  header on top: a chevron, the title, a count. A click anywhere on the header folds it, and both can be open.
- Folded, **In use** still shows its agents' status marks on the right, so a waiting agent is never hidden.
- **Clean up…** sits in the header of Not in use, folded or not, since those are the only ones it can take.
- The header stays at the top while its rows scroll. Each project remembers what you folded. Both start open.
- A section with nothing in it isn't shown. Folding is animated briefly, or not at all with Reduce Motion.

### A row

- Left, a tile with the agent's logo and its status mark on the corner. With no agent, an outlined tile with a branch.
- First line: the branch, and the lines added and removed. Second line: the state ("Working 2m", "Waits for you",
  "Done 14m ago", or when it last changed), and "7 files · 4 commits".
- The main folder comes first in its section, has a small house before its name, and can't be deleted. A detached
  worktree shows its short commit for a name.
- "Files" are the ones not committed. "Commits" are the ones the default branch doesn't have. With neither it says
  **Nothing to lose** and its size.
- Hover puts buttons in place of the numbers: Go to tab or, with no tab there, New agent here and Delete….
- The foot: how many worktrees, and their size on disk.

### A click opens the row

- Its tabs (a click goes there), the commits not in master joined by a line as in the graph, and the files not committed
  (a click opens the diff).
- Buttons: New agent, Terminal, and Delete… when it is not in use.
- One row is open at a time. It stays open when its section is folded and opened again.

### Which tab works where

- By the tab's own folder: the deepest worktree that holds it.
- For Claude also by its lock. Claude locks the worktree it enters with its process id, and fuxx knows which tab that process
  belongs to. This finds a tab that moved in mid-conversation. Reading the lock's text belongs in `providers/claude/`.
- Since 2026-12-29 also by where its agent works and its programs run:
  [the design of that change](2026-12-29-worktree-in-use-by-work-design.md). It replaces "another agent that moves by itself
  stays listed under its first folder".

### Delete

fuxx never passes git's `--force`. It checks again at the moment of deleting, not only when the question opens.

| The worktree has | What happens |
|---|---|
| Files not committed, new ones included | Blocked: "usage-chart has 6 files not committed", with Show the changes |
| A tab in it (one whose agent worked there and is done only gets named in the question), or a lock whose process still runs | Blocked, with Go to tab when it is fuxx's own |
| A lock fuxx can't read, or one you set yourself | Blocked, showing the lock's reason |
| A lock left by a process that is gone | Unlocked, then handled as the rows below |
| No branch (detached) and commits nothing else holds | Blocked |
| Another worktree inside it (added 2026-12-29, the review) | Blocked: it would go too |
| A merge, rebase, cherry-pick or revert half done, or a file git was told to overlook (added 2026-12-29) | Blocked |
| A branch with commits the default branch lacks | The folder goes, **the branch stays**, and the question says so |
| Everything already in the default branch | The folder and the branch go |
| The default branch itself, or one another worktree has too | The folder goes, the branch stays |

- The question always names what git can't see: ignored files such as `target` and `.env` go with the folder.
- The branch is deleted only if it still points where it did when checked.
- "In the default branch" means the local one or origin's. A squash-merged branch doesn't count as in it, so it stays.
- **Clean up…** takes only worktrees with nothing to lose, lists them with sizes first, and says how many it keeps.
- fuxx can't see a program started outside it that uses the folder and holds no lock. The question can't warn about it.

Tried on git 2.54 in a throwaway repository: git itself refuses changed, untracked and locked worktrees. It removes
ignored files silently, **and it also removes a detached worktree with commits of its own silently**, so that check
must be fuxx's.

### Tabs stay with their project

A tab whose folder is in a worktree joins the main project's group in the left sidebar, with a branch chip under its name.

## Part 2 (M11bn): make one and start an agent

- **+** opens a small form in the tab: **Name**, **From** (the default branch), **Open** (Claude, Codex or another agent you
  have, Terminal, Nothing). Enter creates it.
- The folder is `.fuxx/worktrees/<name>` in the project, on a new branch with that name. fuxx adds `.fuxx/worktrees/` to
  the repository's own `.git/info/exclude`, so it never shows as a change and your `.gitignore` isn't touched.
- Files that `.worktreeinclude` lists and git ignores (such as `.env`) are copied in. Claude Code reads the same file,
  so one list serves both. No file means nothing is copied. One that the new branch doesn't ignore isn't copied, and is
  named (added 2026-12-29, the review).
- A name that is taken or that git refuses is said under the field, before anything is made.
- If creating fails halfway, fuxx removes only what that attempt made.
- An agent opened this way starts in the new folder, so Files and Changes follow it.

## Approaches

| | For | Against |
|---|---|---|
| **A. A tab of its own (my pick)** | Room for the list, details and form; Changes stays about one folder; absent outside git with a rule that exists | One more icon in the strip |
| B. A sub-tab in Changes | No new icon | Changes answers "what changed here", this answers "where is everyone"; it already holds the commit box and graph; two levels of tabs in 320 px |
| C. Grow Settings → Storage | Smallest | Far from the work, about disk rather than agents |

## Not in it

- Merging, rebasing, or opening a pull request from the tab.
- Setup commands after creating (installing packages, building), and ports per worktree.
- Files and Changes following a Claude tab that moves into a worktree by itself. It is a real gap, and a good chore of
  its own later.
- Worktrees over SSH, and moving or renaming one.

## Constraints

- **Cost:** read only while the tab shows, off the UI thread. One call lists the worktrees. Then each is read, one at a
  time: its commits (6 ms, any git, detached ones too) and `git status` (0.02 to 0.28 s, measured here), with the back-off
  Changes has. Sizes come from M11be's measuring, once, not on every refresh.
- The main folder and every other worktree are only read. Reading never takes git's index lock.
- git parsing and the delete rules go in `fuxx-git`, free of GPUI: a function from facts to "allowed, blocked by X, or
  keeps the branch", so each table row is a test.
- Storage keeps its list. Its Scope sentence changes, see below.

## What changed in the plan

- **Scope:** the Disk footprint entry says worktrees are "shown with Show in Finder, never deleted by fuxx". It
  gained: "except from the Worktrees tab, on your click, by its rules", plus a new entry for this tab.
- **Roadmap:** M11bm, then M11bn, both after Browser 1. Part 1 is useful alone.

## Left to the builder

The panel kit has the chevron and the count pill's sizes. The folding group is new and belongs beside them, so another
panel can use it. Also: the names of modules and types, the refresh interval, how long lists fold ("4 more"), empty and error wording, and
keyboard movement as in the other tabs.

## Testing

- Unit tests, first: the porcelain text with locks and detached heads, each row of the delete table, matching tabs to
  worktrees, `.worktreeinclude`.
- Against real throwaway repositories: delete, a branch that moves between check and delete, creating and a failure
  halfway.
- Screenshot scenes: the list, a folded section, an open row, both delete answers, clean up, the form, no worktrees, not git.
- On the real app, by you: Claude moving into a worktree mid-conversation shows on the right row.
