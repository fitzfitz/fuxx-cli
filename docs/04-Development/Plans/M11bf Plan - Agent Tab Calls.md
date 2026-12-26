# M11bf — agent tabs calling each other Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** from any agent tab, you (`@tab:<handle>`) or its agent (three tools: list, ask, read) reach any other open
agent tab, whatever agent runs in it, safely and in plain sight of both chats.

**Architecture:** the rules are one new GPUI-free crate, `fuxx-calls` (handles, who may ask whom, the words, the three
tools), driven by events. The app keeps one owner of the calls (`tab_calls`, on the `Workspace`): the socket hands it
requests, the tabs' own events move them on. Each agent gets a small `fuxx tab-tools` process it starts itself, attached
by its provider at session start and known by a secret.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), `serde_json`, `thiserror`, `insta`, `proptest`; MCP over stdio
(2025-11-25, the `initialize` handshake; a `server/discover` probe is answered "method not found", as the spec's
fallback wants). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-09-agent-tab-calls-design.md`.

## What the first look found (2026-12-27, the real CLIs)

| Agent | One session's tool server | Longest call |
|---|---|---|
| Claude 2.1.358 (terminal protocol) | `--mcp-config <file>` | 30 idle minutes on stdio; longer with the server's `timeout` |
| Codex 0.180 (app-server) | `config.mcp_servers` in `thread/start` and `thread/resume` | the server's `tool_timeout_sec` |
| agy 1.6.4 Native, opencode 1.19.6 | `mcpServers` in `session/new` and `session/load` | measured in Task 2 |
| Gemini 0.72 | `mcpServers` | 10 minutes (its bundle's default) |
| agy 1.6.4 (terminal protocol) | none: `--settings` refuses `mcpServers`, the rest is global | — |

- agy over its terminal protocol is the design's allowed exception: it can be called and `@`-ed, and can't call.
- **Codex asks before a tool runs with `mcpServer/elicitation/request`, which fuxx refuses today** (`asks.rs`), so its ask
  would always fail. Task 2 answers it with the ordinary permission card.

## My calls (delegated: "pick the best … untuk scalability dan performance")

- **Nothing polls.** An ask ends on the called tab's own events; its time limit is one timer. An idle fuxx does no work for this.
- **fuxx holds a waiting ask itself** and gives it to a tab only when that tab is free. Agents read a mid-turn message
  into the running turn, which would blur whose answer it is, and a held one can be withdrawn without a trace.
- **Reading a chat walks back from its end** and stops at the part asked for: its cost follows the answer, not the chat.
- **The secret never sits in a command line or an agent's environment** (its shell commands would inherit it): it goes
  over the agent's stdin, or for Claude in a 0600 file removed once Claude has started.
- **The server is named `fuxx_tabs`**, so it never collides with a `fuxx mcp` you added yourself.
- **The sender's name is part of the message's text** (one first line), so the agent sees it, a replayed chat still has
  it, and the row draws it as a label.
- **Rename… on an agent tab names its handle** (the design's); the title stays its first message.

## Global Constraints

- Only these tools reach agent tabs: `list_tabs`, `ask_tab`, `read_tab`. `fuxx mcp` keeps its tools, words and tests.
- Handle: 3 meaningful words, lowercase letters, digits and `-`, at most 24 characters; `<agent>-<n>` before the first
  message, numbers never reused while fuxx runs; a clash gets `-2`; your rename always wins; an empty one gives the automatic name back.
- At most 10 asks per caller turn. No chains, no circles. Only `ask_tab` is refused by them; list and read always work.
- An answer is the called tab's final message of that turn. Answers and reads are cut at 40,000 characters, saying so.
- Tab calls work with `scripting = off`; every other method is then refused and `FUXX_SOCKET` stays unset.
- Never "ACP" in user-facing words; provider quirks only in provider files; never run `fuxx` by name; no work-project names.
- New files ≤ 800 lines with a `//!` header, tests in sibling files. `agent_tab/mod.rs` and `workspace_agent.rs` gain
  only calls into new files. Commits as `fitzgeralmedia@gmail.com`, no AI trailer, staged by name.

## Review Focus

