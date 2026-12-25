# Disk Footprint (M11be) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Settings → Storage page: what fuxx and its agents keep on disk (fuxx's places, each agent's folders, each open project's Claude sessions and worktrees), largest first, Show in Finder on every row, Clean on what fuxx made.

**Architecture:** A GPUI-free walk (`fuxx_base::disk`) measures space on disk without following links; `fuxx_git` lists a repository's worktrees and tells whether one has changes. The app's `storage` feature folder turns fuxx's folders, the agents' folders and the open projects into places, measures them in one background job when the page is first shown, and draws them as rows in a new Settings section; the temp-files group moves there.

**Tech Stack:** Rust, GPUI (pinned), `std::os::unix::fs::MetadataExt::blocks`, `git worktree list --porcelain`.

**Spec:** `docs/superpowers/specs/2026-12-25-disk-footprint-design.md`

## Global Constraints

- Nothing is deleted but fuxx's temp folders (the existing Clean) and `Caches/fuxx/update` (Clean, off while `UpdateState::Downloading`). An agent's data and worktrees: Show only.
- Size = space on disk (`st_blocks × 512`), links never followed, unreadable entries skipped.
- Nothing is measured until the Storage page is shown; measuring runs off the UI thread; results stay for the session; "Measure again" re-measures.
- No folder counted twice (compared by real path).
- Section **Storage** after Sessions; lede "What fuxx and your agents keep on this Mac."; the "Temp files" group moves to it from General unchanged.
- Agents' parts: the 6 largest and "Everything else". Agent rows: one per agent ("Gemini and Antigravity · ~/.gemini" for the shared folder); opencode's three folders; account folders (M11aw) under their agent.
- Projects: the git top level of every terminal's folder and agent tab's folder in open workspaces (or the folder when not in a repo); Claude's sessions from the exact paths (project, known folders under it, its worktrees), never a prefix match.
- Copy: "Measuring…", "Measured <time> ago · Measure again", "Sessions fuxx started: N · size", "Manage →", "Nothing kept here.", "changes", "Everything else", "Freed <size>", group titles "fuxx", "Agents", "Projects"; fuxx rows "Temp files", "Downloaded updates", "Plugins", "Browser data", "Logs", "Fonts and settings".
- Architecture rules: feature folder `crates/fuxx/src/storage/` (≤ 3 levels, one door `mod.rs`), GPUI-free parts in crates, tests in sibling files, files ≤ 800 lines, `preferences.rs` grows by wiring only. Never "ACP" in user-facing text. Test folders via `fuxx_base::test_temp::dir`.

## Review Focus

1. A symlink loop or a link to `/` inside an agent folder: the walk must not follow it (counts the link itself) — `disk_usage_does_not_follow_links`.
2. A folder that vanishes or can't be read mid-walk (an agent deleting its cache while measuring): skipped, never a panic — `disk_usage_skips_unreadable`.
3. Two projects whose Claude folder names collide by mangling (`/a/b.c` and `/a/b-c`), or a sibling with a longer name (`app-old`): each counts only its own exact paths — `claude_sessions_are_exact_paths`.
4. Clicking Clean on Downloaded updates while an update is downloading: off, nothing deleted — `update_clean_off_while_downloading`, `clean_updates_refuses_while_downloading`.
5. The page closed and reopened while a measure runs, or "Measure again" clicked twice: one job's results at a time, never mixed — `a_second_measure_replaces_the_first`.

---

### Task 1: Measuring on disk; worktrees

**Files:**
- Create: `crates/fuxx-base/src/disk.rs`, `crates/fuxx-base/src/disk_tests.rs`
- Modify: `crates/fuxx-base/src/lib.rs` (`pub mod disk;`), `crates/fuxx-base/src/temp_files/store.rs` (`size_of` → `disk::disk_usage`)
- Create: `crates/fuxx-git/src/worktrees.rs`, `crates/fuxx-git/src/worktrees_tests.rs`; Modify `crates/fuxx-git/src/lib.rs`

**Interfaces:**
- Produces: `fuxx_base::disk::{disk_usage(path: &Path) -> u64, parts(path: &Path, n: usize) -> Vec<Part>, Part { name: String, path: Option<PathBuf>, bytes: u64 }}` (`path: None` for "Everything else").
- Produces: `fuxx_git::worktrees::{Worktree { path: PathBuf, branch: Option<String> }, parse_worktrees(porcelain: &str) -> Vec<Worktree>, worktrees(git: &Path, dir: &Path) -> Option<Vec<Worktree>>, has_changes(git: &Path, dir: &Path) -> Option<bool>}` (`parse_worktrees` drops the first entry, the main one).

