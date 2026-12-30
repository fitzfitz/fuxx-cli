# M11bp — The branch popup, redrawn: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the branch popup gets the mockup's look, and creates, renames and deletes branches, opens one in a worktree, says who works
where, and shows a way out of a conflict.

**Architecture:** what git does is GPUI-free in `fuxx-git`: `branch_edit` (create, rename, delete, each judged by a function from facts) and
the worktree maker, which learns branches that exist. "Who works where" and "open something in a worktree" leave the Worktrees tab for
`fuxx/src/worktrees/`, which the tab and the popup both use. The popup becomes a folder: pure decisions (`act.rs`), its steps, its drawing.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), the git on this Mac. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-30-branch-popup-design.md`; look and measures: `mockups/branch-popup.html`.

**Branch:** `m11bp-branch-popup`, off master.

**Built 2026-12-30, as a chore** (your word): the record is in note 126 "Chores", not a note 127; only the popup's own scenes were run, not the
whole suite; and Task 7's live run is the scene `branch-popup-real` on real git, the real window not worked by hand.

## Checked first (2026-12-30, git 2.54.0, throwaway repositories, deleted)

| Question | Answer |
|---|---|
| Does `switch --no-track -c ⟨name⟩ ⟨commit⟩` clean up when a changed file is in the way? | Yes: no branch is left. An existing name is refused (128). With `autoSetupMerge=always` it still tracks nothing. |
| A `post-checkout` hook that fails? | git ends with 1, but you are on the new branch. HEAD decides, not the exit code. |
| Is a branch in the middle of a rebase safe from `update-ref -d`? | **No, it is deleted.** `%(worktreepath)` is empty for it, and for every branch stacked in the same rebase (`--update-refs`). The names are in the git folder: `rebase-merge/head-name`, `rebase-apply/head-name`, `rebase-merge/update-refs`; a bisect's is in `BISECT_START`. |
| Can `feat` be renamed to `feat/x`, and back? | Yes. So its own name isn't "in the way". `feat` to `Feat`: refused, "already exists". |
| A branch whose origin twin is gone, renamed? | It keeps the old name as upstream, and the next `git push` is refused. `branch --unset-upstream` clears that. |
| A worktree whose folder is gone? | `%(worktreepath)` still names it; the list calls it prunable (`list` drops it); `switch` and `worktree add` both refuse the branch. |
| Cost | 2,000 branches with subject, author, worktree and commit: 0.05 s. |

## Global Constraints

- Copy, exactly. Box: `Search, or name a new branch`. Card: `You are here` · `⟨n⟩ uncommitted`. Headings: `Local` · `On origin` · `New`.
- Marks: `⟨Agent⟩ working` · `⟨Agent⟩ waits for you` · `⟨Agent⟩ done` · `⟨Agent⟩ idle` · `Terminal open` · `In use outside fuxx` · `Worktree` ·
  `worktree folder missing` · `1 file in the way` / `3 files in the way` · `↑2` `↓1` · `in ⟨main⟩` · `local only` · `gone from origin`.
- New rows: `Create ⟨name⟩` over `A new branch, starting from`; `Check out ⟨name⟩ from origin` over `If someone pushed it since the last fetch`.
- Foot: `Fetched ⟨2m⟩ ago` · `Fetching…` · `Switching…` · `Creating…` · `Copied ⟨name⟩` · `Renamed to ⟨name⟩` · `Deleted ⟨name⟩` · `⟨folder⟩ isn't on this disk`.
- Menu: `Switch` / `Go there` / `See what's in the way` · `Open in a worktree…` · `Copy name` · `Rename` · `Delete…`. Greyed Rename: `The default
  branch keeps its name` · `It is on origin too` · `⟨Agent⟩ is working in it` · `⟨Agent⟩ waits for you in it` · `In the middle of a rebase`. Greyed
  Delete: `The default branch stays` · `Open in a worktree` · `2 commits aren't in main` / `1 commit isn't in main` · `Can't tell if it is merged` ·
  `In the middle of a rebase`.
- The question: `⟨current⟩ → ⟨name⟩`, then what applies of `A new branch, from ⟨main⟩` · `⟨who⟩ is running in this folder` / `⟨n⟩ programs are running
  in this folder` · `1 uncommitted file comes along` / `2 uncommitted files come along` · `⟨n⟩ commits are on no branch: after switching only the
  reflog has them`; `Cancel`, `Switch` or `Create`.
