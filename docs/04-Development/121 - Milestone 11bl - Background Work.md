---
tags: [milestone, agent-tabs]
---

# 121 - Milestone 11bl - Background Work You Can See

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-28** (`574a61e6`, your "yes go, merge and push"; your "yes go, start M11bl"); designed,
approved and planned the same day. Released in v0.18.0 (2026-12-29, your "langsung tag aja"). Waiting for your check (below). Your words: "some of the processes are idle but they still cost memory"; "status di sidebar idle/stop.. jadi gw bingung"; "buka
detailnya di popover aja"; "naikin jadi 10 menit... setuju, update scope dan roadmap, lanjut tulis plan-nya".

- Design: `docs/superpowers/specs/2026-12-28-background-work-design.md`
- Plan: [[M11bl Plan - Background Work]] (6 tasks)
- Before it: [[120 - Milestone Arch 4b - Terminal Out]]. Next: Browser 1. Builds on
  [[100 - Milestone 11ba - Idle Agent Tabs]] and [[106 - Milestone 11bj - One Door]].

## What it is

A quiet Claude tab really goes to sleep, after 10 minutes. What still runs under an agent is seen: `2 running` in the
sidebar, a shells list that matches what runs, "Also running" for what a turn left behind, and a shell's last 10 lines in
the popover when you click it.

## Facts recorded first (Task 1, 2026-12-28)

From real runs on Haiku: Claude Code 2.1.358 on the stream, and through its adapter 0.119.2. No fact differs from the design.

| Question | What Claude does |
|---|---|
| A command moved to the background mid-run (it passed its own time limit) | `task_started` says `is_backgrounded: false`; then the list names it, then `task_updated` says `patch.is_backgrounded: true`. Its result names the output file ("…was moved to the background (ID: …). Output is being written to: …"). The start is told about 3 s after the command began. |
| A Monitor | A task like a shell's: `task_type: local_bash`, `is_backgrounded: true`. Its command is the Monitor call's own. Its result names **no** file; its end does. |
| `ambient` | Could not be brought about. Claude's own types say it is set on the start, the end and the list's entries, for housekeeping tasks and live-update watchers. Whether one has a process stays unknown; the design covers both. |
| The git monitor | A shell under the `claude` CLI in a group of its own; under it git, and a second shell that waits for Claude's end. All three lines end in `fsmonitor--daemon run`. It starts in some folders and turns only (once 12 s into a turn that wrote a file). |
| Does it outlive Claude? | **No.** Gone 1.0 s after fuxx's way of ending the agent. A copy of its wrapper was gone 0.06 s after its holder was killed outright. |

Recordings: `claude-background-moved.jsonl`, `claude-monitor.jsonl`, `acp-claude-background-moved.jsonl`. The scratch repos and
their sessions are deleted.

## Built (2026-12-28)

- **The git monitor no longer counts as work.** Its shell and all under it must match what Claude runs for itself; a shell
  that runs anything else beside it still keeps the tab awake. A tab sleeps after 10 quiet minutes.
- **The shells list follows Claude's own list**: a missed end ends there, a command moved to the background mid-run
  appears, and a Claude that sends no list behaves as before.
- **What a turn left running** is read off the UI thread every 5 seconds, only while something the agent doesn't list
  itself runs or the popover is open, and never while the window can't be seen. A process counts once two reads in a row
  saw it.
- **`2 running`** in the sidebar, the status bar and the tips of a finished tab. The status underneath doesn't change.
- **The popover:** a click opens a shell's whole command and its last 10 lines, read again each second; Open full log
  opens the file. The list scrolls once the popover fills 60 % of the window.

### Seen in the real app

The dev build with its own home folder and settings, real Claude (2.1.358) and Codex. You were using the Mac, so its window
stayed hidden and its prompts came from a file: **no real click was made and the real window was not looked at.** The
pictures come from the scenes.

| The design's check | Seen |
|---|---|
| 1. A quiet Claude tab sleeps | Asleep after 10 minutes, `claude` and everything under it gone. **No git monitor appeared in these runs**; that it ends with Claude was measured in Task 1. |
| 2. A server in the background | `1 running` after the turn; still awake at almost 14 minutes |
| 3. The server killed from outside | The row ended and the count went to 0. This showed a fault, now fixed (below). |
| 4. A `… \| tail` command | "No output yet…" while it ran, then its lines without another click |
| 5. A command that prints as it goes | Its last line moved; Open full log opened the file tab |
| 6. Codex | The same words, and its last line in the open row |