1. The called agent crashes, or can't start, in the middle of an ask: the caller hears why at once — Task 3, `a_called_tab_that_fails_ends_the_ask`.
2. Two tabs ask the same busy tab: both wait in order, each gets its own answer — Task 1, `asks_to_one_tab_run_in_order`.
3. You type into the called tab during the call: the caller still gets that turn's last words — Task 3, `your_note_mid_call_keeps_the_answer`.
4. A message in a language without spaces, or all emoji: a usable handle, never empty or cut inside a character — Task 1, `any_message_gives_a_valid_handle` (proptest).
5. fuxx quits or the caller's tab closes while it waits: no ask left in the called tab's queue, no hung tool — Task 3, `closing_the_caller_withdraws_its_asks`.

---

### Task 1: The rules (`crates/fuxx-calls`)

**Files:** Create `crates/fuxx-calls/{Cargo.toml,src/lib.rs}` and `src/handle.rs`, `src/names.rs`, `src/calls.rs`,
`src/words.rs`, `src/transcript.rs`, `src/tools.rs`, each with a `_tests.rs`. Modify the root `Cargo.toml`.

**Interfaces (Produces):**
- `handle::{from_message(&str) -> Option<String>, clean(&str) -> Option<String>, typed(&str) -> String}`: from a message;
  a finished name; what the box shows as you type.
- `names::Names<T>`: `add(tab, agent: &str, saved: Option<Saved>)`, `first_message(tab, &str) -> bool`,
  `rename(tab, &str) -> Result<(), Taken>`, `close(tab)`, `of(tab) -> Option<&str>`, `find(&str) -> Result<T, NotFound>`
  (`NotFound::Renamed { old, now }` for the hint), `saved(tab) -> Option<Saved>`; `Saved { auto: String, yours: Option<String> }`.
- `calls::Calls<T>`: `ask(caller, target, message: String) -> Result<AskId, Refusal>`, `next(target) -> Option<AskId>`
  (none while one runs), `delivered(AskId)`, `turn_began(tab)`, `ended(target) -> Option<Finished>`,
  `caller_turn_ended(tab)`, `timed_out(AskId) -> Waiting`, `withdraw(caller) -> Withdrawn { queued: Vec<AskId>, running: Vec<(AskId, T)> }`,
  `dismiss(AskId)`, `close(tab) -> Vec<Finished>`, `answering(tab) -> Option<T>`, `queued(target) -> impl Iterator<Item = &Ask<T>>`.
- `Refusal` (`thiserror`): `Yourself`, `Answering { caller }`, `Circle { tab }`, `TooMany`, with the design's sentences.
- `words::{mark(from, agent, message) -> String, marked(&str) -> Option<(&str, &str)>, note(handle, agent, folder) -> String, Ending}`;
  `transcript::{Line, read(impl Iterator<Item = Line> /* newest first */, Much) -> String}`, `Much::{Turns(u32), All}` (default 3 turns);
  `tools::{INSTRUCTIONS, list() -> Value, request(name, &Value) -> Result<Request, String>, reply(name, &Value) -> String}`.

- [ ] **Step 1: Write the failing tests.** Handles: `"can you fix the retry logic in the api client"` → `fix-retry-logic`;
  `"/compact"`, `""` and `"🎉🎉"` → `None`; `any_message_gives_a_valid_handle` (proptest: matches `^[a-z0-9-]{1,24}$`, no
  edge `-`, same input same output). Names: `codex-1, codex-2`, close 2, add → `codex-3`; two same first messages → `…-2`;
  a rename then a first message keeps yours; `rename(tab, "")` gives the automatic one back; a taken one is `Taken`;
  the old name finds `Renamed`; `Saved` round-trips and the counter starts past restored numbers.
  Calls: `asks_to_one_tab_run_in_order`; A→B running, B→C is `Answering`; A→B waiting, B→A is `Circle`, and through a
  third tab; the 11th is `TooMany` and `caller_turn_ended` frees it; `timed_out` keeps the ask running and no longer
  counts as waiting (B may then ask A only once its called turn ended); `withdraw` splits queued from running; `close` of the target
  finishes every ask to it, of the caller withdraws its own. Words: `marked(mark(…))` gives back sender and message.
  Transcript: stops after the turns asked for (an iterator that panics past them), cut at 40,000 on a character boundary
  with a line saying so. Tools: an `insta` snapshot of `list()`; list and read carry `readOnlyHint: true`, ask doesn't;
  all three descriptions together under 1,600 characters.
