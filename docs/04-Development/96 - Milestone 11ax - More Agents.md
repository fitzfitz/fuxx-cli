---
tags: [milestone, agents]
---

# 96 - Milestone 11ax - More Agents

**Status:** 🟨 **built 2026-12-04** on branch `m11ax-more-agents` (Tasks 0–5, scenes, a whole-branch review on Opus and
its fix wave), **merged to master** 2026-12-04 — **waiting for your on-screen check** (below); push on your word.

Your words: "can you setup also for codex and opencode and any others …" → "yes, go in that order" → approving the
design: "make sure "ACP" stays in code only, never introduce it in client side. This is our secret sauce" → the name
on screen: **Native** → "yes, use codex app-server and install them" → "done, logged in all three" → "yes, build
tasks 1–5".

- Plan: [[M11ax Plan - More Agents over ACP]] (changed 2026-12-04: Codex through `codex app-server`; "Native" on screen)
- The client it builds on: [[95 - Milestone 11av - ACP Client]]

## Task 0 — what the real runs showed (2026-12-04)

**Installs:** from npm, not brew — your Homebrew in `~/.local/Homebrew` has no ready-made bottles, and opencode's
formula started compiling llvm from source (stopped; your llvm 23.1.6 untouched). `npm i -g @openai/codex opencode-ai
@google/gemini-cli`: **Codex 0.174.0**, **opencode 1.19.6**, **Gemini CLI 0.72.0**. Each has its machine mode built
in: `codex app-server`, `opencode acp`, `gemini --acp` (`--experimental-acp` is the deprecated name). **No add-on
for any of them** — what someone who already uses the agent in a terminal has is enough.

**Recording:** `scripts/acp-probe.py` gained a `--codex` dialect (thread/turn ids, `until` a notification,
`interrupt_after`, Codex's approval and question answers). `scripts/record-agent-fixture.py --scrub-file` now also
scrubs Codex's `userId` / `accountId` / `chatgptAccountId` / `installationId` / `serverName`, the machine's host
name, request trace ids, an opencode console org id, a URL-encoded workdir and a scratch dir beside it. Gemini's
two tool runs were recorded again from `/tmp` because its thinking text quoted the work folder split across chunks.
Fixtures: `crates/fuxx-codex/tests/fixtures/codex-{plain,tools,deny,cancel,rich,load,account,account-none}.jsonl`
(steps in `fixtures/steps/`), `crates/fuxx-acp/tests/fixtures/acp-opencode-{plain,tools,rich,cancel,load}.jsonl`,
`acp-gemini-{plain,tools,deny,rich,cancel,load,nologin}.jsonl` (steps `{tools,rich}-{opencode,gemini}.json`,
`deny-gemini.json`). The Codex protocol's full schema comes from the installed binary:
`codex app-server generate-json-schema --experimental --out <dir>` (not checked in; Task 3 reads it again).

### The headline findings

1. **Codex over `codex app-server` works with your normal Codex login** (ChatGPT, read from `~/.codex`):
   `initialize` (+ the `initialized` notification) → `thread/start {cwd, approvalPolicy, sandbox}` → `turn/start
   {threadId, input}`; streamed `item/agentMessage/delta`, `item/started|completed` per item (`userMessage`,
   `agentMessage`, `reasoning`, `commandExecution` with `commandActions` and `outputDelta`, `fileChange`),
   `turn/diff/updated`, `thread/tokenUsage/updated`, **`account/rateLimits/updated` (usage windows, every turn)**,
   `turn/completed {turn.status: completed | interrupted}`. `turn/interrupt {threadId, turnId}` stops a turn.
   `thread/resume {threadId}` reopens a thread (the reply remembered the earlier turn).
2. **Codex asks by server requests:** `item/commandExecution/requestApproval` (command, cwd, a `reason`, the
   decisions it offers) answered `{decision: accept | acceptForSession | decline | cancel}`; `item/fileChange/
   requestApproval` the same shape (not triggered in the runs — edits inside the workspace didn't ask);
   **`item/tool/requestUserInput`** (questions with header, options, `isOther`) answered `{answers: {<id>:
   {answers: [label]}}}` — Codex's questions reach fuxx.
3. **Codex's menus:** `model/list` (models, each with its reasoning efforts low…max and a default); modes are two
   knobs — the **approval preset** (`approvalPolicy` untrusted | on-request | never with `sandbox` read-only |
   workspace-write | danger-full-access) and the **collaboration mode** (`collaborationMode/list`: `plan` | `default`,
   set per turn on `turn/start`, experimental API). Plan mode is where Codex asks its questions.
4. **Codex's login:** without one it does *not* fail fast — a turn retries 401s ("Reconnecting… 1/5") and falls back
   to HTTPS. **`account/read`** answers at once: `{account: null, requiresOpenaiAuth: true}` → fuxx shows the login
   hint before the first turn. Logged in: `{account: {type: "chatgpt", planType, …}}`.
5. **opencode over its built-in mode works with no login at all** for its free models (OpenCode Zen); a paid model
   with an empty balance fails the prompt with `-32603` and opencode's own words (shown as the agent's error). Its
   `authMethods` offer `opencode-login` ("Run `opencode auth login` in the terminal"). Modes and models are **config
   options** (`mode`: build | plan; `model`: 82 choices, `provider/model` ids). It **asked no permissions** in its
   default config (bash and write ran straight away), has **no question tool** in this mode, and a subagent shows as
   a plain `task` tool call (kind `think`) with **no child-session data** — so no lane.
6. **Gemini works** (your Google login): `modes` default | autoEdit | yolo | plan, `models` (unstable) switched by
   `session/set_model`, `session/request_permission` with allow-once / allow-for-session / reject, `session/load`
   replays the conversation, cancel → `stopReason: "cancelled"`. It **reads files through fuxx** (`fs/read_text_file`,
   even to check a file it is about to write — a missing file must answer as "not found", not a failure; the probe's
   error made its `write_file` stumble). No question tool seen; a subagent shows as a `think` call "Delegating to
   agent …" — no lane. Not logged in: `session/new` fails `-32000` "Gemini API key is missing or not configured."
7. **Gemini's free tier is tight:** per-minute and per-day quotas hit during recording (`429`, with a suggested
   retry). fuxx shows the agent's words; recordings ran one at a time, on `gemini-3.5-flash-lite`.