- Steps: `⟨n⟩ files are in the way of ⟨name⟩`, `You changed them here, and that branch has other versions. Commit them first, or open the branch in a
  folder of its own.`, `Back`, `Open in a worktree` · `Open ⟨name⟩ in a worktree`, `Starts from`, `Folder`, `Open with`, `Cancel`, `Open` ·
  `Delete ⟨name⟩?`, `Everything in it is in ⟨main⟩. If it is on origin too, it stays there.`, `Delete`.
- A bad name says the Worktrees tab's words (`A branch has this name` …), from one function.
- **No `-f`, `-M`, `-D`, `--force`; nothing is ever deleted or pushed on origin; a branch that was there before is never taken back.**
- No git, disk or process look on the UI thread. The list shows from the first read, as today; the rest comes after it.
- `Workspace` gains no field (70 is its limit). `anchored(` stays in the kit. No "ACP" in user-facing words; agent names come from the presets.
- New files ≤ 800 lines with a `//!` header and "Must not", tests in sibling `*_tests.rs`. Existing files grow ≤ 50 lines.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name.

## Review Focus

1. Delete or rename while another agent rebases that branch, or one stacked on it: greyed, and refused again right before git — Task 2,
   `a_branch_in_a_rebase_is_held`, `a_rebase_begun_meanwhile_keeps_it`.
2. Someone commits to the branch between the check and Delete: it stays — Task 2, `a_branch_that_moved_stays`.
3. The popup is closed, or its pane, while a worktree is made: the tab still opens, or the Worktrees tab says why not, and a form you were
   filling there isn't lost — Task 4, `a_job_outlives_its_popup`, `a_popups_worktree_leaves_the_form`.
4. Type a name and press Enter before the first read lands: nothing is created, and nothing is lost — Task 6,
   `enter_before_the_read_creates_nothing`.
5. A very long branch name in a narrow window: the name is cut, the mark and ⋮ stay whole — Task 5, scene `branch-popup-narrow`.

## Files

```
crates/fuxx-git/src/
  branch_name.rs      BadName and the rules for a branch's name (from worktrees/make.rs)
  branch_edit/        mod.rs · create.rs · rename.rs · delete.rs · held.rs (who holds a branch mid-rebase or mid-bisect)
  worktrees/spot.rs   the next free folder for a branch;  make.rs gains `On`
crates/fuxx-ui/src/components/
  overlay_panel.rs    `Edge`: the soft rim, corners and layered shadow, as an option
crates/fuxx/src/worktrees/         who works where, and opening something in one: the Worktrees tab's and the popup's
  seats.rs place.rs steps.rs worked.rs (moved)  look.rs  state.rs  making.rs  opens.rs
crates/fuxx/src/branch_switcher/
  mod.rs (the door, the entity)  read.rs  fetch.rs  switch.rs  list.rs  open.rs (Workspace)  shots.rs
  act.rs (what a row says and does: pure)  create.rs  way.rs  tree.rs  menu.rs  job.rs
  view.rs  row_view.rs  step_view.rs  motion.rs
crates/fuxx/src/ui_shots/branch_popup.rs      the new scenes
```

---

### Task 1: Split, nothing changed

**Files:** `fuxx/src/branch_switcher.rs` → `branch_switcher/{mod,read,fetch,switch,list,view,open,shots}.rs`, its tests beside them. The worktrees panel's
`seats`, `place`, `steps`, `worked` (+ tests) → `fuxx/src/worktrees/`; `refresh::look` → `look.rs`; `State`, `told` → `state.rs`; `Making` → `making.rs`;
`Opens`, `choices`, `first_choice`, `go_to_seat`, `open_made` → `opens.rs`. Modify the scenes' `sources`, `main.rs`, `STRUCTURE.md`.

**Interfaces (Produces),** all `pub(crate)`:

```rust
// worktrees/look.rs: what `Known` starts from. Known::from(Look).
pub struct Look { pub home: PathBuf, pub listed: Vec<Listed>, pub base: Option<Base>, pub seats: Vec<Seat>, pub places: Vec<Placement> }
pub fn look(git: &Path, root: &Path, seats: Vec<Seat>, making: &Making) -> Option<Look>;
// worktrees/opens.rs
pub enum Opens { Agent(usize), Terminal, Nothing }
impl Workspace { pub fn open_in_worktree(&mut self, opens: Opens, path: PathBuf, home: Option<Home>, pane: Option<PaneId>, window: .., cx: ..); }
```

