# M11bm — The Worktrees tab Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** a tab in the right sidebar lists every working folder of the open git project, who works in each and what it holds
that the default branch doesn't, and deletes a finished one without ever losing work.

**Architecture:** what git says, and whether a worktree may go, are GPUI-free in `fuxx-git`: facts in, a verdict out, and one
`remove` that reads the facts again before it acts. The panel is one more `PanelKind` in a folder of its own; matching tabs
to worktrees is a pure function over a snapshot of every window's tabs. The left sidebar learns a tab's project from the
worktree's own `.git` file.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), the git on this Mac. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md`, Part 1 only; look: `mockups/worktrees-tab.html`.

**Branch:** `m11bm-worktrees-tab`, off master, after Browser 1 is merged.

## Checked first (2026-12-28, throwaway repositories, deleted)

| Question | Answer |
|---|---|
| What does `git worktree remove` refuse? | Changed or untracked files, and a locked one. **Not** ignored files, and **not** a detached one with commits of its own. |
| Is a branch "in the default branch" enough to delete it? | No: the default branch itself passes that test when a linked worktree has it checked out. |
| Does `git update-ref -d` protect a branch in use? | No, it deletes one checked out elsewhere (that folder then says "No commits yet"). It does refuse when the branch isn't at the given commit. |
| How does a worktree name its project? | Its `.git` is a file: `gitdir: ⟨main⟩/.git/worktrees/⟨name⟩`. No git run needed. |
| How does Claude lock one? | `locked claude session ⟨name⟩ (pid 13576 start Mon Dec 28 09:37:21 2026)`; that pid is under the tab's own agent process. |
| Cost | `worktree list` and `rev-list --count` 6 ms each; `git status` 0.02 to 0.28 s per worktree. |

## Global Constraints

- Copy, exactly: tab `Worktrees` · sections `In use`, `Not in use` · `Clean up…` · `Nothing to lose` · `Working ⟨age⟩` ·
  `Waits for you` · `Done ⟨ago⟩` · `Idle` · `Terminal open` · `In use outside fuxx` · `Commits not in ⟨branch⟩` ·
  `Not committed` · `⟨n⟩ more` · `New agent` · `Terminal` · `Delete…` · `Go to tab` · `New agent here` · `Deleting…`.
- Questions, exactly: `Delete ⟨name⟩?` with `The folder goes (⟨size⟩), with files git ignores such as target and .env.` and then
  one of `Its branch goes too: ⟨base⟩ has all of it.` / `Its branch stays: it has ⟨n⟩ commits ⟨base⟩ doesn't.` / `Its branch
  stays.` / nothing (detached). `⟨name⟩ has ⟨n⟩ files not committed` with `Commit or revert them first. fuxx never deletes
  work that is nowhere else.` and **Show the changes**. `Clean up ⟨n⟩ worktrees?` with `Kept: ⟨n⟩ in use or with work of their
  own.` One of anything is singular.
- **`--force` is never passed to git, `-D` never used, and no folder is removed by fuxx itself**: only `git worktree remove`.
  A source rule pins it (Task 1).
- What can't be read blocks: no answer from git, an unknown lock or an unknown default branch never counts as "nothing to lose".
- The default branch is never deleted, nor a branch another worktree has checked out.
- No git run, process list, `lsof`-like call or disk walk on the UI thread. Nothing runs unless the tab shows (or a delete is
  under way). One git at a time.
- Claude's lock text is read only in `providers/claude/`. No new "ACP" in user-facing words. Never run `fuxx` by name.
- New files ≤ 800 lines with a `//!` header and "Must not", tests in sibling `*_tests.rs`. `workspace.rs`, `sidebar.rs` and
  `changes_panel.rs` gain only fields, arms and calls.
- Not in it: `+`, the form, `No worktrees yet`'s button (M11bn). A project with only its main folder shows that one row.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by
  name.

## Review Focus

1. The default branch is checked out in a linked worktree (the main folder being on another branch): deleting that worktree
   must keep the branch — Task 1, `the_default_branch_stays`.
