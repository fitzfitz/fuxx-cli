---
tags: [milestone, agents]
---

# 99 - Milestone 11az - Agent Sessions

**Status:** 🟨 **built 2026-12-07** and merged to master; **released in v0.14.0** (2026-12-07). Waiting for your
on-screen check (6 items below).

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
- [x] Task 1 — the record and its rules
- [x] Task 2 — agent tabs record their sessions
- [x] Task 3 — where each agent keeps a session, and deleting it
- [x] Task 4 — Settings → Agents: "Sessions fuxx started", Clean and the timer
- [x] Task 5 — the list: Show sessions, Delete, Resume
- [x] Task 6 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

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

## What was built (2026-12-07)

- **The record** (`src/agent_sessions/`): each session an agent tab starts or resumes — Claude and Codex, Gemini and
  opencode, Terminal Agentic and Native — with its agent, its account's folder and env, folder, title and times, in
  `~/Library/Application Support/fuxx/agent-sessions.json` (`-dev` for a debug build). A session a tab resumed that
  fuxx didn't start is marked "from your setup". A bad file is moved aside (`….bad`) and a fresh record begun; a
  session whose account folder is gone drops out at start.
- **Where each agent keeps a session, and deleting it** (each in its provider file): Claude's transcript (found under
  any `projects/*` if the folder moved), its subagents' folder and the per-id entries; Gemini's chat (only the one
  whose first line holds the full id) and its folders; Codex through its own `thread/delete`, then any rollout left;
  opencode through `opencode session delete` with the tab's account env. Only files under the agent's own folder go,
  never through a link.
- **The rules:** nothing goes while it is open in a tab or another process has it on its command line, nor when the
  process list can't be read. Clean and the timer also leave sessions used in the last hour and your setup's; a
  tick deletes those.
- **Settings → Agents → "Sessions fuxx started":** a row per agent — how many, how many open, the size — with Show
  sessions and Clean (which asks first: "Delete 39 sessions (371.0 MB)? They can't be resumed."), and "Delete fuxx's
  sessions after" Off / 30 days / 90 days (`agent-sessions-keep`, Off by default; checked hourly).
- **Show sessions:** the agent's sessions in place of the page, by project, newest first — a tick (none while open),
  the title, the day and size, "open in a tab" or "from your setup", and Resume (a new tab on it, Settings closes);
  the foot counts the ticked and deletes them, asking first.
- **Scenes:** `prefs-agent-sessions`, `prefs-agent-sessions-list`.

## The review and its fix wave

One whole-branch review (Opus, a fresh read): 1 Critical, 3 Important, 6 Minor; the plan's five Review focus items
pass. Fixed, each with a test seen failing first:

- **Critical:** the timer's first round ran at launch, before the window had put its tabs back, so a session a
  restored tab shows didn't count as open and could be deleted. The first round now waits an hour like the rest.
- **Important:** a file that couldn't be deleted (no permission, a link, outside the agent's folder) counted as
  done — the session was forgotten while its files stayed. Now the delete fails and says what stayed.
- **Important:** after `/new`, the old session kept its start as its last use, so Clean could take it at once. A tab
  moving on now marks the old one used.
- **Important:** an account removed while fuxx runs left its opencode sessions listed, and deleting ran opencode
  against the gone folder. Such sessions drop out, and nothing runs for them.

**Rulings** (calls made during the build, each with what it costs if wrong) are in the Progress Log entry. Left as
built: an opencode session of fuxx's later used from opencode's own list in another app keeps fuxx's last-use time
(opencode keeps no file per session to read one from).

**Minors left:** the timer's per-session folder lookups (Claude's `projects/*`, Gemini's `tmp/*/chats`, Codex's
archived folder); a transcript copied under two Claude project folders loses only one copy; Resume stays pressable
while that session is being deleted; a Codex rollout written days after its thread began isn't found (dropped from the
list, not deleted); a tab that starts during a delete may lose its row until it starts again.

## On-screen check (yours)

1. A new Claude Native tab, a message, close it: Settings → Agents lists it under Claude with its size.
2. Show sessions → Resume: a new tab continues it.
3. Tick it → Delete: its transcript and per-id folders are gone; `claude --resume` in Terminal no longer lists it.
4. Resume a session started in Terminal from a fuxx tab: it shows "from your setup"; Clean leaves it.
5. Clean with a tab open: the open one stays.
6. (Codex, live) a Codex tab with one message, closed, then ticked and deleted: its rollout under
   `~/.codex/sessions/…` is gone — Task 0 could only try a thread that never had a message.

## Chore after M11az: two of the review's minors (2026-12-07)

Your words: "fix 2 and 3 as a chore then push".

- **Every copy of a Claude transcript goes.** A session's transcript is looked for in every `projects/*` folder, not
  only until the first is found, so a copy under a second project folder (a project moved, then resumed in both
  places) goes with the session. Test `every_copy_of_a_transcript_goes`.
- **No Resume while its delete runs.** Once you confirm Delete, those sessions' Resume is greyed out and does nothing
  until the delete ends. Test `a_session_being_deleted_cant_be_resumed`.

On-screen check:

7. Tick a session, Delete, confirm: its Resume greys out until the row goes.

## Related

- [[40 - Roadmap]] · [[12 - Scope]] · [[97 - Milestone 11aw - Accounts]] · [[98 - Milestone 11ay - Shared Commands]]
