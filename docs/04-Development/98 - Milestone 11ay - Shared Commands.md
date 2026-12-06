---
tags: [milestone, agents]
---

# 98 - Milestone 11ay - Shared Commands

**Status:** 📝 **planned 2026-12-07** on branch `m11ay-shared-commands` — waiting for your review of the plan; then
Task 0.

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

- [ ] Task 0 — facts from the real agents
- [ ] Task 1 — the shared layer and the fuxx section (`/model`, `/effort`, `/usage`, `/plan`, `/mode`)
- [ ] Task 2 — `/new`, `/clear`, `/compact` in every agent; Claude's compaction line
- [ ] Task 3 — skills for every agent; Codex's own commands
- [ ] Task 4 — `@` files as file references
- [ ] Task 5 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

## Task 0 — what the real runs showed

(Filled in by Task 0.)

## Related

- [[40 - Roadmap]] · [[12 - Scope]] · [[96 - Milestone 11ax - More Agents]] · [[83 - Milestone 11ak - Agent Box]]
