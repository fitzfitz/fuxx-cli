# M11az — Agent sessions fuxx started — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (milestone mode: the session builds every
> task, test-first; per-task gate = `cargo test --bin fuxx` (and `cargo test -p fuxx-codex` when it changes), both
> `cargo clippy` runs, `cargo fmt --check`, `scripts/check-file-size.sh`; no screenshot scenes per task; at the end the
> full `scripts/ui-shots.sh`, one whole-branch review on the most capable model, one fix wave, the full screenshot run
> again). Branch `m11az-agent-sessions` off master, **in its own worktree** (another session works in the main
> checkout). Steps use `- [ ]`.

**Goal:** fuxx records the sessions its agent tabs start (Terminal Agentic and Native), and Settings → Agents lists them per agent and
project, with their size, Resume, Delete for ticked ones, Clean, and "Delete fuxx's sessions after".

**Architecture:** A new feature folder `src/agent_sessions/` (door `mod.rs`): a pure `model.rs` (the entry, the keep
setting, which sessions an action takes), `store.rs` (the record file, sizes, deleting files), `views/` (the Agents
page group and the list). Where each agent keeps a session, and how one is deleted, are provider answers on the
`Provider` trait, implemented in the provider files and `crates/fuxx-codex` (provider-specific code stays there).
Agent tabs report a session when the agent says it started one (`Event::Started`).

**Tech stack:** Rust, GPUI (pinned), `serde_json`, `insta` where a view's text is pinned. No crate added.

**Spec:** [`docs/superpowers/specs/2026-12-07-agent-sessions-design.md`](../../superpowers/specs/2026-12-07-agent-sessions-design.md)

## Global constraints

- **What counts as fuxx's:** a session a fuxx agent tab started, either way (a new id the agent reported — a
  new tab, `/new`, `/clear`, a fork, a rewind that begins a new id). A session a tab
  resumed that the record doesn't have is **from your setup**: listed, marked, skipped by Clean and the timer; only a
  tick deletes it. Sessions from before M11az ships are unknown, so a restored old tab's session is "from your setup".
- **Never deleted:** a session open in any fuxx tab (every window), one `conversation_holder` finds held by another
  process, and — by Clean and the timer only — one whose files (or, without files, its record) changed in the last
  **hour**. Without a process list, nothing is deleted by anything.
- **Deleting:** only files and folders named by the session id inside the agent's own folder for that tab (its
  account's when it has one), links never followed; never another program's database. Codex through its own
  `thread/delete`; opencode through `opencode session delete <id>`; Claude and Gemini by files.
- **Recorded agents:** Claude (Terminal Agentic and Native), Codex, Gemini, opencode. Not agy, not custom agents.
- **The setting:** key `agent-sessions-keep`, values `off` (default), `30d`, `90d`; labels "Off", "30 days", "90
  days"; counted from the session's last use.
- **The record:** `~/Library/Application Support/fuxx/agent-sessions.json` (`agent-sessions-dev.json` in a debug
  build, as `prompt_history::history_path_for`) — data, not a setting, so beside the prompt history rather than the
  config folder the spec named. Unix seconds. Written atomically (temp file + rename). Unreadable: moved aside to
  `agent-sessions.json.bad`, logged, and a fresh one begun (unknown sessions are never deleted, so nothing is lost
  that could be removed by mistake).
- **Copy, verbatim:** group title "Sessions fuxx started"; a row's line "{n} sessions · {m} open" ("1 session",
  "· {m} open" only when m > 0); buttons "Show sessions", "Clean", "Resume", "Delete"; the setting "Delete fuxx's
  sessions after" with "Off keeps them until you press Clean. A deleted session can't be resumed."; the ask "Delete
  {n} sessions ({size})? They can't be resumed." ("Delete 1 session (…)?"; opencode, size unknown: "Delete {n} sessions? They can't be resumed."); markers "open in a tab", "from your
  setup"; the list's foot "{n} selected · {size}"; empty "No sessions yet. Agent tabs you open from now on show up
  here."; sizes with `temp_files::size_label`; dates "Today", "Yesterday", else "Dec 5" (with the year when not this
  year).
