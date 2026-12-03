# M11ax — More agents over ACP (Codex, opencode, Gemini, any ACP agent) — Design and Plan

> **For agentic workers:** first get the user's approval of the **Design** below (written 2026-12-04 at the end of a
> session; the user asked for it to be planned now and built in the next session). Then REQUIRED SUB-SKILL:
> superpowers:executing-plans (milestone mode: the session builds every task, test-first; per-task gate; the full
> `scripts/ui-shots.sh`, one whole-branch review on the most capable model and one fix wave at the end).
> Branch `m11ax-acp-agents` off master, after the one-toggle chore. Steps use `- [ ]`.

**Your words:** "can you setup also for codex and opencode and any others because we are now using ACP, so the setup
would be pretty smooth and easy, right?" → "yes, go in that order" (toggle → M11ax → M11aw).

## Design

### Why
fuxx's ACP client (M11av) can show any ACP agent. Codex and opencode run only as plain terminal tabs today, and Gemini
isn't offered. Over ACP each becomes a full agent tab (chat, permissions, questions, menus, lanes) with one small
profile per agent instead of a translator.

### Goals
1. **Codex, opencode and Gemini as ACP agent tabs.** Facts from research 2026-12-04 (Task 0 confirms):
   - **Codex:** `codex-acp` (npm `@agentclientprotocol/codex-acp`, bundles Codex; `CODEX_PATH` overrides). ACP
     `authMethods` api-key / chat-gpt; **no terminal login**; answers `auth/status`; session options (model, reasoning
     effort, approval modes), `session/load`, native ACP subagent child sessions, form questions.
   - **opencode:** `opencode acp` (brew `opencode` or the curl installer). Login method `opencode-login` with terminal
     auth (`opencode acp --login`); `loadSession`, config options, form questions, child sessions in
     `_meta "opencode/child-session-updates"`.
   - **Gemini:** `gemini --acp` (older builds `--experimental-acp`; brew `gemini-cli` or npm `@google/gemini-cli`).
     `authMethods` oauth-personal / gemini-api-key / vertex-ai; no terminal login; `loadSession`, modes, models
     (`unstable_setSessionModel`).
2. **Any ACP agent you add by its command:** a settings line `acp-agent = <name>: <command …>` (the `agent-preset`
   shape) adds a preset that opens as an ACP agent tab with the generic profile (no extras), in the new-tab menu like
   the built-ins.
3. **The Agents toggle (Terminal Agentic | ACP)** decides Claude and agy, which have both forms. Codex, opencode,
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
- [ ] Install the three **with the user's OK** (global installs): `npm i -g @agentclientprotocol/codex-acp`,
  `brew install opencode`, `brew install gemini-cli`; the user logs each in once.
- [ ] With `scripts/acp-probe.py` record per agent: initialize (note `authMethods`, capabilities), a plain turn, a
  permission (allow/deny), a question, a mode change, a model change, a subagent (Codex, opencode), cancel,
  `session/load`, and a not-logged-in start (scratch `CODEX_HOME`, `GEMINI_CLI_HOME`, `XDG_DATA_HOME`+`XDG_STATE_HOME`)
  for the auth error's code and words. Fixtures `crates/fuxx-acp/tests/fixtures/acp-{codex,opencode,gemini}-*.jsonl`.
- [ ] Note **96 - Milestone 11ax - More Agents over ACP**: parity per agent, mode ids, config categories, each CLI's
  resume command, GO / NO-GO per agent. Roadmap: M11ax current. Commit; **stop and report** (a NO-GO agent drops out).

### Task 1: The crate — three profiles and the generic one
- **Files:** `crates/fuxx-acp/src/profiles/{codex,opencode,gemini,generic}.rs`, `profiles/mod.rs`,
  `crates/fuxx-acp/tests/agents.rs`.
- **Interfaces:** `codex::PROFILE` (`command() = ["codex-acp"]`, `program() = "codex-acp"`, `login_hint`),
  `opencode::PROFILE` (`["opencode","acp"]`), `gemini::PROFILE` (`["gemini","--acp"]` or Task 0's flag),
  `generic::Generic { command: Vec<String> }` with `new(command)` (the app leaks one per added agent to `'static`).
  opencode's `tool_lane` reads `_meta "opencode/child-session-updates"` if Task 0 shows the child id there; Codex's
  child sessions route by the generic session routing (M11av C1).
- [ ] Failing tests: `<agent>_plain_turn_fixture` (snapshots), `<agent>_login_needed_says_how` (Task 0's auth error →
  the exact hint), `<agent>_catalog_has_models_and_modes`, `codex_subagent_is_a_lane` (if recorded),
  `the_generic_profile_runs_its_command`. Implement; gate; commit `M11ax Task 1: ACP profiles for Codex, opencode,
  Gemini and added agents`.

### Task 2: The app — providers without a twin, presets, the toggle, added agents
- **Files:** `src/providers/acp/{provider.rs, agents.rs}`, `src/presets.rs` (Gemini built-in preset and install line;
  `acp-agent` lines), `src/appearance.rs` (parse `acp-agent`), `src/workspace_agent.rs` (`launch_plan_for`,
  `new_agent_kind`: ACP-only agents open as agent tabs; Claude/agy follow the toggle), `src/new_tab_menu.rs` ("Run in
  terminal" for ACP-only presets), `src/welcome_items.rs` (install lines for the ACP programs),
  `src/providers/acp/tests/agents.rs`.
- **Interfaces:** `enum Look { Twin(&'static dyn Provider), Own(ProviderInfo) }`; `AcpProvider::new(look, profile,
  modes, install)`; `agents::by_name` covers `codex`, `opencode`, `gemini` and added agents (`agents::add(name,
  command)` registers a leaked generic provider when settings load); looks: "Codex"/"CX", "opencode"/"OC",
  "Gemini"/"GM", letters unless logo assets exist.
- [ ] Failing tests: `codex_opencode_gemini_resolve_as_acp_providers`, `an_added_agent_line_makes_a_preset_and_provider`
  (`acp-agent = kimi: kimi acp` → preset `kimi`, `by_name("kimi+acp")` runs `["kimi","acp"]`),
  `a_bad_acp_agent_line_warns`, `acp_only_presets_open_agent_tabs_whatever_the_toggle`,
  `claude_and_agy_follow_the_toggle`, `the_welcome_card_offers_the_acp_programs_install_line`,
  `a_missing_codex_acp_says_how_to_install_it`. Implement; gate; extend `real_turn_over_acp` to the GO agents and run
  it; commit `M11ax Task 2: Codex, opencode, Gemini and added agents as ACP agent tabs`.

### Task 3: Each agent's extras that Task 0 showed (only those)
- Codex child sessions as lanes; opencode's child-session `_meta`; Gemini's model menu via `unstable_setSessionModel`
  if its config options carry no models. One test per closed gap (`acp_<agent>_<row>_from_fixture`); "none seen" stays
  a gap in note 96. Commit.

### Milestone end
- [ ] Scenes `src/ui_shots/acp_agents.rs`: `acp-codex-turn`, `acp-opencode-turn`, `acp-gemini-turn`,
  `welcome-acp-agents`; full `scripts/ui-shots.sh`; one whole-branch review (most capable model); one fix wave;
  note 96 "as built" with an on-screen checklist; Roadmap, Features, Scope (the "Out" line about other providers),
  Progress Log, `STRUCTURE.md`.
