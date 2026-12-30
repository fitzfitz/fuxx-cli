# The branch popup, redrawn: design

**Status:** **built 2026-12-30** (note 126 "Chores"), **approved 2026-12-30** ("setuju, commit dan lanjut tulis plannya"). The look and the five additions are yours, from the mockup; what is
marked *(my call)* came up while reading the code, and was approved with it. It is **M11bp**, after Browser 2 and before Browser 3.
Mockup: `mockups/branch-popup.html` (open it in a browser, use the keys; Dark and Light).

## Why

Your words (2026-12-30):

- "redesign popup branch dong, bikin jadi sangat cantik"
- "cakep nih 2 baris, tapi bisa ga lu nambain more experiences? kaya gw bisa nambah branch, worktree atau apalah"
- "setuju, masukin semua paket yang lu saranin ke mockup"
- "di edgesnya bisa bordernya di buat lebih transparent lagi ga trus di luarannya kasih shadow rapi gitu yang lebih elegan"
- "kira kira bisa lebih elegan lagi ga tampilannya dan feelnya?", then "lanjut, ubah Scope dan tulis desainnya"

My reading of the need: the popup only switches. Starting something new, or getting past a conflict, sends you to a terminal or an agent.

**It fails if** a branch with work that is nowhere else can be lost from it, or if it opens slower than today.

## What it does today

One line per branch, ahead and behind, "local only", origin's branches. A branch in your changes' way is greyed out with "conflict 3 file(s)", and
that is the end of it. One that a worktree has fails with git's words. It never creates, renames or deletes (note 66).

## The list

- **Search row:** the box ("Search, or name a new branch"), the folder in grey, the fetch button, which turns while it fetches. No title line.
- **You are here:** the current branch on a faint tint of the accent, with how many files aren't committed. It can't be chosen.
- **Local**, then **On origin**, newest first. Two lines a row: the name with its `feature/` part dimmed, then the last commit's subject and age.
  Origin's rows name the author too.
- **One mark at the right**, the first that applies: who works in its worktree ("Claude working", "Codex idle", "Worktree" when nobody is there),
  "3 files in the way", ↑ and ↓, "in main" (the default branch's real name), "local only", "gone from origin". Even with origin says nothing.
- **Foot:** when it last fetched, or what just happened; and the keys that work on the lit row.
- **Keys:** ↑↓ move, ↵ does the row's main thing, ⌘↵ opens it in a worktree, → opens its menu (with the caret at the box's end), Esc goes back a step,
  then closes. ⋮ on the lit row and a right click open the menu too. Not ⌘K: that is the palette.

| The row | ↵ |
|---|---|
| Any other branch | Switch, after the question |
| In your changes' way | Shows the files |
| Has a worktree, a tab is there | Goes to that tab (the one that needs you most, as in the Worktrees tab) |
| Has a worktree, no tab there | "Open with": an agent or a terminal in it |
| Checked out in the project's main folder, seen from a worktree | The same two |
| Its worktree's folder is gone from the disk | Nothing; the row says "worktree folder missing", the foot which folder *(my call)* |

The last: git keeps such a branch locked, today too. fuxx doesn't clear that by itself, since the folder may be on a disk that isn't plugged in.

**Switching, creating, going there and opening a worktree close the popup** when they worked. Copy, rename and delete leave it open, the foot saying so.

## The five additions

### 1. A new branch

- A name no branch has gives a row **Create release/2.0**, with **main | your current branch** to start from. ⇥ changes it; it starts on the default
  branch. Spaces become `-`.
- ↵ asks first, then makes it and switches; ⌘↵ makes it in a worktree. It tracks nothing until you publish it.
- The row comes only once the branches are read, so a fast Enter never creates one that exists. **Check out … from origin** stays, under it.
- A name git refuses, or one that clashes (`feat` beside `feat/x`, `Feat` beside `feat`), is said on the row, and ↵ does nothing. The Worktrees tab's
  rules and words.
- Starting from main counts the files in the way against main, as a switch does. If git refuses the switch, the new branch is taken back.
- No commit yet: no Create row. Detached: "your current branch" is that commit.

### 2. In a worktree

- The step shows the folder (`.fuxx/worktrees/<branch>`, as the Worktrees tab makes them) and **Open with**: the agents you have, and Terminal. The
  agent used last is chosen; ← → change it. A new branch also shows where it starts.
- If something else is in that folder already, the next free one is used (`<branch>-2`), and the step shows it *(my call)*.
- Making one can take minutes in a big project. The popup says so and can be closed; the work goes on and its tab opens when it is ready. A failure is
  told in the popup, or in the Worktrees tab if you closed it *(my call)*.
- `.worktreeinclude` files are copied, as from the Worktrees tab. Its tab opens in the focused pane and joins the project's group.
- Today fuxx makes worktrees only on a new branch; this adds an existing local one, and origin's (a local branch that tracks it is made first).
- **If it fails, only what this attempt made goes. A branch that was there before is never touched.**

### 3. Who works where

