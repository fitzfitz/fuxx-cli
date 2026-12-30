---
tags: [milestone, acp, agents]
---

# 95 - Milestone 11av - ACP Client

**Status:** 🟨 **built 2026-12-03** on branch `m11av-acp-client` (Tasks 0–6, a whole-branch review and its fix wave),
**waiting for your on-screen check** (below) and your word on merge / push. Task 4's original "files and terminals"
is deferred to the round with Codex, Gemini and opencode (your call: "go with A").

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
| Rewind / Fork | ✓ | `_session/rewind` (extension, client opts in) and `session/fork` (unstable) | Task 5; built 2026-12-30 with `session/fork` alone (note 126) |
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

## As built (2026-12-03)

- **Settings → General → "Claude over ACP" / "Antigravity over ACP"** (`agent-protocol.claude|agy = acp`): new tabs of
  that agent speak ACP; a tab keeps its protocol in its provider id (`claude+acp`), so restore and resume use it.
  Default off: today's stream-json tabs are unchanged (`claude.rs`, `agy.rs` untouched).
- **`crates/fuxx-acp`** (GPUI-free, sans-IO; 61 tests with insta snapshots and proptests) and the app's thin
  `src/providers/acp/` (adapter, the two agents, menus, asks and lanes, drafts, tool rows; 33 tests + an ignored
  real-agent test `real_turn_over_acp`, both agents passing a real turn in ~12 s).
