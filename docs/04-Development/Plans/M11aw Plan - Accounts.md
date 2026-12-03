# M11aw — Accounts and first-time setup, for every agent — Design and Plan

> **For agentic workers:** first get the user's approval of the **Design** below (written 2026-12-04; built after the
> one-toggle chore and M11ax). Then REQUIRED SUB-SKILL: superpowers:executing-plans (milestone mode; one whole-branch
> review at the end, with a security focus). Branch `m11aw-accounts` off master. Steps use `- [ ]`.

**Your words:** "how do I make a connection to my subscription or api key?" → "how do you set it up on fuxx?" →
"yes, add it to the plan and design it" → "follow how orca does it" → "what about first time setting?" → "can you setup
also for codex and opencode and any others" → "yes, go in that order. Plan it good and detailed".

## Design

### Why
Logging an agent in, or switching between your personal and work accounts, takes a terminal and each agent's own
commands today. fuxx should do it from its own screens, as Orca does, and guide a new user from the first launch.

### What Orca does (its docs, read 2026-12-04)
Several accounts per agent, each in **its own config folder**; one **active** account per agent (new sessions use it,
running ones keep theirs); switching from the **usage popover** or Settings → Agents; usage follows the active account;
accounts added by the agent's **own sign-in**; **no API-key fields** for Claude or Codex.
Sources: https://orca.dev/docs/agents/codex-hot-swap, https://orca.dev/docs/agents/claude-code,
https://orca.dev/docs/settings, https://orca.dev/docs/agents/usage-tracking.

### Goals
1. **Accounts per agent** (Claude, agy, Codex, opencode, Gemini; added ACP agents keep System only):
   - **System:** your existing login, never touched.
   - **Added accounts:** a label ("Work") and a folder `~/.config/fuxx/accounts/<agent>/<id>/` (`0700`), used by
     pointing the agent at it when fuxx starts it (research 2026-12-04; Task 0 confirms each):
     - Claude: `CLAUDE_CONFIG_DIR=<folder>` (Claude keys its Keychain entry to that folder).
     - Codex: `CODEX_HOME=<folder>` (its keyring key is a hash of the folder).
     - Gemini: `GEMINI_CLI_HOME=<folder>` (file storage; fuxx never sets `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE`, whose
       Keychain name is shared by all folders).
     - opencode: `XDG_DATA_HOME` and `XDG_STATE_HOME` under the folder (its database and its service lock).
     - agy: `--app-data-dir` / `--gemini-dir` under the folder, **only if Task 0 shows its Keychain entry is per folder**;
       else agy offers System only (its row says so).
   - **One active account per agent.** New tabs and restarts use it; a running tab keeps the one it started with
     (saved with the tab, so restore uses it too).
2. **Logging in from fuxx.** **Log in** (System not logged in) or **Add account** opens a fuxx terminal tab running the
   agent's own sign-in, pointed at the account's folder:
   - ACP terminal login where offered (fuxx advertises `auth.terminal`): Claude adapter `claude-agent-acp --cli auth
     login --claudeai` (and "Console / API billing": `--console`); opencode `opencode acp --login`; agy `agy acp --login`.
   - Else the CLI: Codex `codex login` ("API key": `codex login --with-api-key`, the key typed into Codex itself);
     Gemini `gemini` (sign in, then quit).
   - When the sign-in ends, fuxx reads the status and the row updates.
3. **Status per account,** read from the agent, never from stored secrets: Claude `claude auth status` (JSON:
   `authMethod`, email when present); Codex `codex login status` (stderr text and exit code) or ACP `auth/status`;
   opencode `opencode auth list --format json` (Task 0 confirms); Gemini: `oauth_creds.json` / settings in its folder;
   agy: whatever Task 0 finds (else "unknown").
4. **First-time setup** on the Welcome card: each agent row says **Not installed** (install line, as today), **Not
   logged in** (**Log in**) or **Logged in as …** (and **Accounts…**). An agent tab that needs a login shows **Log in**
   instead of the error (M11av's `login_hint` becomes a button); after the sign-in your message goes through.
5. **Switching:** Settings → **Agents** (a new Preferences page) lists each agent's accounts (label, status, active
   badge, Rename, Remove, Add account). The status bar's usage popover (M11ap) gets an account row per agent with a
   switcher; usage reads follow the active account.
6. **API keys, following Orca:** fuxx stores **no** keys. The API-key ways are the agents' own (Claude's Console login,
   `codex login --with-api-key`, Gemini/agy's settings). A key in your environment beats a login for some agents
   (Claude): the account row says so when its status reports `api_key`.

### Non-goals
- Storing passwords, tokens or keys (no Keychain code in fuxx); accounts for SSH workspaces; moving your existing
  login into an account folder.

