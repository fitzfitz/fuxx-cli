---
tags: [milestone, agents]
---

# 99 - Milestone 11az - Agent Sessions

**Status:** 🟦 **building** on branch `m11az-agent-sessions` (its own worktree).

Your words: "so user can trace and delete everything fuxx did in one place" → it must not put pressure on "user's pc
or maybe user's AI usage" → "C is cool" → "not fuxx's, go with your pick" → "approved" → "build M11az".

- Design: `docs/superpowers/specs/2026-12-07-agent-sessions-design.md`
- Plan: [[M11az Plan - Agent Sessions]]

## What it is

fuxx records the sessions its agent tabs start (Terminal Agentic and Native: Claude, Codex, Gemini, opencode), and
Settings → Agents lists them per agent and project with their size: Resume one, tick and Delete, Clean an agent's at
once, or "Delete fuxx's sessions after" 30 or 90 days. Sessions from your own setup that a tab resumed are listed but
only a tick deletes them.

## Checklist

- [x] Task 0 — facts from the real agents (2026-12-07)
- [ ] Task 1 — the record and its rules
- [ ] Task 2 — agent tabs record their sessions
- [ ] Task 3 — where each agent keeps a session, and deleting it
- [ ] Task 4 — Settings → Agents: "Sessions fuxx started", Clean and the timer
- [ ] Task 5 — the list: Show sessions, Delete, Resume
- [ ] Task 6 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

## Task 0 — what the real agents showed (2026-12-07)

Read on this machine, nothing sent to an agent (no AI usage); Codex and opencode tried in scratch folders under the
build folder, never your own.

- **Claude (2.1.x):** the entries named by a session's full id are `projects/<project>/<id>.jsonl`, the folder
  `projects/<project>/<id>/` (subagents), `file-history/<id>/`, `session-env/<id>/`, `tasks/<id>/` and, when debug
  logging ran, `debug/<id>.txt`. No `todos/` in this version. `jobs/` holds background jobs keyed by an 8-character
  prefix — not sessions fuxx starts, left alone.
- **Codex 0.174.0:** `thread/delete` takes `{"threadId"}` and answers `{}`, then sends `thread/deleted`. On a thread
  that never had a message it removed the thread's own files (`thread-writer-locks/<id>.lock`,
  `shell_snapshots/<id>.*.sh`) and left no row in `state_5.sqlite`'s `threads`. An unknown id answers error -32600
  "no rollout found for thread id …". The id is the `thread.id` fuxx's Codex tab reports as Started. A rollout,
  `sessions/YYYY/MM/DD/rollout-<time>-<id>.jsonl`, only appears after the first message.
- **Gemini 0.72.0:** the chat file `tmp/<project>/chats/session-<time>-<id first 8>.jsonl` starts with
  `{"sessionId":"<full id>",…}`; beside it `chats/<full id>/` and `tmp/<project>/tool-outputs/session-<full id>/`.
- **opencode 1.19.6:** everything sits in `opencode.db`; the id `opencode session delete` takes is the `ses_…` id its
  ACP session reports. It needs the account's env (`XDG_DATA_HOME`, `XDG_STATE_HOME`): it deletes from the database
  that env points at. An unknown id exits 1 ("Session not found").

**Changes to the plan:** an entry keeps the tab's account env as it ran (not only its home): opencode's account needs
two variables, and deleting must run as the tab ran. Claude's per-id list adds `tasks/<id>/` and `debug/<id>.txt`;
Gemini's adds `chats/<id>/` and `tool-outputs/session-<id>/`.

## Related

- [[40 - Roadmap]] · [[12 - Scope]] · [[97 - Milestone 11aw - Accounts]] · [[98 - Milestone 11ay - Shared Commands]]
