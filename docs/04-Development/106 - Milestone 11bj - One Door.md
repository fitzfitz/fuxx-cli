---
tags: [milestone]
---

# 106 - Milestone 11bj - One Door

**Status:** ✅ **done 2026-12-14**: built, reviewed and fixed; **your on-screen check passed**; merged to master and
pushed (your "all good, merge it and push"); **released in v0.15.0** (2026-12-14). Your words: "start m11bj" → "go".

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
- [x] Task 5 — background shells per agent (Claude Native, Codex with ■, Gemini by its process, agy's daemons); review,
  fixes, docs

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

## What was built

- **Plans.** One rule: the agent's latest list replaces the last. Claude's Task tools read on both paths
  (`claude/tasks.rs`; Native through `plan_update` / `plan_removed`, only the session's checklist `"plan"`), with
  **`CLAUDE_CODE_ENABLE_TODO_TOOLS=1` set on both Claude paths** (without it, headless Claude keeps no list at all — the
  main reason the popover never filled for Claude). opencode's `todowrite` and agy's `update_steps` (Native) read from
  the call's input once it completes; agy's stream list only from a DONE step (its print mode denies the tool today);
  Gemini sends none. A subagent's own list stays its own. A resumed or restarted Claude session goes on with its list
  (`Provider::resume_state` / `Translator::carried`). The popover says **"Plan · from plan file"** when the list is the
  plan-file guess.
- **Subagents.** Lanes for opencode's `task` and Gemini's delegations (by their call), and Codex's
  `subAgentActivity` (by its child thread; the child's own turn and items stay off Main's turn — before, a subagent's
  `turn/completed` ended Main's turn).
- **Shells.** One command reading for every agent (ACP's `execute` and Codex's commands read as Claude's Bash: a
  shell edit counts as a changed file). The turn-end rule: a command still running when its turn ends is a background
  shell (no ■), ended by its call's own end; your Stop, the process ending, a pause and a reopened chat end it.
  Per agent: Claude Native through its adapter's raw messages (no ■); Codex's background terminals with ■
  (`thread/backgroundTerminals/terminate`) and their pushed last line; Gemini's "moved to background (PID: N)", its end
  found by watching the process (no ■, its log under its own folder); agy's daemons on its stream from its transcript
  (start, log, end with exit code, the wake reply); agy Native's exit code; opencode has none. agy's stream tool steps
  that end in `ERROR` now end (failed).
- **Review** (a fresh model): "with fixes", 0 Critical, 3 Important, 8 Minor; all fixed at their root, each test first
  (the resumed Claude list, agy's About turn and late transcript reply, a replayed shell), plus a guard that no
  recording leaves a shell running. The screenshot run found one more: agy's waiting `ask_question` read as a shell —
  only a command is a shell now.

## Your on-screen check

1. A Claude tab (Terminal Agentic) and a Native Claude tab: ask it to keep a task list while it works — the Plan popover
   fills and ticks live, the header reads **Plan**.
2. A tab working from a plan file with no list of its own: the header reads **Plan · from plan file**.
3. opencode and agy (Native): their task list fills the popover the same way.
4. A background command per agent (`echo start; sleep 25; echo done` in the background): the shells tab shows it while
   it runs and its end banner fires — Claude (both paths), Codex, Gemini, agy (both paths). ■ shows only on Claude
   (Terminal Agentic) and Codex.
5. Codex and opencode with a subagent: a lane appears and ends.