- [x] **Step 1:** Run the four `branch-switcher*` scenes, `worktrees-*`, and those of `overlays.rs` and `agent_box.rs` that name the switcher; keep
  their pictures in `$TMPDIR`.
- [x] **Step 2:** Move. Only paths, visibility and module headers change. The panel depends on `worktrees/`, never the other way.
- [x] **Step 3:** Run `cargo test -p fuxx` and those scenes → PASS, every picture the same bytes.
- [x] **Step 4: Gate, commit** `refactor: the branch switcher in files, who works where on its own (M11bp)`.

### Task 2: Branches: read more, create, rename, delete

**Files:** Create `fuxx-git/src/branch_name.rs`, `branch_edit/*` (+ tests). Modify `branches.rs`, `branch_list.rs`, `worktrees/{make,remove}.rs`, `lib.rs`,
`fuxx/src/source_scan_tests.rs`.

**Interfaces (Produces):**

```rust
// branch_list.rs: LocalRef gains `subject: String, commit: String, worktree: Option<PathBuf>`; RemoteRef `subject, author`.
pub enum FileState { Modified, Staged, Deleted, New }
// branches.rs: Snapshot::dirty becomes HashMap<PathBuf, FileState>.
pub fn in_way(dirty: &HashMap<PathBuf, FileState>, changed: &HashSet<PathBuf>) -> Vec<(PathBuf, FileState)>;   // sorted by path
pub fn changed_at(git: &Path, root: &Path, full: &str) -> Option<HashSet<PathBuf>>;   // `changed`, for any whole ref
pub fn merged(git: &Path, root: &Path, base: &Base) -> Option<HashSet<String>>;       // local branches wholly in one of its refs
// branch_name.rs: BadName moves here (worktrees re-exports it).
pub fn bad_branch(git: &Path, root: &Path, name: &str, branches: &[String]) -> Option<BadName>;   // Empty, Refused, Branch, Beside
pub fn tidy(typed: &str) -> String;                                                   // trimmed, each run of spaces one `-`
// branch_edit
pub enum NotDone { Name(BadName), Rename(NoRename), Delete(NoDelete), Moved, Git(String) }
pub fn held(git: &Path, root: &Path) -> Option<HashSet<String>>;      // mid-rebase or mid-bisect, in any worktree
pub fn create(git: &Path, root: &Path, name: &str, from: &str /* a whole ref, or HEAD */) -> Result<(), NotDone>;
pub enum NoRename { Default, OnOrigin, Held }
pub fn may_rename(b: &LocalRef, base: Option<&Base>, origin: &[RemoteRef], held: Option<&HashSet<String>>) -> Result<(), NoRename>;
pub fn rename(git: &Path, root: &Path, old: &str, new: &str) -> Result<(), NotDone>;
pub enum NoDelete { Default, Worktree, Held, Ahead(u32), Unknown }
pub struct DeleteFacts<'a> { pub branch: &'a LocalRef, pub base: Option<&'a Base>, pub held: Option<bool>, pub ahead: Option<u32> }
pub fn may_delete(f: &DeleteFacts) -> Result<(), NoDelete>;           // in that order; no base, held or ahead: Unknown
pub fn ahead(git: &Path, root: &Path, commit: &str, base: &Base) -> Option<u32>;      // rev-list --count ⟨commit⟩ --not ⟨refs⟩
pub fn delete(git: &Path, root: &Path, name: &str, commit: &str) -> Result<(), NotDone>;
```

- [x] **Step 1: Failing tests, reading:** a subject with a tab and an emoji; `worktree` for one another worktree has, also when its folder is gone;
  `FileState` for `??`, `A `, `M `, ` M`, `MM`, ` D`, a rename and a conflict → New, New, Staged, Modified, Modified, Deleted, New, Modified;
  `merged` with only origin's main ahead of the local one; a squash-merged branch isn't in it.
- [x] **Step 2: Failing tests, names:** `tidy(" my  new branch ")` = `my-new-branch`; `Feat` beside `feat` → `Branch`; `feat` beside `feat/x` → `Beside`;
  the Worktrees tab's own name tests still pass.
- [x] **Step 3: Failing tests, create:** at main while on another branch, with changes that come along; at a detached HEAD; no upstream with
  `autoSetupMerge=always`; `a_refused_create_leaves_no_branch`; `a_tag_of_that_name_changes_nothing`; `a_failing_hook_still_created_it`.
