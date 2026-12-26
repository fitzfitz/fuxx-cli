# M11bk — agent updates and new models Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** Settings → Agents shows each agent's version and updates it, by itself unless switched off and never under a
working tab; a banner above the box says when an agent offers a new model.

**Architecture:** the rules are pure and live in `fuxx-agent` (`updates/`: versions, who owns a program, what to offer, the
update-check-put-back order over a `Hands` trait, the state file; `model_news`). Each provider answers what is its own
(`updates()`, `model_key()`). The app's `agent_updates/` does the I/O and holds the one global; an agent tab asks it one
question (is my program held?), at the one place a process starts and the one place a message goes.

**Tech Stack:** Rust 2024, GPUI (pinned, untouched), serde/serde_json, `fuxx_base::proc`, `fuxx_plugins`' `Net`/`Curl`. No
new dependency beyond `thiserror` in `fuxx-agent` (already in the workspace).

**Spec:** `docs/superpowers/specs/2026-12-26-agent-updates-design.md`.

## Task 0, answered (2026-12-26, on copies)

- `npm install -g --prefix <p> <pkg>@<version> --no-audit --no-fund` finishes with no terminal (Codex: 18 s), forwards and
  back; an unknown version fails with the old one in place. npm's last output line is only a log's path, so the reason
  shown is its first `npm error` line of four words or more.
- `agy update` with nothing new: "You are already on the latest version.", 3 s.
- `https://registry.npmjs.org/<package>/latest` answers 2–4 KB of JSON with `version`.
- `initialize` is answered in under half a second by all four and leaves nothing on disk: it is the check after an update.
- Asking for models: Codex answers `model/list` before any conversation; `session/new` leaves a conversation behind in agy and
  OpenCode. So only Codex is asked after an update, as the design says.
- OpenCode updates itself only from its own terminal UI, not from `opencode acp`: fuxx updates it.
- Not tried: `codex update` and `opencode upgrade` without a terminal (neither is installed that way here).

## Global Constraints

- Only installed agents have a row; four at most: Claude (Native), Codex, OpenCode, agy. Never "ACP" in the app's words.
- Never by itself: agy, a new major version, a version that didn't work before, a program npm or its own updater doesn't own.
- Checks 30 s after launch then every 24 h (bundled app only), when the page opens (at most once in 10 minutes), on Check now.
- One update at a time; an update is ended after 5 minutes; a waiting one looks again each minute; a failed automatic one is
  tried again after a day.
- `agent-updates = off` is written only when off.
- Words, exactly: `Checking…`, `Up to date`, `0.174.0 → 0.180.0`, `Waiting for 2 tabs to finish`, `Updating…`, `Updated to 0.180.0`,
  `Couldn't update: <line>`, `0.180.0 didn't work with fuxx; back on 0.174.0`, `Updates itself`, `Update it the way you installed it`;
  banner `Codex has a new model: X`, `OpenCode has 3 new models`, `Use it`, `See models`; in a tab `Updating Codex…`.
- An agent's quirks stay in its provider's files; generic code asks. Nothing about you goes in a request.
- New files ≤ 400 lines with a `//!` header, tests in sibling `*_tests.rs`; `agent_tab/mod.rs`, `preferences.rs` and
  `providers/mod.rs` grow ≤ 50 lines each. Every process through `fuxx_base::proc` or `agent_process`.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. Never run `fuxx` by name.

## Review Focus

1. A message sent in the second between "hold" and "sleep", or to a tab already asleep, must go once, after the update, in the
   same conversation, neither lost nor twice — Task 4, `a_message_sent_while_held_goes_once_after`.
2. A new tab opened, or a model change that restarts the agent, while its program is being replaced must wait, not start a
   half-written program — Task 4, `a_start_while_held_waits_for_the_release`.
3. An updater that hangs, or is ended half way, must not leave the agent unusable: the old version comes back — Task 1,
   `an_update_ended_half_way_puts_the_old_one_back`.