**Fixed, found this way:** a command that had just ended still showed as `1 running` and "Also running" for up to 5
seconds, from the last reading of its process.

**Cost**, three finished tabs, old and new build side by side: both 0.4–0.8 % CPU, 1.08 s of CPU time each at the same age,
and no `ps` started by either in 25 seconds. A running server the agent lists costs no reads either (seen live). Only an
unlisted process or an open popover does: two `ps` runs every 5 seconds.

Gate green, suite 4526/4526, screenshots 513/513 (6 new) with all 857 reference pictures the same. The shells scenes have no
reference picture; I looked at the first five new ones. New: `agent-shells-detail`, `-detail-empty`, `-detail-gone`, `agent-shells-also-running`,
`sidebar-still-running`, `sidebar-shell-ended`.

### Review and fixes

One whole-branch review (Opus): no Critical, one Important, three Minor. Fixed, each with a test that failed first:

- **The sidebar could stay on `1 running` after the last command had ended**, when its end came as one message with nothing
  after it. My own fix from the live run had caused it.
- The process list was read every 5 seconds for as long as a listed server ran, for nothing.
- A long line still being written (a test run's dots) showed text from far before its end; now its newest end.

Left as it is: if Claude's list ends a command before its own message about it comes, the row reads "Stopped", not done or
failed, and no banner comes. No recording shows that order.

### Your check

On the real Mac, with a build of this branch:

1. A Claude tab in a git repo, left alone for 10 minutes: it reads Idle.
2. Ask Claude to start a dev server in the background: the sidebar reads `1 running` after the turn.
3. Stop that server from a terminal: the count goes, the row reads Done again.
4. Click a command in the shells popover: its output opens under it, moves while it runs, and a second click closes it.
5. Click a `… \| tail` command while it runs: it says there is no output yet, then shows it by itself.
6. If "Git file monitor" shows under "Also running": the tab still goes to sleep.

## Found on the way (your call)

- **An unlisted command started in an agent's first 20 seconds was taken for the agent's own helper** (M11ba's rule: what
  runs 20 seconds after the start is the agent's). Fixed the same day, on your word (the chore below).
- **A command detached with `nohup … &`** leaves the agent's process tree for good. fuxx neither shows nor ends it.

## Checklist

- [x] Design
- [x] Plan
- [x] Task 1 — the facts, the git monitor, and 10 minutes
- [x] Task 2 — the list matches what runs
- [x] Task 3 — what a turn left behind
- [x] Task 4 — the words
- [x] Task 5 — the details in the popover
- [x] Task 6 — the real app, the review, the docs
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Chore after M11bl (2026-12-28): what is the agent's own

Your "yes go, start the 20-second chore". On master, no branch.

- **A command from an agent's first 20 seconds is work now.** The reading at 20 seconds leaves out what started with the
  agent's first tool call or later. Covered by tests; not seen live, since Claude and Codex list their own commands.
- **Found while doing it, a worse fault: Codex tabs.** Codex starts a helper, `codex-code-mode-host`, with its first command
  and keeps it. When that came more than 20 seconds after the start, fuxx took it for work: **the tab never slept (since
  M11ba) and, since M11bl, read `1 running` for nothing.** Seen on the build before, gone on this one. It is listed under
  "Also running" as "Code runner", Codex's own.
- fuxx now asks an agent's provider about every process that isn't plainly the agent's, not only shells.
- Claude and agy were run too: neither starts such a helper. Gemini and opencode aren't on this Mac: not checked.

My calls:

- What started up to a second or so before the first call counts as work too, since `ps` tells whole seconds — if wrong, a
  helper that starts that late keeps its tab awake.
- No tool call yet, or no ages from `ps`: all of it is the agent's own, as before — if wrong, the old gap in that case.

Gate green, suite 4530/4530. No picture changed on purpose, so no screenshots were taken.

Your check: a Codex tab, first message after half a minute, asking for any command. After the turn it reads Done, not
`1 running`, and it reads Idle 10 minutes later.

## Second chore after M11bl (2026-12-28): `/new` closes the conversation it leaves

Your question, "ini tabnya sekarang idle, tapi kok di memory masih ke simpen banyak banget?", then your "yes go, kerjain
chorenya di worktree terpisah". Built beside Browser 1, merged to master and pushed the same day (your "kalau gate hijau,
commit, merge dan push"). Not released.

- **What you saw:** a finished Native Claude tab at 1.8 GB on v0.17.0. The git monitor kept it awake (fixed in this milestone,
  not released). Under it ran two `claude` processes, each with its own MCP servers, and a Chrome that Playwright had opened.
- **The fault:** `/new` and `/clear` in a Native Claude tab opened a new session and never closed the old one. Its `claude` and
  its MCP servers stayed until the tab slept or closed, one more set per `/new`.
- **Now the old session is closed** (`session/close`). The conversation stays on disk and opens again from the history.
- **A command it left running keeps it open**, a dev server for example, since closing would end the command. It closes by
  itself once Claude says that no command runs there any more.
- What a closed session still says is dropped. While the new one opened, it would have counted as the new one's.

Run with the real Claude (Haiku, adapter from this Mac), through fuxx's own client and its own way of ending an agent; the
app's window was not used:

| Check | Seen |
|---|---|
| `/new` | 1 `claude` and 9 processes before and 15 s after |
| The old conversation, resumed | Opens as itself, with its history |
| `/new` while `sleep 611` ran in the background | The command lived on, with 2 `claude` and 19 processes. After it ended: 1 and 9 |
| A Chrome opened by Playwright (headless), then `/new` | All 7 Chrome processes gone within 2 s |
| The same, the agent ended as a sleeping tab ends it | Everything gone within 2 s, Chrome too |

My calls:

- Only Claude: its adapter runs a process per session. agy can close a session too, but doesn't tell fuxx what a turn left
  running, so closing could end a server unseen — cost if wrong: another agent's old session stays, as before.
- A Claude too old to list what runs has its session closed at once — a server it left would end with it.

Not done, found on the way: with a command of the old conversation still running, the new conversation's first own background
command makes the old one's row read "Stopped", though it runs. It was so before this chore. Codex keeps the old thread
loaded in its one process; what that costs was not measured.

Your check, once this is in a build: a Native Claude tab, a message, `/new`, another message. The resource manager shows one
`claude` under the tab.

## Every call I made while building

In the order made, each with why, and what it costs if it was wrong.

- **Task 1:** the scratch repos for the recordings sit in $TMPDIR, not target/m11bl-facts — inside the repo Claude loads fuxx's own CLAUDE.md, and the recorder says never in the repo — cost if wrong: none
- **Task 1:** AcpProvider forwards own_helper to its twin (not in the plan's file list) — the git monitor was seen on the native path — cost if wrong: none
- **Task 1:** Left and left_running sit in idle/left.rs, not own.rs — own.rs would grow past the size rule's +50, and it is a subject of its own — cost if wrong: one file to fold in
- **Task 2:** only `task_type: local_bash` entries of the list are shells (Monitor is one in the recording) — the start rule knows no other kind — a future Monitor kind would be missing.
- **Task 2:** a moved command's time counts from its `task_started` (Claude's own `start_time`), not from the call — a permission wait would be counted — up to ~3 s short.
- **Task 2:** list logic in new `agent_shells/live.rs`, message parsing in new `claude/shell_words.rs` — the +50 line rule — none.
- **Task 3:** the reading starts when a busy tab becomes finished, never on a fresh tab — nothing ran yet, no reads for restored tabs — none seen.
- **Task 3:** the tests and code were written together; three rules were broken on purpose afterwards and 4 of 8 tests failed — proof the tests guard them — none.
- **Task 4:** between equally urgent tabs the one with something running wins also over a Done terminal and over another agent tab, not only an idle terminal — the row then says what runs — the row could follow the agent tab where the terminal finished later.
- **Task 4:** the chat's own status line keeps "Done"; only the status pill's tip, the sidebar, the status bar and the tab tip say "2 running" — the design: "inside the tab: the shells pill says it" — none.
- **Task 4:** the Activity panel's header keeps its status word — not named in the design — it reads "Done" beside a bar that reads "2 running".
- **Task 5:** the view code was written before its two tests; two rules were broken on purpose afterwards and both tests failed — proof they guard them — none.
- **Task 5:** the footer "Click a row to see its output" shows only when there is a shell row to click — a leftover's row does nothing on a click — none.
- **Task 5:** scenes never read this Mac's real processes (`cfg!(feature = "ui-shots")`) — the pictures would differ from run to run — the reading itself has no picture.
- **Task 5:** the model sits in new `agent_shells/detail.rs` — the +50 line rule — none.
- **Task 6:** the live run used a hidden window and a prompt file instead of clicks — the Mac was in use — clicks and looks are only covered by the scenes and the user's own check.
- **Final:** an open row stays open, with what it read, when the agent ends — the spec says it stays while open; the plan's Review Focus 5 says "closes" — none.