- No AI usage; nothing reads an agent's whole folder on the timer (the record names what to look at). Sizes off the UI
  thread. No "ACP" in anything a user reads. Architecture rules for new code (note 50): ≤ 800-line files, tests in
  sibling files, one door per module; existing files ≤ +50 net lines.

## Review focus

1. **A session resumed from Terminal, then `/new` in that tab:** the resumed one stays "from your setup", the new one is
   fuxx's and the old one is no longer open — Task 2 test `new_after_a_resumed_session_is_fuxxs`.
2. **`ps` can't be read:** Clean, the timer and a ticked Delete delete nothing — Task 1 test
   `nothing_goes_without_a_process_list`.
3. **A Claude project folder moved or renamed after the session:** its transcript is still found (by id under any
   `projects/*`, as `transcript_text` does) and deleted — Task 3 test `a_moved_project_still_finds_its_transcript`.
4. **Two Gemini chats sharing the id's first 8 characters:** only the one whose start holds the full id goes — Task 3
   test `gemini_matches_the_full_id`.
5. **An account removed since (its folder gone):** its sessions drop out of the list, nothing errors, nothing outside
   the old folder is touched — Task 1 test `gone_files_drop_the_entry`.

---

### Task 0: Facts from the real agents (no product code)

**Files:** create note `docs/04-Development/99 - Milestone 11az - Agent Sessions.md` with a "Task 0" section.

Already read (2026-12-07): Codex 0.174.0's app-server has `thread/delete` (and `thread/archive`); opencode 1.19.6 has
`opencode session delete <sessionID>`; Gemini 0.72.0 keeps `~/.gemini/tmp/<project>/chats/session-<date>-<id first 8>.jsonl`;
Claude keeps `projects/<cwd mangled>/<id>.jsonl` plus `file-history/<id>/` and `session-env/<id>/`.

- [ ] **Step 1:** Claude: list every entry named by one session's id across its folder (`projects/*/<id>/`,
  `todos/<id>*`, `debug/<id>*`, `tasks/`, `plans/`…) for a session made now; record which are per-id.
- [ ] **Step 2:** Codex: `thread/delete`'s params and reply from the schema; run it on a throwaway thread — does it
  remove the rollout file and its database rows? Is the thread id the id fuxx's Codex tab reports?
- [ ] **Step 3:** Gemini: where the full session id sits at a chat file's start. opencode: is the id `opencode
  session delete` takes the id the Native tab reports? Does it need the tab's account environment?
- [ ] **Step 4:** Write the findings into note 99 "Task 0"; where one contradicts this plan, change the plan here
  before Task 1 and say so in the note. Commit `M11az: Task 0 facts`.

### Task 1: The record and its rules

**Files:** create `src/agent_sessions/{mod.rs,model.rs,store.rs}`, `src/agent_sessions/tests/{mod.rs,model.rs,store.rs}`;
modify `src/main.rs` (`mod agent_sessions;`, load the record at start as a global).

**Interfaces — produces:**
```rust
// model.rs
pub(crate) struct Entry { pub agent: String, pub home: PathBuf, pub env: Vec<(String, String)>, pub id: String, pub project: PathBuf,
    pub title: Option<String>, pub started: u64, pub seen: u64, pub from_setup: bool }