### Parity per agent

| | Codex (`codex app-server`) | opencode (`opencode acp`) | Gemini (`gemini --acp`) |
|---|---|---|---|
| Plain turn, streaming | ✅ | ✅ | ✅ |
| Thinking | ✅ `reasoning` items | ✅ | ✅ |
| Tool calls + output | ✅ commands, file changes, diffs | ✅ | ✅ |
| Permission asks | ✅ commands (file changes: not seen) | — none asked (its config) | ✅ |
| Questions | ✅ `requestUserInput` (plan mode) | — none | — none seen |
| Plan / todo | — none seen (`turn/plan/updated` exists) | — | — |
| Modes | approval preset + plan/default | build / plan | default / autoEdit / yolo / plan |
| Models (+ effort) | ✅ `model/list` + efforts | ✅ config option | ✅ `session/set_model` |
| Cancel | ✅ `turn/interrupt` | ✅ | ✅ |
| Resume | ✅ `thread/resume` | ✅ `session/load` | ✅ `session/load` |
| Usage | ✅ tokens + rate-limit windows | ✅ context + cost | ✅ context |
| Subagent lanes | — not recorded | — `task` call only | — `think` call only |
| Login missing | `account/read` → hint | none needed (free models) | `-32000` → hint |
| Classic view (CLI resume) | `codex resume <id>` | `opencode --session <id>` | `--resume` takes "latest" / an index, not an id → hidden |

### GO / NO-GO

