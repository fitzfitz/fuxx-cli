---
tags: [milestone, agent-tabs]
---

# 118 - Milestone 11bf - Agent Tabs Calling Each Other

**Status:** 🟨 **in progress** on branch `m11bf-agent-tab-calls` (started 2026-12-27, your "gass M11bf.. ini go ahead aja,
pastiin lu pick the best recommendations yahh untuk scalability dan performance").

- Design: `docs/superpowers/specs/2026-12-09-agent-tab-calls-design.md` (approved 2026-12-09)
- Plan: [[M11bf Plan - Agent Tab Calls]] (6 tasks)
- Before it: [[117 - Milestone Arch 3d - Behind the Shell]]. Next: Arch 4a.

## What it is

From one agent tab, you (`@tab:<handle>`) or its agent reach any other open agent tab, whatever agent runs in it: list the
tabs, ask one, read one. The caller's mode gates its calls, the called tab keeps its own, and both chats show everything.

## Checklist

- [x] Design
- [x] Plan
- [x] Task 1 — the rules, in a crate of their own
- [x] Task 2 — the tool server, and each agent's wiring
- [x] Task 3 — the calls in the app
- [x] Task 4 — handles you can see and change
- [ ] Task 5 — `@tab:` in the box
- [ ] Task 6 — scenes, the real agents, measures, review, docs
- [ ] Your check on the real Mac
