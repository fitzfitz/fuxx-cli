# M11ax — More agents over ACP (Codex, opencode, Gemini, any ACP agent) — Design and Plan

> **For agentic workers:** design approved 2026-12-04 ("Approve"), then changed the same day (below). REQUIRED
> SUB-SKILL: superpowers:executing-plans (milestone mode: the session builds every task, test-first; per-task gate; the
> full `scripts/ui-shots.sh`, one whole-branch review on the most capable model and one fix wave at the end).
> Branch `m11ax-more-agents` off master. Steps use `- [ ]`.

**Your words:** "can you setup also for codex and opencode and any others because we are now using ACP, so the setup
would be pretty smooth and easy, right?" → "yes, go in that order" (toggle → M11ax → M11aw) → approving the design:
"make sure "ACP" stays in code only, never introduce it in client side. This is our secret sauce" → the name on screen:
**"Native"** → after seeing how Orca runs Codex without an add-on: **"yes, use codex app-server and install them"**.

**Changes of 2026-12-04 (after the approval):**
1. **No "ACP" on screen or in anything a user types or reads** — Preferences, notices, errors, settings words, the
   scripting API, provider ids it reports. The ACP side is called **Native** ("Agents: Terminal Agentic | Native",
   `agent-protocol = native`, `protocol: "native"`, ids `claude+native`); old `acp` words and `+acp` ids still read.
   Added agents use **`custom-agent = <name>: <command …>`** (not `acp-agent`). Code names (`fuxx_acp`, `AcpProvider`)
   stay. Package names in install lines can't change (`claude-agent-acp`) — noted to you, not hidden.
2. **Codex through `codex app-server`**, the JSON-RPC mode built into the Codex CLI (as Orca does), **not** the
   `codex-acp` add-on: anyone with Codex installed needs nothing more. A new GPUI-free, sans-IO crate
   `crates/fuxx-codex` speaks it and gives out the same events `fuxx_acp` does, so the app's agent-tab code is shared.

## Design

### Why
fuxx's ACP client (M11av) can show any ACP agent. Codex and opencode run only as plain terminal tabs today, and Gemini
isn't offered. Over ACP each becomes a full agent tab (chat, permissions, questions, menus, lanes) with one small
profile per agent instead of a translator.

### Goals
1. **Codex, opencode and Gemini as ACP agent tabs.** Facts from research 2026-12-04 (Task 0 confirms):
   - **Codex:** `codex app-server` (JSON-RPC over stdio, built into the Codex CLI: npm `@openai/codex` or brew
     `codex`). `initialize` → `thread/start` / `thread/resume` → `turn/start`, `turn/interrupt`; notifications
     `item/started`, `item/agentMessage/delta`, `item/completed`, `turn/completed`, `turn/plan/updated`,
     `thread/tokenUsage/updated`; the agent asks by server requests (command and file-change approvals); `model/list`;
     its login is the Codex CLI's own (`codex login`). Task 0 takes the exact shapes from the installed binary
     (`codex app-server generate-json-schema`) and recordings.
   - **opencode:** `opencode acp` (brew `opencode` or the curl installer). Login method `opencode-login` with terminal
     auth (`opencode acp --login`); `loadSession`, config options, form questions, child sessions in
     `_meta "opencode/child-session-updates"`.
   - **Gemini:** `gemini --acp` (older builds `--experimental-acp`; brew `gemini-cli` or npm `@google/gemini-cli`).
     `authMethods` oauth-personal / gemini-api-key / vertex-ai; no terminal login; `loadSession`, modes, models
     (`unstable_setSessionModel`).
2. **Any ACP agent you add by its command:** a settings line `custom-agent = <name>: <command …>` (the `agent-preset`
   shape) adds a preset that opens as an ACP agent tab with the generic profile (no extras), in the new-tab menu like
   the built-ins.
