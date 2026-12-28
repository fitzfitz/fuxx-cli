# Background work you can see (M11bl): design

Status: **approved 2026-12-28** (your "setuju, update scope dan roadmap, lanjut tulis plan-nya", with "naikin jadi 10
menit" for the limit). Points marked *(my call)* were proposals of mine you approved with it. Plan:
[[M11bl Plan - Background Work]].

## Why

Your words (2026-12-28):

- "is it possible to stop any process if it's being idle for 30 minutes? because some of the processes are idle but they
  still cost memory"
- "kalau pun ada git monitor atau background process yang lagi running, di fuxx gw ga ketahuan dan shell process juga
  kadang ga up to date" (a git monitor or background process can run without fuxx showing it, and the shell list is
  sometimes out of date)
- "jika gw buka running process, cuma membuka halaman file kosong … menurut gw tidak tepat" (opening a running process
  only opens an empty file page, which isn't right)
- "status di sidebar idle/stop.. jadi gw bingung" (the sidebar says idle or stopped, so I'm confused)
- "buka detailnya di popover aja" (open its details in the popover)

fuxx already ends a quiet agent's process after 5 minutes (M11ba; 10 from this milestone on). Some tabs never get there, and nothing on screen
says why.

## What happens today

| You see | Cause | How sure |
|---|---|---|
| A quiet Claude tab never sleeps | Claude Code starts `git … fsmonitor--daemon run` for itself, inside `/bin/sh`, in its own process group. `idle/own.rs` counts any shell under the agent as work a turn left behind. One seen on 2026-12-28 had run since 26 December. | Seen in the process list and the code |
| The sidebar row shows Done's ✓ or the idle mark while a shell runs | `agent_lanes::shown_status` counts live subagents, not background shells | Read in the code |
| The shell list is out of date | A shell ends only on `task_notification`. Claude also sends the whole list of live tasks on every change (`background_tasks_changed`). fuxx asks for it over ACP and reads it nowhere. | Read in the code; the missed end itself was not reproduced |
| A command moved to the background mid-run isn't listed | `Shells::started` drops a task that started with `is_backgrounded: false` and never looks at it again | Read in the code |
| A click opens an empty file | A row opens its output file by design (chore 16). Most background commands in recent sessions pipe or redirect their output, so their file can stay empty until they end. All 197 output files from the last four days had content when checked. | Likely, not reproduced |

## What success looks like

- Looking at the sidebar, you can tell a finished tab from a finished tab with something still running.
- Opening the shells popover, you see everything that keeps the tab awake, and only things that really run.
- Clicking a row tells you what it is doing, or says plainly that it has written nothing yet.
- A tab with only Claude's git monitor left goes Idle after 10 quiet minutes and its memory comes back.

## Goals

### 1. Claude's git monitor doesn't keep a tab awake

- It is recognised as Claude's own helper: a shell directly under the `claude` CLI under which nothing runs but
  `git … fsmonitor--daemon run`. Anything else in that shell's tree makes it ordinary work again.
- What counts as an agent's own helper is asked of the provider (its file under `providers/claude/`); every other
  agent answers "none". The general rule in `idle/own.rs` stays free of Claude's details.
- The sleep timer and the Resources popover's Sleep both follow, since they share one rule.
- After the tab sleeps, the git monitor must be gone too. It sits outside the agent's process group and is written to
  end when Claude goes away; this is checked on the real app, not assumed.
- The limit goes from 5 to **10 minutes** (your word, 2026-12-28). A quiet tab holds its memory 5 minutes longer, and
  a pause of up to 10 minutes no longer costs a restart.

### 2. The list matches what runs

- **Claude, both paths:** each `background_tasks_changed` replaces fuxx's idea of what is live. A shell missing from it
  that fuxx still shows as running ends. If its own end was never told, it reads Stopped, with no banner *(my call)*.
- The list can arrive before `task_started` (it does in both recordings), so a listed task that fuxx doesn't know yet
  waits up to 2 seconds for its start, then is listed with the list's own description and no command until one comes.
- A command that moves to the background mid-run joins the list then, with its command and its time from when it
  started.
- Claude's Monitor tasks are listed as shells are. Tasks marked `ambient` (Claude's word for "not activity") are left
  out. If one has a process of its own, that process is a leftover like any other (goal 3): shown, counted, and it
  keeps the tab awake, so nothing is cut off unseen *(my call)*. Subagents stay in their own lanes.
- **Other agents** keep the signals they have (M11bj).

### 3. What else keeps the tab awake is shown

Under the shells, a second group **Also running** (hidden when empty):

- **Leftover processes:** what the sleep rule finds under the agent that isn't its own, one row per top process, with
  its command and time. No ■, as in M11bb: fuxx doesn't end what it can't vouch for.
- Leftovers are looked for only once the turn and its subagents are over: during a turn, a running command is the
  chat's own row.
- To never show one thing twice, leftovers appear only while no listed shell runs *(my call)*. The cost: a server
  started alongside a shell shows up only once that shell ends.
- **Claude's git monitor:** one dimmed row, "Git file monitor · Claude's own, doesn't keep this tab awake".
- The shells pill (`▣ 1/3`) also appears when only a leftover runs, counting it. The git monitor alone never brings
  the pill up and is never counted.
- **When processes are read** *(my call)*: once when a turn ends, then every 5 s while the window is seen and a leftover
  is known or this popover is open, and at the 10-minute check. A process shows only once two reads in a row saw it, so a
  hook finishing with the turn doesn't flash as running. One read serves every tab, off the UI thread.
  It is the whole process list, as the sleep rule reads it, so what is shown and what keeps the tab awake agree. The
  Resources gauge's own sample and totals don't change. The read gains each process's running time.

### 4. The status says something still runs

When the agent's turn is over, nothing waits for you and no subagent runs, but shells or leftovers do:

- **Sidebar row:** its second line reads **`2 running`**, in place of the title or who/where. A question and a script's
  note still come first *(my call)*:

```
 ✓ fuxx-cli                              4m
   2 running
```

- **Which tab the row follows:** between tabs that are equally urgent, one with something running wins over an idle
  terminal *(my call)*. Working, Needs input and Done keep their order.
- **Mark:** Done keeps its ✓, as today: the agent is finished, and line two says what isn't. An idle row gets the still
  dot of a quiet running terminal. Never the Working arc, since the agent isn't thinking *(my call)*.
- **Status bar and tab tooltip:** the words `2 running` in place of Done or Idle.
- **Inside the tab:** the shells pill says it. The Done card stays as it is.
- Only these words and marks change. The status underneath stays Done or Idle, so the done banner, the unseen mark,
  scripts (`session.status`, `session.wait`) and tab calls behave as today.
- Working, Needs input and "Orchestrating" win over it. An asleep tab reads Idle: nothing runs there.

### 5. A click opens the details in the popover

```
 Shells                          1 of 3 done · 2 running
 ◐ Run tests                                  4:12   ■
   cargo test --workspace | tail -20
   ┌──────────────────────────────────────────────┐
   │ No output yet. This command may only write   │
   │ when it ends.                                │
   └──────────────────────────────────────────────┘
 ◐ Dev server                                12:40   ■
   npm run dev
   Local: http://localhost:5173/
 ✓ Build                                      1:03
   cargo build
   Finished in 1m 03s
 Also running
 · Git file monitor
   Claude's own, doesn't keep this tab awake
```

- A closed row looks as it does today: its command, and its last output line once there is one.
- A click opens the row in place and leaves the popover up; a second click closes it. One row is open at a time.
- An open row shows the whole command (up to 4 lines) and the last 10 lines of output, refreshed each second while it
  is open, always at the newest line, colours stripped.
- **Open full log** sits under the output and opens the file tab, as a click does today. It shows only when the file
  has something in it.
- When there is nothing to show, it says why:
  - file empty, still running: "No output yet. This command may only write when it ends."
  - file empty, ended: "It ended without any output."
  - file gone: "Its output file is gone."
  - agent gives no output (Gemini has a log; Codex sends lines as they come): "⟨Agent⟩ doesn't share this
    command's output." Codex shows the last line it sent.
- A finished row still leaves 2 minutes after it ends, but not while it is open.
- The popover takes at most 60% of the window's height and scrolls past that. ■ works as today.
- Footer: "Click a row to see its output".

## Non-goals

- Ending anything on a clock alone: a dev server or a long build is never stopped for being old.
- Closing idle terminals (about 4 MB each, and their shell state would be lost).
- A separate output tab, input to a running shell, or ■ on leftovers and helpers.
- New signals from Codex, Gemini, agy or opencode. The phone's `/status` keeps its words.

## Anti-goals (a failure even if it works)

- A tab falls asleep while a command, server or watcher still runs.
- The same command shows twice, or a finished one shows as running.
- The sidebar looks busy for something that isn't work, such as Claude's git monitor.
- Reading processes or files while nothing on screen needs them.

## Approaches

- **A: details in the popover (picked by you).** Fast and stays in the chat. Narrow for long logs, so "Open full log"
  stays.
- **B: an output tab of its own.** Roomy, but it takes you out of the chat and is the most work.
- **C: keep the file tab, add a "no output yet" note.** Cheapest, but it still feels like opening a file.

## Plan changes this needs

- [[12 - Scope]]: M11bj's entry says "Not in it: live output of a background shell". M11bl brings that in, for the
  popover only.
- [[40 - Roadmap]]: **M11bl**, a milestone of about 5 tasks, once Arch 4b is merged. Before Browser 1
  (your "setuju", 2026-12-28).

## Facts to record first

From a real Claude, stream and ACP, before any code, as test fixtures:

1. A command moved to the background mid-run: its `task_updated`, the list, and whether its result names an output file.
2. A Monitor task: its `task_type`, its start and its end.
3. An `ambient` task: which messages carry the mark, and whether it has a process.
4. The process tree with the git monitor in it, and the same tree after Claude's process ends.

If one differs from what is written above, the design changes before the build does.

## Left to the builder

Names and module split; how much of a file's end is read for 10 lines.

## On-screen check (when built)

1. A Claude tab in a git repo, left 10 minutes: it reads Idle, and neither `claude` nor its git monitor is left in `ps`.
2. Ask Claude to start a dev server in the background: the sidebar reads `1 running` after the turn, and the tab stays
   awake past 10 minutes.
3. Stop that server outside fuxx: the row ends and the sidebar returns to Done.
4. Click a `… | tail` command while it runs: "No output yet…"; once it ends, its output is there without another click.
5. Click a command that prints as it goes: its lines move; Open full log opens the file.
6. A Codex tab with a background command: the same words in the sidebar, and its last line in the open row.
