---
tags: [milestone, status-bar]
---

# 125 - Milestone 11bo - Status Popovers

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-29** (`952a1e8e`, your "yes, merge dan push"; built on your
"oke gas, pakai cara ringan, kerjain Task 1 sampai 7"), released in v0.19.0 with its two chores. Waiting for your check (below). Design approved the same
day (your "setuju, commit lalu lanjut tulis plan M11bo"). Plan: [[M11bo Plan - Status Popovers]] (7 tasks).

- Design: `docs/superpowers/specs/2026-12-29-status-popovers-design.md`
- Mockups: `mockups/resources-popover.html`, `mockups/ports-popover.html`, `mockups/network-popover.html`
- Before it: [[124 - Milestone 11bn - New Worktree]]. After it: [[126 - Milestone Browser 2 - The Agent Drives]]. Scope: [[12 - Scope]] "Resources, Ports and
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

## Built

- **The numbers.** CPU counts programs that came and went between two reads too, so a build shows what it really uses. Memory in
  use is worked out as Activity Monitor does.
- **Resources, Ports, Network** as the mockups. A program the agent's MCP servers run is under `MCP servers`; a port says which
  program and which tab.
- **Motion:** the cells rise once as the popover opens, folds slide, Network's bars glide to a new read. Nothing moves at rest,
  and nothing at all with `animations` off or macOS Reduce motion.
- **Keyboard:** an open popover has it: ↑ ↓ walk the gauges and rows, ↩ does what a click does, → and ← open and fold, ⌘↩ goes
  to the tab, Esc closes. Then the tab has it again.

### Seen in the real app

The dev build with its own home folder. **The window stayed hidden: no real click was made and the real window was not looked
at.** Stop and Force Stop were called as their buttons do; the pictures come from the scenes.

| What | Seen |
|---|---|
| A real `cargo build` in a tab | fuxx counted 27.2 s of CPU, `time` 26.8 s (fuxx itself is the rest) |
| Three programs at full speed in a tab, one outside | 303% of a core, `top` 300%; the fourth is under Other apps |
| `top` run in a tab, then ended | no jump (see the review) |
| A dev server | listed under its tab; its address answers; Stop ended it |
| One that ignores being asked | still there after Stop, gone after Force Stop |
| Real Claude (Haiku) | its traffic under its tab, by the name Anthropic |
| Another tab ends while a popover is open | **the popover closed: fixed**, it stays and keeps the keyboard |

**Cost**, two idle shells, popovers closed, old and new build side by side, 3 × 2 minutes: 1.24% of a core against 1.23%, and
the commands they run 2.6% against 2.8%. Behind a hidden window that was made to read as if seen, so drawing isn't in it.