3. **The Agents toggle (Terminal Agentic | Native)** decides Claude and agy, which have both forms. Codex, opencode,
   Gemini and added agents have only the ACP form. **AI's call:** they always open as ACP agent tabs; their preset's
   menu keeps **"Run in terminal"** (today's plain terminal tab) so nothing is lost on either toggle setting.
4. **The M11av quality bar:** each agent recorded in Task 0 (fixtures, public example paths, scrubbed), a parity line
   per agent in the note, gaps hidden and never broken.

### Non-goals
- Accounts and logging in from fuxx (M11aw). Until then a missing login shows each profile's `login_hint`: Codex
  "Codex isn't logged in: run `codex login` in a terminal"; Gemini "Gemini isn't logged in: run `gemini` in a terminal
  and sign in"; opencode "opencode isn't logged in: run `opencode auth login` in a terminal".
- Per-agent usage strips or rate limits for the new agents (their `usage_update` shows context use and cost).
- Rewind/Fork, background shells, relays for the new agents; files and terminals through fuxx (still deferred).

### Anti-goals
- Any change to Claude/agy behaviour or their tests. Agent names in generic code (only in
  `crates/fuxx-acp/src/profiles/<agent>.rs` and `src/providers/acp/agents.rs`).

### Approaches
- **A. One `AcpProvider` for all, with its own look when it has no stream twin (chosen, AI's call).** M11av's
  `AcpProvider` takes its look from a stream twin; the twin becomes optional
  (`Look::Twin(&dyn Provider)` | `Look::Own(ProviderInfo)`), so every ACP agent uses the same provider code.
- **B. A separate provider type per twin-less agent.** Duplicates the Provider answers; rejected (no copies).

### Calls left to the builder
- File splits inside the layout; the classic view (`classic_argv`) per agent where its CLI resumes a session (Task 0
  finds the command; none → the classic-view item is hidden for that agent).

## Global constraints
- Per-task gate: `cargo test --bin fuxx`, `cargo test -p fuxx-acp`, both clippy runs, `cargo clippy -p fuxx-acp
  --all-targets -- -D warnings`, `cargo fmt --all --check`, `scripts/check-file-size.sh`; architecture rules (note 50).
- Fixtures scrubbed by `scripts/record-agent-fixture.py --scrub-file`; grep for private names before every push.
- No new crate unless Task 0 shows a need (then [[30 - Tech Stack]]).

## Tasks

### Task 0: Install, record, decide — then stop for the user
- [x] Installed with your OK (2026-12-04) from npm: `npm i -g @openai/codex opencode-ai @google/gemini-cli` (Codex
  0.174.0, opencode 1.19.6, Gemini 0.72.0; brew was building llvm from source, stopped). All three modes present
  (`codex app-server`, `opencode acp`, `gemini --acp`).
- [ ] You log each in once (`codex login`, `opencode auth login`, `gemini`).
- [ ] Codex: `codex app-server generate-json-schema --out <scratch>` (the installed version's shapes; keep only what
  fuxx reads as a fixture). Record with a small probe (extend `scripts/acp-probe.py` with a `--codex` dialect, no new
  script): initialize, a plain turn, a command approval (accept/decline), a file-change approval, a plan update,
  `model/list`, interrupt, `thread/resume`, a not-logged-in start (scratch `CODEX_HOME`). opencode (`opencode acp`;
  check it still exists in the installed version — Orca reads `opencode serve` for opencode 2) and Gemini
  (`gemini --acp`, or `--experimental-acp`): as before — initialize (`authMethods`, capabilities), a plain turn, a
  permission, a question, a mode change, a model change, a subagent (opencode), cancel, `session/load`, not logged in
  (scratch `GEMINI_CLI_HOME`, `XDG_DATA_HOME`+`XDG_STATE_HOME`). Fixtures `crates/fuxx-codex/tests/fixtures/codex-*.jsonl`
  and `crates/fuxx-acp/tests/fixtures/acp-{opencode,gemini}-*.jsonl`, scrubbed.
- [ ] Note **96 - Milestone 11ax - More Agents** (no "ACP" in its title — it is public): parity per agent, mode ids,
  config categories, each CLI's resume command, GO / NO-GO per agent. Roadmap: M11ax current. Commit; **stop and
  report** (a NO-GO agent drops out).

### Task 1: "Native" on screen — no "ACP" anywhere a user sees or types
- **Files:** `src/providers/protocol.rs` (label "Native", value `native`; `acp` still reads; the id ending `+native`,
  `+acp` still reads), `src/preferences.rs` (search words), `src/workspace_api.rs` (`protocol: "native"`, ids as
  `+native`), `crates/fuxx-acp/src/error.rs` (the version error's words), the restore file (writes `+native`).
- [ ] Failing tests: `the_toggle_reads_native_and_the_old_acp`, `an_old_acp_tab_id_restores_as_native`,
  `the_scripting_api_says_native`, `no_user_text_says_acp` (walks every `Protocol` label/value, warning, notice and
  error text the app builds and asserts none contains "acp", any case). Implement; gate; commit `M11ax Task 1: the
  Native name`.

### Task 2: The crate — opencode, Gemini and the generic profile
- **Files:** `crates/fuxx-acp/src/profiles/{opencode,gemini,generic}.rs`, `profiles/mod.rs`,
  `crates/fuxx-acp/tests/agents.rs`.
- **Interfaces:** `opencode::PROFILE` (`["opencode","acp"]`), `gemini::PROFILE` (`["gemini","--acp"]` or Task 0's
  flag), `generic::Generic { command: Vec<String> }` with `new(command)` (the app leaks one per added agent to
  `'static`). opencode's `tool_lane` reads `_meta "opencode/child-session-updates"` if Task 0 shows the child id there.
- [ ] Failing tests: `<agent>_plain_turn_fixture` (snapshots), `<agent>_login_needed_says_how` (Task 0's auth error →
  the exact hint), `<agent>_catalog_has_models_and_modes`, `the_generic_profile_runs_its_command`. Implement; gate;
  commit `M11ax Task 2: profiles for opencode, Gemini and added agents`.

### Task 3: `crates/fuxx-codex` — Codex's app-server, sans-IO
- **Files:** `crates/fuxx-codex/` (`lib.rs` the one door; `wire/` the JSON-RPC shapes Task 0 recorded; `session/`
  the state machine; tests in `tests/` with `insta`), workspace `Cargo.toml`, [[30 - Tech Stack]] (one line: an
  in-repo crate, no new dependency beyond what `fuxx-acp` uses).
- **Interfaces:** `CodexClient::new(opts)`, `on_line(&str) -> Output`, `act(AcpAction) -> Output` — the **same**
  `fuxx_acp::{AcpAction, AcpEvent, Output}` types, so the app's translator takes either client. Mapping: agent
  message deltas → message text; reasoning → thinking; command/file-change/MCP items → tool calls (kind, title,
  diff, output); approval requests → `PermissionAsk` (accept / accept for the session / decline); `turn/plan/updated`
  → plan; `thread/tokenUsage/updated` → usage; `model/list` → the model menu; approval policy → the mode menu;
  `turn/completed` → stop reason; a login error → `login_hint` "Codex isn't logged in: run `codex login` in a
  terminal". Anything unrecorded is dropped, never guessed.
- [ ] Failing tests: `codex_plain_turn_fixture`, `codex_command_approval_round_trip`, `codex_file_change_is_a_diff`,
  `codex_plan_updates`, `codex_models_and_modes`, `codex_interrupt_stops_the_turn`, `codex_resume_reopens_the_thread`,
  `codex_login_needed_says_how`, `an_unknown_notification_is_ignored`. Implement; gate (+ `cargo test -p fuxx-codex`,
  `cargo clippy -p fuxx-codex --all-targets -- -D warnings`); commit `M11ax Task 3: the Codex client crate`.

### Task 4: The app — providers without a twin, presets, the toggle, added agents
- **Files:** `src/providers/acp/{provider.rs, agents.rs, adapter.rs}` (the adapter takes either client through one
  small trait), `src/presets.rs` (Gemini built-in preset and install line; `custom-agent` lines),
  `src/appearance.rs` (parse `custom-agent`), `src/workspace_agent.rs` (`launch_plan_for`, `new_agent_kind`: Codex,
  opencode, Gemini and added agents open as agent tabs; Claude/agy follow the toggle), `src/new_tab_menu.rs` ("Run in
  terminal" for those presets), `src/welcome_items.rs` (install lines), `src/providers/acp/tests/agents.rs`.
- **Interfaces:** `enum Look { Twin(&'static dyn Provider), Own(ProviderInfo) }`; `AcpProvider::new(look, client,
  modes, install)` where `client` is the ACP profile or Codex; `agents::by_name` covers `codex`, `opencode`, `gemini`
  and added agents (`agents::add(name, command)` registers a leaked generic provider when settings load); looks:
  "Codex"/"CX", "opencode"/"OC", "Gemini"/"GM", letters unless logo assets exist.
- [ ] Failing tests: `codex_opencode_gemini_resolve_as_native_providers`, `an_added_agent_line_makes_a_preset_and_provider`
  (`custom-agent = kimi: kimi acp` → preset `kimi`, `by_name("kimi+native")` runs `["kimi","acp"]`),
  `a_bad_custom_agent_line_warns`, `native_only_presets_open_agent_tabs_whatever_the_toggle`,
  `claude_and_agy_follow_the_toggle`, `the_welcome_card_offers_the_install_lines`,
  `a_missing_codex_says_how_to_install_it` ("npm install -g @openai/codex"). Implement; gate; extend
  `real_turn_over_acp` to the GO agents (Codex through its client) and run it; commit `M11ax Task 4: Codex, opencode,
  Gemini and added agents as agent tabs`.

### Task 5: Each agent's extras that Task 0 showed (only those)
- opencode's child-session `_meta` as lanes; Gemini's model menu via `unstable_setSessionModel` if its config options
  carry no models; Codex's collab/subagent items as lanes if recorded. One test per closed gap
  (`<agent>_<row>_from_fixture`); "none seen" stays a gap in note 96. Commit.

### Milestone end
- [ ] Scenes `src/ui_shots/native_agents.rs`: `codex-turn`, `opencode-turn`, `gemini-turn`, `welcome-agents`; full
  `scripts/ui-shots.sh`; one whole-branch review (most capable model); one fix wave; a last grep of every user-facing
  string and the public vault notes this milestone wrote for "ACP"; note 96 "as built" with an on-screen checklist;
  Roadmap, Features, Scope (the "Out" line about other providers), Progress Log, `STRUCTURE.md`.
