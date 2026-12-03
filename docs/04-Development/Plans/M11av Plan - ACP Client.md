# M11av ACP Client Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (this repo's build mode: the session
> builds every task itself; no screenshot scenes per task; the full `scripts/ui-shots.sh`, one whole-branch review on
> the most capable model, one fix wave and the full screenshots again only at the end). Steps use checkbox (`- [ ]`).

**Goal:** A full ACP client in fuxx — one generic ACP client that shows the conversation, runs the agent's commands
in real fuxx terminals and writes its files — with Claude (through `claude-agent-acp`) and agy (through `agy acp`)
able to run on it side by side with today's stream-json paths, chosen per agent, default unchanged.

**Architecture:** The first crate of a Cargo workspace (same repo, one `fuxx` binary): `crates/fuxx-acp`, a GPUI-free,
**sans-IO** ACP client — agent lines in; typed `AcpEvent`s, lines to write and `HostRequest`s out. JSON-RPC is
hand-written over fuxx's existing line-based `agent_process`. In the app, a thin subfeature `src/providers/acp/` adapts
it to today's `Provider` / `Translator` and `Event` language, and does the I/O the agent asks for (files, terminals).
Each agent's quirks and extras live in a crate profile (`crates/fuxx-acp/src/profiles/{claude,agy}.rs`);
`src/providers/claude.rs` and `src/providers/agy.rs` are not touched.