4. No network must leave the rows readable and the versions shown — Task 3, `offline_keeps_the_version_and_says_so`.
5. Logging in to another OpenCode service, or a second account, must not announce its whole list — Task 2,
   `a_service_not_seen_before_is_quiet`, `another_account_starts_quiet`.

---

### Task 1: What can be updated, and how one update goes (pure)

**Files:**
- Create: `crates/fuxx-base/src/version.rs` (+ `_tests.rs`), moved from `crates/fuxx/src/update_release.rs` (`Version`,
  `parse_version`), which uses it from there
- Create: `crates/fuxx-agent/src/updates/{mod,owner,offer,order,words}.rs` (+ `_tests.rs`)
- Modify: `crates/fuxx-agent/src/providers/{mod.rs,acp/provider.rs,acp/agents.rs,acp/native_agents.rs}`

**Interfaces — Produces:**
```rust
// fuxx_base::version
pub struct Version(pub u64, pub u64, pub u64);           // Ord, Display, serde as a string
pub fn parse_version(s: &str) -> Option<Version>;
pub fn version_in(printed: &str) -> Option<Version>;      // the first word that is one: "codex-cli 0.180.0"
// fuxx_agent::updates
pub struct Updates { pub label: &'static str, pub program: &'static str, pub package: Option<&'static str>,
    pub own: Option<OwnUpdater>, pub by_itself: bool, pub lists_models: bool }
pub struct OwnUpdater { pub words: &'static [&'static str], pub takes_version: bool }
pub enum Owner { Npm { prefix: PathBuf }, Itself, Elsewhere }
pub fn owner(real: &Path, updates: &Updates) -> Owner;
pub fn command(owner: &Owner, updates: &Updates, to: Option<Version>) -> Option<Vec<String>>;
pub fn can_pin(owner: &Owner, updates: &Updates) -> bool;
pub enum Offer { UpToDate, Newer { to: Version, by_itself: bool }, Major(Version), ByHand(Version), UpdatesItself }
pub fn offer(now: Version, latest: Option<Version>, owner: &Owner, updates: &Updates, bad: Option<Version>) -> Offer;
pub trait Hands { fn version(&self) -> Option<Version>; fn install(&self, to: Option<Version>) -> Result<(), String>;
    fn answers(&self) -> bool; }
pub enum Done { Updated(Version), Same, Failed(String), PutBack { bad: Version, back: Version } }
pub fn carry_out(hands: &dyn Hands, to: Option<Version>, can_pin: bool) -> Done;
pub fn why(stdout: &str, stderr: &str) -> String;         // the line to show for a failure
// Provider
fn updates(&self) -> Option<&'static Updates> { None }
fn hello_probe(&self) -> Option<Probe> { None }           // its first message, `until` its answer
pub fn updatable() -> Vec<(&'static str, &'static dyn Provider)>; // providers::acp, in the page's order
pub fn program_path(command: &str, path_env: Option<&str>) -> Option<PathBuf>; // `on_path` asks it
```

- [ ] **Step 1: failing tests.** `version_in`: `"codex-cli 0.180.0"` → 0.180.0, `"1.6.4\n"`, `"0.9.0" < "0.10.0"`, `"0.181.0-alpha.2"` →
  None. `owner`: `/h/lib/node_modules/@openai/codex/bin/codex.js` → `Npm{prefix:/h}`;
  `/h/Cellar/opencode/1.0/libexec/lib/node_modules/opencode-ai/…`, `/h/Caskroom/codex/…`, `…/pnpm/global/5/node_modules/…`, `~/.bun/install/global/node_modules/…`
  → `Elsewhere`; `~/.opencode/bin/opencode` → `Itself`; the adapter (no updater of its own) outside npm → `Elsewhere`.
  `command`: npm → `["npm","install","-g","--prefix","/h","@openai/codex@0.180.0","--no-audit","--no-fund"]`; OpenCode's own →
  `["opencode","upgrade","1.20.0"]`; Codex's → `["codex","update"]`; agy → `["agy","update"]`; `Elsewhere` → None.
  `offer`: older → `Newer{by_itself:true}`; 1.9.0 → 2.0.0 `Major`; `bad` equal to it → `by_itself:false`; `Elsewhere` → `ByHand`; agy →
  `UpdatesItself`; latest lower or None → `UpToDate`. `why`: npm's ETARGET output → `No matching version found for @openai/codex@9.9.9.`; else
  the last line that isn't empty, without colour codes.
