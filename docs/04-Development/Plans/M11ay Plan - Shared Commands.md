# M11ay — Shared commands, skills and `@` files in every agent tab — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (milestone mode: the session builds every
> task, test-first; per-task gate = `cargo test --bin fuxx` (and the touched crate's `cargo test -p`), both
> `cargo clippy` runs, `cargo fmt --check`, `scripts/check-file-size.sh`; no screenshot scenes per task; at the end
> the full `scripts/ui-shots.sh`, one whole-branch review on the most capable model, one fix wave, the full screenshot
> run again). Branch `m11ay-shared-commands` off master. Steps use `- [ ]`.

**Goal:** The same `/` commands (`/model`, `/effort`, `/usage`, `/plan`, `/mode`, `/new`, `/clear`, `/compact`) doing
the same thing in every agent tab, each agent's own commands under them, skills for every agent, and `@` files sent as
real file references.

**Architecture:** One pure module, `src/shared_commands/`, owns the shared list, decides which commands an agent is
offered (from small answers each provider gives plus the catalog) and how clashes hide. The agent tab runs them
through a child module `src/agent_tab/shared.rs` with fuxx's existing actions (menus, mode change) and two new
`Action`s (`NewConversation`, `Compact`) that each translator encodes its own way. `Provider::own_command` and
`BoxCommand` go away — the shared layer replaces them.

**Tech stack:** Rust, GPUI (pinned), `insta`; crates `fuxx-acp` and `fuxx-codex` (sans-IO). No crate added.

**Spec:** [`docs/superpowers/specs/2026-12-07-shared-commands-design.md`](../../superpowers/specs/2026-12-07-shared-commands-design.md)

## Global constraints

