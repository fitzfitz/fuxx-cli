---
tags: [milestone, acp, agents]
---

# 95 - Milestone 11av - ACP Client

**Status:** 🟨 Task 0 done 2026-12-03; both agents GO; **Task 4 (files and terminals) deferred** to the round with
Codex, Gemini and opencode (your call: "go with A"). Building Tasks 1–6 on branch `m11av-acp-client`.

Your words: "Let's do ACP integration … without touch the current claude/antigravity" → "our current claude and agy
will use ACP" → "go with A" (side by side, then switch) → "full client" → "ACP plus extras" → "approved, write the
plan" → the architecture rules ("love all these") → "yes, go ahead with Task 0".

- Design: `docs/superpowers/specs/2026-12-02-acp-client-design.md`
- Plan: [[M11av Plan - ACP Client]]
- Architecture rules: [[50 - Agentic Workflow]] "Architecture rules for new code"

## Task 0 — what the real runs showed (2026-12-03)

Recorded with `scripts/acp-probe.py` (drives an agent from a steps file, answers its requests as a client would),
scrubbed by `scripts/record-agent-fixture.py --scrub-file` (now also scrubs `email` / `organization` anywhere and cuts
ACP's `/` command lists to built-ins). Fixtures: `crates/fuxx-acp/tests/fixtures/acp-{claude,agy}-{plain,tools,deny,
rich,cancel,load,question}.jsonl`, their steps in `fixtures/steps/`. Versions: **agy 1.5.20** (`agy acp`), **Claude
Code 2.1.332** through **`@agentclientprotocol/claude-agent-acp` 0.114.0** (binary `claude-agent-acp`; install
`npm install -g @agentclientprotocol/claude-agent-acp`; the `@zed-industries/…` packages are deprecated).

### The headline findings

1. **Both agents work over ACP**: initialize, `session/new`, prompt, streaming chunks, `stopReason`, `session/load`
   (replays your messages and the replies), `session/cancel` (→ `stopReason: "cancelled"`), live mode and model changes.
2. **Neither agent uses fuxx's terminals or file writes**, even when fuxx advertises `terminal` and `fs`. Both run
   commands and write files themselves. Claude's adapter has no client-terminal or client-fs code at all; agy's runs
   showed none either. Command output still arrives (in `tool_call_update` content; Claude also in
   `_meta.claudeCode.toolResponse.stdout`), and every edit arrives as a `diff` (path, old, new) — so "who wrote this
   line" can be exact from the diffs, without fs writes. **This affects Task 4 — your call below.**
3. **Most extras come through standard (draft) ACP, not `_meta`**, once fuxx advertises them in `initialize`:
   `plan`, `subagents`, `elicitation.form`, `session.{promptSuggestions, notices, compaction}`. With them:
   - **Questions** (Claude's `AskUserQuestion`, **and agy's `ask_question`**) arrive as `elicitation/create` with a
     form schema — agy's questions finally reach fuxx (stream-json's print mode answered them "User Skipped").
   - **Claude's subagents** arrive as `subagent_update` (child session id, title, kind, `capabilities.cancel`, state)
     and `session_message` (Main → child prompt, child → Main reply); the child's tool calls carry
     `_meta.claudeCode.parentToolUseId`.
   - **Claude's plan approval** is a permission with kind `switch_mode` and options `exit-plan-default` /
     `exit-plan-auto` / `exit-plan-bypass` / `reject`, then `current_mode_update` and a `plan_update` (markdown).
4. **Your own Claude hooks run in ACP too** (same as today's tabs): GateGuard blocked the first try of several calls
   (`_meta.claudeCode.nonExecutionKind: "permission-rule"`), Claude retried. Nothing fuxx does; noted so it isn't read as
   a bug.
5. **Privacy:** Claude's adapter sends your account email and organization in `auth/status_update` /
   `_auth/status_update`. Fixtures are scrubbed; fuxx should never show or log those lines.

### Parity checklist — Claude

| Feature | stream-json today | ACP today (0.114.0) | Gap → the extra that closes it |
|---|---|---|---|
| Permissions | ✓ card | ✓ `session/request_permission` (allow-once / allow-with-updates / reject) | — |
| Plan approval | ✓ (ExitPlanMode card) | ✓ `switch_mode` permission + `plan_update` (needs `plan` cap) | — |
| Questions | ✓ card | ✓ `elicitation/create` form (needs `elicitation.form`) | — |
| Subagents (see, follow) | ✓ lanes | ✓ `subagent_update` + `session_message` + `parentToolUseId` (needs `subagents`) | — |
| Stop a subagent | ✓ | `capabilities.cancel` on the child | verify the call in Task 5 |
| Relay to a subagent | ✓ via Main | `session_message` exists | verify in Task 5 |
| Modes | ✓ | ✓ `session/set_mode`; ids `default` (Manual), `acceptEdits`, `plan`, `auto`, `bypassPermissions` | — |
| Models + effort | ✓ | ✓ config options `model`, `effort` (`set_config_option`, live) | — |
| Resume | ✓ `--resume` | ✓ `session/load` | — |
| Rewind / Fork | ✓ | `_session/rewind` (extension, client opts in) and `session/fork` (unstable) | Task 5 |
| Cancel turn | ✓ | ✓ `session/cancel` → `cancelled` | — |
| Queued messages | ✓ (take back) | `_meta.claudeCode.promptQueueing`, `steering` | Task 5 |
| Images | ✓ | ✓ `promptCapabilities.image` | — |
| Usage | ✓ live + `/usage` | ✓ `usage_update` (used/size, **cost USD**), `_meta._claude/rateLimit` (5-hour / 7-day) | — |
| Prompt suggestions | ✓ | advertised (`session.promptSuggestions`), **none sent in these runs** | check in Task 5 |
| Background shells | ✓ | not seen; the adapter has AIR "async tasks" (a `_meta` capability) | unverified |
| `/` commands | ✓ | ✓ `available_commands_update` | — |
| Title | — | `session_info_update` (title) | new, optional |

**Auth:** `authMethods: []` (uses Claude Code's login). **Capabilities:** `loadSession`, sessions close / delete /
fork / list / options / resume / status / title, `promptCapabilities.image`.

### Parity checklist — agy

| Feature | stream-json today | ACP today (1.5.20) | Gap → the extra that closes it |
|---|---|---|---|
| Permissions | ✗ not routed | ✓ `session/request_permission` (allow / deny; no "always") | **better than today** |
| Questions | by message ("User Skipped") | ✓ `elicitation/create` form (needs `elicitation.form`) | **better than today** |
| Plan | ✗ no todo | plan mode writes a plan file in agy's own folder; no `plan` update | none seen |
| Subagents | ✓ via transcript follow | ✗ one opaque "Run invoke_subagent" call; child tool calls arrive with ids `<child>:<call>` | partly: group child calls by the id prefix (Task 6) |
| Stop a subagent | ✗ | ✗ | — |
| Modes | ✓ (flags, restart) | ✓ live `session/set_mode`; ids `default`, `accept-edits`, `auto`, `plan` | **better** (live) |
| Models | ✓ (restart) | ✓ live: `models` (20, with effort in the id) + config option `model` | **better** (live) |
| Resume | ✓ | ✓ `session/load` (also `resume`, `list`, `close`) | — |
| Rewind / Fork | ✗ (Edit tip) | ✗ | — |
| Cancel turn | ✓ | ✓ `session/cancel` → `cancelled` | — |
| Queued messages | each its own turn | not advertised | — |
| Images | ✓ | ✓ `promptCapabilities.image` | — |
| Usage | ✓ credits probe | `usage_update` (used/size, no cost); prompt result has token counts | credits probe stays |
| `/` commands | ✓ | ✓ `available_commands_update` | — |
| Title | — | `session_info_update` (title) | new, optional |

**Auth:** `authMethods` oauth-personal / oauth-business / gemini-api-key / agent-platform (uses agy's own login).

### Versions and the crate decision (Task 0 Step 1)

- `agent-client-protocol-schema` **1.22.0** is types-only, but its `unstable_*` features don't cover the drafts both
  agents use (`subagent_update`, `session_message`, `plan_update`, `elicitation/create`), and its types are strict
  where the agents aren't (agy repeats fields in snake_case). **Ruling (2026-12-03): `wire/types.rs` is fuxx's own
  serde structs** for the subset used, tolerant (`#[serde(default)]`, unknown kinds kept as `Other`). One dependency
  fewer.
