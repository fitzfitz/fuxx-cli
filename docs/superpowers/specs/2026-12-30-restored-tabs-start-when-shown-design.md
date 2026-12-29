# A restored agent tab starts when you open it

**Status:** approved 2026-12-30 ("setuju, commit lalu langsung kerjain sebagai chore"). Changes one line of [the idle tabs' design](2026-12-07-idle-agent-tabs-design.md) ("What a restored
tab does: unchanged, it starts"). Built as a chore; what changed on the way is under "As built".

## Why

Your words: "pas gw lagi start pertama kali fuxx, kan ada banyak tab agent tuh, itu tuh aktif secara default atau sleep ya?" (when I start fuxx
there are many agent tabs: are they active by default, or asleep?)

They are all active: fuxx starts every restored tab's agent at once, in every workspace, also those that slept when you quit. Each then sleeps
after 10 quiet minutes, so most start only to be ended.

Counted on your Mac on 2026-12-30: 12 agent tabs saved, all Claude. The two awake then held 17 and 16 processes, mostly tool servers. Starting all
12 could mean close to 200.

## What you get

- When fuxx opens, only the agent tabs **on screen** start: the tab each visible pane shows.
- Every other one rests. It reads **Idle**, as an asleep tab does, and has no process.
- It starts when you open it, and its chat comes in then. From there everything is as today, the 10 minutes too.
- A new tab, a fork and a resumed chat start at once, as today.

**What it costs you:** the first time you open a rested tab, its chat takes a moment to come in. Today that happens before you look.

## The rule

A restored tab starts at the first of these:

1. It is on screen for 0.3 s, so stepping past it with the keyboard starts nothing.
2. Another agent calls it (`ask_tab`). The message waits until the agent is there, as it does today.
3. Another agent reads its chat (`read_tab`). The answer comes once the chat is in.

It starts the way a restored tab does today, with the same check that no other process holds the conversation.

## Worktrees: nothing may be deleted by mistake

The Worktrees tab knows from a tab's chat where its agent worked. A rested tab has no chat yet, so its worktree would show as **Not in use**, and
**Clean up…** could take it.

So fuxx keeps with each tab the folders its agent worked in last, and uses them until the chat is in. This also closes today's gap: right after a
start, the same thing is true for some seconds.

A tab saved by an older fuxx has no such folders. Until it has started once, Clean up… leaves the worktrees of its project alone, and Delete…
asks first.

## Approaches

| | For | Against |
|---|---|---|
| **A. Start when opened (my pick)** | One rule for every agent; the chat is there when you look; the start is today's own | A short wait the first time you open a tab |
| B. Rest until your message, as a sleeping tab does | The fewest processes | Your chats come from the agent itself, so an opened tab would be empty until you write |
| C. Start all, a few at a time | No wait later | The same processes and memory, only spread out |

## Limits

- Panes side by side each start their tab.
- Going through 12 tabs one by one starts 12 agents. Each sleeps after its 10 minutes.
- Nothing is lost by resting: an agent tab's agent already ends when fuxx quits, so none has work going on at a start.

## For the builder

- The whole boot waits (`AgentTab::new`'s `_boot`: history, holder check, process), not just the process. What is sent meanwhile queues as it does
  while `booting`; `quiet`, `rests` and an agent's update must not take a tab that hasn't started for one that is starting.
- `Workspace::note_agents_shown` already tells which tabs came on screen.
- `asleep()` stays what it is (a chat in memory, waking by `ResumeAsked`). Not started is its own state, worded the same.
- `tab.read` gets a later answer, as `tab.ask` has, with a limit.
- The folders are saved in `AgentData`, from `worktrees_panel::steps`; a missing field reads as "not known".
- Tests first: which tabs start for a layout, the 0.3 s, a call, `read_tab`, the saved folders in `place`, Clean up… with an unknown tab. The
  scenes: a rested tab in the sidebar, and one just opened.
- Then in a hidden test copy with real Claude tabs: processes and memory after a start, before and after; the wait when a tab is first opened.

## As built

- **A tab saved by an older fuxx starts at once, one time**, instead of the special rule for Clean up… and Delete…: its folders are then known and
  kept, and it rests from the next start on. One start costs what every start costs today.
- **What you or an agent sends waits until the chat is in**, not only until the agent is there: an agent that tells the chat itself would leave it
  out if a message was shown first. Until then an empty tab says "Opening the chat…".
- **"Open in classic view" on a resting tab** opens it first, then its classic view, so the tab is never left without its chat.
- **An agent that can't start** gives your message back to the box, and a call that waited is told why. One that isn't logged in says so; after
  Log in the chat comes, then your message goes.
- **`read_tab` waits 60 s** at most.

## Your check

1. Quit and open fuxx: only what you see starts (Resources shows it).
2. Open a rested tab: its chat comes in. Is the wait fine?
3. Write at once in a tab you just opened: the message goes.
4. Worktrees right after a start: the worktree of a rested tab's agent is under **In use**.

## Size

Small: about 3 tasks (when a tab starts, who else needs it, the worktrees), one review at the end.
