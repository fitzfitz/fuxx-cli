---
tags: [milestone, agent-tabs]
---

# 118 - Milestone 11bf - Agent Tabs Calling Each Other

**Status:** 🟡 **merged to master 2026-12-27** (`b871115f`, your "yes go") and pushed; released in v0.18.0 (2026-12-29, your "langsung tag aja"). Built and reviewed on
branch `m11bf-agent-tab-calls` (see "Built"); waiting for your check on the Mac. Your words: "gass M11bf.. ini go ahead aja, pastiin lu pick the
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

## Every call I made

In the order made, each with what it costs if it was wrong.

- **Setup:** work on a branch in the main checkout, not a worktree — no other session's branch is in flight, and a worktree would need its own full target folder — cost if wrong: another session's edits mix in (files are staged by name).
- **Setup:** no pause for a plan review — the user's "go ahead aja" and delegated calls — cost if wrong: rework of one plan.
- **Task 1:** `Calls` keeps one short list of live asks, not a queue per tab — a handful live at once, same order, less to keep in step — cost if wrong: a scan of tens of items.
- **Task 1:** `Refusal` says its words with `words(name)`, not `thiserror` — it is generic over the tab and needs its handle — cost if wrong: none seen by you.
- **Task 1:** added a `Given` state, `gave_up` and `get` — an ask handed to a sleeping tab isn't its turn yet, and a tab that can't start must still end it — cost if wrong: none.
- **Task 1:** the first gate run failed one lint (collapsible match in handle.rs); fixed, clippy and the crate's tests rerun, the other steps passed — cost if wrong: Task 2's full gate would show it.
- **Task 2:** one field `Start::tools: Option<Tools>` (`Server` or `File`) instead of `tools` + `tools_file` — each agent takes exactly one — cost if wrong: none seen by you.
- **Task 2:** Codex's tool-server calls now show as steps, and any server's approval shows as a card (before: not shown, refused) — its asks need the card, and one server isn't special — cost if wrong: extra rows in Codex chats.
- **Task 2:** the progress tick is the socket's read timeout, no extra thread — cost if wrong: none.
- **Task 2:** Claude's two `--mcp-config` flags (fuxx's beside yours) are taken to add up; checked live in Task 6 — cost if wrong: your own config flag would lose its servers.
- **Task 2:** gate's two clippy steps failed on `tool_server` having no caller until Task 3; marked `expect(dead_code)` (Task 3 must remove it), both clippy runs, fmt and file-size rerun clean; tests, deny, machete, scenes had passed — cost if wrong: Task 3's full gate would show it.
- **Task 3:** the flows are tested by `ui_shots` scenes over a real socket, not `#[gpui::test]` — the repo has none and scenes are its way — cost if wrong: none.
- **Task 3:** a tab paused for its classic view gets the same check as your own message; its caller is refused only while something still holds the conversation — a closed classic view shouldn't block calls — cost if wrong: one notice in the called chat.
- **Task 3:** `Saved::auto` is optional and a bare number (`codex-3`) isn't saved; a clash's number is — cost if wrong: an unused tab's number may change after a restart.
- **Task 3:** a call can name a tab that has no name yet (handle and title from its message, without the caller's line); its old name gives the hint — cost if wrong: a tab named by an agent's words.
- **Task 3:** a caller's own turn ending doesn't take back its asks (some agents run long tools in the background); only Stop, a failure or closing does, and an ask whose tool hung up is dropped at its turn in line — cost if wrong: a call runs whose caller gave up.
- **Task 3:** a model or mode you picked for your next message stays held for it; a call doesn't use it — cost if wrong: none seen.
- **Task 3:** with scripting off the socket still runs and refuses everything but `tab.*`; a script now hears "scripting is off" instead of finding no socket — cost if wrong: a script that checks exit code 3 sees another one.
- **Task 3:** the full gate failed one lint (a needless borrow in rows.rs); fixed, both clippy runs, fmt, file-size and the 5 scenes rerun clean; tests, deny, machete, scenes' tests had passed — cost if wrong: Task 4's gate would show it.
- **Task 4:** elsewhere (the palette, Telegram, the close question) a tab you renamed is called by your name for it, as before M11bf; its title in the bar stays its first message's — cost if wrong: one line in `agent_title`.
- **Task 4:** Rename Tab… on an agent tab now changes its handle, no longer its title (a title you gave before M11bf stays and names the handle) — the spec's; cost if wrong: long names with capitals can't be given any more.
- **Task 4:** `/rename` hides an agent's own `/rename` (Claude's) and is offered in a sub-agent lane's box too, since it acts on the tab — cost if wrong: the agent's own session name can't be set from fuxx.
- **Task 4:** a new tab reads `claude-1 · Claude` — the plan's shape with no title yet; cost if wrong: a repeated word in new tabs.
- **Task 4:** part of the code was written in the same step as its unit tests, so those were not seen failing first; the scenes `tab-handles` and `tab-rename` check the behaviour end to end — cost if wrong: a weak unit test.
- **Task 5:** the "Tabs" row is last in the `@` list so `@` then Return still picks the first file or agent — cost if wrong: it can sit below the fold.
- **Task 5:** the file listing still starts when `@` is typed (`tab:` can't be known yet); it is only not ranked or shown for a `tab:` query — cost if wrong: one listing per tab, cached.
- **Task 5:** a handle typed by hand without picking is plain text (the tools accept `@tab:` names anyway) — cost if wrong: no note for the agent.
- **Task 5:** clicking a tab pill does nothing special, and a named tab shows no chip under the sent message (it is in the text) — cost if wrong: small.
- **Task 5:** fuxx's notes are stripped from messages when a chat is read back from the agent — cost if wrong: none seen.
- **Task 5:** in a tab whose agent can't take tools, `@tab:` shows only "This agent can't reach other tabs" — cost if wrong: tabs can't be named there.
- **Task 5:** after undo an old pill name comes back as plain text — cost if wrong: small.
- **Task 6:** a step's words come from one place (`fuxx_calls::tools::step`), each agent's own naming read in its provider's file; `fuxx-agent` now depends on `fuxx-calls` for it — cost if wrong: one more crate edge.
- **Task 6:** Gemini's title doesn't say whose tool it is when it has arguments, so a tool of the same name on a server of yours reads as fuxx's in a Gemini tab — cost if wrong: a wrong label on such a row.
- **Task 6:** the message a called agent gets now says its final message is sent back and not to call the asking tab (the spec's one-line label was read as "call them back" by Claude and Codex in most runs; 0 of 18 with the new words) — cost if wrong: about 20 tokens a call.
- **Task 6:** the real agents were run in a headless window of the debug build (real processes, real socket, real logins, fuxx's own files in a scratch home), not a window on your screen — cost if wrong: something only a real window shows; it is on your check list.
- **Task 6:** idle cost was measured as work done in a simulated idle minute with 10 agent tabs (no writes of the open-tabs list, no timer of the feature) and the CPU time of 10 tool servers over 30 s (none), not as a CPU percentage against master — cost if wrong: a small idle cost unseen.
- **Final:** waiting messages scroll in 240 px, each cut to 4 lines or 400 characters, instead of "+N more" — every one stays reachable with its × — cost if wrong: a long held message of yours can't be read whole until it is sent
- **Final:** a program of the same user can read the tab secret from the tool server's command line (`ps`) or from session logs an agent may keep — such a program can already read the chats and drive the agents — cost if wrong: it can also ask and read tabs while that tab is open
- **Final:** the tools file could outlive a start cut short (0600, in the tab's own temp folder) — its secret dies with the tab — cost if wrong: a dead file stays until the folder goes
- **Final:** Codex shows every tool-server step like its own steps; only fuxx's three get the plain words — cost if wrong: one more line in the chat
- **Final:** a call to a tab you just rewound removes Undo, as your own message does — cost if wrong: you can't undo that rewind
- **Final:** the answer is the last words of the turn the call began; what background subagents add in a later turn is not in it, read_tab shows it — cost if wrong: an early answer
- **Final:** Stop in the called tab ends the running call only; the ones waiting go next, each with its own × — cost if wrong: a few more clicks
- **Final:** typing with an input method while a named tab is renamed may end the composition — rare, no text lost — cost if wrong: retype a word
- **Final:** a tab whose conversation is held elsewhere reads as having no messages — fuxx has none loaded — cost if wrong: the reader thinks it is empty
- **Final:** tab ids are unique within the one window fuxx has — cost if wrong: only if several windows are ever added
- **Final:** a crash with a call still held goes to the next start, or is told as a failure; the narrow orders the reviewer couldn't confirm stay unchanged — cost if wrong: a caller told of a failure that later ran