#[derive(Default)] pub(crate) enum Keep { #[default] Off, Day30, Day90 }   // ALL, value(), label(), age()
pub(crate) enum Why { Clean, Sweep(Keep), Ticked }
pub(crate) struct Facts { pub open: bool, pub held: bool, pub used: u64 }  // used: newest of files' mtime and seen
pub(crate) fn takes(entry: &Entry, facts: Option<&Facts>, now: u64, why: Why) -> bool;  // None: no process list → false
// store.rs
pub(crate) struct Record { /* entries */ }
impl Record {
    pub fn load(path: &Path) -> Record;  pub fn save(&self, path: &Path) -> io::Result<()>;
    pub fn started(&mut self, entry: Entry);             // new id: add; known id: refresh seen/title, keep from_setup
    pub fn seen(&mut self, id: &str, now: u64);  pub fn retitle(&mut self, id: &str, title: &str);
    pub fn remove(&mut self, ids: &[String]);    pub fn entries(&self) -> &[Entry];
}
pub(crate) fn record_path(home: &Path, dev: bool) -> PathBuf;
pub(crate) fn remove_files(home: &Path, files: &[PathBuf]) -> u64;  // freed bytes; only paths under `home`, no links
// mod.rs (door): the global `Sessions` (the Record), `open_ids(cx: &App) -> HashSet<String>` (Task 4 fills it)
```

- [ ] **Step 1: Failing tests** (`tests/model.rs`): `nothing_goes_without_a_process_list` (`takes` with `facts:
  None` is false for every `Why`); `open_and_held_are_never_taken` (all three Whys);
  `clean_skips_from_setup_and_the_last_hour` (from_setup → false; used 59 min ago → false; 61 min → true);
  `ticked_takes_from_setup_and_recent` (true for both, false when open or held); `sweep_waits_the_days` (Off never;
  Day30 at 31 days used → true, 29 → false); `keep_round_trips` (values `off`/`30d`/`90d`, default Off).
- [ ] **Step 2: Failing tests** (`tests/store.rs`, in `test_temp::dir`): `record_round_trips`;
  `a_known_id_keeps_from_setup` (started twice, the second `from_setup: false` → stays true);
  `an_unreadable_record_is_moved_aside` (garbage file → empty Record, `.bad` exists); `remove_files_stays_in_home`
  (a path outside `home` and a symlink → untouched, the count excludes them); `gone_files_drop_the_entry` (an entry
  whose home no longer exists is dropped by the door's `prune` without error); `each_build_has_its_own_record`
  (`record_path` → `…/Application Support/fuxx/agent-sessions.json` and `-dev`).
- [ ] **Step 3:** Run `cargo test --bin fuxx agent_sessions` — FAIL (missing). Implement; run — PASS. Gate. Commit
  `M11az: the record and its rules`.

### Task 2: Agent tabs record their sessions

**Files:** modify `src/providers/mod.rs` (`session_home`), `src/providers/claude.rs`, `src/providers/acp/adapter.rs`
(Codex, Gemini, opencode homes from their profiles), `src/agent_tab.rs` (`on_events`' `Event::Started` arm, the tab's
close), `src/workspace_agent.rs` (where an agent tab's title is stored → `retitle`); tests in
`src/agent_sessions/tests/recording.rs` and the providers' test modules.

**Interfaces — produces:**
```rust
// Provider (default None: not recorded — agy, custom agents)
fn session_home(&self, env: &[(String, String)], home: &Path) -> Option<PathBuf>;
// agent_sessions door
pub(crate) fn on_started(agent: &str, home: PathBuf, id: &str, project: &Path, resumed: Option<&str>,
    title: Option<&str>, cx: &mut App);   // from_setup = resumed == Some(id) && the record lacks id
