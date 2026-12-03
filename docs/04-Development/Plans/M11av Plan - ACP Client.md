# M11av ACP Client Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (this repo's build mode: the session
> builds every task itself; no screenshot scenes per task; the full `scripts/ui-shots.sh`, one whole-branch review on
> the most capable model, one fix wave and the full screenshots again only at the end). Steps use checkbox (`- [ ]`).

**Goal:** One generic ACP client in fuxx that shows the whole conversation (permissions, plan, questions, subagents,
modes, models, usage) — with Claude (through `claude-agent-acp`) and agy (through `agy acp`) able to run on it side by
side with today's stream-json paths, chosen per agent, default unchanged.

**Revised 2026-12-03 after Task 0** (your call: "go with A"): neither agent uses client terminals or file writes, so
the full-client host (the old Task 4) moves to the round that adds Codex, Gemini and opencode, and fuxx does **not**
advertise `fs` or `terminal`. The drafts both agents do use (questions as `elicitation/create`, subagents, plan
updates) are generic ACP and form the new Task 4; Tasks 5 and 6 keep only each agent's own extras. Wire types are
fuxx's own serde structs (Task 1 ruling: the schema crate lacks these drafts and is strict where the agents aren't).

**Architecture:** The first crate of a Cargo workspace (same repo, one `fuxx` binary): `crates/fuxx-acp`, a GPUI-free,
**sans-IO** ACP client — agent lines in; typed `AcpEvent`s and lines to write out. JSON-RPC is
hand-written over fuxx's existing line-based `agent_process`. In the app, a thin subfeature `src/providers/acp/` adapts
it to today's `Provider` / `Translator` and `Event` language.
Each agent's quirks and extras live in a crate profile (`crates/fuxx-acp/src/profiles/{claude,agy}.rs`);
`src/providers/claude.rs` and `src/providers/agy.rs` are not touched.

**Tech Stack:** Rust, GPUI (pinned rev, unchanged), `serde` / `serde_json`, `thiserror` (crate errors), `insta` and
`proptest` (crate dev-dependencies). Versions from Task 0 (note 95).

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
- `initialize` sends `protocolVersion: 1`, `clientCapabilities` = `{"plan": {}, "subagents": {}, "elicitation":
  {"form": {}}, "session": {"promptSuggestions": {}, "notices": {}, "compaction": {}}}` (no `fs`, no `terminal`),
  `clientInfo.name: "fuxx"`, `version` = the app version. `session/new` and `session/load` send `cwd`
  = the tab's folder (absolute) and `mcpServers: []`.
- fuxx trusts the agent's own `session/request_permission`; no extra fuxx prompt. `auth/status_update` and
  `_auth/status_update` (they carry your account email) are dropped: never shown, never logged.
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
  src/lib.rs                       the door: AcpClient, AcpEvent, AcpAction, ids, AcpError
  src/ids.rs  error.rs  event.rs
  src/wire/      rpc.rs, types.rs, drafts.rs   JSON-RPC framing; typed ACP messages; the draft messages
  src/session/   client.rs, lifecycle.rs, updates.rs, permissions.rs, questions.rs, subagents.rs
  src/profiles/  mod.rs (AcpProfile), claude.rs, agy.rs
  tests/         lifecycle.rs, updates.rs, drafts.rs, extras_claude.rs, extras_agy.rs, fixtures/, snapshots/
src/providers/acp/
  mod.rs                           the door: by_name(), the two AcpProviders
  agents.rs                        ProviderInfo + profile for "claude" / "agy"
  adapter.rs                       AcpTranslator: Translator over AcpClient; AcpEvent → Event; Action → AcpAction
  tests.rs
