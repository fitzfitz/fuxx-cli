---
tags: [milestone, agents]
---

# 100 - Milestone 11ba - Idle Agent Tabs

**Status:** 🟦 **building** (started 2026-12-07).

Your words: "worried a quiet tab spends my AI usage" → "when the agent done work on stuff, I want it to be idle. if I
change model, effort, etc it will do nothing, only when I start the chat again, it continues to not idling and all of
the changes applied after idle such as the change of model or effort or mode" → "I meant the tab idle, not the app
idle" → "yes, go with 5 minutes and write the design" → "approved, write the plan" → "build M11ba".

- Design: `docs/superpowers/specs/2026-12-07-idle-agent-tabs-design.md`
- Plan: [[M11ba Plan - Idle Agent Tabs]]

## What it is

A finished agent tab does nothing and sends nothing. A model, effort or mode picked between turns is held until your
next message, which applies them and then goes. After 5 quiet minutes the agent's process is ended and the tab reads
**Idle**; your next message starts it again on the same conversation.

## Checklist

- [x] Task 0 — facts from the real agents (2026-12-07)
- [ ] Task 1 — held changes
- [ ] Task 2 — the quiet rule and the agent's own processes
- [ ] Task 3 — falling asleep, and the word Idle
- [ ] Task 4 — waking on your message
- [ ] Task 5 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

## Task 0 — what the real agents showed (2026-12-07)

Each agent started as fuxx starts it, in scratch folders under the build folder, with only its handshake (`initialize`
and a new session; for Codex `initialize` and its usage read) — no prompt, no AI usage. Then left quiet for 10
minutes, sampled every 30 seconds. The scratch sessions this made (two opencode, two Gemini) were deleted afterwards;
Claude and agy wrote none.

**While quiet, with the process up:**

| Agent | Its processes at start (stayed the same) | Network while quiet | Output while quiet |
|---|---|---|---|
| Claude 2.1.x, stream | 7 (your MCP servers and their helpers) | new HTTPS connections every 2–3 minutes: four to Google Cloud hosts, one to Anthropic's API host | none |
| Claude, `claude-agent-acp` | 8 (the same, plus its `claude`) | the same, from its `claude` child | its command list, twice |
| agy (`agy acp`) | 2 (language-server helpers) | two connections to a Google host, once | none |
| Gemini (`--acp`) | 1 | none | none |
| opencode (`acp`) | 0 | none | none |
| Codex (`app-server`) | 0 | none | none |

- What Claude's quiet connections carry can't be read from outside (no prompt went, and no turn followed). Ending the
  process stops all of it, which is what this milestone does.
- **Codex usage** read before and after the 10 minutes: unchanged (3 % of its 24-hour window, 1 % of the week).
  Claude, agy, Gemini and opencode have no usage read that doesn't itself make a call, so theirs wasn't read.
- **Gemini writes a session file on `session/new`** with no prompt (an empty chat in its `tmp/<project>/chats/`).
- **The descendant baseline holds:** every agent's child processes were the same at the start and 10 minutes later,
  so "a process newer than its start" is a sound sign of something a turn left running.

**Resuming:** every agent can — Claude stream (`--resume`), Codex (`thread/resume`), and the Native ones answer
`loadSession: true` in `initialize` (Claude's ACP agent, agy, Gemini, opencode). So every agent tab kind gets Idle; no
`Provider::sleeps()` is needed. A resume itself wasn't run on one of your conversations (it would touch your own
session files); it is the same start and handshake as above, which sent nothing.

**Prompt-cache windows (documented):**

- Claude: 5 minutes, refreshed on each use (a 1-hour option exists at extra cost).
- OpenAI (Codex): about 5–10 minutes in memory, up to an hour; newer models keep it longer (typically ~30 minutes, up
  to 24 hours).
- Gemini: implicit caching, no window documented. opencode: whichever model provider it runs.
- So 5 minutes stands. A window longer than 5 minutes costs nothing here: the cache lives on the provider's side,
  keyed by the conversation, so a resumed conversation still finds it.

**Claude's prompt suggestions** (`--prompt-suggestions true` while Settings' "Prompt suggestions" is on): fuxx gets the
suggestion right after a turn's result, so its call happens at the turn's end, long before the 5 minutes. Left to that
setting, as the design says.