**Tech Stack:** Rust, GPUI (pinned rev, unchanged), `serde` / `serde_json`, `thiserror` (crate errors), `insta` and
`proptest` (crate dev-dependencies), `alacritty_terminal` + `portable-pty` (existing, the agent's terminals). Versions
via Context7 in Task 0.

**Spec:** `docs/superpowers/specs/2026-12-02-acp-client-design.md` (approved 2026-12-02; architecture 2026-12-03).
Rules: [[50 - Agentic Workflow]] "Architecture rules for new code". Note: [[95 - Milestone 11av - ACP Client]].

## Global Constraints

- **Untouched:** `src/providers/claude.rs`, `src/providers/agy.rs`, their fixtures. With `agent-protocol.<agent>`
  unset or `stream`, every existing test and scene passes unchanged.
- **Architecture rules** (note 50) for all new code: the layout below, one door (`lib.rs` / `mod.rs`), one dependency
  direction, typed ids and errors, no `serde_json::Value` past `wire/` (and `profiles/` for `_meta`), tests in sibling
  `tests.rs` or the crate's `tests/`, every new file ≤ 800 lines (soft 400) with a `//!` header, existing files grow
  ≤ 50 lines each. The crate names no agent outside `profiles/`; `src/providers/acp/` names none outside `agents.rs`.
- **Per-task gate** (this milestone): `cargo test -p fuxx-acp`, `cargo test --bin fuxx`, both clippy runs plus
  `cargo clippy -p fuxx-acp --all-targets -- -D warnings`, `cargo fmt --all --check`, `scripts/check-file-size.sh`.
- Settings keys: `agent-protocol.claude = stream | acp`, `agent-protocol.agy = stream | acp`; default `stream`; a bad
  value warns and counts as `stream`. Applies to **new** agent tabs; a tab keeps its protocol (saved with it).
- `initialize` sends `protocolVersion: 1`, `clientCapabilities.fs.readTextFile: true`, `fs.writeTextFile: true`,
  `terminal: true`, `clientInfo.name: "fuxx"`, `version` = the app version. `session/new` and `session/load` send `cwd`
  = the tab's folder (absolute) and `mcpServers: []`.
- A relative path from the agent → JSON-RPC `-32602` "path must be absolute". fuxx trusts the agent's own
  `session/request_permission`; no extra fuxx prompt.
- Copy, exact: **"Couldn't resume — started a new conversation"** (notice row); **"`<program>` isn't installed.
  Install it with: `<command>`"** (start error); **"The agent sent a message over 8 MB; fuxx dropped it"** (error row).
- ACP agents are children of the app via `agent_process` (process groups, end-all on quit), as today.
- Fixtures use public example paths only; app test scratch via `test_temp::dir`. Branch `m11av-acp-client` off
  master; commit per task; the user pushes.

## Layout (created across the tasks)

```
Cargo.toml                         + [workspace] members = ["crates/*"]; + fuxx-acp = { path = "crates/fuxx-acp" }
crates/fuxx-acp/
  Cargo.toml                       [lints]: unreachable_pub, clippy::too_many_lines, clippy::cognitive_complexity
  src/lib.rs                       the door: AcpClient, AcpEvent, AcpAction, HostRequest, HostReply, ids, AcpError
  src/ids.rs  error.rs  event.rs
  src/wire/      rpc.rs, types.rs              JSON-RPC framing; typed ACP messages
  src/session/   client.rs, lifecycle.rs, updates.rs, permissions.rs
  src/host/      requests.rs, text.rs          HostRequest parsing/answers; pure clip/slice helpers
  src/profiles/  mod.rs (AcpProfile), claude.rs, agy.rs
  tests/         lifecycle.rs, updates.rs, host.rs, extras_claude.rs, extras_agy.rs, fixtures/, snapshots/
src/providers/acp/
  mod.rs                           the door: by_name(), the two AcpProviders
  agents.rs                        ProviderInfo + profile for "claude" / "agy"
  adapter.rs                       AcpTranslator: Translator over AcpClient; AcpEvent → Event; Action → AcpAction
  host/          mod.rs (AgentHost), files.rs, terminals.rs
  components/    terminal_row.rs
  tests.rs
src/ui_shots/acp.rs                the milestone's scenes (not in the 5.7k-line agent_box scenes file)
scripts/acp-probe.sh  scripts/check-file-size.sh
```

## Review Focus

1. **A request fuxx doesn't know** (unknown method, or an `_` extension no profile takes) → answered at once with
   `-32601`; the agent never waits forever. (Task 1.)
2. **The agent process dies mid-turn** with a permission card open and a terminal running → the card closes, its
   terminals are killed and marked ended, the tab ends as today's do. (Task 4.)
3. **A file the host can't read or write** (missing, no permission, not UTF-8, a directory) → a JSON-RPC error with
   the OS message; never a panic or a silent success; writes create missing parent folders. (Task 4.)
4. **A message typed before the session is open** → held, sent as the first `session/prompt` once the session
   exists; never dropped, never sent twice. (Task 1.)
5. **A line over `agent_process::MAX_LINE` (8 MB)** arrives as the overlong marker, its id lost → the exact error row
   copy, not silence. (Task 3, where the adapter sees the marker.)

---

### Task 0: Real runs, fixtures, versions, GO / NO-GO — then stop for the user

**Files:** Create `scripts/acp-probe.sh`, `crates/fuxx-acp/tests/fixtures/{agy,claude}-*.jsonl`,
`docs/04-Development/95 - Milestone 11av - ACP Client.md`. Modify `docs/01-Overview/12 - Scope.md`,
`docs/04-Development/40 - Roadmap.md`, `docs/03-Tech-Stack/30 - Tech Stack.md`.

- [ ] **Step 1:** Context7 + crates.io: ACP protocol v1 shapes (`initialize`, `session/new|load|prompt|cancel|
  set_mode`, config options, every `session/update` kind, `session/request_permission`, `fs/*`, `terminal/*`); the
  current versions of `thiserror`, `insta`, `proptest`; whether `agent-client-protocol-schema` is types-only (serde,
  no runtime) — if so it may back `wire/types.rs`, else our own structs. Record all in [[30 - Tech Stack]].
- [ ] **Step 2:** Verify the Claude adapter's npm package, binary name and install command
  (`github.com/agentclientprotocol/claude-agent-acp`); install it; note its version.
- [ ] **Step 3:** `scripts/acp-probe.sh <program> [args…] < script.jsonl` — writes the script's lines to the agent,
  answers `fs/*` and `terminal/*` with canned results, saves the agent's stdout and stderr. Record, from `agy acp`
  (1.5.20) and the Claude adapter, in a scratch repo under a public example path: initialize; a plain turn; a tool
  call needing permission (allow, then deny); a shell command (does it use `terminal/*`?); a file edit (does it use
  `fs/write_text_file`?); a plan; a mode change; a model change; a question; a subagent; cancel mid-turn;
  `session/load`; usage.
- [ ] **Step 4:** Note 95: the **parity checklist** per agent (rows: questions, permissions, subagents, plan, modes,
  models and effort, resume, Rewind/Fork, stop, queued messages, images, usage, prompt suggestions, background
  shells, `/` commands, cancel) with "stream-json today" (notes 79/93), "ACP today" (fixtures), and the **extra** that
  could close each gap (`_meta` field or extension method seen) or "none seen"; each agent's mode ids, config option
  ids, auth methods.
- [ ] **Step 5:** Scope (ACP client in scope, your words 2026-12-02; Codex/Gemini/opencode next round), Roadmap
  (M11av **current**, ahead of M11as, M11at, M11ad — your reorder 2026-12-02).
- [ ] **Step 6:** Commit `docs: M11av Task 0 — ACP runs, fixtures, parity checklists`. **Stop and report to the
  user:** versions, GO / NO-GO per agent with headline gaps. One NO-GO → continue with the other (its Task 5 or 6
  dropped); both → stop the milestone.

### Task 1: The crate — workspace, JSON-RPC, the session's lifecycle, messages and turns

**Files:** Modify root `Cargo.toml`. Create `crates/fuxx-acp/{Cargo.toml, src/lib.rs, src/ids.rs, src/error.rs,
src/event.rs, src/wire/{mod,rpc,types}.rs, src/session/{mod,client,lifecycle}.rs, src/profiles/mod.rs}`,
`crates/fuxx-acp/tests/lifecycle.rs`, `scripts/check-file-size.sh`.

**Interfaces (produces):**
- `ids.rs`: `pub struct SessionId(pub String)`, `ToolCallId(pub String)`, `TerminalId(pub String)` (each `Clone, Debug,
  PartialEq, Eq, Hash, Serialize, Deserialize`, `#[serde(transparent)]`, `Display`); `pub enum RpcId { Num(i64),
  Str(String) }` (`#[serde(untagged)]`, `Display` for use as an event key).
- `error.rs`: `#[derive(thiserror::Error, Debug)] pub enum AcpError { RelativePath(PathBuf), UnknownMethod(String),
  Malformed(String), Io(String), Rpc { code: i64, message: String } }` with `pub fn code(&self) -> i64` (`-32602`,
  `-32601`, `-32700`, `-32603`, `code`).
- `profiles/mod.rs`: `pub trait AcpProfile: Sync { fn command(&self, extra: &[String]) -> Vec<String>; fn program(&self)
  -> &'static str; fn install_command(&self) -> &'static str; }` (Task 5 adds the extras hooks with do-nothing defaults).
- `session/client.rs`: `pub struct AcpClient`; `pub struct OpenOptions { pub cwd: PathBuf, pub resume: Option<SessionId>,
  pub client_version: String }`; `pub struct Output { pub events: Vec<AcpEvent>, pub lines: Vec<String> }`;
  `AcpClient::new(profile: &'static dyn AcpProfile, opts: OpenOptions) -> Self`, `hello(&mut self) -> Vec<String>`,
  `on_line(&mut self, line: &str) -> Output`, `act(&mut self, action: AcpAction) -> Output`.
- `event.rs` (this task's part): `pub enum AcpEvent { Started { session: SessionId, model: Option<String> },
  Notice(String), TextDelta { message: String, text: String }, Thought { message: String, text: String },
  MessageDone { message: String }, TurnDone { stop: StopReason }, TurnFailed(String), Error(String) }`;
  `pub enum StopReason { EndTurn, Cancelled, MaxTokens, Refusal, Other(String) }`; `pub enum AcpAction { Send { text:
  String, images: Vec<ImageBlock> }, Interrupt }` (later tasks add variants).
- Lifecycle: `Initializing → Opening → Ready(SessionId) | Failed`. The `initialize` response → `session/load` when
  `resume` is Some and `agentCapabilities.loadSession`, else `session/new`; a failed load → `session/new` +
  `Notice(exact copy)`. `Send` before Ready is held; the open response writes the held `session/prompt`s in order.
- `scripts/check-file-size.sh [base]` (default base `master`): for `.rs` files under `src/` and `crates/` vs `git
  merge-base HEAD base`: an **added** file over 800 lines → `FAIL`, over 400 → `WARN`; a **modified** file whose net
  growth exceeds 50 lines → `FAIL`; exit 1 on any FAIL.

- [ ] **Step 1:** Workspace + crate skeleton: root `[workspace] members = ["crates/*"]` (the root package stays the
  default member, so `cargo build` / `cargo test --bin fuxx` are unchanged), the crate's `Cargo.toml` with `[lints]`
  and the Task 0 versions; `lib.rs` re-exports only the door. Run `cargo build`, then the release bundle script once
  — both still produce the one `fuxx` binary / `fuxx.app`.
- [ ] **Step 2: Write the failing tests** in `crates/fuxx-acp/tests/lifecycle.rs` (Task 0 fixtures; `insta` snapshots
  of `Output` where noted):
  - `hello_is_initialize_with_fuxx_capabilities` (snapshot).
  - `unknown_request_gets_method_not_found` — `on_line(r#"{"jsonrpc":"2.0","id":7,"method":"x/unknown","params":{}}"#)`
    → no events, one line with `"id":7` and `"code":-32601`.
  - `fresh_start_opens_session_new_with_cwd_and_no_mcp`, `resume_uses_session_load_when_offered`,
    `resume_without_load_capability_starts_new_with_notice`, `failed_load_falls_back_to_new_with_notice` (exact copy).
  - `send_before_ready_is_held_then_prompted_once`.
  - `agy_plain_turn_fixture`, `claude_plain_turn_fixture` — the fixture through `on_line` → snapshot of events
    (`TextDelta`s with one message id, `MessageDone`, `TurnDone { stop: EndTurn }`).
  - `cancelled_turn_is_turn_done_cancelled_not_error`; `rpc_error_on_prompt_is_turn_failed`.
  - `interrupt_is_session_cancel_notification` — one line, no `id`, carrying the session id.
  - `src/wire/rpc.rs`'s sibling `tests.rs`, with `proptest`: any `RpcId` (number or string) round-trips through a
    request and its response unchanged; `parse` never panics on arbitrary strings.
- [ ] **Step 3:** Run `cargo test -p fuxx-acp` — FAIL.
- [ ] **Step 4:** Implement `ids`, `error`, `wire/rpc` (framing, id counter), `wire/types` (the typed messages used so
  far), `session/{client,lifecycle}`, `event`. Images go as `image` blocks only when `promptCapabilities.image`.
- [ ] **Step 5:** Write `scripts/check-file-size.sh`; check it with an 801-line scratch file (FAIL), then remove it.
- [ ] **Step 6:** `cargo insta review` (accept the reviewed snapshots); the per-task gate — PASS.
- [ ] **Step 7:** Tick note 95; commit `M11av Task 1: fuxx-acp crate — JSON-RPC, lifecycle, turns`.

### Task 2: The crate — updates and permissions

**Files:** Create `crates/fuxx-acp/src/session/{updates,permissions}.rs`, `crates/fuxx-acp/tests/updates.rs`.
Modify `event.rs`, `wire/types.rs`, `session/client.rs`.

**Interfaces (produces),** added to `AcpEvent` / `AcpAction`:
- `ToolStarted(ToolCall)`, `ToolUpdated(ToolCall)`, `ToolFinished { id: ToolCallId, ok: bool, output: Option<String> }`;
  `pub struct ToolCall { id: ToolCallId, title: String, kind: ToolKind, content: Vec<ToolContent>, locations:
  Vec<PathBuf>, raw_input: Option<String> }`; `pub enum ToolContent { Text(String), Diff { path: PathBuf, old:
  Option<String>, new: String }, Terminal(TerminalId) }`; `ToolKind` = ACP's kinds plus `Other(String)`.
- `Plan(Vec<PlanEntry>)` (`PlanEntry { text, state: PlanState::{Pending, Active, Done} }`), `Mode(String)`,
  `Catalog { modes: Vec<ModeInfo>, current_mode: Option<String>, models: Vec<ModelOption>, commands:
  Vec<CommandInfo> }` (sent whole whenever any part changes), `Usage { used: u64, size: u64, cost: Option<Cost> }`,
  `Suggestion(String)` (first suggestion's text; an empty list sends nothing), `PastUser(String)` (load replay).
- `Permission(PermissionAsk)`, `PermissionAsk { ask: RpcId, call: ToolCall, always_label: Option<String> }`; actions
  `Allow { ask: RpcId }`, `AlwaysAllow { ask }`, `Deny { ask }` → the `allow_once` / `allow_always` / `reject_once`
  option ids; `Interrupt` also answers every open ask `{outcome: "cancelled"}`.
- `SetMode(String)` → `session/set_mode`; `SetConfig { option: String, value: String }` → the config-option request
  Task 0 recorded.

- [ ] **Step 1: Write the failing tests** (`tests/updates.rs`, fixtures + snapshots): `tool_call_diff_fixture`
  (snapshot), `tool_call_update_completed_and_failed`, `terminal_content_is_terminal_id`, `plan_states_map`,
  `mode_update_and_catalog_from_session_new`, `commands_update_keeps_models`, `set_mode_and_config_requests`,
  `usage_update_keeps_tokens_and_cost` (53000 / 200000, cost USD 0.045), `suggestions_first_wins_empty_list_none`,
  `permission_fixture_card_and_buttons` (Allow / AlwaysAllow / Deny → each `optionId`), `interrupt_cancels_open_asks`,
  `load_replay_gives_past_user_messages`.
- [ ] **Step 2:** Run — FAIL. **Step 3:** Implement `updates.rs`, `permissions.rs`, the types.
- [ ] **Step 4:** Gate — PASS. **Step 5:** Tick note 95; commit `M11av Task 2: fuxx-acp — updates, permissions`.

### Task 3: The app adapter and wiring — providers, setting, tabs, restore, install check

**Files:** Create `src/providers/acp/{mod.rs, agents.rs, adapter.rs, tests.rs}`, `crates/fuxx-acp/src/profiles/
{claude,agy}.rs`. Modify `Cargo.toml` (`fuxx-acp` path dependency), `src/providers/mod.rs`, `src/presets.rs`,
`src/prefs.rs`, `src/preferences.rs`, `src/workspace_agent.rs`, `src/new_tab_menu.rs`, `src/agent_tab.rs`, the saved
agent-tab record (`grep -rn provider_name src`). Each existing file ≤ 50 lines net **across the whole milestone** —
`agent_tab.rs` is touched again in Task 4, so its logic lives in `src/providers/acp/` and the tab only calls in.

**Interfaces (produces):**
- `src/providers/protocol.rs` (new, re-exported by `providers/mod.rs`): `pub enum Protocol { #[default] Stream, Acp }`
  (`Serialize, Deserialize`, `parse`, `as_str`) and `resolve` below — kept out of `providers/mod.rs` for its 50-line budget. `providers/mod.rs`:
  `Translator::take_lines(&mut self) -> Vec<String>` (default empty; the tab writes them after each decode);
  `Provider::protocol(&self) -> Protocol` (default `Stream`); `Provider::translator_for(&self, start: &Start) ->
  Box<dyn Translator>` (default `self.translator()`; the tab calls it where it calls `translator()` today);
  `pub fn resolve(name: &str, protocol: Protocol) -> Option<&'static dyn Provider>` (`Stream` → `by_name`; `Acp` →
  `acp::by_name`); `Event::Host(fuxx_acp::HostRequest)`, `Action::HostReply(fuxx_acp::HostReply)` (types finished in
  Task 4; the stream translators ignore them); one new `ToolDetail::Terminal(String)`.
- `providers/acp/adapter.rs`: `pub(super) struct AcpTranslator { client: AcpClient, lines: Vec<String> }` implementing
  `Translator` (`hello` → `client.hello()`; `decode` → `client.on_line`, events mapped, lines kept for `take_lines`;
  the overlong marker → `Event::Error(exact copy)`); `fn to_events(e: AcpEvent) -> Vec<Event>`; `fn to_action(a:
  &Action) -> Option<AcpAction>`. Ids become `String` here, at the edge. `Usage` → `context_pct = round(used * 100 /
  size)`, `cost_usd` only for USD; `ToolContent::Diff` → `ToolDetail::Diff` + `writes` + `texts`;
  `ToolContent::Terminal` → `ToolDetail::Terminal(id)`; `Plan` → `Todo`; `Permission` → `Event::Permission { id:
  ask, tool: kind, what: title, detail: raw_input, always: always_label, about: None, by: None, plan: None }`.
- `providers/acp/agents.rs`: `pub(super) static ACP_CLAUDE`, `ACP_AGY: AcpProvider` — the stream provider's look
  (name `"claude"` / `"agy"`, badge, logo, label) with the ACP mode ids from note 95, plus the crate profile.
  `AcpProvider` implements `Provider` (`protocol()` = `Acp`; `applies` = `Live` for model, effort and mode).
- `prefs.rs`: `pub fn agent_protocol(entries: &[Entry], agent: &str) -> (Protocol, Option<String>)`,
  `pub fn agent_protocol_values(p: Protocol) -> Vec<String>` (nothing for `Stream`, `["acp"]` for `Acp`).
- `presets::provider_for(preset, protocol: Protocol)`; callers pass `agent_protocol(.., &preset.name)`. The saved
  agent tab gains `protocol: Protocol` (`#[serde(default)]`); restore resolves with the saved one.
- Crate profiles: `command` — agy `["agy", "acp", …extra]`, Claude the adapter's binary (Task 0); `install_command`
  — agy as `presets::install_command("agy")`, Claude the adapter's (Task 0). Before spawning an ACP agent the tab
  checks `program()` is on the login `PATH`; if not, the start error with the exact copy.

- [ ] **Step 1: Write the failing tests** (`src/providers/acp/tests.rs` and beside the touched code):
  `protocol_parses_stream_acp_any_case`, `agent_protocol_defaults_to_stream_and_warns_on_bad_value`,
  `agent_protocol_values_write_nothing_for_stream`, `resolve_stream_is_todays_provider_and_acp_is_the_profile`
  (`resolve("claude", Acp).unwrap().protocol() == Acp`; `resolve("codex", Acp)` is None), `adapter_maps_plain_turn`,
  `adapter_maps_usage_to_pct_and_usd`, `adapter_maps_permission_to_card`, `overlong_marker_is_the_exact_error_row`,
  `saved_agent_tab_without_protocol_reads_as_stream`, `saved_agent_tab_keeps_acp_after_setting_changes`,
  `missing_program_gives_install_message`, `tab_writes_take_lines_after_decode` (scene tab: the `session/new` answer
  puts the held `session/prompt` in `written`).
- [ ] **Step 2:** Run — FAIL. **Step 3:** Implement. Preferences, on the page with "Prompt suggestions": switches
  **"Claude over ACP"** and **"Antigravity over ACP"**, line "Applies to new agent tabs." (AI's copy).
- [ ] **Step 4:** Gate — PASS. By hand: `agent-protocol.agy = acp`, open an agy tab, send, see the reply; the same for
  Claude. Write what was seen in note 95.
- [ ] **Step 5:** Tick note 95; commit `M11av Task 3: ACP adapter and wiring`.

### Task 4: The full client — files and terminals through fuxx

**Files:** Create `crates/fuxx-acp/src/host/{mod,requests,text}.rs`, `crates/fuxx-acp/tests/host.rs`,
`src/providers/acp/host/{mod,files,terminals}.rs`, `src/providers/acp/components/terminal_row.rs`. Modify
`crates/fuxx-acp/src/{event.rs, session/client.rs}`, `src/providers/acp/adapter.rs`, `src/agent_tab.rs` (own an
`AgentHost`, hand it `Event::Host`, `end_all` in `end_process` and on close, feed writes to M11af's authorship as
`ToolStarted.writes` is fed), `src/agent_rows.rs` (draw `ToolDetail::Terminal` with the component), the split-open
path `open-links-in = split` uses.

**Interfaces (produces):**
- Crate: `pub struct HostRequest { pub call: RpcId, pub what: HostCall }`; `pub enum HostCall { ReadFile { path:
  PathBuf, line: Option<u32>, limit: Option<u32> }, WriteFile { path: PathBuf, content: String }, TerminalCreate {
  command: String, args: Vec<String>, env: Vec<(String, String)>, cwd: Option<PathBuf>, output_limit: Option<u64> },
  TerminalOutput(TerminalId), TerminalWait(TerminalId), TerminalKill(TerminalId), TerminalRelease(TerminalId) }`;
  `pub struct HostReply { pub call: RpcId, pub result: Result<HostAnswer, AcpError> }`; `pub enum HostAnswer {
  Text(String), Done, Created(TerminalId), Output { output: String, truncated: bool, exit: Option<ExitStatus> },
  Exited(ExitStatus) }`; `pub struct ExitStatus { pub code: Option<u32>, pub signal: Option<String> }`.
  `AcpEvent::Host(HostRequest)`; `AcpAction::HostReply(HostReply)`. A relative path → `AcpError::RelativePath`
  answered inside `on_line`, no event.
- Crate pure helpers (`host/text.rs`): `pub fn clip_output(text: &str, limit: Option<u64>) -> (String, bool)` (keeps the
  end within `limit` bytes, cut forward to a char boundary); `pub fn read_slice(text: &str, line: Option<u32>, limit:
  Option<u32>) -> String` (1-based `line`).
- App `host/mod.rs`: `pub(crate) struct AgentHost`; `pub(crate) fn handle(&mut self, req: HostRequest, cx) ->
  Task<HostReply>`; `pub(crate) fn view(&self, id: &str) -> Option<Entity<TerminalView>>`; `pub(crate) fn
  end_all(&mut self)`. `files.rs`: `pub(super) fn read(path, line, limit) -> Result<String, AcpError>`,
  `pub(super) fn write_atomic(path, content) -> Result<(), AcpError>` (temp file in the same folder + rename, parents
  created); both run via `cx.background_spawn`. `terminals.rs`: `pub(super) trait Terminals` (the test seam: `spawn`,
  `output`, `exit`, `kill`), the real one over `TerminalView::spawn(cx, Some(argv), cwd, None, &env)`, a fake in tests.
  Hosted views are view-only (no typing, no ⌃C); a released terminal keeps its output until the tab closes;
  `end_all` kills, never just drops.
- `components/terminal_row.rs`: the row for `ToolDetail::Terminal(id)` — the command and `tail_text(3)` live while it
  runs, then "exit <code>" (or the signal); a click opens `host.view(id)` as a split on the right.

- [ ] **Step 1: Write the failing tests:** crate `tests/host.rs` — `fs_and_terminal_requests_become_host_events` (all
  seven), `relative_path_is_refused_with_invalid_params`, `host_reply_encodes_result_and_error` (`Created` →
  `{"terminalId"}`, `Output` → `{"output","truncated","exitStatus"}`, an error → its `AcpError::code`); `host/text.rs`'s
  sibling tests — `clip_output("héllo wörld", Some(6)) == ("wörld".into(), true)`, `Some(5)` → `("örld", true)`,
  `None` → `(whole, false)`, `read_slice("a\nb\nc\nd", Some(2), Some(2)) == "b\nc"`, and `proptest`: `clip_output`'s
  result is valid UTF-8, ≤ limit bytes and a suffix of the input. App `host` sibling tests —
  `write_atomic_creates_parents_and_replaces`, `write_into_a_directory_errs`, `read_non_utf8_errs_with_message`,
  `process_end_kills_terminals_and_closes_permission_card` (fake `Terminals`), `tab_close_kills_hosted_terminals`.
- [ ] **Step 2:** Run — FAIL. **Step 3:** Implement, reusing `TerminalView::spawn`, the split-open path and M11af's
  authorship entry (no copies).
- [ ] **Step 4:** Gate — PASS. By hand (each GO agent): a turn that runs `ls` and edits a file — live lines in the
  row, the pane opens, the file view marks the lines as the agent's. Note it in 95.
- [ ] **Step 5:** Tick note 95; commit `M11av Task 4: full ACP client — files and terminals`.

### Task 5: Claude's extras (dropped if Task 0 said NO-GO for Claude)

**Files:** Modify `crates/fuxx-acp/src/profiles/{mod,claude}.rs`, `event.rs`, `session/client.rs`,
`src/providers/acp/{adapter,agents}.rs`. Create `crates/fuxx-acp/tests/extras_claude.rs`.

**Interfaces (produces):** on `AcpProfile`, each with a do-nothing default — `fn extra_update(&self, update:
&wire::SessionUpdateRaw, state: &mut ExtraState) -> Option<Vec<AcpEvent>>` (Some replaces the generic mapping), `fn
extra_request(&self, method: &str, params: &wire::RawParams) -> Option<Vec<AcpEvent>>`, `fn encode_extra(&self,
action: &AcpAction, out: &mut wire::Outgoing, session: &SessionId) -> Option<Vec<String>>`, and `fn abilities(&self)
-> Abilities` (what `relays_to_subagents`, `branching`, `questions_by_message`, `cancels_queued`, … answer; default
none, forwarded by `AcpProvider`). `SessionUpdateRaw` / `RawParams` are `wire/` types that keep `_meta` and unknown
fields — raw JSON only inside `wire/` and `profiles/`. New `AcpEvent` / `AcpAction` variants mirror, field for field,
the app events of each closed row (e.g. `SubagentStarted { lane, kind, prompt }`, `Question { .. }`,
`ShellStarted { .. }`, `StopSubagent { lane }`); the adapter maps them one to one. Claude's readers: exactly the
note-95 rows whose "extra" names a field or method seen in Task 0; "none seen" rows stay gaps (hidden).

- [ ] **Step 1: Write the failing tests:** `acp_claude_<row>_from_fixture` per closed row (snapshots; e.g. the subagent
  fixture → `SubagentStarted` … `SubagentEnded` for one lane id its children carry as `parent`), plus
  `generic_profile_ignores_claude_meta` (same fixture, a profile with no extras → only generic events).
- [ ] **Step 2:** Run — FAIL. **Step 3:** Implement. **Step 4:** Gate — PASS; fill the checklist's "ACP in fuxx"
  column for Claude. **Step 5:** Commit `M11av Task 5: Claude over ACP — extras`.

### Task 6: agy's extras (dropped if Task 0 said NO-GO for agy)

**Files:** Modify `crates/fuxx-acp/src/profiles/agy.rs` (+ `event.rs` / adapter for any new row). Create
`crates/fuxx-acp/tests/extras_agy.rs`.

- [ ] **Step 1: Write the failing tests:** `acp_agy_<row>_from_fixture` per closed row of agy's checklist (its
  questions answered through ACP when the fixture shows agy waiting, else by message as today; subagents; usage),
  plus `generic_profile_ignores_agy_meta`.
- [ ] **Step 2:** Run — FAIL. **Step 3:** Implement. **Step 4:** Gate — PASS; fill agy's column. **Step 5:** Commit
  `M11av Task 6: agy over ACP — extras`.

### Milestone end (not a task)

- [ ] Scenes in `src/ui_shots/acp.rs`: `acp-terminal-row` (running, exited), `acp-terminal-split`,
  `prefs-agent-protocol`, `acp-resume-notice`, `acp-install-missing`; the full `scripts/ui-shots.sh`.
- [ ] `cargo machete`; one whole-branch review on the most capable model (spec, this plan, note 50's architecture
  rules, the diff); one fix wave; full ui-shots again.
- [ ] Docs: note 95 "as built" + your on-screen checklist; Roadmap (M11av 🟨 built); `STRUCTURE.md` (the workspace and
  new folders); [[20 - Architecture Overview]], [[11 - Features]], [[30 - Tech Stack]]; Progress Log.
  `scripts/prune-target.sh` after the gates.
- [ ] Not here: switching an agent's default to ACP — it waits for your approval of its checklist.