- [ ] **Step 2: Run** `cargo test -p fuxx-calls`. Expected: FAIL (nothing there).
- [ ] **Step 3: Implement** the interfaces above. `Circle` is a walk over the asks still waited on (at most one per tab
  pair); running and queued asks sit in one `VecDeque` per target.
- [ ] **Step 4: Run** `cargo test -p fuxx-calls` (PASS), then `scripts/gate.sh`.
- [ ] **Step 5: Commit** `feat: fuxx-calls, the rules of agent tabs calling each other (M11bf)`.

### Task 2: The tool server, and each agent's wiring

**Files:** Create `crates/fuxx/src/mcp/server.rs` (the message loop out of `mcp.rs`, which becomes `mcp/mod.rs`),
`crates/fuxx/src/tab_tools.rs`, `crates/fuxx-codex/src/session/tool_asks.rs`. Modify `cli.rs`, `main.rs`, `api_client.rs`;
`fuxx-acp` `session/client.rs`, `session/lifecycle.rs`, `wire/types.rs`; `fuxx-codex` `session/mod.rs`, `session/asks.rs`;
`fuxx-agent` `providers/mod.rs`, `providers/claude/mod.rs`, `providers/acp/{adapter,client,provider}.rs`.

**Interfaces:**
- Consumes: `fuxx_calls::tools`.
- Produces: `fuxx_acp::ToolServer { name, command, args, env: Vec<(String, String)>, call_limit: Duration }`;
  `OpenOptions::tools: Option<ToolServer>`; `Start::tools: Option<ToolServer>`, `Start::tools_file: Option<PathBuf>`;
  `Provider::tool_wait(&self) -> Option<Duration>` (default `None`: it can't take one) and
  `Provider::tools_file(&self, &ToolServer) -> Option<String>` (Claude: the file's JSON).
  `fuxx tab-tools`, a hidden command reading `FUXX_TABS_SOCKET`, `FUXX_TABS_SECRET`, `FUXX_TABS_WAIT`; it sends `tab.list`,
  `tab.ask`, `tab.read` with `secret` (and `wait` on an ask).
- `tool_wait`: Claude and Codex 25 minutes; Gemini 9; agy and opencode by the measurement (a call of 130 s with
  progress: finished → 9 minutes; cut → 20 s under the cut); an added agent 50 s.

- [ ] **Step 1: Write the failing tests.** The `mcp` tests pass unmoved in substance after the split. `tab_tools`: an ask
  with a `progressToken` sends `notifications/progress` every 20 s (a fake clock) and none without; a cancelled call's
  reply is dropped; `server/discover` answers -32601. ACP: `session/new` and `session/load` carry the server as
  `{"name","command","args","env":[{"name","value"}]}`, and `[]` without one; a `/new` carries it again. Codex:
  `thread/start` and `thread/resume` carry `config.mcp_servers.fuxx_tabs` with `tool_timeout_sec` 30 s over the wait;
  a recorded `mcpServer/elicitation/request` (`codex_approval_kind: mcp_tool_call`) is a permission; Allow answers
  `{"action":"accept"}`, Always adds `_meta.persist: "session"`, Deny `decline`, a stop `cancel`; any other elicitation is
  declined. Claude: argv has `--mcp-config <file>` beside a `--mcp-config` of yours, and the file holds the server with
  its `timeout`; without tools, today's argv.
- [ ] **Step 2: Run** `cargo test -p fuxx-acp -p fuxx-codex -p fuxx-agent` and `cargo test -p fuxx mcp tab_tools`. Expected: FAIL.
- [ ] **Step 3: Implement.** The generic loop takes `trait Tools { fn instructions(&self) -> &str; fn list(&self) -> Value;
  fn call(&self, name: &str, args: &Value, tick: &dyn Fn()) -> Result<Value, (i64, String)>; }`.
- [ ] **Step 4: Run** the same tests (PASS); drive `target/debug/fuxx tab-tools` by hand with `initialize` and `tools/list`,
  noting its start time and memory; then `scripts/gate.sh`.
- [ ] **Step 5: Commit** `feat: fuxx's tab tools attached to every agent that can take them (M11bf)`.

### Task 3: The calls in the app

**Files:** Create `crates/fuxx/src/tab_calls/{mod.rs,requests.rs,deliver.rs}` with tests, `crates/fuxx/src/agent_tab/called.rs`.
Modify `fuxx-wire/src/scripting.rs` (`TAB_METHODS`), `scripting_state.rs`, `main.rs` (`start_scripting`),
`workspace_api.rs` (`dispatch`), `workspace.rs` (one field), `workspace_agent.rs` (`make_agent_tab`, `on_agent_event`, `sync`'s
closed tabs), `agent_tab/mod.rs` (`spawn_process`, `stop`, `force_stop`, the pending rows), `agent_tab/rows.rs`, `agent_tab/tab_item.rs`.

**Interfaces:**
- Consumes: Task 1's `Names`, `Calls`, `words`, `transcript`; Task 2's `ToolServer`, `tool_wait`, `tools_file`.
- Produces: `tab_calls::TabCalls` (names, calls, secrets, and the connection each ask answers on);
  `Workspace::tab_request(&Request, &Conn, …) -> Result<Option<Value>, ApiError>`;
  `AgentTab::{take_call(text, cx), free_for_call(&App) -> bool, call_answer() -> Ending, set_waiting_calls(Vec<WaitingCall>, cx),
  transcript_lines() -> impl Iterator<Item = Line>}`; `AgentTabEvent::{Stopped, CallDismissed(AskId)}`;
  `AgentData::{handle: Option<String>, renamed: Option<String>}`, saved only when set.
- `Scripting::socket()` stays "the socket scripts may use" (none when off); `Scripting::tab_socket()` is the tools'.

- [ ] **Step 1: Write the failing tests** (`#[gpui::test]`, offline tabs fed events): an ask to a free tab shows the
  marked message there and replies with its final words; to a busy one waits, shown under its chat, and goes at the turn's
  end; `a_called_tab_that_fails_ends_the_ask`; `your_note_mid_call_keeps_the_answer`; Stop in the called tab replies
  "stopped" with its text so far; Stop in the caller drops a queued ask and stops a running one;
  `closing_the_caller_withdraws_its_asks`; closing the called tab says so; × on a waiting ask replies "you turned it down
  there"; past the wait it says "still working, read it later" and the turn is still a call; a sleeping tab wakes; one open
  in classic view is refused, saying so; an unknown handle lists the open ones, an old one gives the hint; a wrong or
  missing secret is `refused` and names nothing; with scripting off `tab.list` works and `session.list` doesn't, and an
  agent's environment has no `FUXX_SOCKET`; `sessions.json` without the new fields reads and writes byte for byte as before.
- [ ] **Step 2: Run** `cargo test -p fuxx tab_calls called scripting tab_item`. Expected: FAIL.
- [ ] **Step 3: Implement.** The called turn ends at the first of: `TurnEnded`, a status that leaves Working and Waiting
  after the turn began, `Failed`, closing. `deliver` runs on those events and on a new ask, never on a timer. The row draws
  a marked message's sender as a label over the bubble.
- [ ] **Step 4: Run** the same tests (PASS), then `scripts/gate.sh`.
- [ ] **Step 5: Commit** `feat: agent tabs ask and read each other (M11bf)`.

### Task 4: Handles you can see and change

**Files:** Modify `tab_facts.rs` and `tab_bar.rs` (a `handle` drawn before the title), `agent_tab/tab_item.rs`, `rename_box.rs`,
the kit's name input (an optional filter and an error line), `shared_commands/mod.rs`, `agent_tab/shared/mod.rs`, `agent_tab/mod.rs` (`submit`).

**Interfaces:** Consumes `Names`, `handle::typed`. Produces `TabFacts::handle: Option<SharedString>`, `Shared::Rename`,
`shared_commands::with_words(&str, &[Shared]) -> Option<(Shared, &str)>`, `Workspace::rename_handle(TabId, &str, cx) -> Result<(), Taken>`.

- [ ] **Step 1: Write the failing tests:** the bar reads `fix-retry-logic · can you fix the retry logic…`; a tab from
  before M11bf gets its handle from its saved title; typing `My Tab` shows `my-tab`; Enter on a taken name keeps the box
  open with "`codex-api` is taken by another tab"; `/rename codex-api` renames and sends nothing; a bare `/rename` opens the
  box; `/renamed x` is sent as a message; a taken `/rename` says so and keeps the line.
- [ ] **Step 2: Run** `cargo test -p fuxx tab_bar rename shared_commands` and `cargo test -p fuxx-ui`. Expected: FAIL.
- [ ] **Step 3: Implement**; the handle keeps its width and the title is what gets cut.
- [ ] **Step 4: Run** the same tests (PASS), then `scripts/gate.sh`.
- [ ] **Step 5: Commit** `feat: agent tabs have handles, shown and renamable (M11bf)`.

### Task 5: `@tab:` in the box

**Files:** Create `crates/fuxx/src/agent_tab/tab_pills.rs` and `crates/fuxx/src/tab_calls/open_tabs.rs` with tests. Modify
`agent_box/mod.rs` (`AtRow::Tab`), `agent_box/menus.rs`, `agent_tab/mod.rs` (`open_at`, `rank`, `pick_at`, `Attachment::Tab`), `agent_tab/pills.rs` (`box_atoms`).

**Interfaces:** Consumes `words::note`, `Names`. Produces `open_tabs::OpenTabs` (a GPUI global of
`TabLine { tab, handle, agent, title, folder, status }`, written only when a line changes) and
`open_tabs::matching(&[TabLine], own: TabId, query: &str) -> Vec<(usize, Vec<usize>)>`.

- [ ] **Step 1: Write the failing tests:** `@tab:` lists the others in sidebar order, never your own; `@tab:retry` finds
  by handle, `@tab:gemini` by agent, and by title and folder; a pick puts `@tab:<handle> ` in as a pill; a rename changes
  the pill's text in every box holding it and it still means that tab; the wire text ends with one note line per tab
  named, once; a closed tab's pill sends as plain text without a note; plain `@` still lists files, agents and skills, with
  one "Tabs" row leading to `@tab:`; in a tab whose agent can't take tools the list says so in one line.
- [ ] **Step 2: Run** `cargo test -p fuxx tab_pills open_tabs agent_box`. Expected: FAIL.
- [ ] **Step 3: Implement**; the file listing isn't started or ranked for a `tab:` query.
- [ ] **Step 4: Run** the same tests (PASS), then `scripts/gate.sh`.
- [ ] **Step 5: Commit** `feat: @tab: names another agent tab in the box (M11bf)`.

### Task 6: Seen, measured, reviewed, written down

**Files:** Create `crates/fuxx/src/ui_shots/tab_calls.rs`; modify the help's command list, `README.md` if it lists the box's
commands, note 118, Roadmap, Plan Tracker, Progress Log, Scope's status, the user-facing docs that name `/` commands.

- [ ] **Step 1:** Scenes `tab-handles`, `tab-picker`, `tab-pill`, `call-waiting` (a held ask under a busy chat), `call-received`
  (the sender's label), `call-asked` (the caller's step and answer). The steps read "Ask tab", "Read tab", "List tabs" for
  every agent's own tool naming, each named in its provider's file.
- [ ] **Step 2:** The real agents, one short turn each, from a debug build under its own home and socket: Claude → Codex ask,
  Codex → Claude read, opencode and agy (Native) → ask; Stop from both sides; the approval card in an asking mode.
- [ ] **Step 3:** Measure: idle CPU with 10 agent tabs against master (no difference beyond noise), the memory of one
  `tab-tools` process, the time of `read_tab` on a 5,000-item chat. Note them in 118.
- [ ] **Step 4:** Full `scripts/ui-shots.sh`; one whole-branch review on the most capable model; one fix wave; the run again.
- [ ] **Step 5:** Docs, the build folder's size, the screenshots and probes of this task removed. Commit
  `docs: M11bf built and reviewed`. Merge, push and release wait for your word.
