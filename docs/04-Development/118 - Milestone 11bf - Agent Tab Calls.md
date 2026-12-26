---
tags: [milestone, agent-tabs]
---

# 118 - Milestone 11bf - Agent Tabs Calling Each Other

**Status:** 🟡 **built and reviewed 2026-12-27** on branch `m11bf-agent-tab-calls` (see "Built"); not merged, not pushed:
waiting for your word to merge and your check on the Mac. Your words: "gass M11bf.. ini go ahead aja, pastiin lu pick the
best recommendations yahh untuk scalability dan performance".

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
- [x] Task 5 — `@tab:` in the box
- [x] Task 6 — scenes, the real agents, measures, review, docs
- [ ] Your check on the real Mac

## My calls while building

All in the plan's ledger; the ones that change what you see or what it costs:

- **Nothing runs while nothing is asked.** No polling and no timer except one per open ask (its longest wait). The list of
  open tabs is written only when a name, title, folder or status in it changed, and only an open `@tab:` list reads it.
- **Each agent waits as long as it really can**: 25 minutes for Claude and Codex, 9 for opencode, agy and Gemini. After
  that the caller hears "still working on it" and can read the answer later.
- **agy's terminal protocol can't take a tool server for one session**, so an agy Terminal Agentic tab can be asked and
  read, but can't ask. Its Native tab can.
- **The message a called agent gets says its final message is sent back.** With the design's shorter line, Claude and Codex
  mostly called the asking tab back, sometimes asking you to approve it. With the new line: 0 of 18 tries.
- **"Tabs" is the last row of the `@` list**, so `@` then Return still picks the first file or agent.
- **`/rename` renames the tab**, also in Claude's tabs, whose own `/rename` it hides.
- **What waits under a chat stays small**: each waiting message shows its first 4 lines, and the area scrolls.

## Built (2026-12-27)

Commits `ff306131` (plan), `45ce6f49`, `f2d68778`, `87c720b3`, `b779ba83`, `9a74411b`, `81f05573`, `93d5c758`, then the fix
pass `ffe61b57`.

- **The rules** are a crate of their own, `fuxx-calls`, with no window and no socket in it: who may ask whom, in what order,
  how an ask ends, the handles, the words both sides read.
- **The tool server** is `fuxx` itself, started by each agent for its tab with a secret only that tab has. It works with
  scripting switched off, and opens nothing else.
- **In the app:** `tab_calls/` moves the calls on when a tab says something happened; `agent_tab/called.rs` is a tab's side.
- **In the chats:** "Ask tab", "Read tab" and "List tabs" as steps in every agent; "From <tab>" over a received message; a
  waiting one under the chat with ×.

Measured:

| What | Result |
|---|---|
| Idle: 10 agents' tool servers, 30 s | no CPU used |
| Idle: a minute with 10 tabs (simulated) | the list of open tabs written 0 times |
| Memory of one tool server | 14.6 MB, 3.7 MB of it its own; gone as soon as its agent closes |
| `read_tab` on 5,100 messages and steps | 3.1 ms for the last 3 turns, 4 ms for all (cut at 40,000 characters) |

The whole app's idle CPU with 10 real agent tabs was not measured against master; the rows above are the parts this adds.

Tried with the real agents, one short turn each: Claude asks Codex, Codex reads Claude, opencode asks Claude, agy (Native)
asks Claude, Claude (Native) asks Claude, Stop from both sides, the approval card "Ask tab codex-1".

Gate green, suite 4461/4461 (4368 before), screenshots 507/507 (15 new scenes).

### Review and fixes

One whole-branch review (Opus): no Critical, five Important, eleven Minor. The five and three of the Minor are fixed, each
with a test that failed first:

- `/clear` in a tab with a message waiting sent the asking agent an empty answer. The message now waits for the fresh chat.
- Part of another agent's message could be hidden from you in the chat when it looked like fuxx's own note.
- A message had no size limit, and a long one filled the tab. Over 40,000 characters is refused with a sentence.
- A new tab could take the old name of a renamed one, so an agent that knew the old name would reach the wrong tab.
- Copy, edit, rewind and fork put fuxx's own first line in your box.
- An agent that exited in the middle of a call, or a message you took back, answered with older or half words.
- Taking back your own held message left another tab's message stuck behind it.

### Found, not fixed

- **Gemini never answered any prompt on this Mac**, also without fuxx, so its tab tools are untested with the real agent.
- A single last message over 40,000 characters reads as "earlier part left out" and nothing else.
- When the asking agent cancels its own tool call, the called tab still finishes the work.
- A message sent from the phone uses up `@tab:` names you had in the box.
- A message held while its agent fails to start can be told "open in classic view".
- A taken-back message keeps a renamed tab's old name; "read it later" uses the name from when it was asked.
- A tab whose messages can't name it is looked through again at each turn; each waiting ask holds one of 64 connections.

### Your check

On the real Mac, with two or three agent tabs open:

1. Send a first message in each tab: the tab is named after it. `/rename` and a double-click on the tab change the name.
2. Type `@`, choose Tabs, pick a tab: a pill. Rename that tab: the pill follows.
3. "Ask @tab:… where X is": the step says "Ask tab", the other tab shows "From …" and answers, your agent uses the answer.
4. The same while the other tab is busy: the message waits under its chat, × turns it down, and it goes when the turn ends.
5. Stop in the asking tab stops the other one; Stop in the called tab tells the asking one.
6. In a mode that asks first, the card names the tab. An agy Terminal Agentic tab can be asked but can't ask.
7. Quit and reopen: the names are the same, and the received message still says who it is from.