- **What an ACP tab shows:** replies; tool calls filled in as they run (`Event::ToolChanged`) with diffs, so "who
  wrote this line" is exact from the diffs; permissions on today's card with the agent's own options; the plan on
  the plan-approval card; questions as today's card (**agy's for the first time**); subagents as lanes (Claude's from
  `subagent_update`, agy's from its call ids), their own words in their lane, stopping one (Claude); live mode, model
  and effort (confirmed to the tab); usage, cost and Claude's live rate limits; `/` commands; resume through
  `session/load` (history shown once); a failed open said at once; "isn't installed" with the install command.
- **Whole-branch review** (Fable, fresh context): "with fixes" — 2 Critical and 6 Important found and fixed test-first
  (a subagent's own updates leaking into the main session; live switches not confirmed; respawn duplicating history;
  a failed open stranding the tab; menus shared between a folder's stream and ACP tabs; multi-question forms; "Ask
  Main about it"; card ids repeating). Tests: crate 61, app 3116; clippy at the 31-warning baseline; ui-shots 408 of
  409 (`agent-tab-wide` is display-dependent: its 1600-pt window is clamped to this Mac's 1512-pt screen).

### ACP in fuxx (the parity checklists' last column)

- **Claude:** permissions ✓, plan approval ✓, questions ✓, subagents ✓ (lanes, their words, stop one), modes / models /
  effort ✓ live, resume ✓, cancel ✓, images ✓, usage + cost + rate limits ✓, `/` commands ✓. **Gaps (hidden in ACP tabs):**
  Rewind/Fork, taking back a queued message, relaying to a running subagent; prompt suggestions and background shells
  never appeared in the runs. So Claude's default stays stream-json for now.
- **agy:** permissions ✓ (new), questions ✓ (new), modes / models / thinking level ✓ live (new), resume ✓, cancel ✓,
  images ✓, usage ✓, `/` commands ✓, subagents as a lane of their calls (titled "Subagent", ended with the turn).
  **Gaps:** plan (agy writes it to a file), stopping a subagent, Rewind/Fork. agy over ACP already does more than its
  stream-json; switching its default is your call.

### Your on-screen check

1. Settings → General shows "Claude over ACP" and "Antigravity over ACP" under "Prompt suggestions", both off.
2. With "Antigravity over ACP" on, a **new** agy tab starts (its badge as before) and answers a message; an existing
   agy tab is unchanged.
3. Ask agy for something that edits a file: the permission card shows Allow / Deny; Deny stops the edit.
4. Ask agy to ask you a multiple-choice question: the question card shows; your pick reaches agy.
5. Switch the mode chip (e.g. to Plan and back) and the model: the chip follows, and a new message runs in it.
6. With "Claude over ACP" on (after `npm install -g @agentclientprotocol/claude-agent-acp`), a Claude tab answers;
   ask for a subagent: a lane appears with its task, and its reply stays in the lane.
7. Ask Claude to plan something in Plan mode: the plan-approval card shows the plan.
8. Quit and reopen fuxx: an ACP tab comes back as ACP, its earlier messages shown once.
9. With the adapter uninstalled (or renamed), a new Claude ACP tab says "`claude-agent-acp` isn't installed. Install it
   with: …".
10. Turn a switch off again: new tabs of that agent are stream-json; its menus aren't mixed with the ACP tab's.

### Chores after M11av: the review's minors, all fixed (2026-12-03)

Your words: "what is this deffered section?" → "fix them all". Built on master, test-first (crate 69 tests, app 3124;
the five ACP scenes pass; the changed scenes 410 of 411, the one failure the display-dependent `agent-tab-wide`).

- **"Isn't installed"** only for a missing program: a tab whose folder is gone gets the OS's words (`spawn_failure`
  checks the folder).
- **Logging in:** an agent that answers "auth required" (ACP's −32000) says how to log in — agy: "Antigravity isn't
  logged in: run `agy acp --login` in a terminal"; Claude: "Claude isn't logged in: run `claude` in a terminal and type
  /login" (each profile's `login_hint`).
- **A cut-off reply says so:** "The reply was cut off: it reached the agent's length limit" (other stop reasons: "The
  turn ended: …").
- **Command output** loses Claude's ```` ```console ```` fence; **a diff** is drawn again only when it changed;
  **finished calls** are forgotten (no whole files kept for the session); **the overlong marker** is matched by text
  (one parse per line, as before).
- **Odd request ids** (null, a decimal, past `i64`) are answered with themselves; **another ACP version** fails to open
  with "The agent speaks ACP version N; fuxx speaks version 1".
- **Form order** is the schema's (`serde_json`'s `preserve_order` declared by the crate).
- **An image for an agent that takes none** goes by its marker (`[Image #1]`), never a blank line.
- **"Prompt suggestions" off** is honoured: the session isn't asked for them and none are shown.
- **Settings:** `agent-protocol.<unknown agent>` warns ("fuxx has no ACP agent called …"); a bad value counts as stream.
- **Scripting API:** `session.list` rows for agent tabs say the agent in `provider` (`"claude"`, as before) and a new
  `"protocol": "stream" | "acp"`.
- **agy lanes** only from a conversation-id-shaped prefix (`<uuid>:<call>`), never any id with a colon.
- **No raw JSON past `wire/`** (rule 7): the session reads an opaque `wire::Payload`; `adapter.rs` split into
  `actions.rs` and `calls.rs` (382 lines); the app tests into `tests/` (`minors.rs` for these).
- **No "Conversation restored"** above an ACP tab's replayed history (`Provider::replays_history`); a failed resume still
  says "Couldn't resume that conversation; this is a new one".
- **Scenes:** `acp-resume-notice`, `acp-install-missing` (`src/ui_shots/acp_notices.rs`); the Preferences switches are
  pictured by the existing `preferences` scene (every section).
- **Your on-screen check, three more items:** (11) with agy logged out, an agy ACP tab says how to log in; (12) a long
  reply cut off says so; (13) with "Prompt suggestions" off, an ACP tab shows no guess.

### Chore after M11av: one Agents toggle — Terminal Agentic | ACP (2026-12-04)

Your words: "for the setting toggle, just make 1 toggle to switch from ACP to "Terminal Agentic" which terminal agentic
is the claude/agy we already built right now" → "yes, go in that order" → "yes, build the toggle". Plan
[[M11av Chore Plan - One Agents Toggle]]. Built on master, test-first (app 3125 tests, crate green; the `preferences`
scene passes, its fingerprints rewritten). A whole-change review (Fable) found 2 Important, both fixed: v0.13.17's
per-agent lines carry over (they were released, not test-only) and the Features / Scope notes describe the one choice.

- **The setting:** `agent-protocol = terminal | acp`, default `terminal` (Terminal Agentic: today's stream-json Claude
  and agy). Settings → General → Interface shows **Agents: Terminal Agentic | ACP** ("How new agent tabs talk to their
  agent."), where the two "over ACP" switches were; ⌘K finds it by "agents", "acp", "terminal agentic".
- **Applies to new agent tabs**, and only to an agent with an ACP twin (Claude, agy); a tab keeps its protocol.
- **Old lines** `agent-protocol.claude` / `agent-protocol.agy` (released in v0.13.17) warn: "agent-protocol.claude is
  replaced by agent-protocol = acp | terminal". While there's no `agent-protocol` line, an old `= acp` line still means
  ACP, so an updated v0.13.17 user keeps ACP; choosing in Preferences writes the line out (`terminal` too, so it wins
  over the old lines). `agent-protocol = stream` is not a value (it warns, and is Terminal Agentic).
- **Scripting API:** `session.list`'s `"protocol"` now says `"terminal"` or `"acp"` (v0.13.17 said `"stream"`; note it
  in the next release).
- **Code:** `Protocol::ALL` / `label` / `value`, `protocol::new_tab_provider`, `protocol::from_entries` (the reader,
  through `choice_from_entries`, moved to `settings.rs` for it); `acp_agents`, `Protocol::parse`/`as_str` and
  `acp::names` removed; Preferences' four segmented choices (cursor style, cursor fun, open links in, agents) share one
  `choice_switch`; tests in `src/providers/acp/tests/agents_toggle.rs`.
- **Your on-screen check** (replaces items 1, 2, 6 and 10's "switch" wording above): (14) Settings → General shows
  Agents: Terminal Agentic | ACP under "Prompt suggestions", Terminal Agentic chosen; (15) choose ACP: a **new** Claude
  or agy tab is ACP (an existing tab unchanged); (16) choose Terminal Agentic: new tabs are stream-json again; (17) with only an
  old `agent-protocol.claude = acp` line in the settings file, the choice shows ACP and the log has the "is replaced by"
  warning; choosing Terminal Agentic then makes new tabs stream-json.