- [x] **Step 4: Failing tests, rename:** the config and the reflog follow; a worktree on it follows; `feat` → `feat/x` works; `feat` → `Feat` →
  `Name(Branch)`; `a_gone_upstream_is_dropped` (then `git push -u origin HEAD` works); each `NoRename`, no answer about `held` counting as held.
- [x] **Step 5: Failing tests, delete:** one per row of the spec's table; `a_branch_in_a_rebase_is_held` (its own, a stacked one, a bisected one, and in a
  worktree whose folder is gone); `a_rebase_begun_meanwhile_keeps_it`; `a_branch_that_moved_stays` → `Moved`; its `branch.⟨name⟩` section goes too;
  origin's stays.
- [x] **Step 6: Run** `cargo test -p fuxx-git` → FAIL.
- [x] **Step 7: Implement.** `held` reads the files named in "Checked first" in the common git folder and in each `worktrees/*` under it, so a missing
  folder counts. `rename` and `delete` read their facts again themselves and judge right before git; `delete` ends in `delete_ref` with the
  commit it was asked for. `create` is the `switch -c` above, and asks HEAD whether it worked.
- [x] **Step 8: The rule.** `worktrees_go_only_through_git` covers `branch_edit/` and `branch_switcher/`, forbids `"-M"` too, and allows `"branch", "-m"`
  only in `rename.rs`.
- [x] **Step 9: Run** → PASS. **Step 10: Gate, commit** `feat: create, rename and delete a branch, or say why not (M11bp)`.

### Task 3: A worktree on a branch that exists

**Files:** Create `fuxx-git/src/worktrees/spot.rs` (+ tests). Modify `make.rs`, `remove.rs`, `branches.rs`.

**Interfaces (Produces):**

```rust
pub enum On<'a> { New { name: &'a str, from: &'a str }, Local(&'a str), Origin(&'a str) }
/// Makes it at `at`. `make` stays for the Worktrees tab: On::New in the folder of its name.
pub fn make_on(git: &Path, home: &Path, on: &On, at: &Path) -> Result<Made, NotMade>;
/// `.fuxx/worktrees/⟨branch⟩` in the main folder, or the next free one: the number goes on the first part that is in the way.
pub fn spot(git: &Path, home: &Path, branch: &str) -> Option<PathBuf>;
// branches.rs, out of `switch`: the local branch that tracks origin's, and what takes it back.
pub(crate) fn track(git: &Path, root: &Path, name: &str) -> Result<Tracking, String>;   impl Tracking { pub(crate) fn undo(&self, ..); }
// remove.rs: `made`: the commit this attempt made branch `on` at; none: the branch was there before, and stays.
pub(super) fn take_back(git: &Path, home: &Path, path: &Path, on: &str, made: Option<&str>) -> Rest;
```

- [x] **Step 1: Failing tests, `spot`:** free → `feat/x`; a file there → `feat/x-2`, that one too → `feat/x-3`; a worktree at `feat` → `feat-2/x`;
  an empty folder is free; asked from a linked worktree it is still in the main folder.
- [x] **Step 2: Failing tests, `make_on`:** Local at its commit, its upstream untouched; Origin with a local twin that tracks it; `.env` copied for
  both; one checked out elsewhere → git's words; `at` taken meanwhile → `Name(Folder)`.