2. Something changes between the question and the click (a new file, a new commit, a tab opened there): nothing goes, and the
   question says the new reason — Task 1, `what_changed_since_the_question_blocks`; Task 4, `a_tab_opened_meanwhile_blocks`.
3. A tab works there in another window, or as `claude` typed in a terminal: the worktree is in use — Task 2,
   `every_window_counts`, `a_lock_under_a_terminal_is_that_tab`.
4. A folder of many gigabytes takes minutes to delete: the row says `Deleting…`, git isn't killed half way, and the rest of the
   panel works — Task 4, `a_long_delete_holds_nothing_up`.
5. A path with spaces, a branch with `/`, a submodule's or a bare repository's `.git`: nothing is mistaken for a worktree or its
   project — Task 1, `odd_names_read_whole`; Task 5, `a_submodule_is_its_own_project`.

## Files

```
crates/fuxx-git/src/worktrees/
  mod.rs        the door; Worktree, worktrees, main_worktree, has_changes as Storage uses them (from worktrees.rs)
  list.rs       Listed, parse_list, list
  read.rs       Base, Holds: what one worktree holds
  judge.rs      Facts → Verdict
  remove.rs     the only code that deletes
  home.rs       a folder's worktree and project, from its `.git` file (Task 5)
crates/fuxx-agent/src/providers/claude/worktree_lock.rs
crates/fuxx-ui/src/components/fold_group.rs      the folding group, for any panel
crates/fuxx/src/worktrees_panel/
  mod.rs        the record (`panel`), WorktreesPanel, refresh
  seats.rs      which tab works in which worktree
  rows.rs       sections, rows and their words, from facts
  view.rs       draws them;  detail.rs  an open row
  delete.rs     the questions, Delete, Clean up
crates/fuxx/src/ui_shots/worktrees.rs            the scenes
```

---

### Task 1: What git says, and what may go

**Files:** `git mv crates/fuxx-git/src/worktrees.rs worktrees/mod.rs` (and its tests), then the four files above; a rule in
`crates/fuxx/src/source_scan_tests.rs`.

**Interfaces (Produces):**

```rust
pub struct Listed { pub path: PathBuf, pub head: String, pub branch: Option<String>, pub main: bool, pub lock: Option<String> }
pub fn list(git: &Path, dir: &Path) -> Option<Vec<Listed>>;   // main first; prunable and bare ones left out
/// The default branch: its short name, and the refs that count as it (the local one, origin's).
pub struct Base { pub name: String, pub refs: Vec<String> }
pub fn base(git: &Path, dir: &Path) -> Option<Base>;
pub struct Line { pub hash: String, pub subject: String }
pub struct Holds {
    pub changes: ChangeList,          // status::changes
    pub ahead: Option<u32>,           // commits no Base ref has; none: no Base
    pub commits: Vec<Line>,           // the newest 20 of them
    pub orphans: bool,                // detached, with a commit no branch, tag or remote has
    pub touched: Option<SystemTime>,  // the newest of its HEAD log and its changed files
}
impl Holds { pub fn files(&self) -> usize }   // paths, not entries: a file staged and edited again is one
pub fn read(git: &Path, at: &Listed, base: Option<&Base>) -> Option<Holds>;

pub enum Lock { None, Live, Gone, Unknown(String) }
pub struct Facts<'a> { pub at: &'a Listed, pub holds: Option<&'a Holds>, pub base: Option<&'a Base>, pub used: bool,
    pub lock: Lock, pub shared: bool /* another worktree has its branch */ }
pub enum Block { Main, Unread, Files(usize), Used, Locked(String), Orphans }
pub enum Branch { Goes, Stays(u32), Kept, None }   // Kept: the default branch, shared, or no Base
pub enum Verdict { Blocked(Block), Goes(Branch) }
pub fn judge(facts: &Facts) -> Verdict;
impl Verdict { pub fn nothing_to_lose(&self) -> bool }   // Goes, and not Stays, and a Base is known

/// `live`: what fuxx knows of the lock and its tabs, asked again just before.
pub fn remove(git: &Path, project: &Path, asked: &Listed, live: &dyn Fn(&Listed) -> (bool, Lock)) -> Result<Branch, Refused>;
pub enum Refused { Blocked(Block), Git(String) }
```

