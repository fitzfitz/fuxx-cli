---
tags: [milestone, agent-tabs]
---

# 121 - Milestone 11bl - Background Work You Can See

**Status:** 🟨 **being built since 2026-12-28** on branch `m11bl-background-work` (your "yes go, start M11bl"); designed,
approved and planned the same day. Your words: "some of the processes are idle but they still cost memory"; "status di sidebar idle/stop.. jadi gw bingung"; "buka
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

## Checklist

- [x] Design
- [x] Plan
- [x] Task 1 — the facts, the git monitor, and 10 minutes
- [x] Task 2 — the list matches what runs
- [x] Task 3 — what a turn left behind
- [x] Task 4 — the words
- [ ] Task 5 — the details in the popover
- [ ] Task 6 — the real app, the review, the docs
- [ ] Your check on the real Mac
