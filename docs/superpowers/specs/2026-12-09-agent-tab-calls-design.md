# Agent tabs calling each other — design

Status: approved 2026-12-09 ("after M11bb–be, approved"). Milestone **M11bf**, after M11be; in [[12 - Scope]]
"Agent tabs calling each other" and [[40 - Roadmap]]. The plan is written when M11bf is next.

## Why

Your words: "agent talk to agent"; "on 1 agent tab, I can call another agent tab to communicate, dont care wether it's
opencode, codex, claude, agy, gemini, I can call it to maybe get reference or anything"; "it can do work too but how
can we make it safe?"; "both, agent calls it but I can also @ it".

You run several agent tabs at once, each building up its own knowledge: what it read, what it decided, what it did.
Today that knowledge is stuck in its tab. Terminal sessions can already reach each other (M9: `fuxx send` / `read` /
`wait`, `fuxx mcp`). Agent tabs only partly: since M11aa, `fuxx mcp` (when you add it to an agent yourself) lists
agent tabs (`a2`) and can check their status, wait on them, and read and answer their permission questions
(`src/mcp.rs`). It can't send an agent tab a message or read its chat, and Scope keeps "scripts sending to agent
tabs" out (M11ba).

## What success looks like

From any agent tab you can reach any other open agent tab, whatever agent runs in it:

- **You** write `@tab:codex-api` in the box, and your agent reads that tab's chat or asks it, as your message says.
- **The agent** does the same on its own when it needs to, through fuxx's tools.
- The called tab answers with everything it already knows and may do work, under its own permission mode. Everything
  shows in both chats, and nothing runs away.

## Goals

1. **Every agent tab has a short handle** you and agents can name it by (below).
2. **`@tab:` in the agent box** picks an open agent tab as a pill. The message goes to *your* agent, which decides to
   read or ask (your pick: "one @ and the caller decides").
3. **Three tools for every agent tab**, from fuxx's own tool server (approach 1): **list tabs**, **ask a tab**, **read a
   tab**.
4. **Safe by default**: the caller's mode gates its calls, the called tab keeps its own mode, there are no chains, both
   chats show everything, and Stop works both ways.
5. **Every agent**: Claude, Codex, agy, Gemini, opencode and added agents, both tab kinds (Terminal Agentic and
   Native), on either protocol setting. The one possible exception is under Risks.

## Non-goals

- **Terminal sessions.** They keep M9's `fuxx send` / `read`; they're neither callable from this nor callers.
- **Opening a tab to call** (your pick: "only open tabs"). `@tab:gemini` with no Gemini tab finds nothing.
- **Chains.** A tab answering a call can't ask another tab.
- **New `fuxx` commands for scripts.** The tab methods live on the private socket because the tool server needs them,
  but there are no `fuxx tab …` commands, so Scope's "scripts sending to agent tabs" stays out.
- **The agent naming its own tab** (your pick: B, fuxx names it, "3 words is fine").

## Anti-goals (a failure even if it works)

- **A call that loosens the called tab's rules.** A Claude in Plan mode must not get edits done by asking a Codex in
  full auto *without you seeing it*. The guard is that the caller's mode gates the ask and both chats show it. See
  "Your calls to check".
- **Ping-pong**: two tabs calling each other forever and burning usage.
- **A call that silently goes nowhere.** Every ask ends with an answer or a plain reason: closed, stopped, refused,
  still working.
- **A rename that sends a call to the wrong tab.** Routing goes by the tab's internal id, never by a stale name.
- **Tools showing up for agents fuxx didn't start**, or reaching outside your fuxx.
- **The word "ACP" anywhere you can see it**, and **provider quirks in shared code**. Each agent's wiring lives in its
  provider file.

## Approaches

