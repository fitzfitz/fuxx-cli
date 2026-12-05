# Compaction notice, Codex and opencode usage, the usage icon — design

**Date:** 2026-12-05 · **Kind:** chore under M11aw (note 97 "Chores after M11aw"), built on master. · **Size:** a
small change (short design). · **Status:** waiting for your approval.

## Intent

Your words: "show a notice when a native tab compacts" — for both reasons: "the tab going quiet and knowing it
forgot". Then: "A, plus codex fix, and opencode show limit. when there's nothing to show, hide the icon".

## What was found (2026-12-05)

- **Compaction.** fuxx tells Native agents it takes compaction reports (`initialize`'s `session.compaction`), then
  drops them: Claude's adapter (0.114.0) sends `compaction_update` (`in_progress`, then `completed` / `failed` /
  `cancelled`, an `error` on failure) and `compaction_summary_chunk`; Codex (0.174.0) has a `contextCompaction`
  thread item (`item/started`, `item/completed`). opencode, Gemini and Antigravity send nothing in this mode.
- **Codex usage.** Codex answers `account/rateLimits/read` at once (tried: a 24 h and a 7-day window, the same
  `rateLimits` shape as `account/rateLimits/updated`). fuxx never asks, so View Usage says "isn't available" until
  Codex mentions its windows mid-turn.
- **opencode usage.** opencode has no limits of its own (it runs on the provider you pick); `opencode stats` prints
  its cost and tokens (`--days N`, `--project`).
- **Gemini.** Its quota is only on its own interactive stats screen; no command or ACP message gives it.

## Approaches (you picked A)

- **A — one line that changes in place** (picked): "Compacting conversation…" while it runs, then the outcome.
- B — two separate lines: simpler, but leaves a stale "Compacting…" line.
- C — A plus a click to read the summary the agent kept (Claude only): not now.

## The design

1. **Compaction line (Claude and Codex Native tabs).** One notice row, in the chat where it happens:
   - while it runs: **"Compacting conversation…"**, with the working line's shimmer;
   - done: **"Conversation compacted · earlier details are kept only as a summary"**;
   - failed: **"Couldn't compact: ‹the agent's reason›"**; cancelled: **"Compaction stopped"**.
   The same row changes; a second report for the same compaction changes nothing. A reopened conversation shows the
   done line where it happened (Claude replays it). The summary chunks are not shown (C, not now).
2. **Codex usage.** A Codex tab asks `account/rateLimits/read` when its session starts and each time View Usage
   opens; the answer fills the same windows a turn's report does today.
3. **opencode usage** (my call on "show limit", since opencode has none): View Usage shows what `opencode stats
   --days 7` reports: **Last 7 days** — cost, input and output tokens, sessions. Read the way Claude's usage is read
   (a short process outside the conversation). opencode's code stays in opencode's files.
4. **The usage icon hides when there's nothing to show:** an agent with no usage reading and no windows of its own
   (Gemini, added agents) has no gauge in its box. Claude, Antigravity, Codex and opencode keep it.

## Non-goals

- Compaction lines for opencode, Gemini, Antigravity (they send nothing); terminal tabs (unchanged).
- Showing the kept summary (C).
- Gemini usage.

## Left to the builder

Where the compaction row's state lives, the exact parse of `opencode stats`' boxes, test names, and the scenes to add
or change (a compacting and a compacted row; Codex and opencode usage panels; a Gemini box without the gauge).