- [ ] **Step 2: failing tests for `carry_out`** with a stand-in `Hands` (a script of versions and answers): works → `Updated`; exit
  error and the same version → `Failed(line)`; **exit 0 and the same version with a `to`** → `Failed("It finished, but the version didn't
  change")`; no `to` and the same → `Same`; **error exit but the version changed and it answers** → `Updated`; doesn't answer (asked twice) →
  installs the old one, `PutBack`; **version unreadable after a timed-out install** → `PutBack` (`an_update_ended_half_way_puts_the_old_one_back`);
  can't pin → `Failed("0.180.0 didn't work with fuxx")`; putting back fails → `Failed("0.180.0 didn't work with fuxx, and 0.174.0 couldn't be put back")`.
- [ ] **Step 3: failing test over the providers:** the four `updatable()` rows are exactly claude / codex / opencode / agy with labels
  `Claude (Native)`, `Codex`, `OpenCode`, `agy`; only agy has `by_itself`; only Codex `lists_models`; each `hello_probe` writes one line holding
  `"initialize"` and `until` takes `{"id":0,"result":{}}`-shaped answers, not notifications nor errors; Gemini and an added agent answer None.
- [ ] **Step 4:** run `cargo test -p fuxx-base version; cargo test -p fuxx-agent updates`. Expected: FAIL (not found). Implement. Run again:
  PASS, and `cargo test -p fuxx update_release` still passes.
- [ ] **Step 5:** the gate's steps; commit `feat: what an agent's update is, and how one goes (M11bk)`.

### Task 2: What makes a model new (pure), and the state file

**Files:** Create `crates/fuxx-agent/src/{model_news.rs,updates/state.rs}` (+ `_tests.rs`); Modify `providers/mod.rs`, `providers/opencode.rs`,
`providers/claude/mod.rs`, `acp/provider.rs`.

**Interfaces — Produces:**
```rust
pub struct ModelKey { pub key: String, pub service: Option<String> }
fn model_key(&self, model: &ModelChoice) -> Option<ModelKey>   // Provider; default: the id, no service
pub struct Scope { pub agent: String, pub way: String, pub account: String }   // way: catalog_key
pub struct ModelNews { … }                                      // serde
impl ModelNews {
  pub fn heard(&mut self, scope: &Scope, provider: &dyn Provider, list: &Catalog) -> bool;  // whether anything changed
  pub fn fresh<'a>(&self, agent: &str, provider: &dyn Provider, list: &'a Catalog) -> Vec<&'a ModelChoice>;
  pub fn clear(&mut self, agent: &str, keys: &[String]) -> bool;
}
pub struct UpdatesState { pub news: ModelNews, pub last_check: Option<u64>, pub bad: BTreeMap<String, Version>, pub failed_at: BTreeMap<String, u64> }
impl UpdatesState { pub fn to_json(&self) -> String; pub fn from_json(&str) -> Result<Self, StateError>; } // StateError::{Bad, OtherVersion}
```

- [ ] **Step 1: failing tests:** the first list is quiet; a second with one more id is news in every list that has it and in no list
  that hasn't; Claude's `opus` going from "Opus 5" to "Opus 5.5" is news, "Default (recommended)" never; `a_service_not_seen_before_is_quiet`
  (`anthropic/…` arriving beside `opencode/…`), then a later model of that service is news; `another_account_starts_quiet`; `fallback_models: true` neither
  records nor announces; a model gone and back isn't news; three at once → three; `clear` of one leaves the others and holds for
  every account; an empty list changes nothing. State: round trip; `insta` snapshot of the file; junk → `Bad`; `"version":2` → `OtherVersion(2)`.
- [ ] **Step 2:** `cargo test -p fuxx-agent model_news state`. Expected: FAIL, then implement, then PASS.
- [ ] **Step 3:** the gate's steps; commit `feat: what makes a model new, and the file that remembers (M11bk)`.

### Task 3: The app checks: rows in Settings → Agents, the switch

**Files:** Create `crates/fuxx/src/agent_updates/{mod,host,schedule}.rs` (+ tests), `agent_updates/view.rs`, `ui_shots/agent_updates.rs`; Modify
`main.rs`, `preferences.rs`, `appearance.rs`, `prefs.rs`, `ui_shots/{mod,registry}.rs`.

**Interfaces — Consumes:** Task 1's `offer`, `owner`, `updatable`; Task 2's state. **Produces:**
```rust
pub(crate) enum Row { Checking, UpToDate, Offer(Offer), Waiting(usize), Updating, Updated(Version), Failed(String),
    PutBack { bad: Version, back: Version }, CouldntCheck }
