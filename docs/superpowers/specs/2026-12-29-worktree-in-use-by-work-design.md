# A worktree is in use when an agent works in it

**Status:** approved 2026-12-29 ("setuju, commit lalu langsung kerjain sebagai chore"), built the same day (note 125 "Chores"). Changes one part of
[the Worktrees tab's design](2026-12-28-worktrees-tab-design.md) ("Which tab works where").

## Why

Your words: "agent gue lagi bikin worktree baru … kok di worktree yang baru dibuat ada di 'Not In Use' ya padahal lagi masih
berjalan?" (my agent is making a new worktree … why is it under Not in use while it is still running?)

Today a worktree is in use when a tab's own folder is in it, or when Claude locked it. An agent that runs
`git worktree add`, then works there with `cd <worktree> && …`, does neither: its process stays in the project's folder. Seen
on a real session of 2026-12-29: over 800 commands went into the worktree that way, and the tab listed it as Not in use.

It is more than a wrong label. A new worktree with nothing in it yet is "Nothing to lose", so **Clean up… would take it from
under the agent**.

## What you get

- A worktree an agent works in is under **In use**, with that agent's logo, status and age, and Go to tab.
- The agent shows where it works. It is no longer listed under the main folder, unless it works there too. (Claude's own
  lock already does this today.)
- An agent whose subagents work in two worktrees shows in both.

## The rule

**Working in it** is any of these, by an agent tab or its subagents:

1. It changed, made or deleted a file there.
2. It ran a command there: `cd <worktree>`, `git -C <worktree>`.
3. It made the worktree (`git worktree add`), so a new one counts from its first second.

And for every tab, terminals too:

4. A program the tab started runs in that folder now (a build, a dev server).

Only reading or searching a file there doesn't count.

**How long:** until the tab closes, or the agent finishes a later turn that worked somewhere else and not there. A question
you ask in between changes nothing.

## Delete

| The agent that worked there | Delete… | Clean up… |
|---|---|---|
| Works, or waits for you | Blocked, with Go to tab | Leaves it |
| Is done or idle | Asks, and says so: "Claude worked here last, 14m ago" | Leaves it |

So you never have to close a chat to delete the worktree it finished with. A tab whose own folder is there, or a live lock,
blocks as today. It is all checked again at the moment of deleting.

## Approaches

| | For | Against |
|---|---|---|
| **A. The agent's own steps (my pick)** | fuxx has them already, for every agent; it knows which tab; nothing new to read | Not for an agent in a plain terminal |
| B. The folder in Claude's session file | Exact, and true for `cd` in an earlier command | Claude only; reads a big file again and again; a format Claude can change |
| C. Files changed there lately | Works for anything | Can't say who, so no Go to tab; silent while an agent reads or thinks |

## Limits

- An agent in a **plain terminal** (not an agent tab) counts only while a program of its runs there (rule 4), or by Claude's
  lock. Between commands its worktree can still show as Not in use.
- After fuxx restarts, an agent tab counts once its chat is loaded.
- An agent that goes back to the main folder and only runs commands there, naming no folder, stays in its worktree's row until it
  changes a file there (seen in the real run: Claude Code takes a `cd` to its own folder out).
- A path hidden in a script or a variable (`cd "$DIR"`) isn't seen.
- Files and Changes still follow the tab's own folder. That stays out, as the Scope says.

## For the builder

- The command reader (`fuxx_agent::agent_activity_command`) already follows `cd`; it also gives the folders a command went to
  and the worktrees it made, kept on `Activity`, so no provider needs code of its own
  (opencode does, a little: it says a command's folder beside the command).
- "The folders of the latest turn that worked anywhere" is a pure function over the conversation, worked out once a pass, never
  per frame. What you say mid-turn starts no turn.
- `place::place` takes them beside the folder and the lock; `judge` learns "worked there last" apart from `Used`.
- Rule 4 asks the kernel for the folder of each program below a tab (`process_cwd`), in the pass that already runs off the UI
  thread.
- Tests first: the command reader, the turn rule, `place`, `judge` and the delete words. Then one real agent that makes a
  worktree and works in it with `cd`.

## Size

Small: a chore on master, about 3 tasks (what a step says, who is where, delete), one review at the end.