Gate green, suite 4865/4865, screenshots 558/558; 112 reference pictures renewed (the ports in every window's status bar).

### Review and fixes

One whole-branch review (Opus): 0 Critical, 3 Important, 4 Minor. Fixed: all Important and three Minor, and most of the fourth.

- **Ending `top` or a `sudo` command showed far over 100% for one read.** macOS hides a root program's CPU while it runs, then
  gives all of it to the shell at once. Now that read counts none of it, and no read is ever more than the whole Mac.
- **A popover opened over a rename box** would have left the keyboard with the tab behind it. The box closes first now.
- **Idle tabs swapped places** around 0.5% CPU. Everything under 1% counts the same now.
- Network: a tab with short, small connections hopped in and out of the quiet line. Once shown, it stays for a minute.
- A web page in a browser tab would have covered part of an open popover. It hides now, as for the other menus.

**Left as it is:** a program that leaves its tab and ends within the same 5 seconds makes that one read a little low.

**Found, not part of this:** in both builds a program (`yes`) went on after its tab was closed, until fuxx quit. Seen only
behind the hidden window, where nothing is drawn again; not looked into further.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| A root program's CPU (`top`, `sudo`) shows under Other apps while it runs | a `sudo` build isn't in its tab's number |
| A popover closes when you go to a tab or open another box | you open it again |
| ← and → on a gauge choose between the two; ↩ on a port opens it | not the keys you expect |
| Usage doesn't take the keyboard | it has no rows to walk |
| Network sorts by itself, apart from Resources | two sortings to set |
| fuxx's own ports fold by their title too | one more thing that folds |
| Network's small bars share one scale, the busiest workspace's | a slow tab's bars are low |

**The closing was the light one you chose:** 2-minute idle runs instead of 5, one review. The screenshots ran in full in the
end, since the ports moved in every window's picture.

### Your check

On the real Mac, with a build of master:

1. Resources: do CPU and memory agree with Activity Monitor (Memory Used, and CPU 100% − Idle)?
2. The three popovers against the mockups, light and dark.
3. Open one: do the cells rise well? Fold a title; leave Network open for a new read.
4. Walk it with the arrows, ⌘↩, Esc, then type: the tab has the keyboard.
5. A dev server: does Ports go from 0 to 1 port, and do Open and Stop work?
6. No dev server at all: `0 ports` and the empty picture.
7. A browser tab beside it: the popover isn't behind the page.

## Checklist

- [x] Your word on the written design
- [x] Plan ([[M11bo Plan - Status Popovers]], 7 tasks)
- [x] Your OK on the plan
- [x] Build, review, one fix wave
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Chores (2026-12-29): the Worktrees tab's status mark

Your words: "ini workingnya ga muter, atau mungkin statusnya samain aja kaya yg ada di left sidebar".

- **Why it stood still:** the tab drew Working's turning arc on purpose without its turn (M11bm), so it looked stuck.
- **Now:** the left sidebar's badge, one shared piece (`fuxx_ui::marks::badge`): a dot in a soft halo while working, a dot
  while it waits for you, a muted ✓ when done. On a row's tile, on an open row's tabs, and on **In use** when it is folded.
- **Why not make it turn:** the right sidebar isn't drawn from a cache, so all of it would be drawn 10 times a second while
  an agent works.
- [ ] Your check: Worktrees with an agent working, waiting and done; fold **In use**.

## Chores (2026-12-29): a worktree is in use when an agent works in it

Your words: "agent gue lagi bikin worktree baru … kok di worktree yang baru dibuat ada di 'Not In Use' ya padahal lagi masih
berjalan?"; "setuju, commit lalu langsung kerjain sebagai chore". Design:
`docs/superpowers/specs/2026-12-29-worktree-in-use-by-work-design.md`.

- **Why:** a worktree counted only when a tab's own folder was in it, or Claude had locked it. An agent that makes one and works
  there with `cd` does neither, and **Clean up… could have taken the new, empty worktree from under it**.
- **Now it is In use** when an agent or its subagents changed a file there, ran a command there or made it, or when a program a
  tab started runs there. It stays so until the tab closes or a later turn works elsewhere; a question in between changes
  nothing. The agent leaves the main folder's row, unless it works there too.
- **Delete…** is blocked while that agent works or waits for you. Once it is done, it asks: "Claude worked here last, 14m ago."
  **Clean up…** always leaves it.
- **Seen with a real Claude** (Haiku, a throwaway repository, a hidden window): `b` was In use at the first pass after
  `git worktree add`, still while a command ran there, after it was done and after a question; it was let go once Claude wrote
  a file in the main folder. The window itself wasn't looked at.
- **One review (Opus), 6 findings.** Fixed, with tests: a message you send mid-turn cut the turn in two and let the worktree go;
  opencode says a command's folder beside the command, which wasn't read; a file copied to a worktree's root counted for its
  parent; a folder in a variable was taken for the tab's own.
- **Left:** each pass reads the latest turns of every agent tab again (2 ms for a chat of 2,000 items, dev build), and the one
  line that hands a tab's steps to the panel has no test of its own, only the real run.

**Limits**

- An agent typed in a plain terminal counts only while a program of its runs there, or by Claude's lock.
- After fuxx restarts, an agent tab counts once its chat is loaded.
- `cd "$DIR"` isn't seen.
- An agent back in the main folder that only runs commands there, with no folder named, stays listed in its worktree until it
  edits a file in the main folder. Delete… still works then.

- [ ] Your check: let an agent make a worktree and work in it: it is under **In use** within seconds. When it is done, try
  **Delete…** on it (the question names the agent) and **Clean up…** (it isn't offered).