- Not used: `agent-client-protocol` 5.6.1's connection (async runtime; the crate stays sans-IO).
- `thiserror` 2.0.21, `insta` 1.49.0, `proptest` 1.12.0.

### GO / NO-GO

- **agy: GO.** Over ACP it gains what stream-json never had: real permissions, real questions, live modes and models.
  It loses the subagent detail stream-json gets from transcripts (partly recoverable).
- **Claude: GO.** Over ACP nearly every row is covered by standard drafts; Rewind/Fork, queueing, suggestions and
  background shells are Task 5's to verify.

**Your call before Task 1:** neither agent uses fuxx's terminals or file writes (finding 2), so Task 4's "full client"
would have no visible effect for Claude or agy today. The edits are still exact from the diffs, and command output
still shows in the rows.

## Tasks

- [x] Task 0 — real runs, fixtures, checklists (2026-12-03)
- [x] Task 1 — the crate: workspace, JSON-RPC, lifecycle, turns (2026-12-03; 21 crate tests)
- [x] Task 2 — the crate: updates and permissions (2026-12-03; 39 crate tests)
- [x] Task 3 — the app adapter and wiring (2026-12-03): Settings → General → "Claude over ACP" / "Antigravity over ACP"; a tab's provider id carries its protocol (`claude+acp`); real turns of both agents through the adapter pass (`real_turn_over_acp`, ignored test, ~9 s). Your on-screen check: below
- [x] Task 4 — the standard drafts: questions, subagents, plan updates (2026-12-03): both agents' questions as today's card (agy's for the first time), Claude's subagents as lanes, the plan on the approval card *(the old Task 4, files and terminals, is
  deferred — "go with A", 2026-12-03)*
- [x] Task 5 — Claude's extras (2026-12-03): a subagent's tool calls in its lane, stopping one subagent, live rate limits. Still gaps (hidden): Rewind/Fork, taking back a queued message, relaying to a running subagent; prompt suggestions and background shells never appeared in the runs
- [x] Task 6 — agy's extras (2026-12-03): a subagent's tool calls (ids `<child>:<call>`) as a lane named "Subagent", ended with the turn