The same facts as the Worktrees tab (its folder, its lock, its agent's steps), read when the popup opens. The agents' words stay live while it is open.

### 4. The way out of a conflict

"3 files are in the way of feature/old", the files with modified, staged, deleted or new, then **Back** or **Open in a worktree** (↵ or ⌘↵). Nothing is
stashed, committed or thrown away for you. A long list scrolls.

### 5. The row's menu

Switch, Go there or See what's in the way · Open in a worktree… · **Copy name** · **Rename** · **Delete…**

- **Rename** is typed in the row, and only for a branch that isn't on origin *(my call, tighter than the first mockup)*: with another name there, git
  refuses the next push, and the old name would come back under On origin. Also greyed for the default branch, and while an agent in its worktree works
  or waits for you. A worktree's folder keeps its name.
- **Delete** asks, and goes only when the default branch, here or on origin, has every commit of it. Never forced, never on origin.

| The branch | Delete |
|---|---|
| The current one | Has no menu |
| The default one | Greyed: "The default branch stays" |
| Checked out in any worktree | Greyed: "Open in a worktree" (the Worktrees tab deletes the two together) |
| Has commits the default branch lacks | Greyed: "2 commits aren't in main". A squash-merged one counts as this |
| No default branch is known, or git gave no answer | Greyed: "Can't tell if it is merged" |
| Everything is in the default branch | Asks, then goes, if it still points where it did when checked |

Origin's rows have no Rename and no Delete.

## What stays

- **The question before every switch**, now `current → target`: what runs in the folder, what comes along, commits on no branch. Creating asks the same
  way. *(My call, a gap found on the way:)* today it knows terminals only, so it misses an agent tab at work, and it counts what runs in the worktrees
  inside the folder. It will go by "who works where".
- The automatic fetch that never opens a sign-in window, the button that may, and nothing over SSH.
- While git switches, renames or deletes, keys and clicks wait. git's own refusal is shown, now in the foot.
- The ways in: the branch in the Changes tab, the agent box's chip, and ⌘K.

## Look and feel

- **Edge:** a line at about 8 % instead of a solid one, corners of 16, and a shadow in four soft layers. **Only this popup**; the others stay as they are.
- **One filled thing at a time:** the lit row. Hairline under the search, no line over the foot, and the list fades where more is above or below.
- **Motion:** the light glides to the next row (0.13 s), the popup's height follows what it holds (0.15 to 0.22 s), a step comes in from the right and
  goes back to the left (0.22 s). None of it with Reduce Motion or Animations off. A key pressed meanwhile is never waited for.

**Two things will differ from the mockup:** fuxx can't scale a panel, so the menu fades and slides a few points instead of growing from its button. And over
a browser tab the shadow stops at the page: the page gives way only to the popup itself.

## Approaches

| | For | Against |
|---|---|---|
| **A. Grow this popup, on the Worktrees tab's git (my pick)** | One place for branches; the rules that keep work safe exist once | The popup's file is 1830 lines and has to be split first |
| B. Only the new look; the rest stays in the Worktrees tab | Small | Not what you asked for: a conflict stays a dead end |
| C. A Branches tab in the right sidebar | Room for more | Overlaps the Worktrees tab; two steps for what is one key now |

## Not in it

Pull and push from the popup, a branch's contents at a glance, cleaning up merged branches at once, pinning (all "later" on the list you saw). Merge, rebase,
stash, reset, force, deleting on origin, pull requests and CI, other remotes, SSH.

## For the builder

- **Split first, nothing changed:** `branch_switcher.rs` becomes a folder of files under 800 lines; its scenes stay the same.
- **git goes in `fuxx-git`,** free of GPUI. Create, rename and delete are new there, each spelled out, no `-f`, `-M` or `-D`. The worktree maker gains
  "on a branch that exists". Whether a branch may go is a function from facts to the table above, so each line is a test.
- **Tried on git 2.54 in a throwaway repository:** `update-ref -d` deletes a branch even while a worktree has it, so that check must be fuxx's, made
  again right before deleting. `branch -m` renames one a worktree has, and the worktree follows. `for-each-ref` gives subject, author and worktree (a
  missing folder too) in the call made today; `--merged` gives "in main" in one more per base.
- **Who works where** lives inside the Worktrees tab today. It moves to where both can use it; no second copy.
- **Cost:** the list shows from the first read, as today. Who is where and "in main" come after it, off the UI thread; the question waits for them if it
  must. Nothing runs while the popup is closed, but a worktree being made: that belongs to the window, not to the popup.
- The edge and the shadow are an option of the shared panel, so another popup can take them later.
- Over a page, the hole follows the popup's height. If that flickers, the height jumps there instead of gliding.

Left to you: names, exact points and colours (from the mockup and the kit), how marks shorten in a narrow window, empty and error words.

## Testing

- First, unit tests: the delete table, which mark wins, the name rules, what ↵ does per row.
- On real throwaway repositories: create and its take-back, a worktree on a local and an origin branch and a failure halfway (the old branch still there),
  rename, delete, a branch that moves between the check and the delete.
- Scenes: each state in the mockup, dark and light, a narrow window, over a browser tab, Reduce Motion.

## Your check

How the motion feels, a real worktree with an agent from ⌘↵, and the shadow in your theme. I only see still pictures.
