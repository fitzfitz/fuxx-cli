# Idle agent tabs — design (M11ba)

Status: draft for your approval, 2026-12-07.

## Why

Your words: "worried a quiet tab spends my AI usage", and "when the agent done work on stuff, I want it to be idle. if I
change model, effort, etc it will do nothing, only when I start the chat again, it continues to not idling and all of
the changes applied after idle such as the change of model or effort or mode". Then "go with 5 minutes".

A quiet agent tab today is not quiet:

- **A change goes out at once.** Picking a model, effort or mode after a turn either tells the running agent there and
  then (`Action::SetModel`, `SetEffort`, `SetMode`) or restarts its process on the same conversation (`Step::Live` /
  `Step::RestartNow` in `agent_box::step_for`). No message is sent, but the agent is woken while you only adjust.
- **The agent's process stays up.** Whatever it does on its own while it runs can still happen.
- **Claude makes a model call after each turn** to suggest your next prompt (`--prompt-suggestions true`) — while
  Settings' existing "Prompt suggestions" (`agent-suggestions`) is on, which it is by default. Turning it off already
  stops that; this milestone leaves the setting as it is.

## What success looks like

When an agent tab has finished its work, it does nothing and sends nothing until you send the next message. Changes
you make in between wait for that message. After 5 quiet minutes the agent's process is ended, so nothing can run or
spend at all, and the tab says **Idle**.

## Goals

1. **Held changes.** Once a turn has ended (or before the first message), a model, effort or mode pick is held: the
   box shows it as chosen, nothing is sent to the agent, nothing restarts. Your next message applies every held
   change, then goes.
2. **Idle after 5 minutes.** A tab with nothing running for 5 minutes has its agent's process ended. Its status reads
   Idle. Your next message starts the agent again on the same conversation, with the held changes as its start
   settings, then sends.
3. **Every agent tab kind:** Terminal Agentic (Claude, agy) and Native (Claude, agy, Codex, Gemini, opencode, added
   agents).
4. **Known quiet costs found and named.** A first task checks, for each agent, what its process does while quiet and
   what starting it again costs — without sending any prompt.

## Non-goals

- Terminals (a `claude` run in a terminal tab): fuxx doesn't own that process.
- A setting for the 5 minutes (fixed for now; your call: "go with 5 minutes").
- Changes during a turn: they keep today's rules (a mode mid-turn still goes at once — your words from the agent box
  work, "Make sure I can choose mode mid run"; a model or effort pick still waits for the turn's end, and is then held
  like any other).

## Anti-goals (a failure even if it works)

- Ending a process that is still doing something you'd lose: a turn, a permission or question waiting for you, a
  subagent, a running tool, a background shell, a `/compact`, a message held for the process, a restart in flight.
- A message that goes nowhere: after Idle, your message must always start the agent and arrive, or say plainly why
  not and keep your text in the box.
- Two writers on one conversation: while the process is gone, another app may have resumed the same session; fuxx must
  not start a second one on it.
- Any prompt, probe or "warm-up" sent by fuxx to an agent on its own.

## Approaches

- **A — end the process after 5 quiet minutes (chosen).** Nothing can spend while there is no process. Costs a few
  seconds on the first message after Idle while the agent starts. Reuses the paused tab ("Open in classic view",
  R13): `pause_for_classic` ends the process without an exit row, and `resume_after_classic` checks that no other
  process holds the conversation, starts again with `--resume`, and sends.
- **B — keep the process, only hold changes.** The next message is instant, but whatever the running agent does by
  itself is not ruled out.
- **Why 5 minutes:** agents keep a conversation in their prompt cache for about 5 minutes (to be confirmed per agent
  in Task 0); past that, a live process saves little but the start-up seconds, while a shorter wait would restart
  during a normal back-and-forth.

## How it behaves

### States

A tab is **quiet** when none of these holds: a turn running (`Working`), something waiting for you (`Waiting`: a
permission or the agent's question), a live subagent lane, a running tool, a running background shell, a held
message (`queued`), a held `/new` / `/compact`, a boot or restart in flight — **or a process the agent started that is
still running** (my call, from your "nothing is running in the background (subagents, tasks, scripts)"): only Claude
reports its background shells, so for every agent fuxx also compares the agent process's descendants now with those
it had once it had started (its MCP servers and helpers); any newer one still running (a dev server, a watcher) keeps
the tab awake. Read from the process list fuxx already reads (`ps`), off the UI thread, when the 5 minutes are up —
if it can't be read, the tab stays awake.

**What "Idle" is** (my call): the tab's status underneath stays what it is (Done after a turn; Idle before the first
message), so scripts (`session.status`, `session.wait`), the switcher's order, the Activity log and the sidebar's
"done" mark don't change. On top of it the tab is **asleep**, and the status pill and the sidebar row show the word
**Idle** for an asleep tab.