1. **fuxx's tool server attached to each agent tab (chosen).** When fuxx starts an agent tab, it attaches its own
   tool server (an MCP server, like today's `fuxx mcp`, told which tab it belongs to). Being real tools, they're gated
   by each agent's own mode, which gives "follow the caller's mode" for free. ACP sessions already get a tool-server
   list from fuxx at start, empty today (`crates/fuxx-acp/src/wire/types.rs:236`). Claude and Codex need one launch
   setting each. Your pick: "go with 1".
2. **A shell command** (`fuxx tab ask codex-1 "…"`) run by the agent. It needs no per-agent wiring, but each agent
   must be told the command exists (tokens every session, unreliable), and modes that ask before any shell command
   would show a card even for a harmless read. That fights "follow the caller's mode".
3. **fuxx catching `@tab:` in the agent's reply text.** Dropped: the caller's turn ends before the answer comes back,
   so every reply is a new turn, and fuxx would need approvals of its own.

## The design

### Handles

- **Before the first message:** `<agent>-<n>`, e.g. `codex-1`. Numbers count up per agent and are never reused or
  shifted while fuxx runs, so closing `codex-2` leaves `codex-3` as it is.
- **When the first message is sent, fuxx names the tab** from its first 3 meaningful words, dropping filler ("can you
  please", "the", "a", …): *"can you fix the retry logic in the api client"* → `fix-retry-logic`. The name is
  lowercase letters, digits and `-`, at most 24 characters. A message with no usable words (only an image, only a `/`
  command) keeps `codex-1`. The name is set once and never changes as the chat goes on.
- **A clash gets a number**: `fix-retry-logic-2`.
- **Rename**: right-click the tab → **Rename…**, or `/rename <name>` in the tab's box (a shared command, like the other
  `/` commands). The same character rules apply, uppercase is lowercased and spaces become `-` as you type, and a name
  another open tab has is refused on the spot ("`codex-api` is taken by another tab"). Renaming to an empty name gives
  the automatic name back. **Your rename always wins**: nothing automatic overwrites it.
- **Closing a tab frees its name.** Handles are saved with the tab and come back when fuxx restores it.
- **The tab bar shows the handle before the title**: `fix-retry-logic · can you fix the retry logic…`.
- **A renamed tab's old name is remembered only for a hint**: an agent using it gets "no tab `codex-1`; it was renamed
  to `codex-api`". The old name never routes anywhere.

### `@tab:` in the box

- **Typing `@tab:` opens a picker of the open agent tabs**, your own tab left out:
  ```
  @tab:
   fix-retry-logic   Codex   can you fix the retry logic…    ~/proj/api   working
   write-docs-export Codex   please write docs for the e…    ~/proj/cli   idle
   review-pr         Claude  review this PR                  ~/proj/api   done
  ```
  Typing filters on handle, agent, title and folder, so `@tab:retry` finds the first row. Picking one makes a pill,
  like an `@` file.
- **A pill points at the tab, not the text**: after a rename, the pill shows the new name and still means that tab.
- **What your agent receives**: `@tab:<handle>` plus a short note naming the tab (agent, folder) and that the fuxx tab
  tools reach it. The exact wording is the builder's; keep it to one line.

### The three tools

Every agent tab gets fuxx's tab tool server, and only these three tools. It doesn't get the 14 tools of `fuxx mcp`:
those would add tokens, let agents type into your terminals, and let them answer other tabs' permission questions,
which would break safety rule 2. `fuxx mcp` itself stays as it is, for anyone who adds it to an agent by hand.

| Tool | Does | Returns |
|---|---|---|
| **list tabs** | the open agent tabs, own tab left out | handle, agent, title, folder, status (working / waiting / done / idle) |
| **ask a tab** `(tab, message)` | puts the message into that tab's chat, marked "from `<caller handle>`", and waits for that turn to end | the called tab's final answer for that turn, or a plain reason it has none |
| **read a tab** `(tab, how much)` | looks at that tab's chat without asking its agent anything | your messages and its answers, tool steps as one line each; the last part by default, more or all on request |

- **Read is marked read-only** to the agent, so modes that let reads through without asking do so here too.
- **Ask in the called tab**: the message waits in its queue (the queue that exists today) if it's busy. An Idle tab
  wakes, as if you'd typed into it. Its own mode applies, and its own permission questions show in *its* tab with the
  ring, as now. It spends its own agent's usage.
- **Ask in the calling tab**: it's an ordinary tool step, so the call and its answer show in the chat.
- **The answer is the final message only.** The steps stay visible in the called tab.
- **Endings that aren't an answer**, each returned as a plain sentence: the tab was closed; you stopped it there
  (with any text it had written so far); the call was refused (chain, circle, too many asks, unknown tab); or "still working, read it later",
  when the wait nears the caller agent's limit on how long a tool may run.

### Safety rules

1. **The caller's mode gates every call**: an approval card in modes that ask, straight through in Auto (your pick:
   "A, follow the caller's mode"). fuxx adds no approval of its own. Your own `@tab:` message is your approval for
   your agent to act on it, and its tool calls still go through its mode.
