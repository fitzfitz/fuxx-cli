---
tags: [milestone, agents]
---

# 98 - Milestone 11ay - Shared Commands

**Status:** 📝 **planned 2026-12-07** on branch `m11ay-shared-commands` — plan reviewed ("yes, commit and start Task 0"); Task 0 done, building Task 1.

Your words: "seems like [Orca] has the same slash command on each agent providers like oc, claude, agy, gemini, codex"
→ "same behavior across all agents, like orca's shared layer" → "yes, add /clear same as /new … what about skills or
`@ mention`?" → "one milestone on all of them" → "yes, go with B" → "agree, no escape key needed" → "approve, start
M11ay".

- Design: `docs/superpowers/specs/2026-12-07-shared-commands-design.md`
- Plan: [[M11ay Plan - Shared Commands]]

## What it is

The same `/` commands doing the same thing in every agent tab, run by fuxx itself: `/model`, `/effort`, `/usage`,
`/plan`, `/mode`, `/new`, `/clear` (= `/new`), `/compact` — each shown only where the agent can do it, in a **fuxx**
section above the agent's own Commands, Skills and Agents. A shared command typed with arguments goes to the agent as
typed. Skills for every agent that has them (Codex's from `skills/list`), and `@` files sent as real file references
where the agent takes one.

## Checklist

- [x] Task 0 — facts from the real agents (2026-12-07)
- [ ] Task 1 — the shared layer and the fuxx section (`/model`, `/effort`, `/usage`, `/plan`, `/mode`)
- [ ] Task 2 — `/new`, `/clear`, `/compact` in every agent; Claude's compaction line
- [ ] Task 3 — skills for every agent; Codex's own commands
- [ ] Task 4 — `@` files as file references
- [ ] Task 5 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

## Task 0 — what the real runs showed (2026-12-07)

**ACP (Context7, the protocol's own docs):** every agent takes `text` and `resource_link` blocks in a prompt (the
baseline; `image`, `audio` and embedded `resource` need the agent's prompt capabilities). A client may call
`session/new` again on the same connection — `/new` needs no restart for Native agents.

**Codex 0.174.0 (`codex app-server`, live runs in a throwaway git folder):**
- `thread/compact/start {threadId}` → `{}`, then `turn/started`, an `item/started`/`item/completed` of type
  `contextCompaction`, `turn/completed` — the compaction line fuxx already reads. Fixture `codex-compact.jsonl`.
- `skills/list {cwds}` → `data[].skills[] {name, description, path, scope, enabled}`. Fixture `codex-skills.jsonl`.
- A `{type:"skill", name, path}` input works: Codex loaded the skill and quoted its first heading.
- A `{type:"mention", name, path}` input for a **file does not give Codex the file**: asked not to use tools, it said
  "NOT VISIBLE". So Codex keeps getting files as their paths in the text (it reads them itself).
- `thread/goal/set {threadId, objective}` → `{goal {objective, status:"active", …}}` and a `thread/goal/updated`
  notification; `thread/goal/get` answers the same.
- `review/start {threadId, target:{type:"uncommittedChanges"}}` → `enteredReviewMode`, a turn (it runs `git` itself),
  `exitedReviewMode {review}` and an `agentMessage` with the findings. Fixture `codex-review.jsonl`. (Started right after
  a compaction in the same thread it ended at once as `interrupted`; in a fresh thread it ran.)

**Claude Code 2.1.337 (stream-json, recorded with `/compact` then `/clear`):** `/compact` gives `system` `status`
`"status":"compacting"` (running), then `system` `status` `"status":null,"compact_result":"success"` (done), then
`system` `compact_boundary` with `compact_metadata {trigger:"manual", pre_tokens, post_tokens, …}`, a replayed
`<local-command-stdout>Compacted …` user line and a `result`. Only `success` was seen. `/clear` gives
`conversation_reset` (fuxx already reads it as `Event::Cleared`). Fixture `claude-compact.jsonl`.

**agy, opencode, Gemini (the recorded M11ax fixtures and `agy -p /help`):**
- agy (terminal agentic) `/help`: agents, changelog, config, credits, effort, help, hooks, model, permissions, plugin,
  skills, usage — **no compact**, and no skills listed as such.
- Native agents' `available_commands_update`: Claude Native lists `compact`, `effort`, `model`, `usage` and its
  skills; agy Native lists `compact` and its skills; opencode and Gemini list their skills/commands. **None marks which
  rows are skills** (no `_meta`), so for them skills stay in Commands as today.
- Plan mode ids: Claude (both sides) `plan`, agy (both) `plan`, Gemini `plan`, Codex `plan`; opencode's modes come as
  a config option (its agents). Every agent with a Plan mode calls it `plan`.

**Changes to the plan from these facts** (rulings in the ledger): no `Provider::plan_mode` — `/plan` is offered when
the tab's mode list has `plan`; Codex sends `@` files as text only (no mention input); agy terminal agentic has no
`/compact`; Native agents' skills aren't split out (none says which are skills); Codex's own `/review` and `/goal` are
in.

## Related

- [[40 - Roadmap]] · [[12 - Scope]] · [[96 - Milestone 11ax - More Agents]] · [[83 - Milestone 11ak - Agent Box]]