- [x] **Step 3: Failing tests, halfway:** a failing checkout and a failing copy, for Local (`a_branch_from_before_stays`: same commit, same config)
  and Origin (`only_the_twin_it_made_goes`: branch and its two keys gone, origin's there); a twin that moved meanwhile stays, and is named.
- [x] **Step 4: Run** `cargo test -p fuxx-git worktrees` → FAIL. **Step 5: Implement;** `switch` uses `track`, its tests unchanged.
- [x] **Step 6: Run** → PASS. **Step 7: Gate, commit** `feat: a worktree on a branch that is there already (M11bp)`.

### Task 4: What a row says and does, and the job behind it

**Files:** Create `branch_switcher/{act,job}.rs` (+ tests). Modify `read.rs`, `open.rs`, `worktrees/{making,opens}.rs`, `worktrees_panel/{making,new_run}.rs`.

**Interfaces:** Consumes Tasks 1–3. Produces:

```rust
// act.rs: pure, no gpui
pub(super) enum There { Here(usize /* its seat, the one that needs you most */), Free, Outside, Missing }
pub(super) struct Facts { pub at: HashMap<PathBuf, There>, pub base: Option<Base>, pub merged: HashSet<String>, pub held: Option<HashSet<String>> }
pub(super) enum Mark { Who(String, Status), Terminal, Outside, Worktree, Missing, InWay(usize), Track { up: u32, down: u32 }, InMain(String), LocalOnly, Gone }
pub(super) fn mark(row: &Row, facts: Option<&Facts>, seats: &[Seat]) -> Option<Mark>;
pub(super) enum Act { Ask, Way, GoTo(usize), OpenWith(PathBuf), Missing(PathBuf), Wait }
pub(super) fn act(row: &Row, facts: Option<&Facts>) -> Act;                 // Wait: it has a worktree and `facts` aren't in yet
pub(super) fn runs_here(at: &Path, look: &Look, programs: &[(TabId, PathBuf, String)]) -> Vec<String>;
// job.rs
pub(crate) enum Start { New { from: String }, Local, Origin, There /* the folder is there: only open */ }
pub(crate) struct Job { pub project: PathBuf, pub main: PathBuf, pub branch: String, pub start: Start, pub at: PathBuf, pub opens: Opens }
impl Workspace { pub(crate) fn run_worktree_job(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) -> bool; } // false: one is being made
```

- [x] **Step 1: Failing tests, pure.** `mark`: two that apply, for each neighbour in the spec's order; even → none; before `facts`, one with a worktree
  says `Worktree` and none says `in main`. `act`: one per row of the spec's ↵ table, and `Wait`. `runs_here`: an agent tab counts; one in a worktree
  inside the folder doesn't; a terminal with Claude in it counts once.
- [x] **Step 2: Failing tests, the job.** `the_tab_opens_in_its_worktree` (cwd, the project's group, the pane that had the focus);
  `a_job_outlives_its_popup`; `a_closed_pane_gives_way_to_the_focused_one`; `a_failure_with_the_popup_closed_is_in_the_worktrees_tab`;
  `a_popups_worktree_leaves_the_form` (a half-typed form of that project stays); `one_at_a_time` (the tab's + is dim meanwhile, and the other way round).
- [x] **Step 3: Run** → FAIL. **Step 4: Implement.** After the first read, one background pass gathers `look`, `merged`, `held` and which folders are
  there; seats are read again as the window's agents change, so the words stay live. The job's name lives in `WorktreesPanel`, beside
  `being_made`; `made` splits into "it arrived" and "close the form". A window gone: `Making` ends as it does today.
- [x] **Step 5:** The question before a switch uses `runs_here`, waiting for the pass if it must.
- [x] **Step 6: Run** → PASS. **Step 7: Gate, commit** `feat: who works where in the branch popup, and opening one in a worktree (M11bp)`.

### Task 5: The look

**Files:** Create `branch_switcher/{row_view,step_view,motion}.rs`, `ui_shots/branch_popup.rs`. Modify `view.rs`, `overlay_panel.rs`, `ui_shots/{branch,registry,mod}.rs`.

**Interfaces (Produces):**

```rust
pub struct Edge { pub rim: f32 /* alpha */, pub radius: f32, pub lift: Vec<BoxShadow> }
impl Edge { pub fn plain(ui: &UiColors) -> Edge /* today's */; pub fn soft(ui: &UiColors) -> Edge }
pub fn shell_edged(ui: &UiColors, width: f32, edge: Edge) -> Div;     // `shell` and `shell_rounded` go through it, unchanged to look at
// motion.rs
pub(super) const GLIDE: u64 = 130; pub(super) const STEP: u64 = 220; pub(super) const MENU: u64 = 140;
pub(super) fn height_ms(from: f32, to: f32) -> u64;                   // 150 up to 220, longer the further
pub(super) struct Glide { .. }  // from, to, a turn count: a new target starts where the light is now
```

- [x] **Step 1: Failing tests:** `height_ms` at 0, 100 and 600; `a_new_target_starts_where_the_light_is`; `no_motion_when_it_is_off` (Reduce Motion, and
  Animations off); `keys_go_on_during_a_step` (Esc 1 ms after a step opens it goes back).
- [x] **Step 2: Run** → FAIL. **Step 3: Draw it** to the mockup's last values: 600 wide; search row 54, text 16; rows pad 8/12, radius 8, right 26 with ⋮
  (18 × 28) in it; list at most 404; light .085 dark, .075 light; rim .08 / .09; corners 16; card accent 7 %; hairline under the search; fades 22 and
  40; steps pad 24/24/20, title 17/24; buttons 32, radius 8. Colours come from the kit, no literal one.
- [x] **Step 4: Narrow** (under 480): the folder in the search row goes; who is the agent's name alone; `3 in the way`; the name is cut, never the mark.
- [x] **Step 5: Over a page:** the hole follows the height; if a recording shows it flicker, the height jumps there.
- [x] **Step 6: Scenes,** dark and light unless said: `branch-popup-list`, `-marks`, `-ask`, `-fetching`, `-empty` (`No other branch`), `-narrow`
  (dark, a name of 120 letters), `-over-page` (dark), `-still` (dark, Reduce Motion). The old four keep what they assert, with the new words.
  Look at each beside the mockup; every other overlay's picture is unchanged.
- [x] **Step 7: Gate, commit** `feat: the branch popup's new look (M11bp)`.

### Task 6: The five additions, wired in

**Files:** Create `branch_switcher/{create,way,tree,menu}.rs` (+ tests). Modify `switch.rs`, `list.rs`, `main.rs` + `main_tests.rs`, `help_shortcuts.rs`.

**Interfaces:** `enum Step { List, Ask(Ask), Way(Way), Tree(Tree), Delete(Delete) }`; the menu and a rename lie over `List`. Keys: `cmd-enter`, in
`BranchSwitcher`; `tab` in `(BranchSwitcher && naming) > NameInput`; `right` in `(BranchSwitcher && atend) > NameInput`; `left`/`right` in
`BranchSwitcher && tree`. Elsewhere ← → stay the caret's.

- [x] **Step 1: Failing tests, create:** `enter_before_the_read_creates_nothing` (the text stays, and the row comes with the read); no row for a name a
  local or origin branch has, nor with no commit yet; ⇥ goes main → current → main, and isn't offered on main or with no default branch; main is the
  local one, origin's only when there is none; detached, current reads as its short hash; conflicts counted at main, none at current; a bad name's
  words on the row and a dead ↵; ↵ asks, then `create`; ⌘↵ goes to the worktree step.
- [x] **Step 2: Failing tests, the steps:** Way lists each file with its state, ↵ and ⌘↵ go to Tree, Esc to the list with the same row lit; Tree shows
  `spot`'s folder, the last agent used, ← → round the ones installed and Terminal; `the_folder_was_taken_meanwhile` reads `spot` again and says so; while
  it is made the step says `Creating…` and Esc closes the popup, not the job.
- [x] **Step 3: Failing tests, the menu:** its items for each kind of row, with the reasons (`…` while a count is read); → only with the caret at the end;
  ⋮ and a right click; Rename starts with the name selected, Esc leaves it, a refusal is said in the row, and the renamed row stays lit; Delete asks,
  then the next row is lit; a refusal is in the foot, and the list is read again; nothing answers while git is at it.
- [x] **Step 4: Run** → FAIL. **Step 5: Implement.** Switching, creating, going there and opening one close the popup; the rest leave it open.
- [x] **Step 6: Scenes,** dark and light: `branch-popup-new`, `-new-bad`, `-way`, `-way-long`, `-tree`, `-tree-making`, `-menu`, `-rename`, `-delete`.
- [x] **Step 7: Run** the tests and these scenes → PASS. **Step 8: Gate, commit** `feat: create, open in a worktree, rename and delete from the branch
  popup (M11bp)`.

### Task 7: In the real app, and closing

- [x] **Step 1: Live, in a hidden dev build with its own home folder, on throwaway repositories** (Claude on Haiku), git's own list compared after each:
  switch, create from main and from current, ⌘↵ on a new, a local and an origin branch, go there, a conflict to a worktree, rename, delete, a rebase in a
  worktree, a worktree whose folder was moved; the popup closed while a repository of 50,000 files gets one; opening the popup with 2,000 branches, timed
  beside master's build: not slower.
- [x] **Step 2:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model, given this plan's Review Focus; one fix wave; the full
  screenshot run again.
- [x] **Step 3: Docs.** Note 127 (what was built, what was seen, "Your check"), Roadmap, Scope ("Built …"), [[11 - Features]], `STRUCTURE.md`, Plan Tracker,
  Progress Log. Throwaway repositories, their sessions and pictures deleted.
- [x] **Step 4: Gate, commit** `docs: M11bp built`. Merge and push on your word.