- **Codex: GO** — through `codex app-server` (Task 3's crate). Hint: "Codex isn't logged in: run `codex login` in a
  terminal". Install line: `npm install -g @openai/codex`.
- **opencode: GO** — profile `["opencode", "acp"]`; login hint "opencode isn't logged in: run `opencode auth login`
  in a terminal" (only for its login error). Install line: `npm install -g opencode-ai`.
- **Gemini: GO** — profile `["gemini", "--acp"]`; hint "Gemini isn't logged in: run `gemini` in a terminal and sign
  in". Install line: `npm install -g @google/gemini-cli`. Its classic view is hidden.
- **Task 5's extras:** none of the three showed child-session data, so lanes stay a gap for all three; Gemini's model
  menu comes from `models` (+ `session/set_model`) since its config options carry none.

## As built (2026-12-04)

- **Native on screen (Task 1).** Settings → General → **Agents: Terminal Agentic | Native**; the settings word is
  `agent-protocol = terminal | native` (an old `acp` still reads, silently); tab ids end `+native` (old `+acp` ids
  restore); the scripting API says `"native"`. A test checks every user-facing string for the protocol's name.
- **opencode and Gemini (Task 2):** a profile each in `crates/fuxx-acp/src/profiles/` (`opencode acp`,
  `gemini --acp`, their login hints), and a generic profile for an agent you add.
- **Codex (Task 3):** a second GPUI-free, sans-IO crate, `crates/fuxx-codex`, speaking `codex app-server` and giving
  the same events behind the shared `fuxx_acp::AgentClient` trait: the handshake, `account/read` (the login hint
  before the first turn), `model/list` (models and their efforts), thread start / resume (a failed resume starts anew
  with a notice), turns with the approval preset and plan mode, approvals and questions, Stop, usage and the rate-limit
  windows. Its modes: **Read only**, **Auto** (the start), **Full access**, **Plan**.
- **In the app (Task 4):** Codex (badge CX), opencode (OC) and Gemini (GM) open as Native agent tabs **whatever the
  Agents toggle says** (they have no Terminal Agentic side); Claude and agy follow the toggle. A **Gemini** preset joins
  the built-ins (`npm install -g @google/gemini-cli` on the Welcome card when it's missing). Typed in the + menu, each
  of the three also offers "**<agent> in a terminal**", which runs its own CLI in a terminal tab. The classic view
  resumes with `codex resume <id>` / `opencode --session <id>` (Gemini: none). Add any agent that speaks the protocol:
  `custom-agent = kimi: kimi acp` in the settings file makes a **kimi** preset that opens a Native tab; a bad line or
  a built-in name warns; the line removed, it is gone on the next reload.
- **Gemini's model menu (Task 5):** from its `models` list, switched with `session/set_model` (any agent whose options
  carry no model gets the same). Gaps that stay: subagent lanes for all three (none recorded).
- **Real runs:** a turn through each real agent passed (`real_turn_over_acp`; Gemini on `gemini-3.5-flash-lite`, its
  default model was out of daily quota). App 3137 tests, fuxx-acp and fuxx-codex green, ui-shots 415/415 with four
  new scenes (`codex-turn`, `opencode-turn`, `gemini-turn`, `welcome-agents`).
- **The review's fixes:** an added agent offers no "in a terminal" row (its command is a server); added agents follow
  the settings on reload; resume ids for the classic view are letters, digits, `-` and `_` only; Stop pressed before
  Codex has named the turn is sent once it does; a long command's "Always allow" label is cut to its first line.
- **Left for later (minor):** a customised preset's flags (`agent-preset = opencode: opencode --model x`) are dropped
  now that it opens a Native tab; a `custom-agent` line replaces an `agent-preset` of the same name without a warning;
  an added agent whose program is missing gets the plain failure; Codex's **Deny** stops the whole turn when Codex
  offers no "decline", and its **Always allow** writes Codex's own lasting rule.

## On-screen check

1. Settings → General → Agents shows **Terminal Agentic | Native**; nothing on screen says "ACP".
2. ⌘T's + menu: **codex**, **opencode** and **gemini** rows; a click opens a Native agent tab with its badge (CX, OC,
   GM), with Agents on Terminal Agentic too.
3. Codex tab: a reply streams; a command it runs shows as a call; the model and effort menus list Codex's models; the
   mode menu has Read only / Auto / Full access / Plan; Plan mode asks its questions as a card.
4. Codex asks before a command outside the workspace (Read only mode): Allow, Always allow (a short label), Deny.
5. Codex: Stop right after sending stops the turn.
6. Codex: the usage meter shows its limits (the hour window and the week).
7. opencode tab: a reply, its tools, its model menu (82 models) and Build / Plan.
8. Gemini tab: a reply, its model menu (Auto, the Gemini models), its four modes; a permission card for a command.
9. Type "codex" in the + menu: "codex in a terminal" runs the Codex CLI in a terminal tab.
10. Welcome card (Help → Welcome to fuxx): five agents; one that isn't installed shows its install line and Copy.
11. Classic view on a Codex tab opens `codex resume …` in a terminal; on a Gemini tab it isn't offered.
12. `custom-agent = <name>: <command>` in `~/.config/fuxx/config` adds a preset that opens a Native tab; removing the
    line and saving removes it.
13. Close and reopen fuxx: Codex, opencode and Gemini tabs restore and continue their conversations.