- The 5 minutes start when the tab becomes quiet, and start over whenever it stops being quiet (a background shell
  ending counts as becoming quiet).
- The sidebar's unread mark and the "done" notification are unchanged: a tab finishing still tells you once. Going
  Idle tells you nothing.

### Held changes

- After a turn, and before the first message, `step_for`'s `Live` and `RestartNow` become **Held** (the box chips show
  the pick, as an after-turn wait shows today). A pick that matches what the agent already runs drops the held one.
- **Folder** changes are not part of this (they start a fresh conversation by your own choice): unchanged.
- **On send, process alive:** apply the held changes the way today's rules would (live where the agent takes them,
  else a restart on the same conversation), then send. A restart leaves its "Switched to …" line as today.
- **On send, Idle:** the held changes are the start settings; the agent starts on the conversation (`--resume` /
  `session/load` / `thread/resume` — each agent's own), then the message goes. A held change leaves its "Switched
  to …" line as today; a plain resume says nothing.

### Going Idle

- Its own state, not the classic view's `paused` (my call): it shares only the ending of the process without an exit
  row, and the holder check on the way back. No row is added to the conversation; nothing is unqueued (a quiet tab
  holds nothing). "Open in classic view" on an asleep tab opens it at once (there is no process to stop); the tab is
  then paused as today.
- What you typed stays in the box. Attachments stay.
- The tab's conversation id, model, effort and mode stay as they were (plus any held change).

### Leaving Idle

- Only a message does it: Enter in the box, or a shared command that needs the agent. Opening, focusing or scrolling
  the tab does not. (Scripts can't send to agent tabs today; that stays so.)
- Before starting, the same check `resume_after_classic` makes: if another process holds the conversation, one notice
  says where, the text stays in the box, nothing starts. That check finds a holder by the id on its command line; a
  Native session (Codex, Gemini, opencode, ACP Claude and agy) is resumed over the connection, not the command line,
  so fuxx also checks its own windows' tabs (my call: no two fuxx tabs on one session). Another app holding the same
  session over ACP can't be seen — the same blind spot fuxx has today for Native tabs; named on the on-screen list.
- **A tab that never got a message** has no conversation the agent knows (my call): it goes Idle like any tab, and its
  next message starts a new conversation, as a fresh tab does. The session its first start opened stays in Settings →
  Agents' list as an empty session until it is cleaned or drops out (M11az).
- If the start fails (agent gone, login expired, resume refused), the tab shows that failure as a failed start does
  today and your message stays in the box.
- Agents that can't resume a conversation keep their process: no Idle for them (Task 0 says which, if any).

### What a restored tab does

It starts and shows its history as today, then follows the same rule. Since 2026-12-30 it starts when you open it, not when fuxx does:
[the design](2026-12-30-restored-tabs-start-when-shown-design.md).

## Task 0 (facts first, no prompts sent)

For each agent (Claude 2.1.x stream and ACP, agy, Codex app-server, Gemini ACP, opencode ACP), on this machine:

1. While a started process sits quiet for 10 minutes: does it open network connections, write to its conversation, or
   show any usage change (its own usage/status read before and after)? No prompt sent.
2. Starting again on an existing conversation: does the start itself spend usage (usage before and after, no prompt)?
   And each agent's normal child processes once started (MCP servers, helpers), so the descendant rule has a baseline.
3. Whether it can resume at all in its fuxx mode (sets "no Idle" for those that can't).
4. Its prompt cache window as documented (confirms the 5 minutes; if an agent's window is far off, that comes back to
   you — the number stays one fixed value otherwise).
5. Claude's `--prompt-suggestions`: when the call happens (at the turn's end or later) and whether it shows in usage.

## Left to the builder

- Where the 5-minute timer lives (the tab owns it; one timer per tab, dropped when it stops being quiet).
- How "Idle" shows in the status pill and sidebar (today's Idle look).
- Names of the new step and state.

## On-screen check (when built)

1. A Claude tab: finish a turn, change the model and effort: nothing restarts, the box shows the picks; send: the
   reply comes from the new model.
2. Leave a tab 5 minutes: it reads Idle and its process is gone (`ps`); send: it starts on the same conversation and
   answers.
3. A tab with a background shell running: it doesn't go Idle until the shell ends, plus 5 minutes.
4. Idle, then resume the same session in Terminal, then send from the tab: it says where the session is open and
   keeps your text.
5. A Native Codex tab and an opencode tab: same as 1 and 2.
6. A Codex tab whose turn started a dev server (`npm run dev`) that keeps running: it doesn't go Idle while the
   server runs.