### Anti-goals
- Touching the System login's files or Keychain entries; a switch changing a running tab; removing an account without
  saying what goes (the agent's own logout runs in its folder first, then the folder is deleted).

### Approaches
- **A. A folder per account, the agent's own sign-in in a fuxx terminal (chosen; follows Orca).** Nothing secret in
  fuxx; each agent keeps its own credentials.
- **B. fuxx keeps tokens or keys in the Keychain and passes them in.** Rejected: fuxx would hold secrets, and
  subscription logins aren't keys.

### Calls left to the builder
- The accounts file's shape (`~/.config/fuxx/accounts.json`: agent, id, label, active; no secrets); where a tab's
  account is saved (with its provider id like `+acp`, or a field on the saved tab); the Agents page's layout in the
  Preferences panel's card style.

## Global constraints
- Per-task gate as M11ax; architecture rules (note 50): a feature folder `src/accounts/` (`model/` pure: the accounts
  file, statuses; `services/`: status probes, the sign-in terminal; `views/`: the Agents page, the popover row, the
  Welcome rows). Per-agent env/flags/sign-in/status live in each agent's profile (crate `profiles/` for ACP agents),
  never in generic code; stream Claude/agy get theirs from `src/accounts/services/env.rs` keyed by agent name, their
  provider files untouched.
- Remove deletes only inside `~/.config/fuxx/accounts/` and asks first.

## Tasks

### Task 0: Confirm each agent's folder, sign-in and status — then stop for the user
- [ ] For each agent with a scratch folder: run its sign-in pointed at the folder; confirm the login lands there (or in
  its folder-keyed Keychain entry) and the System login is untouched; run its status logged in and out and keep the
  outputs as fixtures (`src/accounts/fixtures/`, scrubbed).
- [ ] agy: is its Keychain entry per `--app-data-dir`? (decides whether agy gets added accounts).
- [ ] Note **97 - Milestone 11aw - Accounts**; Roadmap M11aw current; commit; **stop and report**.

### Task 1: The model — accounts file and statuses
- **Files:** `src/accounts/{mod.rs, model/{file.rs, status.rs}}`, tests beside.
- **Interfaces:** `Account { agent, id, label, folder: Option<PathBuf> /* None = System */ }`; `Accounts { list,
  active: HashMap<agent, id> }` with `load(path)`, `save(path)`, `add(agent, label) -> Account`, `rename`, `remove`,
  `set_active`, `active_for(agent)`; `Status { LoggedIn { who: Option<String>, how: How }, LoggedOut, Unknown }`,
  `How { Subscription, Console, ApiKey, Other }`; parsers `status::{claude, codex, opencode, gemini, agy}` over Task 0's
  fixtures.
- [ ] Failing tests: the file round-trips; ids are unique; remove stays inside the accounts folder; each status parser
  over its fixtures (logged in / out). Implement; gate; commit.

### Task 2: Starting agents with an account
- **Files:** crate `profiles/*` (`account_env(folder)`, `account_args(folder)`, `login_command`, `status_probe`),
  `src/providers/mod.rs` (`Provider::account_env(&self, folder: &Path) -> Vec<(String, String)>`, `account_args`),
  `src/accounts/services/env.rs` (stream Claude/agy), `src/agent_tab.rs` (start with the tab's account), the saved tab.
- [ ] Failing tests: `claude_account_sets_claude_config_dir`, `codex_account_sets_codex_home`,
  `gemini_account_sets_gemini_cli_home`, `opencode_account_sets_xdg_data_and_state`,
  `a_tab_keeps_its_account_after_a_switch`, `system_sets_nothing`. Implement; gate; by hand: a Claude tab on an added
  account answers from that account; commit.

### Task 3: Sign-in and status services
- **Files:** `src/accounts/services/{signin.rs, probe.rs}`; the crate advertises `clientCapabilities.auth.terminal` and
  reports `AcpEvent::LoginMethods(Vec<LoginMethod>)` from `initialize`.
- [ ] Failing tests: `terminal_login_methods_are_read_from_initialize` (Claude/opencode/agy fixtures),
  `signin_runs_the_agents_own_command_in_the_accounts_folder`, `a_status_probe_runs_off_the_ui_thread_and_updates_the_row`
  (a fake probe). Implement; gate; commit.

### Task 4: The screens — the Agents page, the popover row, the Welcome rows, the tab's Log in
- **Files:** `src/accounts/views/{agents_page.rs, popover_row.rs, welcome_rows.rs}`, `src/preferences.rs` (the Agents
  section; inventory tests), `src/welcome_items.rs`, the M11ap usage popover, the agent tab's login card.
- [ ] Failing tests (state): a row per status; Add account opens a terminal tab with the sign-in; Remove asks; the
  popover switch changes the active account and new tabs use it; the tab's Log in appears on a login-needed error and
  its message is sent once the status reads logged in. Implement; gate; commit.

### Milestone end
- [ ] Scenes `src/ui_shots/accounts.rs`: `prefs-agents-accounts`, `usage-popover-accounts`, `welcome-first-run` (not
  installed / not logged in / logged in), `agent-tab-log-in`; full ui-shots; one whole-branch review (most capable
  model) with a security focus (no secrets stored, folders `0700`, deletes confined); one fix wave; note 97 "as built"
  with an on-screen checklist; Scope, Features, Architecture, Progress Log, `STRUCTURE.md`.