2. **The called tab keeps its own mode.** A call never loosens it.
3. **No chains.** While a tab is working on a turn that came from a call, its *ask* is refused ("this tab is answering
   a call from `<caller>` and can't call other tabs now"). *List* and *read* still work there: they spend nothing and
   change nothing.
4. **No waiting in a circle.** An ask is refused when the target tab is itself waiting on an ask to the caller (or
   to a tab waiting on the caller): "codex-api is waiting on you; answer it first". This covers two turns you
   started that ask each other.
5. **At most 10 asks per caller turn.** The 11th is refused with "too many asks this turn", so an Auto tab can't
   loop on ask.
6. **Stop works both ways.** Stopping the caller's turn withdraws its pending asks: a queued one leaves the called
   tab's queue, and one already running is stopped in the called tab. Stopping the called tab ends the ask with
   "stopped".
7. **Everything is visible**: the message, marked with its sender, in the called tab, and the tool step with its
   answer in the caller's.
8. **Only fuxx's own tool server can make a call.** fuxx gives each tab's tool server a secret of its own, and the
   socket refuses tab calls without it. So a shell command or script on the socket can't pose as a tab or skip rules
   1–5.

**An ask that outlives its tool call.** When an ask returns "still working, read it later", the called turn is
still a call: rules 3 and 6 keep applying until it ends. Its final answer stays in the called tab, where the caller
can *read* it. It's never pushed into the caller's chat, since that would start a turn and spend usage on its own.

**Independent of the `scripting` setting.** The tab calls use the same private socket as scripting. With `scripting
= off`, the socket still starts but accepts only tab calls carrying a tab's secret, so turning scripting off doesn't
take the tools away from agent tabs.

### Wiring per agent

Each agent's way of attaching the tool server lives in its provider file (`src/providers/<agent>.rs`). The tool server
knows its tab from how fuxx starts it.

- **ACP agents** (Gemini, opencode, and Claude/agy with `agent-protocol = acp`): fill the tool-server list sent at
  session start.
- **Claude over its terminal protocol**: one more launch setting. Check the exact flag in current docs.
- **Codex (app server)**: its config takes tool servers. Check how to pass one for a single session without touching
  your own `config.toml`.
- **agy over its terminal protocol**: to check (see Risks).

## Risks

- **agy over its terminal protocol may have no way to attach a tool server.** If so, those agy tabs can still be called
  and `@`-ed but can't call others. Their tool list simply lacks the three tools, and switching agy to ACP gives them.
  Find out in the first planning task.
- **Agents cap how long one tool call may run**, and the caps differ. A long ask returns "still working, read it later"
  before the cap. Learn each cap in planning.
- **Tokens**: the three tool descriptions sit in every agent tab's context on every turn, usually cached. Keep them
  short.

## Constraints

- **The architecture rules for new code** ([[50 - Agentic Workflow]], 2026-12-03): a feature folder; GPUI-free parts
  (handle naming, the call rules, the tool server's protocol) sans-IO and unit-tested, the naming with `proptest`;
  typed ids; `thiserror`; files ≤ 800 lines. The pending architecture cleanup
  (`2026-12-09-architecture-cleanup-design.md`) may decide where the feature lives, if it lands first.
- **Library APIs checked through Context7** before use: MCP, each agent's launch and config options.
- **What a unit test can't show is checked on screen by you**: picker, pills, tab bar, cards, both chats.

## Left to the builder

- The filler-word list and the exact "meaningful words" rule, within: 3 words, 24 characters, deterministic.
- How much *read* returns by default, and its size cap.
- The exact wording of the pill note, the "from" marker and the plain-sentence endings.
- The socket method names for the tab calls, and how the tool server learns its tab.
- Milestone splitting, if one milestone is too big.

## Your calls to check

These are my calls, not yours, each with a reason:

- **The circle check and the 10-asks cap** (rules 4–5), so ping-pong can't happen even between turns you started.
- **A secret per tab** (rule 8), because the socket is reachable from any shell you own.
- **Tab calls work with `scripting = off`**, because that setting is about scripts driving fuxx, not about agent tabs.
- **"Still working" leaves the answer in the called tab** for *read*, and pushes nothing into the caller's chat.
- **`fuxx mcp` stays unchanged** next to the new tools.
- **The called tab may be in a looser mode than the caller** (Plan asking Auto). I'd allow it and rely on rules 1 and 7,
  because blocking it would make the strictest tab decide for every other tab.
- **Stopping the caller also stops a running ask in the called tab**, because "Stop works both ways" read literally.
  The other way would let the called tab finish its work on its own.
- **No setting to turn the feature off**, because the token cost is small. A switch could come later if you want one.
- **Only the three tab tools** go to agent tabs, not all of `fuxx mcp`.
- **Read stays allowed during a call; only ask is blocked.**
