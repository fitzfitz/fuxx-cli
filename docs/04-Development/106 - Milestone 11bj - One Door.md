---
tags: [milestone]
---

# 106 - Milestone 11bj - One Door

**Status:** 🔨 **building** (started 2026-12-14, your "start m11bj" → "go").

- Design: `docs/superpowers/specs/2026-12-10-one-door-design.md` ("yes approved", 2026-12-10; background shells per
  agent folded in 2026-12-13)
- Plan: [[M11bj Plan - One Door]] (written 2026-12-14 against master after M11bg)
- Evidence: [[Input - Background Shells Research]]
- Before it: [[105 - Milestone 11bg - Usage Ping]]. Next: **M11bh — Flying fuxx: agent tabs from Telegram**.
- Scope: [[12 - Scope]] "One door: plans, subagents, shells".

## What it is

Every agent's task list, subagents and shell commands reach fuxx through one shared shape each. The Plan popover
shows the agent's own list live (the plan-file guess only as a labelled fallback), and a command still running when
its turn ends shows as a background shell, for every agent.

## Checklist

- [x] Task 1 — recordings of what each agent sends (below)
- [x] Task 2 — plans: Claude (both paths, with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`), ACP plan operations, the fallback label
- [x] Task 3 — the other agents' lists and lanes (opencode, agy; lanes for Codex, Gemini, opencode; Codex's child threads kept off the main turn)
- [x] Task 4 — shells: one command reading, the turn-end rule (and agy's `ERROR` tool steps now end, failed)
- [ ] Task 5 — background shells per agent; review, fixes, docs

## What each agent sends (Task 1, recorded 2026-12-14)

Installed: Claude Code 2.1.346, `claude-agent-acp` 0.114.0, Codex 0.174.0, Gemini 0.72.0 (`gemini-3.5-flash-lite`),
opencode 1.19.6, agy 1.5.30. Each run asked the agent to keep a three-item list while writing three files, or to
hand one read to a subagent. Recorded with your own hooks switched off (`ECC_GATEGUARD=off`), so the fixtures hold
the agent's own behaviour only.

| Agent and path | Task list | Subagent signal | Fixture |
|---|---|---|---|
| Claude, stream-json | **None unless `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`**: as fuxx starts it (`-p`), Claude 2.1.346 has neither TodoWrite nor the Task tools (`ToolSearch` finds none). With it: deferred `TaskCreate` / `TaskUpdate` / `TaskList` (loaded by `ToolSearch`); results structured in `tool_use_result` (`{task:{id,subject,description}}`, `{success,taskId,updatedFields,statusChange}`, `{tasks:[{id,subject,status,blockedBy}]}`) and as text (`Task #1 created successfully: write a.txt`, `#1 [completed] write a.txt`) | a subagent calls `TaskUpdate` on the main list; no `TodoWrite` exists in this build | `claude-tasks.jsonl`, `claude-tasks-subagent.jsonl` |
| Claude, Native | the same switch is needed (without it: no list); with it, `plan_update` `{type: items, planId: "plan", entries[{content,status,priority}]}`, sent again on every Task call | (M11ar, unchanged) | `acp-claude-tasks.jsonl` |
| Codex | `turn/plan/updated` is read today, but Codex didn't call its plan tool when asked (no fixture kept) | `subAgentActivity` items (`kind` `started` / `completed`, `agentThreadId`, `agentPath` `/root/<name>`, `model`) and a `collabAgentToolCall` `wait`; **the child thread's own `turn/started`, items and `turn/completed` come on the same stream, under its thread id** (fuxx reads them as the main thread's today) | `codex-subagent.jsonl` |
| Gemini (ACP) | **none**: no `write_todos` call, even asked for by name | a `think` tool call titled `Delegating to agent 'codebase_investigator'`, no input, `completed` at its end | `acp-gemini-tasks.jsonl`, `acp-gemini-subagent.jsonl` |
| opencode (ACP) | a `todowrite` tool call; the whole list in the `in_progress` update's `rawInput.todos[{content,status,priority}]` | a `task` tool call (kind `think`), `rawInput {description, prompt, subagent_type}`, `completed` at its end; no child updates on the stream | `acp-opencode-tasks.jsonl`, `acp-opencode-subagent.jsonl` |
| agy, Native (ACP) | an `update_steps` tool call (title `Run update_steps`), `rawInput.steps[{title, status: pending / in_progress / done}]`; no `plan` / `plan_update` | (note 93, unchanged) | `acp-agy-tasks.jsonl` |
| agy, stream-json | the same `update_steps` step, but **agy's print mode denies it** (`ERROR`, "user denied permission for custom(tool:update_steps)", in `auto` and `accept-edits` alike), and the model then stops keeping the list | (note 93, unchanged) | `agy-tasks.jsonl` |
| agy, stream-json daemon | — | — | `agy-background-daemon.jsonl` (re-recorded on 1.5.30) and its main transcript `agy-background-daemon-transcript.jsonl`: step 2 `GENERIC` `RUNNING` "running as a background task with task id: `<conv>/task-2`" with its log; step 4 a `SYSTEM_MESSAGE` from `sender=<conv>/task-2` saying it finished; step 5 the wake reply |