src/ui_shots/acp.rs                the milestone's scenes (not in the 5.7k-line agent_box scenes file)
scripts/acp-probe.py  scripts/check-file-size.sh
```

## Review Focus

1. **A request fuxx doesn't know** (unknown method, or an `_` extension no profile takes) → answered at once with
   `-32601`; the agent never waits forever. (Task 1.)
2. **The agent process dies mid-turn** with a permission card or a question card open → the card closes, the tab
   ends as today's do; nothing waits on an answer that can't be written. (Task 3.)
3. **A question form fuxx can't draw** (an `elicitation/create` whose schema has a field other than a single choice,
   a multiple choice or text, or `mode: "url"`) → answered at once with `{"action": "decline"}` and a notice row "The
   agent asked something fuxx can't show"; the agent never waits forever. (Task 4.)
4. **A message typed before the session is open** → held, sent as the first `session/prompt` once the session
   exists; never dropped, never sent twice. (Task 1.)
5. **A line over `agent_process::MAX_LINE` (8 MB)** arrives as the overlong marker, its id lost → the exact error row
   copy, not silence. (Task 3, where the adapter sees the marker.)

---

### Task 0: Real runs, fixtures, versions, GO / NO-GO — then stop for the user

**Files:** Create `scripts/acp-probe.sh`, `crates/fuxx-acp/tests/fixtures/{agy,claude}-*.jsonl`,
`docs/04-Development/95 - Milestone 11av - ACP Client.md`. Modify `docs/01-Overview/12 - Scope.md`,
`docs/04-Development/40 - Roadmap.md`, `docs/03-Tech-Stack/30 - Tech Stack.md`.

- [x] **Step 1:** Context7 + crates.io: ACP protocol v1 shapes (`initialize`, `session/new|load|prompt|cancel|
  set_mode`, config options, every `session/update` kind, `session/request_permission`, `fs/*`, `terminal/*`); the
  current versions of `thiserror`, `insta`, `proptest`; whether `agent-client-protocol-schema` is types-only (serde,
  no runtime) — if so it may back `wire/types.rs`, else our own structs. Record all in [[30 - Tech Stack]].
- [x] **Step 2:** Verify the Claude adapter's npm package, binary name and install command
  (`github.com/agentclientprotocol/claude-agent-acp`); install it; note its version.
- [x] **Step 3:** `scripts/acp-probe.sh <program> [args…] < script.jsonl` — writes the script's lines to the agent,
  answers `fs/*` and `terminal/*` with canned results, saves the agent's stdout and stderr. Record, from `agy acp`
  (1.5.20) and the Claude adapter, in a scratch repo under a public example path: initialize; a plain turn; a tool
  call needing permission (allow, then deny); a shell command (does it use `terminal/*`?); a file edit (does it use
  `fs/write_text_file`?); a plan; a mode change; a model change; a question; a subagent; cancel mid-turn;
  `session/load`; usage.
- [x] **Step 4:** Note 95: the **parity checklist** per agent (rows: questions, permissions, subagents, plan, modes,
  models and effort, resume, Rewind/Fork, stop, queued messages, images, usage, prompt suggestions, background
  shells, `/` commands, cancel) with "stream-json today" (notes 79/93), "ACP today" (fixtures), and the **extra** that
  could close each gap (`_meta` field or extension method seen) or "none seen"; each agent's mode ids, config option
  ids, auth methods.
- [x] **Step 5:** Scope (ACP client in scope, your words 2026-12-02; Codex/Gemini/opencode next round), Roadmap
  (M11av **current**, ahead of M11as, M11at, M11ad — your reorder 2026-12-02).
- [x] **Step 6:** Commit `docs: M11av Task 0 — ACP runs, fixtures, parity checklists`. **Stop and report to the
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

- [x] **Step 1:** Workspace + crate skeleton: root `[workspace] members = ["crates/*"]` (the root package stays the
  default member, so `cargo build` / `cargo test --bin fuxx` are unchanged), the crate's `Cargo.toml` with `[lints]`
  and the Task 0 versions; `lib.rs` re-exports only the door. Run `cargo build`, then the release bundle script once
  — both still produce the one `fuxx` binary / `fuxx.app`.
- [x] **Step 2: Write the failing tests** in `crates/fuxx-acp/tests/lifecycle.rs` (Task 0 fixtures; `insta` snapshots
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
- [x] **Step 3:** Run `cargo test -p fuxx-acp` — FAIL.
- [x] **Step 4:** Implement `ids`, `error`, `wire/rpc` (framing, id counter), `wire/types` (the typed messages used so
  far), `session/{client,lifecycle}`, `event`. Images go as `image` blocks only when `promptCapabilities.image`.
- [x] **Step 5:** Write `scripts/check-file-size.sh`; check it with an 801-line scratch file (FAIL), then remove it.
- [x] **Step 6:** `cargo insta review` (accept the reviewed snapshots); the per-task gate — PASS.
- [x] **Step 7:** Tick note 95; commit `M11av Task 1: fuxx-acp crate — JSON-RPC, lifecycle, turns`.

### Task 2: The crate — updates and permissions

**Files:** Create `crates/fuxx-acp/src/session/{updates,permissions}.rs`, `crates/fuxx-acp/tests/updates.rs`.
Modify `event.rs`, `wire/types.rs`, `session/client.rs`.

**Interfaces (produces),** added to `AcpEvent` / `AcpAction`:
- `ToolStarted(ToolCall)`, `ToolUpdated(ToolCall)`, `ToolFinished { id: ToolCallId, ok: bool, output: Option<String> }`;
  `pub struct ToolCall { id: ToolCallId, title: String, kind: ToolKind, content: Vec<ToolContent>, locations:
  Vec<PathBuf>, raw_input: Option<String> }`; `pub enum ToolContent { Text(String), Diff { path: PathBuf, old:
  Option<String>, new: String }, Other }`; `ToolKind` = ACP's kinds plus `Other(String)`.
- `Plan(Vec<PlanEntry>)` (`PlanEntry { text, state: PlanState::{Pending, Active, Done} }`), `Mode(String)`,
  `Catalog { modes: Vec<ModeInfo>, current_mode: Option<String>, models: Vec<ModelOption>, commands:
  Vec<CommandInfo> }` (sent whole whenever any part changes), `Usage { used: u64, size: u64, cost: Option<Cost> }`,
  `Suggestion(String)` (first suggestion's text; an empty list sends nothing), `PastUser(String)` (load replay).
- `Permission(PermissionAsk)`, `PermissionAsk { ask: RpcId, call: ToolCall, always_label: Option<String> }`; actions
  `Allow { ask: RpcId }`, `AlwaysAllow { ask }`, `Deny { ask }` → the `allow_once` / `allow_always` / `reject_once`
  option ids; `Interrupt` also answers every open ask `{outcome: "cancelled"}`.
- `SetMode(String)` → `session/set_mode`; `SetConfig { option: String, value: String }` → the config-option request
  Task 0 recorded.

- [x] **Step 1: Write the failing tests** (`tests/updates.rs`, fixtures + snapshots): `tool_call_diff_fixture`
  (snapshot), `tool_call_update_completed_and_failed`, `unknown_content_is_other`, `plan_states_map`,
  `mode_update_and_catalog_from_session_new`, `commands_update_keeps_models`, `set_mode_and_config_requests`,
  `usage_update_keeps_tokens_and_cost` (53000 / 200000, cost USD 0.045), `suggestions_first_wins_empty_list_none`,
  `permission_fixture_card_and_buttons` (Allow / AlwaysAllow / Deny → each `optionId`), `interrupt_cancels_open_asks`,
  `load_replay_gives_past_user_messages`.
- [x] **Step 2:** Run — FAIL. **Step 3:** Implement `updates.rs`, `permissions.rs`, the types.
- [x] **Step 4:** Gate — PASS. **Step 5:** Tick note 95; commit `M11av Task 2: fuxx-acp — updates, permissions`.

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
  `acp::by_name`).
- `providers/acp/adapter.rs`: `pub(super) struct AcpTranslator { client: AcpClient, lines: Vec<String> }` implementing
  `Translator` (`hello` → `client.hello()`; `decode` → `client.on_line`, events mapped, lines kept for `take_lines`;
  the overlong marker → `Event::Error(exact copy)`); `fn to_events(e: AcpEvent) -> Vec<Event>`; `fn to_action(a:
  &Action) -> Option<AcpAction>`. Ids become `String` here, at the edge. `Usage` → `context_pct = round(used * 100 /
  size)`, `cost_usd` only for USD; `ToolContent::Diff` → `ToolDetail::Diff` + `writes` + `texts` (so
  "who wrote this line" is exact from the diffs); `Plan` → `Todo`; `Permission` → `Event::Permission { id:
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

- [x] **Step 1: Write the failing tests** (`src/providers/acp/tests.rs` and beside the touched code):
  `protocol_parses_stream_acp_any_case`, `agent_protocol_defaults_to_stream_and_warns_on_bad_value`,
  `agent_protocol_values_write_nothing_for_stream`, `resolve_stream_is_todays_provider_and_acp_is_the_profile`
  (`resolve("claude", Acp).unwrap().protocol() == Acp`; `resolve("codex", Acp)` is None), `adapter_maps_plain_turn`,
  `adapter_maps_usage_to_pct_and_usd`, `adapter_maps_permission_to_card`, `overlong_marker_is_the_exact_error_row`,
  `saved_agent_tab_without_protocol_reads_as_stream`, `saved_agent_tab_keeps_acp_after_setting_changes`,
  `missing_program_gives_install_message`, `tab_writes_take_lines_after_decode` (scene tab: the `session/new` answer
  puts the held `session/prompt` in `written`).
- [x] **Step 2:** Run — FAIL. **Step 3:** Implement. Preferences, on the page with "Prompt suggestions": switches
  **"Claude over ACP"** and **"Antigravity over ACP"**, line "Applies to new agent tabs." (AI's copy).
- [x] **Step 4:** Gate — PASS. By hand: `agent-protocol.agy = acp`, open an agy tab, send, see the reply; the same for
  Claude. Write what was seen in note 95.
- [x] **Step 5:** Tick note 95; commit `M11av Task 3: ACP adapter and wiring`.

### Task 4: The standard drafts — questions, subagents, plan updates

*(The old Task 4, files and terminals through fuxx, is deferred to the round with Codex, Gemini and opencode — your
call 2026-12-03, "go with A".)*

**Files:** Create `crates/fuxx-acp/src/wire/drafts.rs`, `crates/fuxx-acp/src/session/{questions,subagents}.rs`,
`crates/fuxx-acp/tests/drafts.rs`. Modify `event.rs`, `session/{client,updates}.rs`, `src/providers/acp/adapter.rs`.

**Interfaces (produces),** added to `AcpEvent` / `AcpAction`, each mirroring an app event that exists today:
- Questions: `elicitation/create` with `mode: "form"` → `AcpEvent::Question { ask: RpcId, call: Option<ToolCallId>,
  questions: Vec<FormQuestion> }`, `FormQuestion { key: String, header: String, text: String, options:
  Vec<FormOption>, multi: bool, other: bool }` read from `requestedSchema` (a string `enum` / `oneOf` → single choice;
  an `array` of those → multi; a free `string` property → `other`); `AcpAction::Answer { ask: RpcId, answers:
  Vec<(String, FormValue)> }` → `{"action": "accept", "content": {key: value}}`; `AcpAction::Skip { ask }` →
  `{"action": "decline"}`. Anything else (Review Focus 3) → `decline` at once + `AcpEvent::Notice("The agent asked
  something fuxx can't show")`. Adapter: `Event::Question { id: ask, questions, by: None }` (header, text, options as
  `QOption`, multi); `Action::Answer { id, answers }` → `AcpAction::Answer`; `Action::Deny` on a question → `Skip`.
- Subagents: `subagent_update` → `AcpEvent::SubagentStarted { lane: SessionId, title, kind, cancel: bool }` the first
  time a child id is seen, `SubagentEnded { lane, ok: bool }` when its state goes idle / ended with a stop reason;
  `session_message` Main → child → the child's task text (on `SubagentStarted` if it came first, else
  `SubagentTask { lane, text }`); child → Main → `SubagentReply { lane, text }`. Which lane a tool call belongs to is
  the profile's (Tasks 5 / 6); the generic code leaves `parent` empty. Adapter: `Event::SubagentStarted { id: lane,
  parent: None, label: title, kind, task, model: None, controls: LaneControls { stop: cancel, .. } }`,
  `Event::SubagentEnded { id, end }`.
- Plan updates: `plan_update` with `plan.type: "markdown"` → `AcpEvent::PlanDraft { title, markdown }` (title = the
  first `# ` heading, "Plan:" taken off); a permission whose tool call kind is `switch_mode` while a plan draft is
  known → the adapter fills `Event::Permission.plan`, so today's plan card shows; its `exit-plan-*` options keep their
  labels.
- `notice` updates → `AcpEvent::Notice(text)`; `session_info_update` (a title) → ignored for now (no UI asks for it).

- [x] **Step 1: Write the failing tests** (`tests/drafts.rs`, the Task 0 fixtures `acp-claude-question`,
  `acp-agy-question`, `acp-claude-rich`, snapshots): `claude_question_fixture_is_a_question`,
  `agy_question_fixture_is_a_question` (keys, options, multi as recorded), `answer_encodes_accept_with_content`,
  `skip_encodes_decline`, `url_or_unknown_form_is_declined_with_notice`,
  `claude_subagent_fixture_starts_and_ends_one_lane` (lane = the child session id, title "Count lines in README.md",
  cancel true), `plan_update_is_a_plan_draft`, `switch_mode_permission_carries_the_plan`; app side
  (`src/providers/acp/tests.rs`): `adapter_maps_question_and_answer`, `adapter_maps_subagent_lane`.
- [x] **Step 2:** Run — FAIL. **Step 3:** Implement `wire/drafts.rs`, `session/{questions,subagents}.rs`, the adapter
  mappings.
- [x] **Step 4:** Gate — PASS. By hand (each agent): ask for a multiple-choice question — the card shows, the answer
  reaches the agent; Claude: a subagent shows as a lane. Note it in 95.
- [x] **Step 5:** Tick note 95; commit `M11av Task 4: ACP drafts — questions, subagents, plan updates`.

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
`ShellStarted { .. }`, `StopSubagent { lane }`); the adapter maps them one to one. Claude's readers (note 95): a child's tool calls into
its lane via `_meta.claudeCode.parentToolUseId`; stopping a subagent (the child's `cancel` capability) and relaying
through `session_message`; Rewind (`_session/rewind`, opted into in `initialize`) and Fork (`session/fork`); taking
back a queued message (`promptQueueing`); rate limits from `usage_update._meta["_claude/rateLimit"]`; prompt
suggestions and background shells only if a run shows them. A row Task 5 can't close stays a gap (hidden), written in
note 95.

- [x] **Step 1: Write the failing tests:** `acp_claude_<row>_from_fixture` per closed row (snapshots; e.g. the subagent
  fixture → `SubagentStarted` … `SubagentEnded` for one lane id its children carry as `parent`), plus
  `generic_profile_ignores_claude_meta` (same fixture, a profile with no extras → only generic events).
- [x] **Step 2:** Run — FAIL. **Step 3:** Implement. **Step 4:** Gate — PASS; fill the checklist's "ACP in fuxx"
  column for Claude. **Step 5:** Commit `M11av Task 5: Claude over ACP — extras`.

### Task 6: agy's extras (dropped if Task 0 said NO-GO for agy)

**Files:** Modify `crates/fuxx-acp/src/profiles/agy.rs` (+ `event.rs` / adapter for any new row). Create
`crates/fuxx-acp/tests/extras_agy.rs`.

- [x] **Step 1: Write the failing tests:** `acp_agy_<row>_from_fixture` per closed row of agy's checklist (child
  tool calls grouped into one lane by their `<child>:<call>` id prefix, under the "Run invoke_subagent" call),
  plus `generic_profile_ignores_agy_meta`.
- [x] **Step 2:** Run — FAIL. **Step 3:** Implement. **Step 4:** Gate — PASS; fill agy's column. **Step 5:** Commit
  `M11av Task 6: agy over ACP — extras`.

### Milestone end (not a task)

- [x] (partly: `acp-question-card`, `acp-agy-question-card`, `acp-subagent-lane` built; the other three deferred, note 95) Scenes in `src/ui_shots/acp.rs`: `prefs-agent-protocol`, `acp-question-card`, `acp-subagent-lane`,
  `acp-resume-notice`, `acp-install-missing`; the full `scripts/ui-shots.sh`.
- [x] `cargo machete`; one whole-branch review on the most capable model (spec, this plan, note 50's architecture
  rules, the diff); one fix wave; full ui-shots again.
- [x] Docs: note 95 "as built" + your on-screen checklist; Roadmap (M11av 🟨 built); `STRUCTURE.md` (the workspace and
  new folders); [[20 - Architecture Overview]], [[11 - Features]], [[30 - Tech Stack]]; Progress Log.
  `scripts/prune-target.sh` after the gates.
- [ ] Not here: switching an agent's default to ACP — it waits for your approval of its checklist.