pub(crate) struct AgentRow { pub agent: &'static str, pub label: &'static str, pub now: Option<Version>, pub row: Row }
pub(crate) fn words(row: &AgentRow) -> (String, Option<&'static str>);   // the line, the button's word
pub(crate) fn start(cx: &mut App);                                       // the global; the schedule in the bundled app
pub(crate) enum Why { Schedule, PageOpened, Asked }
pub(crate) fn check(why: Why, cx: &mut App);
// host: blocking, off the UI thread
pub(crate) fn look(provider, path: Option<&str>, net: &dyn Net) -> Option<Found>  // None: not installed
```

- [ ] **Step 1: failing tests:** `words` for every row against the exact words above; `due(why, last, now)`: page opened 9 minutes after →
  no, 10 → yes, asked → always; `look` with a folder of stand-in programs and a stand-in `Net`: installed, not installed, npm's in an
  unwritable folder → by hand, `offline_keeps_the_version_and_says_so` (row `Couldn't check for a newer version`); the URL asked holds only
  the package. Settings: `agent-updates` parses on/off, on by default, `agent_updates_values(true)` removes the line; the switch and the list
  sit in a group "Updates" right after "Agent tabs"; search finds it by "update", "version", "codex".
- [ ] **Step 2:** FAIL → implement → PASS (`cargo test -p fuxx agent_updates preferences appearance prefs`).
- [ ] **Step 3:** scenes `prefs-agents-updates` (every row state) and `prefs-agents-updates-off`; look at each picture. Then the gate's steps;
  commit `feat: Settings → Agents shows each agent's version (M11bk)`.

### Task 4: An update runs, and the tabs wait for it

**Files:** Create `agent_updates/runner.rs` (+ tests), `agent_tab/update_hold.rs` (+ tests); Modify `agent_tab/mod.rs`, `agent_tab/shared/mod.rs`,
`agent_tab/idle/mod.rs`, `workspace_agent.rs`, `agent_updates/{mod,host,view}.rs`.

**Interfaces — Consumes:** `carry_out`, `Hands`. **Produces:**
```rust
// agent_updates
pub(crate) fn update(agent: &str, by: By, cx: &mut App);   // By::{You, Itself}; queued, one at a time
pub(crate) fn held(program: &str, cx: &App) -> bool;
// agent_tab::update_hold
pub(crate) enum Rest { NoProcess, Quiet, Busy }
impl AgentTab { pub(crate) fn rests(&self, table: Option<&[Proc]>) -> Rest; pub(crate) fn sleep_for_update(&mut self, cx);
    pub(crate) fn held_for_update(&self, cx: &App) -> bool; pub(crate) fn update_released(&mut self, cx); }
// workspace_agent
pub(crate) fn agent_tabs_everywhere(cx: &App) -> Vec<Entity<AgentTab>>;
```

- `spawn_process` is the one place a process starts: held, it keeps `resume` for the release and returns. `send` checks the hold before
  it wakes anything and queues. The process list is read once, then in one step either every tab of that program sleeps or none does.
- [ ] **Step 1: failing tests** (pure: `next_step`; tabs: the tests' no-process tab): a tab at work → none sleeps, `Waiting(1)`, hold let go,
  what was queued goes; quiet tabs → all sleep, then the update; `a_message_sent_while_held_goes_once_after`, in an awake, an asleep and a paused tab;
  `a_start_while_held_waits_for_the_release`; a queued message alone doesn't count as busy; a tab of another program is untouched; Claude's Terminal
  Agentic tab isn't held by the adapter's; switched off while waiting → an update of fuxx's own is dropped, yours stays; two asked → one
  after the other; `Done::PutBack` saves `bad`, `Failed` by itself saves `failed_at` and is due again only after 24 h.
- [ ] **Step 2: host test** with stand-in shell programs as updaters: works, fails, hangs (a short cap), lies about its exit code.
- [ ] **Step 3:** FAIL → implement → PASS. Under the queued messages the line reads `Updating Codex…`. Scene `agent-updating`.
- [ ] **Step 4:** the gate's steps; commit `feat: an agent is updated while its tabs rest, and put back if it doesn't answer (M11bk)`.

### Task 5: New models: the banner, the "New" mark, the lists read again

**Files:** Create `agent_updates/news.rs` (+ tests), `agent_tab/news_banner.rs`; Modify `agent_tab/mod.rs`, `agent_catalog.rs`, `agent_box/{mod,menus}.rs`,
`accounts/services/tabs.rs`, `ui_shots/agent_updates.rs`.

**Interfaces — Consumes:** `ModelNews`. **Produces:**
```rust
pub(crate) fn heard(provider: &'static dyn Provider, env: &[(String, String)], list: &Catalog, cx: &mut App);
pub(crate) fn fresh(provider: &dyn Provider, list: &Catalog, cx: &App) -> Vec<ModelChoice>;
pub(crate) fn clear(provider: &dyn Provider, models: &[ModelChoice], cx: &mut App);
pub(crate) enum Banner { One { label: String, model: usize }, Many(usize) }
pub(crate) fn banner(agent: &str, fresh: &[ModelChoice], list: &Catalog) -> Option<(String, Banner)>;
accounts::account_of(agent: &str, env: &[(String, String)], cx: &App) -> AccountId;
agent_catalog::read_again(agent: &str, cx: &mut App);       // lists read by a short process, the old kept until the new is there
```

- [ ] **Step 1: failing tests:** `banner` words for one and three; a tab whose list hasn't the model shows none; Use it sends the same change as the
  menu's row; ×, Use it and See models each clear; clearing in one tab clears the other; `model_rows` marks `new`; a list from a tab and a list
  from a probe are both heard; the state is saved only when something changed; `read_again` leaves a failed read's old list in place; the
  Codex list asked after an update goes to the folders of Codex tabs on the active account only.
- [ ] **Step 2:** FAIL → implement → PASS. Scenes `agent-new-model`, `agent-new-models` (with the menu open, "New" marks), `agent-new-model-use`
  (`Kind::State`: Use it, the change is written, the banner is gone in both tabs).
- [ ] **Step 3:** the gate's steps; commit `feat: a banner when an agent offers a new model (M11bk)`.

### Task 6: The real update, screenshots, review, fixes, docs

- [ ] **Step 1:** a test marked `#[ignore]` drives the app's own `Hands` on the real Codex (0.174.0 → the newest); run it once on your Mac;
  `--version` before and after, `initialize` answered. Expected: `Updated`. Codex processes running then are listed first, and nothing is
  updated under a Codex tab that works.
- [ ] **Step 2:** full `scripts/ui-shots.sh`: only the new scenes and the model menu's differ. One whole-branch review (Opus), one fix pass (each
  fix with a test seen failing), the gate, the full screenshots again.
- [ ] **Step 3:** docs: note 116, Roadmap, Progress Log, `STRUCTURE.md`, rule 13 if a door was added with its `source_scan` rule; leftovers removed
  (`target/tmp/m11bk`, scratch scripts, the workspace). Commit `docs: M11bk built and reviewed`. No merge, push or release.