- [ ] **Step 1: Failing tests, parsing.** `list_tests.rs`: `locks_and_detached_read` (`locked` alone gives `Some("")`, a
  reason whole; `detached` gives no branch), `odd_names_read_whole` (`/r/my app/a b`, `feat/x/y`), `a_bare_main_is_left_out`.
- [ ] **Step 2: Failing tests, the table.** `judge_tests.rs`, one per row of the design's Delete table; when several apply
  the first of Main, Unread, Used, Locked, Files, Orphans is told; plus `the_default_branch_stays`, `a_shared_branch_stays`,
  `no_default_branch_is_never_nothing_to_lose`, `a_lock_left_behind_does_not_block`.
- [ ] **Step 3: Failing tests, real repositories** in `test_temp::dir`, `remove_tests.rs`: ignored files go; an untracked file
  blocks; `a_branch_with_its_own_commits_stays` (the branch still at its commit after); a merged branch goes, with its
  `branch.⟨name⟩` settings; `what_changed_since_the_question_blocks` (a file written, then a commit made, after `asked`);
  a detached commit blocks; a stale lock is unlocked, a live one is `Blocked(Locked(_))` and stays locked; a submodule inside
  is `Refused::Git` with git's words and everything still there. `read_tests.rs`: `files` counts a staged and re-edited file
  once; a commit only origin's default branch has isn't `ahead`.
- [ ] **Step 4: Run** `cargo test -p fuxx-git worktrees` → FAIL (nothing defined).
- [ ] **Step 5: Implement.** `base`: origin's default as `sync::base_of` finds it (share that lookup), its local twin when there
  is one, else a local `main` or `master`. `ahead` and `commits`: `rev-list` / `log` of `HEAD --not ⟨refs⟩`; `orphans`:
  `HEAD --not --branches --tags --remotes`. `remove`, in order: list again (path and head as `asked`, else judge what is there now),
  read, `live`, judge; `worktree unlock` for `Lock::Gone` only; `worktree remove ⟨path⟩` with a cap of its own,
  `REMOVE_CAP` 15 minutes; then for `Branch::Goes` `update-ref -d refs/heads/⟨b⟩ ⟨head⟩` and the `branch.⟨b⟩` section. A branch
  that moved meanwhile answers `Kept`, not an error.
- [ ] **Step 6: The rule.** `worktrees_go_only_through_git`: under `worktrees/` and `worktrees_panel/` no `--force`, `"-f"`,
  `"-D"`, `remove_dir`; `"worktree", "remove"` only in `remove.rs`.
- [ ] **Step 7: Run** `cargo test -p fuxx-git` and `cargo test -p fuxx worktrees_go_only` → PASS. Storage's tests unchanged.
- [ ] **Step 8: Gate, commit** `feat: what a worktree holds, and whether it may go (M11bm)`.

### Task 2: Who works where