- **Same name, same result, or hidden.** A shared command is offered only where it works (spec "When each shared
  command is shown").
- **Bare line only:** a shared command runs when the whole trimmed line is `/name`; with arguments it goes to the agent
  as typed. Unknown `/words` go to the agent as typed.
- **Clashes:** a shared command hides the agent's own `CommandKind::Command` of the same name or alias — never a skill or
  a sub-agent.
- **Loading or failed list:** `/model`, `/effort`, `/plan`, `/mode` stay offered; hidden only once the list is `Ready`
  and lacks them.
- **In a sub-agent lane's box:** only `/model`, `/effort`, `/usage`; the others typed bare go to the lane as text.
- **`/new` and `/clear` wait their turn** like any message: nothing stopped, nothing dropped.
- Menu heading for the shared section: **`fuxx`**. Rows' about-lines, verbatim:
  `/model` "Choose the model" · `/effort` "Choose reasoning effort" · `/usage` "View usage" · `/plan` "Switch to Plan
  mode" · `/mode` "Choose the mode" · `/new` "Start a new conversation" · `/clear` "Clear the conversation and start
  fresh" · `/compact` "Compact the conversation".
- **No "ACP"** in anything a user reads. Provider-specific code stays in provider files / the crates.
- New code in new files (≤ 800 lines); `src/agent_tab.rs` and `src/agent_box.rs` only gain calls and small type changes.
- Context7 for the ACP prompt-content facts; the installed binaries for the rest.

## Review focus

1. **`/model` typed in the first second of a tab** (list still loading) opens the menu, never reaches the agent as
   text — Task 1 test `loading_list_keeps_model_menu_commands`.
2. **`/compact please keep the API notes`** goes to the agent as typed, in every agent — Task 1 test
   `arguments_go_to_the_agent`.
3. **`/new` typed while a turn runs with two messages queued** — the two reach the old conversation, then the fresh one
   starts — Task 2 tests `new_conversation_is_held_behind_queued_sends` (fuxx-acp) and its Codex twin.
4. **A Codex skill picked then edited away** (`$name` deleted before Send) sends no skill input — Task 3 test
   `skill_input_only_for_names_still_in_the_text`.
5. **An `@` file deleted or renamed before Send** — the text still goes; no file reference for a path that is gone —
   Task 4 test `missing_file_sends_no_reference`.

---

### Task 0: Facts from the real agents (no product code)

**Files:** note `docs/04-Development/98 - Milestone 11ay - Shared Commands.md` "Task 0" section; fixtures under
`src/providers/fixtures/` and the crates' fixture folders as recorded.

Already read from `codex app-server generate-json-schema` (Codex 0.174.0, 2026-12-07): `thread/compact/start
{threadId}`; `skills/list {cwds, forceReload}` → `SkillsListEntry {cwd, skills: [SkillMetadata {name, description, path,
enabled, …}]}`; `UserInput` has `{type:"skill", name, path}` and `{type:"mention", name, path}`; `review/start
{threadId, target:{type:"uncommittedChanges"}}`; `thread/goal/set`, `thread/goal/get`; `thread/start`.

- [ ] **Step 1:** Context7 (ACP): confirm `resource_link` is baseline prompt content (`{type:"resource_link", uri,
  name}`), and that `session/new` may be sent on an open connection. Record the answers.
- [ ] **Step 2:** Codex live runs (record the JSON lines): `thread/compact/start` (its notifications), `skills/list` in
  this repo, a turn with a `skill` input, a turn with a `mention` input for a file (**does Codex read the file from
  it?** — if not, Codex sends files as text only, Task 4), `review/start` uncommitted, `thread/goal/set`.
- [ ] **Step 3:** Claude terminal agentic: record `/compact` through `claude -p --output-format stream-json
  --input-format stream-json` → `src/providers/fixtures/claude-compact.jsonl`: the marker(s) for running and done.
- [ ] **Step 4:** agy: `agy -p /help --output-format json` — a compact command? skills? opencode and Gemini: their
  `available_commands_update` (is `compact` there? anything marking skills?). Each Native agent's Plan mode id, if any.
- [ ] **Step 5:** Write the findings into note 98 "Task 0"; where a finding contradicts this plan, change the plan here
  before Task 1 and say so in the note. Commit `M11ay: Task 0 facts`.

### Task 1: The shared layer and the `/` menu (`/model`, `/effort`, `/usage`, `/plan`, `/mode`)

**Files:**
- Create: `src/shared_commands/mod.rs`, `src/shared_commands/tests.rs`, `src/agent_tab/shared.rs`
- Modify: `src/main.rs` (`mod shared_commands;`), `src/providers/mod.rs` (drop `own_command`, `BoxCommand`),
  `src/providers/claude.rs`, `src/providers/agy.rs` (drop `own_command`), `src/agent_box.rs` (`SlashRow`,
  `slash_rows`, `SLASH_HEADINGS`, the row drawing), `src/agent_tab.rs` (`mod shared;`, `submit`, `send`'s history
  check, `pick_slash`)

**Interfaces — produces:**
```rust
// src/shared_commands/mod.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared { Model, Effort, Usage, Plan, Mode, New, Clear, Compact }
impl Shared {
    pub const ALL: [Shared; 8];               // in the order above (the menu's order)
    pub fn name(self) -> &'static str;        // "model", … (no slash)
    pub fn about(self) -> &'static str;       // the Global constraints' lines
}
/// What the tab knows; `None` = the agent's list is loading or failed (offered then).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    pub has_models: Option<bool>,
    pub has_efforts: Option<bool>,
    pub plan_available: Option<bool>, // the mode list has `PLAN_MODE` and the tab isn't in it
    pub many_modes: Option<bool>,     // two or more modes
    pub has_usage: bool,
    pub fresh: bool,                  // New/Clear offered (Task 2 sets it true)
    pub compacts: bool,               // Compact offered (Task 2)
    pub in_lane: bool,
}
/// The id every agent gives its Plan mode (Task 0).
pub const PLAN_MODE: &str = "plan";
pub fn offered(ab: &Abilities) -> Vec<Shared>;
/// The shared command the whole trimmed line names, among `offered`.
pub fn bare(typed: &str, offered: &[Shared]) -> Option<Shared>;
/// Whether `cmd` is hidden by one of `offered` (name or alias; `CommandKind::Command` only).
pub fn hidden(cmd: &AgentCommand, offered: &[Shared]) -> bool;


// src/agent_box.rs
pub enum SlashSection { Fuxx, Kind(CommandKind) }
pub const SLASH_HEADINGS: [&str; 4] = ["fuxx", "Commands", "Skills", "Agents"];
pub enum SlashRow { Heading(SlashSection), Shared { which: Shared, positions: Vec<usize> }, Item { ix: usize, positions: Vec<usize> } }
pub fn slash_rows(shared: &[Shared], commands: &[AgentCommand], query: &str, limit: usize) -> Vec<SlashRow>;

// src/agent_tab/shared.rs (impl AgentTab)
pub(crate) fn abilities(&self, cx: &App) -> Abilities;
pub(crate) fn run_shared(&mut self, which: Shared, cx: &mut Context<Self>);
```

- [ ] **Step 1: Failing tests** in `src/shared_commands/tests.rs`:
  - `offered_when_all_known` — every `Some(true)`, usage, fresh, compacts → `Shared::ALL`.
  - `loading_list_keeps_model_menu_commands` — the four `None` → Model, Effort, Plan, Mode offered.
  - `ready_list_without_them_hides_them` — the four `Some(false)`, no usage, `fresh`, no compact → `[New, Clear]`.
  - `lane_offers_only_model_effort_usage` — `in_lane: true`, all else true → `[Model, Effort, Usage]`.
  - `bare_line_only` — `bare(" /model \n", &ALL) == Some(Model)`; `bare("/model sonnet", &ALL) == None`;
    `bare("/mode", &[Model]) == None`.
  - `arguments_go_to_the_agent` — `bare("/compact please keep the API notes", &ALL) == None`.
  - `hides_clashing_command_not_skill` — Command `compact` hidden by `[Compact]`; Skill `compact` not; Command `reset`
    with alias `clear` hidden by `[Clear]`.
  - In `src/agent_box.rs` tests: `slash_rows_put_fuxx_first` (insta) — shared `[Clear, Compact]`, agent commands
    `compact` (Command) and `commit` (Skill), query `"c"` → heading fuxx, `/clear`, `/compact`, heading Skills,
    `commit`; the agent's `compact` absent.
- [ ] **Step 2:** `cargo test --bin fuxx shared_commands slash_rows` — FAIL (module missing).
- [ ] **Step 3:** Implement `src/shared_commands/mod.rs` and the new `slash_rows`: the shared rows filtered with the
  same `fuzzy` as items, their section first and not counted against `SLASH_LIMIT`; agent commands `hidden` dropped.
- [ ] **Step 4:** `src/agent_tab/shared.rs`: `abilities` from `catalog_lookup` (Ready → `Some(..)`, else `None`), the
  running model's efforts, the mode list the mode chip's menu draws (has `PLAN_MODE`, and `self.mode()` isn't it),
  `provider.has_usage()`, and `self.view != View::Main` for `in_lane`; `fresh: false, compacts: false` until Task 2.
  `run_shared`: Model/Effort/Usage = today's `open_box_command` bodies (moved here; the old fn deleted); Plan =
  `choose_mode(PLAN_MODE)`; Mode = `open_menu(BoxMenu::Mode)`.
- [ ] **Step 5:** `submit`: replace the `own_command` branch with `shared_commands::bare(&text, &offered)` →
  `run_shared` (before `lane_submit`; in a lane `offered` holds only the three). `send`'s history check uses `bare`.
  `pick_slash` on a `SlashRow::Shared` runs it at once and empties the box.
- [ ] **Step 6:** Delete `Provider::own_command`, `BoxCommand`, Claude's and agy's `own_command` and their
  `own_commands` tests (now `bare_line_only`).
- [ ] **Step 7:** Gate. Commit `M11ay: the shared commands layer and the fuxx section of the / menu`.

### Task 2: `/new`, `/clear`, `/compact` in every agent, and Claude's compaction line

**Files:**
- Modify: `src/providers/mod.rs` (`Action::NewConversation`, `Action::Compact`, `Fresh`, `Provider::fresh`,
  `Provider::compacts`), `src/providers/claude.rs` (encode both; decode the compaction marker),
  `src/providers/acp/adapter.rs` (map both), `crates/fuxx-acp/src/event/mod.rs` (`AcpAction::NewSession`,
  `AcpAction::Compact`), `crates/fuxx-acp/src/session/` (hold, then `session/new`), `crates/fuxx-codex/src/session/`
  (`thread/start`, `thread/compact/start`), `src/shared_commands/mod.rs` (`compact_route`), `src/agent_tab/shared.rs`
- Test: each file's existing sibling tests; fixture `src/providers/fixtures/claude-compact.jsonl` (Task 0)

**Interfaces — produces:**
```rust
// src/providers/mod.rs
Action::NewConversation, Action::Compact
pub enum Fresh {
    /// The translator starts it (`Action::NewConversation`): `Event::Cleared` then `Event::Started` follow.
    InPlace,
    /// The tab restarts the agent without resume once the turn ends (as `restart_waits`).
    Restart,
}
fn fresh(&self) -> Fresh { Fresh::Restart }
/// The agent compacts on `Action::Compact`. Default: no.
fn compacts(&self) -> bool { false }
// src/shared_commands/mod.rs
pub enum CompactRoute { Action, Text }   // Text = send "/compact" as a message
pub fn compact_route(provider_compacts: bool, agent_lists_compact: bool) -> Option<CompactRoute>;
// crates/fuxx-acp
AcpAction::NewSession, AcpAction::Compact   // held like Send; Compact writes nothing for an ACP agent
```

- [ ] **Step 1: Failing tests:**
  - fuxx-acp `new_conversation_is_held_behind_queued_sends` — during a turn: `Send a`, `Send b`, `NewSession` → no
    `session/new` line until both prompts went and their turns ended; then `session/new` with the same cwd; events
    `Cleared`, then the new session's start.
  - fuxx-codex: the same order with `thread/start`; `compact_starts_thread_compaction` — `Compact` writes
    `thread/compact/start {threadId}` for the open thread.
  - claude: `new_conversation_sends_clear` (a user message `/clear`); `compact_sends_compact`;
    `compact_marker_is_the_compaction_line` (`claude-compact.jsonl`: `system`/`status` `"status":"compacting"` →
    `Event::Compaction { Running }`; `system`/`status` with `compact_result` `"success"` → `{ Done }`, any other
    `compact_result` → `{ Failed(it) }`; `compact_boundary` → nothing more). The compaction id: one per `compacting`.
  - fuxx-codex `compact_fixture_is_the_compaction_line` — `codex-compact.jsonl` through the client gives `Compaction`
    Running then Done (the existing `items.rs` path) after a `Compact` action.
  - `src/shared_commands/tests.rs` `compact_route`: (true, _) → `Action`; (false, true) → `Text`; (false, false) → None.
- [ ] **Step 2:** Run — FAIL.
- [ ] **Step 3:** Implement. Claude: `fresh() = InPlace` (its `/clear` gives `conversation_reset` → `Event::Cleared`,
  `claude.rs:2171`), `compacts() = true`. Native ACP agents: `InPlace`, `compacts() = false` (they get `/compact` as
  text when their list has it: Claude Native and agy Native do). Codex: `InPlace`, `compacts() = true`. agy terminal
  agentic: `Restart`, `compacts() = false` (its `/help` has no compact — Task 0).
  `run_shared`: New/Clear with `InPlace` go through the same path as `send` (so they queue); `Restart` uses the tab's
  restart without resume after the turn. Compact follows `compact_route`. `abilities`: `fresh = true`, `compacts =
  compact_route(..).is_some()`.
- [ ] **Step 4:** PASS. Gate. Commit `M11ay: /new, /clear and /compact for every agent`.

### Task 3: Skills for every agent, and Codex's own commands

**Files:**
- Modify: `src/providers/mod.rs` (`Provider::skill_text`), `src/agent_tab.rs` (`at_insertion` and the `/` pick use it),
  `crates/fuxx-codex/src/menus.rs` (skills and own commands in the catalog), `crates/fuxx-codex/src/session/`
  (`skills/list` once the thread opens; `skill` input; `/review` and `/goal` as requests), the Codex provider entry
  (`skill_text`). Native agents and agy mark no skills (Task 0): their rows stay as today.
- Test: sibling tests

**Interfaces — produces:**
```rust
// src/providers/mod.rs — how a picked skill is written in the box. Default `/name`; Codex `$name`.
fn skill_text(&self, name: &str) -> String { format!("/{name}") }
```
Codex's own commands (Task 0: both work): `review` "Review the uncommitted changes" → `review/start
{threadId, target:{type:"uncommittedChanges"}}`; `goal` "Set or show the goal" → `/goal <objective>` is
`thread/goal/set {threadId, objective}`, bare `/goal` is `thread/goal/get`; either answer shows as a notice
`Goal: <objective>` (`Event::Notice`), none set → `No goal set`.

- [ ] **Step 1: Failing tests:**
  - fuxx-codex `skills_list_fills_the_catalog` (the recorded `skills/list` answer → catalog commands marked skill, with
    descriptions); `skill_input_for_a_named_skill` (`Send "$tidy fix the lints"`, known skill `tidy` → `turn/start`
    input `[{type:"text",…},{type:"skill",name:"tidy",path:…}]`); `skill_input_only_for_names_still_in_the_text`;
    `review_is_a_request` (`Send "/review"` → `review/start` uncommitted, no `turn/start`); `goal_sets_the_goal`
    (`Send "/goal ship M11ay"` → `thread/goal/set {objective:"ship M11ay"}`; its answer → `Notice("Goal: ship M11ay")`);
    `bare_goal_shows_the_goal` (`Send "/goal"` → `thread/goal/get`); `review_fixture_shows_the_findings`
    (`codex-review.jsonl` → the findings as an agent message).
  - app `picked_skill_uses_the_agents_form` (`at_insertion` for a Skill row: Codex → `$tidy `, Claude → `/tidy `).
  - adapter: Codex's skills arrive as `Event::Skills(names)`, so `Catalogs::mark_skills` marks them.
- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS, gate, commit `M11ay: skills for every agent; Codex's
  own commands`.

### Task 4: `@` files as real file references

**Files:**
- Modify: `src/providers/mod.rs` (`Action::Send` gains `files: Vec<PathBuf>`), `src/agent_tab.rs` (`send` fills it from
  the `Attachment::File`s it already collects, paths that still exist), `src/providers/acp/adapter.rs`, `crates/fuxx-acp`
  (`AcpAction::Send { files }` → `resource_link` blocks after the text), `crates/fuxx-codex` (ignores `files`: a
  mention input doesn't give Codex the file — Task 0 — so its paths stay in the text), every other `Action::Send`
  match (ignores `files`)
- Test: sibling tests

- [ ] **Step 1: Failing tests:** fuxx-acp `files_go_as_resource_links` (`Send { text, files: ["/repo/src/main.rs"] }` →
  prompt `[{type:"text",…},{type:"resource_link", uri:"file:///repo/src/main.rs", name:"main.rs"}]`; a path with a
  space is percent-encoded in the uri); fuxx-codex `files_stay_text` (`Send` with `files` → one text input only); app
  `missing_file_sends_no_reference`.
- [ ] **Step 2:** FAIL. **Step 3:** Implement; the text keeps the paths as today (`wire_text`). **Step 4:** PASS, gate,
  commit `M11ay: @ files sent as file references`.

### Task 5: Scenes, docs, milestone end

**Files:** `src/ui_shots/agent_box.rs`, `src/ui_shots/registry.rs`; note 98, `40 - Roadmap.md`, `60 - Progress Log.md`,
the Features note if it lists the box's commands.

- [ ] **Step 1:** Scenes: `agent-slash-shared-claude`, `-agy`, `-claude-native`, `-codex`, `-opencode`, `-gemini`
  (`/` open, empty query), `agent-slash-shared-filter` (`/c`), `agent-slash-lane` (a lane's box),
  `agent-at-skills-codex`.
- [ ] **Step 2:** Full `scripts/ui-shots.sh`; one whole-branch review on the most capable model; one fix wave; the full
  run again.
- [ ] **Step 3:** Docs: note 98 status, what was built, the on-screen checklist (each shared command in each agent; a
  skill and an `@` file reaching Codex and opencode); roadmap M11ay status; Progress Log entry. Commit, merge to
  master; push on your word.