pub(crate) fn on_closed(id: &str, cx: &mut App);
pub(crate) fn on_titled(id: &str, title: &str, cx: &mut App);
```
Homes: Claude — `CLAUDE_CONFIG_DIR` else `~/.claude` (reuse `config_dir`); Codex — `CODEX_HOME` else `~/.codex`;
Gemini — `GEMINI_CLI_HOME` (then `.gemini` under it) else `~/.gemini`; opencode — `XDG_DATA_HOME/opencode` else
`~/.local/share/opencode`. Saves go off the UI thread.

- [ ] **Step 1: Failing tests:** `session_home_follows_the_account` (each of the four, with and without its env var);
  `agy_and_custom_have_no_home`; `a_new_session_is_fuxxs` (no resume → from_setup false);
  `a_resumed_unknown_session_is_from_your_setup`; `a_resumed_known_session_stays_fuxxs`;
  `new_after_a_resumed_session_is_fuxxs` (resume X unknown → Started X → `/new` → Started Y: X from_setup, Y not);
  `a_terminal_agentic_claude_tab_records` (the stream-json Claude provider's `Started` is recorded like a Native one);
  `a_fork_is_recorded` (the fork tab's new id is fuxx's, even when its source was from your setup);
  `a_rewind_to_a_new_id_is_recorded`.
- [ ] **Step 2:** Run — FAIL. Implement; the agent tab calls `on_started` on each `Event::Started` whose id differs
  from the last it reported, `on_closed` when the tab closes, the workspace `on_titled` where it stores a title. Run —
  PASS. Gate. Commit `M11az: agent tabs record their sessions`.

### Task 3: Where each agent keeps a session, and deleting it

**Files:** modify `src/providers/mod.rs` (`session_files`, `delete_way`), `src/providers/claude.rs`,
`src/providers/acp/adapter.rs`, `crates/fuxx-codex/src/` (the `thread/delete` request and reply, sans-IO); create
`src/agent_sessions/delete.rs` (runs a `DeleteWay`, blocking, with a 20 s limit) and
`src/agent_sessions/tests/delete.rs`; fixtures as small made-up folders in `test_temp::dir`.

**Interfaces — produces:**
```rust
// Provider (defaults: no files, DeleteWay::None)
fn session_files(&self, home: &Path, project: &Path, id: &str) -> Vec<PathBuf>;   // reads files: off the UI thread
fn delete_way(&self, id: &str) -> DeleteWay;
pub enum DeleteWay { None, Files, Run(Vec<String>), CodexThread }
// fuxx-codex
pub fn delete_thread_request(id: &str, request_id: u64) -> serde_json::Value;
pub fn delete_thread_reply(line: &str, request_id: u64) -> Option<Result<(), String>>;
// agent_sessions
pub(crate) fn delete(entry: &Entry) -> Result<u64, String>;   // freed bytes; runs with entry.env (Task 0)
pub(crate) fn size(entry: &Entry) -> Option<u64>;   // None: unknown (opencode)
```
Claude: the transcript (its project's mangled folder, else any `projects/*` holding `<id>.jsonl`), `<id>/` beside it,
and Task 0's per-id entries (`file-history/<id>`, `session-env/<id>`, `tasks/<id>`, `debug/<id>.txt`). Gemini also
`chats/<id>/` and `tool-outputs/session-<id>/` in the chat's project folder. Gemini: chat files under `tmp/*/chats/` whose name holds the id's first 8 characters
**and** whose start holds the full id. Codex (its own `thread/delete`, found in Task 0's reading, replaces the spec's archive-then-delete: it frees the
space and keeps Codex's list right in one step): rollout files `*-<id>.jsonl` under `sessions/` and `archived_sessions/`
(for size and recency); deleted by `thread/delete` on a one-shot `codex app-server` with the entry's account env.
opencode: no files (size unknown); `Run(["opencode","session","delete",id])` with the account env.

- [ ] **Step 1: Failing tests:** `claude_files_are_the_ids_own` (transcript, `<id>/`, `file-history/<id>`,
  `session-env/<id>`; another id's files untouched); `a_moved_project_still_finds_its_transcript`;
  `gemini_matches_the_full_id`; `codex_rollouts_are_found_in_both_folders`; `opencode_runs_its_own_delete`;
  `delete_thread_round_trips` (fuxx-codex: the request's JSON and an `ok` / error reply); `a_failed_way_deletes_nothing`
  (a `Run` exiting non-zero → `Err`, files intact).
- [ ] **Step 2:** Run — FAIL. Implement; run — PASS (both crates). Gate. Commit `M11az: each agent's session files and
  deleting`.

### Task 4: Settings → Agents — "Sessions fuxx started", Clean and the timer

**Files:** create `src/agent_sessions/views/{mod.rs,group.rs}`, `src/agent_sessions/tests/views.rs`; modify
`src/preferences.rs` (Section::Agents' third group, two `Control`s, labels, ⌘K keywords), `src/appearance.rs`
(`agent_sessions_keep`), `src/prefs.rs` (`agent_sessions_keep_values`), `src/palette_items.rs` (count),
`src/workspace_agent.rs` (`agent_conversations(&self, cx) -> Vec<String>`: every agent tab's live or saved id),
`src/main.rs` (`agent_sessions::start_sweeping(cx)` beside the temp files').

**Interfaces — produces:**
```rust
pub(crate) fn open_ids(cx: &App) -> HashSet<String>;   // every window's Workspace::agent_conversations
pub(crate) struct Summary { pub agent: String, pub count: usize, pub open: usize, pub size: Option<u64> }
pub(crate) fn summaries(cx: &App) -> Vec<Summary>;     // sizes measured off the UI thread by the view
pub(crate) fn take(why: Why, only: Option<&str /*agent*/>, ids: Option<&[String]>, open: &HashSet<String>) -> Tidied;
pub(crate) fn start_sweeping(cx: &mut App);            // hourly, with the setting as it is each time
pub(crate) struct SessionsGroup;                       // Render: the rows + the inline ask
```
Rows in the order Claude, Codex, Gemini, opencode, only agents with entries; the keep row always. Clean asks inline
(as the Accounts page's Remove), counting only what it would take; then runs off the UI thread, then re-measures.

- [ ] **Step 1: Failing tests:** `the_agents_page_has_the_sessions_group` (title, row order, the setting's labels);
  `a_rows_line_reads_well` ("42 sessions · 3 open", "1 session", "5 sessions"); `clean_asks_with_what_it_takes`
  ("Delete 39 sessions (371 MB)? They can't be resumed."; one → "Delete 1 session (…)?"; opencode → no size);
  `agent_sessions_keep_reads_and_defaults` (a bad value warns `agent-sessions-keep "7d": expected off, 30d or 90d`);
  `the_palette_finds_sessions_on_agents`; `open_ids_cover_saved_and_live_ids`.
- [ ] **Step 2:** Run — FAIL. Implement; run — PASS. Gate. Commit `M11az: the Sessions group, Clean and the timer`.

### Task 5: The list — Show sessions, Delete, Resume

**Files:** create `src/agent_sessions/views/list.rs`, `src/agent_sessions/tests/list.rs`; modify
`src/agent_sessions/views/group.rs` (Show sessions), `src/accounts/views/agents_page.rs` or `src/preferences.rs`
(only to swap the Agents page body for the list and back), `src/workspace_agent.rs` (`resume_session(provider, cwd,
id, cx)`: a new agent tab with `TabKind::Agent { conversation: Some(id), .. }`, Settings closed).

The list shows **inside Settings → Agents in place of the page**, with "‹ Agents" back (ruling: a modal over the
Settings panel would be a second layer of overlay). Groups by project (the folder's name, upper-case), newest first;
each row: tick (none when open), title (else "Untitled"), date · size, "open in a tab" or "from your setup", Resume.
Foot: "{n} selected · {size}" and Delete, which asks as Clean does.

- [ ] **Step 1: Failing tests:** `rows_group_by_project_newest_first`; `open_rows_have_no_tick`; `dates_read_well`
  ("Today", "Yesterday", "Dec 5", "Dec 5, 2025"); `the_foot_counts_the_ticked`; `resume_opens_a_tab_on_the_session`
  (the new tab's `TabKind::Agent` carries the id and the project as cwd); `the_empty_list_says_so`.
- [ ] **Step 2:** Run — FAIL. Implement; run — PASS. Gate. Commit `M11az: the sessions list`.

### Task 6: Scenes, the milestone end, docs

**Files:** create `src/ui_shots/agent_sessions.rs` (registered in `mod.rs`, `registry.rs` and ORDER); modify note 99,
`docs/04-Development/40 - Roadmap.md`, `docs/06-Progress-Log/60 - Progress Log.md`, `docs/01-Overview/11 - Features.md`.

- [ ] **Step 1:** Scenes (both themes, a scene-own record and made-up folders): `prefs-agent-sessions` (the group with
  three agents, one with open sessions) and `prefs-agent-sessions-list` (two projects, an open row, a "from your
  setup" row, two ticked, the foot). Run `scripts/ui-shots.sh agent-sessions --png`; look at both.
- [ ] **Step 2:** The milestone end: full `scripts/ui-shots.sh`; the whole-branch review (most capable model; this
  plan's Review focus verbatim); one fix wave; the full screenshot run again.
- [ ] **Step 3: Docs:** note 99 (what was built, the rulings, the on-screen check — the spec's five items), Roadmap
  status, Progress Log entry, a Features line. Commit `M11az: scenes and docs`; merge to master; push on your word.