**Files:** Create `claude/worktree_lock.rs`, `worktrees_panel/{mod,seats}.rs`. Modify `providers/mod.rs`, `claude/mod.rs`,
`acp/provider.rs` (the twin's answer, as `own_helper`), `workspace_sessions.rs` (its window walk made shared).

**Interfaces:**

```rust
// Provider, default None: the process a worktree's lock reason names, when it is this agent's.
fn worktree_lock_pid(&self, _reason: &str) -> Option<u32>;

pub(crate) struct Seat { pub window: Option<WindowHandle<Workspace>> /* none: this one */, pub tab: TabId,
    pub agent: Option<&'static str> /* provider; none: a terminal */, pub title: SharedString, pub status: Status,
    pub since: Option<Instant>, pub pid: Option<u32>, pub folder: Option<PathBuf> }
pub(crate) enum Held { Free, Fuxx(Vec<usize>) /* seats, most urgent first */, Outside }
pub(crate) struct Placement { pub held: Held, pub lock: Lock }
/// Off the UI thread: `real` canonicalizes, `table` is one `ps_table`, `alive` is `proc::alive`.
pub(crate) fn place(listed: &[Listed], seats: &[Seat], table: &[Proc], alive: &dyn Fn(u32) -> bool,
    real: &dyn Fn(&Path) -> PathBuf) -> Vec<Placement>;
impl Workspace { pub(crate) fn worktree_seats(&self, window: Option<..>, cx: &App) -> Vec<Seat>; }
```

- [ ] **Step 1: Failing tests.** `worktree_lock_tests.rs`: the line in the table above → 13576; `claude agent a1 (pid 7)` → 7;
  `on a USB disk`, `(pid 7)` alone and `claude session x` → none. `seats_tests.rs`: `the_deepest_worktree_holds_a_tab` (a
  worktree inside the main folder); `a_sibling_with_the_same_start_is_another` (`/r/app` and `/r/app-2`);
  `a_moved_claude_sits_where_its_lock_is` (folder says main, lock says the worktree: only the worktree);
  `a_lock_under_a_terminal_is_that_tab`; `every_window_counts`; `a_live_lock_of_no_tab_is_outside`; `a_dead_pid_is_gone`;
  `a_reason_nobody_reads_is_unknown`; `a_file_tab_is_no_seat`.
- [ ] **Step 2: Run** `cargo test -p fuxx-agent worktree_lock` and `cargo test -p fuxx worktrees_panel` → FAIL.
- [ ] **Step 3: Implement.** A seat is an agent tab (its folder and `agent_pid`) or a local terminal (what it reported, else its
  shell's own folder by `process_cwd` off the UI thread, else its project; its shell's pid). A lock's pid belongs to the seat
  whose `procs::descendants` hold it. Without a process list (`ps` failed), a lock with a pid is `Live` if `alive`.
- [ ] **Step 4: Run** both → PASS. **Step 5: Gate, commit** `feat: which tab works in which worktree (M11bm)`.

### Task 3: The tab

**Files:** Create `fold_group.rs`, `worktrees_panel/{rows,view,detail}.rs`, `ui_shots/worktrees.rs`. Modify
`workspace_panels.rs` (one line, one field, `load`), `restore.rs` and `workspace.rs` (the saved folds), `changes_panel.rs` (its
`count_pill` moves to `panel_kit`; `in_git`), `ui_shots/registry.rs`.

**Interfaces:**

```rust
// fuxx-ui
pub struct FoldGroup { pub id: &'static str, pub title: &'static str, pub count: usize, pub open: bool,
    pub turned: Option<u64> /* a number per fold: animates once */, pub height: f32 /* its rows' */ }
pub fn fold_group(g: FoldGroup, ui: UiColors, end: Option<AnyElement>, rows: Vec<AnyElement>, toggle: impl Fn(..)) -> Div;
// rows.rs
pub(crate) struct Section { pub used: bool, pub rows: Vec<Row> }
pub(crate) struct Row { pub path: PathBuf, pub name: String, pub main: bool, pub tile: Tile, pub state: State, pub facts: String,
    pub added: u64, pub removed: u64, pub verdict: Verdict, pub seats: Vec<usize>, pub deleting: bool }
pub(crate) fn sections(..the last pass, the seats, sizes, now..) -> Vec<Section>;   // an empty one left out
// restore.rs, newest first, at most 50, only projects with something folded
pub struct SavedFold { pub project: PathBuf, pub used: bool, pub unused: bool }
```

- [ ] **Step 1: Failing tests.** `rows_tests.rs`: the words of every state; `7 files · 4 commits`, `1 file`, `2 commits`, none →
  `Nothing to lose` and the size (no size yet: nothing there, never `0`); not read yet → `…`; `the_main_folder_leads`; a
  detached one is named by its short commit; `an_empty_section_is_left_out`; `a_folder_deleted_outside_drops_its_row`.
  `mod_tests.rs`: `the_tab_needs_a_repository` (unknown and SSH: absent; while another folder of the same window is looked up:
  as before); `a_late_answer_for_another_project_is_dropped`; `it_waits_ten_times_what_a_pass_took` (at least 2 s, at most 30);
  `opening_a_row_closes_the_other`; `folding_a_section_keeps_its_open_row`; `folds_are_kept_per_project`.
- [ ] **Step 2: Run** `cargo test -p fuxx worktrees_panel` → FAIL.
- [ ] **Step 3: The panel's record and refresh.** Key `worktrees`, after Changes; `Icon::GitFork` is new (its
  Lucide file is there already); `shown_when` `ChangesPanel::
  in_git` (rooted in a repository, kept while the next root is looked up). A pass: seats taken on the UI thread; off it `list`,
  `base`, `place`, then `read` per worktree, each answer applied as it comes, redrawn only when it differs. This window's
  statuses are read live when drawing. The state is kept by project (`Listed::main`'s path), so another worktree of the same
  project keeps it. Sizes (`disk::disk_usage`) follow the first pass, one at a time, and again after a delete, for a new
  worktree, or when the tab is shown after 10 minutes *(my call)*.
- [ ] **Step 4: Draw it** to the mockup's sizes: group radius 12, header 36, row 48, tile 28 with the mark on its corner, inset
  10. Colours from `UiColors` only (`side`, `card_lift`, `side_hover`, `count_inks`, `mark_ink`). The header of the section on
  top stays while its rows scroll, as Changes' does. The fold animates its height and chevron over `CHEVRON_TURN` through
  `with_animation`, so Reduce Motion draws it still. Icon buttons have tooltips; names cut at the end, whole in the tooltip.
- [ ] **Step 5: What it does.** A tab's line: `select_tab`, or that window brought forward first (as `at_reach`). A file:
  `open_file_tab(⟨worktree⟩/⟨path⟩, FileMode::Diff)`; a folder entry or a deleted file as Changes handles it. New agent:
  `new_agent_like` in the focused pane with `agents.last_provider()`, else Claude *(my call)*. Terminal: `terminal_in_folder`,
  its project the worktree.
- [ ] **Step 6: Scenes** (both themes for the first two): `worktrees`, `worktrees-open-row`, `worktrees-folded`,
  `worktrees-unused-open`, `worktrees-main-only`, `worktrees-reading`, `worktrees-long-names`, and in
  `right-sidebar` one not in git. Look at each picture beside the mockup.
- [ ] **Step 7: Run** the tests and `scripts/ui-shots.sh` for these scenes and Changes' (the pill moved) → PASS, Changes'
  pictures unchanged. **Step 8: Gate, commit** `feat: the Worktrees tab (M11bm)`.

### Task 4: Delete and Clean up

**Files:** Create `worktrees_panel/delete.rs`. Modify `view.rs`, `detail.rs`, `ui_shots/worktrees.rs`.

**Interfaces:** `enum Question { Delete { at: PathBuf, words: Words, go: bool }, CleanUp { at: Vec<(PathBuf, Option<u64>)>, kept:
usize }, Refused { at: PathBuf, words: Words } }`; `fn question(row: &Row, base: Option<&str>, size: Option<u64>) -> Question`;
`fn clean_up(sections: &[Section]) -> Option<Question>` (none: nothing to clean, so no button); both pure.

- [ ] **Step 1: Failing tests.** `delete_tests.rs`: the words for each `Block` and each `Branch`, exactly, one and many;
  `clean_up_takes_only_nothing_to_lose` (one with a kept default branch counts, one unread doesn't); `a_question_falls_with_
  its_row`; `a_tab_opened_meanwhile_blocks`; `a_long_delete_holds_nothing_up` (rows, folds and other deletes' questions go on;
  that row has no buttons); `clean_up_goes_on_past_a_refusal` (the refused one is named after).
- [ ] **Step 2: Run** `cargo test -p fuxx worktrees_panel::delete` → FAIL.
- [ ] **Step 3: Implement.** The question sits under the list, above the foot; one at a time; it falls when the panel's project
  changes. Delete runs `remove` off the UI thread, one at a time, whichever panel shows; `live` takes fresh seats of every
  window on the UI thread first. A tab that opens there after that check is git's to refuse or yours to close: the row says
  `Deleting…` and offers nothing. `Refused::Blocked` asks again with the new words; `Refused::Git` shows git's own line.
- [ ] **Step 4: Scenes** `worktrees-delete`, `worktrees-delete-files` (both themes), `worktrees-clean-up`, `worktrees-deleting`.
- [ ] **Step 5: Run** → PASS. **Step 6: Gate, commit** `feat: delete a finished worktree, never work (M11bm)`.

### Task 5: Tabs stay with their project

**Files:** Create `fuxx-git/src/worktrees/home.rs`. Modify `workspace_git.rs` (`Places`), `workspace.rs` (`session_group`,
`folder_group`, `sync`'s regroup, a new workspace's place), `sidebar.rs` (the chip), `ui_shots/sidebar.rs`.

**Interfaces:** `pub struct Home { pub main: PathBuf, pub worktree: PathBuf }`; `pub fn home_of(dir: &Path) -> Option<Home>` (up
from `dir` to the first `.git`; none unless that is a file naming `⟨main⟩/.git/worktrees/⟨name⟩`, absolute or relative);
`Places::project_key(&self, key: GroupKey) -> GroupKey`, the one place a worktree's folder becomes its project's.

- [ ] **Step 1: Failing tests.** `home_tests.rs`: from the top and from deep inside; a relative `gitdir`;
  `a_submodule_is_its_own_project` (`…/.git/modules/x`), a bare repository's worktree and a plain folder → none.
  `workspace_git_tests.rs` and `workspace_tests.rs`: a terminal's and an agent-only workspace's group is the main folder's;
  dragged out and back, `placed` is none again; a group closed before stays closed; `a_new_tab_still_starts_in_the_worktree`.
- [ ] **Step 2: Run** `cargo test -p fuxx-git home_of`, `cargo test -p fuxx workspace_git` → FAIL.
- [ ] **Step 3: Implement.** Looked up once per folder: with the saved file at launch, so groups don't jump, and off the UI
  thread for a folder first met later, then regrouped. `session.project` and a workspace's `home` keep the worktree's path.
- [ ] **Step 4: The chip.** A row whose folder is in a linked worktree says `⟨branch icon⟩ ⟨branch⟩` in place of its title or who
  and where; a question, a note, `not live` and `2 running` still win *(my call: a question matters more than a branch)*. The
  branch comes from `ask_branch`, for agent-only workspaces too; `Places::retain` keeps those folders.
- [ ] **Step 5: Scene** `sidebar-worktrees` (both themes). **Step 6: Run** → PASS; the other sidebar scenes unchanged.
- [ ] **Step 7: Gate, commit** `feat: a worktree's tabs stay in their project's group (M11bm)`.

### Task 6: In the real app, and closing

- [ ] **Step 1: Live, in a dev build on a throwaway repository** (Claude on Haiku): Claude enters a worktree mid-conversation
  and its row moves there within one pass; a `claude` typed in a terminal does the same; Claude ended, its lock reads as left
  behind; delete, Clean up and each block once, with git's own list compared after; a 5 GB ignored folder deleted while the
  panel is used; 12 worktrees with the tab open for 5 minutes: fuxx's and git's CPU written down, and none with the tab closed.
- [ ] **Step 2:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model, given this plan's Review
  Focus; one fix wave; the full screenshot run again.
- [ ] **Step 3: Docs.** Note 123 (what was built, the measurements, "Your check"), Roadmap, Scope ("Built …"), [[11 - Features]],
  `STRUCTURE.md`, Progress Log. Throwaway repositories, their sessions and pictures deleted.
- [ ] **Step 4: Gate, commit** `docs: M11bm built`. Merge and push on your word.