- [ ] **Step 1: Write the failing tests** (`disk_tests.rs`, folders from `test_temp::dir`): `disk_usage_counts_blocks` (a 10 000-byte file: ≥ 10 000 and a multiple of 512), `disk_usage_sums_nested`, `disk_usage_does_not_follow_links` (a link to a folder holding 1 MB: the folder with the link counts < 64 KB), `disk_usage_skips_unreadable` (a `0o000` folder inside: no panic, the rest counted; permissions restored after), `disk_usage_of_missing_is_zero`, `parts_largest_first_and_rest` (entries 5/3/2/1 × 4 KB, `n = 2`: names in order, then `Everything else` with the last two summed and `path: None`), `parts_no_rest_when_all_fit`. `worktrees_tests.rs`: `parse_worktrees_skips_the_main` (porcelain with three `worktree` blocks, one `detached`: two `Worktree`s, branch `Some("feature-x")` from `branch refs/heads/feature-x`, `None` when detached), `a_real_worktree_is_listed_with_changes` (a test repo, `git worktree add ../wt -b wt`: listed; `has_changes` false, then true after writing a file in it).
- [ ] **Step 2: Run** `cargo test -p fuxx-base disk` and `cargo test -p fuxx-git worktrees`. Expected: FAIL (not defined).
- [ ] **Step 3: Implement** both. `disk_usage` walks with `symlink_metadata` (a link counts its own blocks), `blocks() * 512`; `parts` = `read_dir` + `disk_usage`; `worktrees` runs `run_git(git, dir, &["worktree", "list", "--porcelain"])`; `has_changes` runs `status --porcelain`, answers non-empty. `temp_files::store::size_of` calls `disk_usage` (adjust any exact-length assertion in its tests to blocks).
- [ ] **Step 4: Run** the two commands and `cargo test -p fuxx-base temp_files`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(disk): measure space on disk without following links; list worktrees (M11be)`.

### Task 2: The places

**Files:**
- Create: `crates/fuxx/src/storage/mod.rs` (door), `storage/places.rs`, `storage/places_tests.rs`
- Modify: `crates/fuxx-agent/src/providers/claude/history.rs` (the folder name pulled out), `crates/fuxx-agent/src/providers/claude/mod.rs` (re-export), `crates/fuxx/src/main.rs` (`mod storage;`)

**Interfaces:**
- Consumes: Task 1's `Worktree`.
- Produces: `fuxx_agent::providers::claude::project_folder(home: &Path, cwd: &Path) -> PathBuf` (`home/projects/<mangled>`; `transcript_at` uses it).
- Produces (`storage::places`, GPUI-free):
  - `FuxxPlace { TempFiles, Updates, Plugins, BrowserData, Logs, Other }`, `label()` with the Global Constraints' copy; `fuxx_places(home: &Path, dev: bool) -> Vec<(FuxxPlace, Vec<PathBuf>)>`: TempFiles `Library/Caches/fuxx/tmp` (`tmp-dev` when `dev`), Updates `Library/Caches/fuxx/update`, Plugins `Library/Application Support/fuxx/{plugins,plugin-data}`, BrowserData `Library/{WebKit,Caches}/{io.github.fitzfitz.fuxx,fuxx}` minus `Library/Caches/fuxx` itself, plus the `Library/HTTPStorages/io.github.fitzfitz.fuxx*` entries, Logs `Library/Logs/fuxx`, Other: the remaining direct entries of `Library/Caches/fuxx` and `Library/Application Support/fuxx`. Only paths that exist.
  - `AgentPlaces { name: String, agents: Vec<&'static str>, places: Vec<(String, PathBuf)> }` and `agent_places(home: &Path, accounts: &[(String, String, PathBuf)]) -> Vec<AgentPlaces>`: Claude `~/.claude`; Codex `~/.codex`; "Gemini and Antigravity" `~/.gemini` (agents `gemini`, `agy`); opencode `~/.local/share/opencode`, `~/.config/opencode`, `~/.cache/opencode`; each `(agent, label, folder)` account added to its agent's row with its label; only places that exist; a place whose `canonicalize` equals an earlier one dropped; a row with no places left out.
  - `Project { root: PathBuf, claude: Vec<PathBuf>, worktrees: Vec<Worktree> }` and `projects(known: &[PathBuf], top_of: impl Fn(&Path) -> Option<PathBuf>, worktrees_of: impl Fn(&Path) -> Vec<Worktree>, claude_homes: &[PathBuf]) -> Vec<Project>`: known folders grouped under `top_of` (else themselves), one project per root in first-seen order; `claude` = the existing `project_folder(home, p)` for each Claude home and each `p` in {root, known folders under root, worktree paths}, deduped.
- [ ] **Step 1: Write the failing tests** (`places_tests.rs`, a fake home under `test_temp::dir`): `fuxx_places_name_each_folder` (each place's paths; `tmp-dev` only when `dev`; `tmp`, `update`, `plugins` not in Other), `agent_places_only_existing` (only `~/.claude` made: one row "Claude"), `gemini_and_agy_share_one_row`, `opencode_three_folders`, `an_account_joins_its_agent` (`("claude", "Work", folder)` → a second place labelled "Work"), `a_folder_is_counted_once` (an account folder that is a link to `~/.claude`: dropped), `projects_group_by_top_level` (`/r/a`, `/r/b` with top `/r`, and `/x` with none: roots `/r`, `/x`), `claude_sessions_are_exact_paths` (Claude folders for `/r`, `/r/a`, `/r-old` exist; project `/r` with known `/r/a`: `claude` holds the first two only). In fuxx-agent: `project_folder_mangles_slash_and_dot` (`/a/b.c` → `projects/-a-b-c`).
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx storage::places` and `cargo test -p fuxx-agent project_folder`. Expected: FAIL.
- [ ] **Step 3: Implement** as the Interfaces say.
- [ ] **Step 4: Run** the same. Expected: PASS.
- [ ] **Step 5: Commit** `feat(storage): fuxx's, the agents' and the projects' places (M11be)`.

### Task 3: The measure and the rows

**Files:**
- Create: `storage/state.rs`, `storage/state_tests.rs`, `storage/rows.rs`, `storage/rows_tests.rs`, `storage/measure.rs`

**Interfaces:**
- Consumes: Tasks 1–2.
- Produces:
  - `PlaceKey { Fuxx(FuxxPlace), Agent(usize), Project(usize) }` (indexes into `Places`), and `Places { fuxx: Vec<(FuxxPlace, Vec<PathBuf>)>, agents: Vec<AgentPlaces>, projects: Vec<Project> }`.
  - `Measured { key: PlaceKey, bytes: u64, parts: Vec<Part>, changes: Vec<Option<bool>> }` (an agent's parts: one place → `parts(path, 6)`, several → each place as a part; a project's parts: its Claude sum as "Claude sessions", then each worktree; `changes` per worktree).
  - `measure(places: &Places, send: impl FnMut(Measured))` (`measure.rs`, blocking): fuxx's, then agents', then projects'.
  - `StorageState { job: u64, measuring: bool, measured_at: Option<Instant>, places: Option<Places>, sizes: HashMap<PlaceKey, Measured>, open: HashSet<PlaceKey>, freed: Option<u64> }` with `start(&mut self, places: Places) -> u64` (new job id, sizes cleared, `measuring`), `take(&mut self, job: u64, m: Measured)` (ignored unless `job` is current), `done(&mut self, job: u64, now: Instant)`, `toggle(&mut self, key: PlaceKey)`.
  - `Row { Group { title: &'static str, bytes: Option<u64> }, Place { key: PlaceKey, label: String, path: Option<PathBuf>, bytes: Option<u64>, depth: u8, open: Option<bool>, clean: Clean, changes: bool }, Sessions { agent: String, count: usize, bytes: u64 }, Nothing }`, `Clean { None, Ready, Off, Freed(u64) }`, and `storage_rows(state: &StorageState, sessions: &[(String, usize, u64)], downloading: bool) -> Vec<Row>` (the Temp files row is not among them: the page draws the existing `TempFilesRow` first).
- [ ] **Step 1: Write the failing tests:** `state_tests.rs`: `a_second_measure_replaces_the_first` (start → job 1, start → job 2, `take(1, …)` ignored, `take(2, …)` kept), `done_stamps_the_time`. `rows_tests.rs`: `groups_in_order_fuxx_agents_projects`, `unmeasured_rows_have_no_bytes`, `agents_largest_first_folded`, `an_opened_agent_lists_parts_then_sessions` (parts in order, "Everything else" last, then `Sessions` for an agent with an entry in `sessions`; none for one without), `update_clean_off_while_downloading` (`Off` when `downloading`, `Ready` otherwise, `Freed(n)` after a clean), `an_empty_project_says_nothing_kept`, `a_worktree_with_changes`.
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx storage::`. Expected: FAIL.
- [ ] **Step 3: Implement.** A group's bytes is the sum of its places once all are measured (none before). Agents and projects ordered by bytes once measured, first-seen order before.
- [ ] **Step 4: Run** the same. Expected: PASS.
- [ ] **Step 5: Commit** `feat(storage): measure off the UI thread; the page's rows (M11be)`.

### Task 4: The Settings page

**Files:**
- Create: `storage/page.rs` (the `StoragePage` entity and its drawing), `storage/clean.rs` (Downloaded updates' Clean), `storage/clean_tests.rs`
- Modify: `crates/fuxx/src/preferences.rs` (Section::Storage: icon, title, lede; `Control::Storage`; the "Temp files" group moved from General to Storage, then a group with the Storage control; a `StoragePage` made beside `agents_page`; `select`/`shown_as` tell it when it's shown), `crates/fuxx/src/agent_sessions/views/group.rs` (`pub(crate) fn list(&mut self, agent: &str, cx: &mut Context<Self>)` opens that agent's list), `crates/fuxx/src/workspace.rs` (`pub(crate) fn storage_folders(&self, cx: &App) -> Vec<PathBuf>`: every terminal's `folders_now` and every open agent tab's folder, local only), a disk icon asset if none fits.

**Interfaces:**
- Consumes: Task 3; `crate::temp_files::TempFilesRow`; `agent_sessions::entries` and `delete::size` for the per-agent sessions line; `updater::Updates` for `downloading`.
- Produces: `StoragePage::new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self`, `StoragePage::shown(&mut self, cx: &mut Context<Self>)` (measures once per session; "Measure again" calls a fresh `start`). `clean::clean_updates(dir: &Path, downloading: bool) -> Result<u64, String>` (empties `dir`, keeps the folder, returns bytes freed; `Err` while downloading).

- [ ] **Step 1: Write the failing tests:** `preferences_tests.rs`: `storage_section_after_sessions` (`Section::ALL` order, title "Storage", lede exact), `temp_files_group_lives_in_storage` (General has no `TempFiles`; Storage's first group is "Temp files"). `clean_tests.rs`: `clean_updates_empties_the_folder` (a fake `update/` with a zip and a folder: emptied, the folder kept, freed bytes returned), `clean_updates_refuses_while_downloading` (nothing deleted).
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx -- preferences storage`. Expected: FAIL.
- [ ] **Step 3: Implement.** On `shown`: `Places` collected on the UI thread (home, the accounts from `accounts::Store`, `storage_folders`, the Claude homes from the Claude row), `top_of`/`worktrees_of` run inside the background job; one `background_executor` job runs `measure`, sending each `Measured` through a channel; a `cx.spawn` loop `take`s them with `cx.notify()`, then `done`. Rows: depth-indented, a chevron on foldable rows (the Settings row look), size right-aligned with one byte formatter (reuse `temp_files::size_label`), Show → `fuxx_base::proc::open(["-R", path])`, Manage → `Preferences::select(Section::Agents)` and `SessionsGroup::list(agent)`, Clean → `clean_updates` off the UI thread, then `freed` and that row measured again.
- [ ] **Step 4: Run** the same, then `scripts/gate.sh`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(settings): the Storage page (M11be)`.

### Task 5: Scenes, review, fixes, docs

**Files:**
- Create: `crates/fuxx/src/ui_shots/storage.rs`; Modify `ui_shots/registry.rs`, `ui_shots/mod.rs`, any scene that shot General's "Temp files" group.

- [ ] **Step 1: Write the scenes:** `settings-storage` (both themes; fixed results set through `StorageState::take`: the three groups, Claude opened to its parts and its sessions line, a project opened to a worktree with "changes"; a pixel check that the group titles are drawn), `settings-storage-measuring` (before results: "Measuring…"), `settings-storage-manage` (a click on Manage → shows Settings → Agents with Claude's sessions list open).
- [ ] **Step 2: Run** `scripts/ui-shots.sh settings-storage`. Expected: the three pass; then the full `scripts/ui-shots.sh`.
- [ ] **Step 3:** One whole-branch review (Opus), one fix pass (each fix RED→GREEN), the full screenshots again.
- [ ] **Step 4: Docs:** note 112 (checklist, Built, Review and fixes, Your check), Roadmap, Scope "Disk footprint" settled details, Features (a Storage bullet), Progress Log.
- [ ] **Step 5: Commit** `test(ui-shots): the Storage page's scenes (M11be)`, the fixes, `docs: M11be built and reviewed`.
