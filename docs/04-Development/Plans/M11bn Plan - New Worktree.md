# M11bn — New worktree Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the Worktrees tab's **+** makes a worktree on a new branch, with the files `.worktreeinclude` lists, and opens an
agent or a terminal in it.

**Architecture:** everything git does is one GPUI-free function in `fuxx-git`, `make`: it checks, makes the branch, lets git make
the folder, copies, and takes back only what it made if a step fails. The form is a small state in the panel; what opens
afterwards goes through the doors New agent and the + menu use today.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), the git on this Mac. No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md`, Part 2; look: `mockups/worktrees-tab.html` ("New
worktree", "No worktrees yet").

**Branch:** `m11bn-new-worktree`, off master.

## Checked first (2026-12-28 and 29, git 2.54.0, throwaway repositories, deleted)

| Question | Answer |
|---|---|
| Does git clean up after a `worktree add -b` that fails? | The folder yes, **the new branch no**: it stays after a failed checkout and when the folder wasn't empty. |
| Can fuxx know the branch is its own? | Yes: `update-ref refs/heads/⟨name⟩ ⟨commit⟩ 0…0` only ever creates. Then `worktree add ⟨path⟩ ⟨name⟩` checks it out, right even when a tag has that name. |
| A `post-checkout` hook that fails? | git ends with 3, but the worktree and its branch are whole. |
| How does one look while git fills it? | Listed, `locked initializing`. |
| Which names does git refuse? | `fix login`, `-x`, `HEAD`, `a..b`, `x.lock`, `.hid`. It takes `@`; `valid_branch` already refuses that. `feat` and `feat/x` can't both be branches. |
| What does `.worktreeinclude` match? | `ls-files --others --ignored -X .worktreeinclude`: never a tracked file, and not inside other worktrees. But `.env` also finds `node_modules/x/.env`. |
| What does Claude Code do there? | It doesn't reach into a wholly ignored folder unless the pattern names that folder (its docs). |
| Cost | That listing: 0.13 s in this repository with its 12 GB `target`. `std::fs::copy` clones on APFS: 1 GB in under 1 ms, no space taken. It follows a link. |

## Global Constraints

- Copy, exactly: tooltip and button `New worktree` · `Name` · `From` · `Open` · `Terminal` · `Nothing` · `Cancel` · `Create` ·
  `Creating…` · `One folder so far` · `A worktree is a second folder of this project on its own branch, so two agents don't edit
  the same files.`
- The hint: `Goes in .fuxx/worktrees/⟨name⟩, on a new branch of the same name.` and, only when something is copied, `Copies .env
  and .env.local (.worktreeinclude).`; more than two: `Copies .env, .env.local and 3 more (.worktreeinclude).` No name typed: `…`.
- Under Name, exactly: `Type a name` · `git doesn't take this name` · `A branch has this name` · `Branch ⟨other⟩ is in the way` ·
  `.fuxx/worktrees/⟨name⟩ is there already` · `⟨other⟩ is a worktree: this would go inside it`.
- In the form, exactly: `Commit something first: a worktree starts from a commit.` · `⟨git's line⟩ Nothing was made.` ·
  `⟨file⟩ couldn't be copied: ⟨why⟩. Nothing was made.` · `Not all of it could be taken back. What is left is in ⟨path⟩.` with
  **Show in Finder**. After it is made: `⟨name⟩ was made` with `git said: ⟨line⟩` and/or `Not copied: ⟨files⟩`.
- **Nothing is forced and fuxx removes no folder itself.** Taking back is git's own unforced `worktree remove`, then
  `update-ref -d` with the commit it was made at, and only for a branch this attempt created.
- `.gitignore` is never written, and no file that is already in the new folder is written over.
- No git run, copy or `PATH` check on the UI thread. One worktree is made at a time per window.
- No "ACP" in user-facing words. Agent names come from the presets, never spelled out in the panel. Never run `fuxx` by name.
- New files ≤ 800 lines with a `//!` header and "Must not", tests in sibling `*_tests.rs`. Existing files grow ≤ 50 lines;
  `workspace.rs`, `sidebar.rs` and `changes_panel.rs` gain only fields, arms and calls.
- Not in it: setup commands, ports, moving or renaming one, SSH, a branch that exists already.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by
  name.

## Review Focus

1. A branch of that name appears between the check and git (an agent makes one): the attempt fails and that branch stays —
   Task 2, `a_branch_made_meanwhile_stays`.
2. `.env` in `.worktreeinclude` in a project with `node_modules`: only the project's own are copied — Task 1,
   `a_wholly_ignored_folder_is_not_reached_into`.
3. The new branch has its own `.env`, or a link where a folder was: nothing is written over, nothing lands outside the new
   folder — Task 1, `what_the_branch_has_stays`, `nothing_goes_through_a_link`.
4. A `post-checkout` hook that fails (husky, LFS not installed): you still get the worktree, and what git said — Task 2,
   `a_failing_hook_keeps_it`.
5. A click on From, on another tab or in another project while the form is open or git is at it: the name isn't lost and the
   answer isn't either — Task 3, `leaving_the_name_box_keeps_the_form`; Task 4, `a_failure_waits_for_its_project`.

## Files

```
crates/fuxx-git/src/worktrees/
  include.rs    what `.worktreeinclude` lists and git ignores, and copying it
  make.rs       names, the folder, `make`: the only code that adds a worktree
  remove.rs     gains `take_back`
crates/fuxx-ui/src/components/select.rs         a dropdown and its list (the font's, made shared)
crates/fuxx/src/worktrees_panel/
  new.rs        the form's state and its words;  new_view.rs  draws it, and the empty state
  new_run.rs    reads what the form needs, runs `make`, opens the tab
```

---

### Task 1: What is copied

**Files:** Create `fuxx-git/src/worktrees/include.rs` (+ `include_tests.rs`). Modify `worktrees/mod.rs`.

**Interfaces (Produces):**

```rust
/// Files of `main` that its `.worktreeinclude` lists and git ignores, relative, sorted. Empty: no such file.
/// None: git gave no answer.
pub fn included(git: &Path, main: &Path) -> Option<Vec<PathBuf>>;
/// Whether the file's lines reach into `dir`, a wholly ignored folder: one that isn't a comment or a `!` line has one of
/// `dir`'s names between its slashes.
fn reaches(lines: &str, dir: &Path) -> bool;
pub(super) struct NotCopied { pub file: PathBuf, pub why: String }
/// Copies `files` into `to`; the ones left out (no plain file, or a link in the way).
pub(super) fn copy_in(main: &Path, to: &Path, files: &[PathBuf]) -> Result<Vec<PathBuf>, NotCopied>;
```

- [x] **Step 1: Failing tests,** in real repositories (`repo_tests::Repo`): `no_file_copies_nothing`;
  `only_what_git_ignores_too` (an untracked `notes.txt` it lists: no); `a_tracked_file_is_not_listed`; `an_exclamation_takes_one_out`;
  `a_wholly_ignored_folder_is_not_reached_into` (`.env` gives `.env` and `sub/.env`, where only `sub/.env` itself is ignored,
  not `node_modules/x/.env`); `a_named_folder_is` (`config/s.json` and `config/` with `/config/` ignored);
  `another_worktree_is_never_copied` (line `.fuxx/`, a worktree in it).
- [x] **Step 2: Failing tests, copying:** folders are made as needed; the mode is kept (`0600`); `a_link_gives_its_content`;
  `a_dead_link_or_a_link_to_a_folder_is_left_out`; `what_the_branch_has_stays`; `nothing_goes_through_a_link` (in `to`,
  `config` is a link to a folder outside); a file that can't be read → `NotCopied` naming it.
- [x] **Step 3: Run** `cargo test -p fuxx-git worktrees::include` → FAIL (nothing defined).
- [x] **Step 4: Implement.** `ls-files -z --others --ignored -X ⟨main⟩/.worktreeinclude`, entries ending in `/` dropped; then one
  `check-ignore -z --stdin` over those files and each folder above them (with a `/`). A file stays if it is ignored and its
  topmost ignored folder, if any, is reached.
- [x] **Step 5: Run** → PASS. **Step 6: Gate, commit** `feat: what .worktreeinclude copies (M11bn)`.

### Task 2: Make one, or nothing

**Files:** Create `make.rs` (+ `make_tests.rs`). Modify `remove.rs` (`take_back`), `branches.rs` (`valid_branch` becomes
`pub(crate)`), `worktrees/mod.rs`, `fuxx/src/source_scan_tests.rs`.

**Interfaces:** Consumes `included`, `copy_in`, `list`, `base`. Produces:

```rust
pub const FOLDER: &str = ".fuxx/worktrees";
pub struct Start { pub name: String /* master, origin/x */, pub full: String /* refs/heads/master */ }
/// What the form offers. `starts`: the default branch first, then local ones, then origin's that no local one has.
pub struct Offer { pub main: PathBuf, pub starts: Vec<Start>, pub copies: Vec<PathBuf> }
pub fn offer(git: &Path, home: &Path) -> Option<Offer>;            // none: no main folder (bare), or git failed
pub enum BadName { Empty, Refused, Branch, Beside(String), Folder, Inside(String) }
pub enum NotMade { Name(BadName), NoCommit, Git(String), Copy { file: PathBuf, why: String }, Left { path: PathBuf, why: String } }
pub struct Made { pub at: Listed, pub left_out: Vec<PathBuf>, pub said: Option<String> }
pub fn make(git: &Path, home: &Path, name: &str, from: &str /* Start::full */) -> Result<Made, NotMade>;
/// `make`, with `checked` called once every check has passed and nothing is made yet (the tests' way in between).
fn make_checked(git: &Path, home: &Path, name: &str, from: &str, checked: &dyn Fn()) -> Result<Made, NotMade>;
// remove.rs: whether all of it is gone. The branch only once the worktree is, and only at `commit`.
pub(super) fn take_back(git: &Path, home: &Path, path: &Path, name: &str, commit: &str) -> bool;
```

- [x] **Step 1: Failing tests, names:** each name git refuses in the table, and `@` → `Refused`; `A` beside branch `a` → `Branch`
  (this Mac's disk takes them for one); `feat/x` beside `feat`, and `feat` beside `feat/x` → `Beside`; a folder with files →
  `Folder`, an empty one is fine; `a_name_inside_another_worktree` (worktree `feat`, now detached and its branch gone, then
  `feat/x`) → `Inside`. After each: `git worktree list`, the branches and `info/exclude` as before.
- [x] **Step 2: Failing tests, making:** the branch is at `from`'s commit with no upstream, also from `origin/x` and with a tag
  of the same name on another commit; asked from inside a linked worktree it still goes in the main folder; a submodule's goes in
  the submodule, its own `info/exclude` written; `status` of the main folder says nothing new; `the_line_is_written_once`, on a line
  of its own when the file didn't end with one, and not at all when git already ignores the folder; `.env` is in the new one.
- [x] **Step 3: Failing tests, going wrong:** `a_failed_checkout_leaves_nothing` (a filter that is `required` and fails);
  `a_failed_copy_leaves_nothing`; `a_branch_made_meanwhile_stays` (`checked` makes it, at the same commit);
  `a_failing_hook_keeps_it` (`said` is its line); `what_cant_go_is_named` (a hook writes an untracked file, then the copy fails:
  `Left`, the file and the branch still there); no commit yet → `NoCommit`.
- [x] **Step 4: Run** `cargo test -p fuxx-git worktrees::make` → FAIL.
- [x] **Step 5: Implement `make`,** in order: `list` for the main folder; the name; `from` to its commit; `included`; the line
  `.fuxx/worktrees/` in `rev-parse --git-path info/exclude`; `update-ref` create-only; `worktree add ⟨path⟩ ⟨name⟩` with a cap of
  15 minutes; `copy_in`. After a git that failed, `list` decides: there and not locked is made (`said` keeps git's line), anything
  else is taken back. The line in `info/exclude` stays *(my call: the next one needs it)*, and so do empty parent folders.
- [x] **Step 6: The rule.** `worktrees_go_only_through_git` also says: `"worktree", "add"` only in `make.rs`.
- [x] **Step 7: Run** `cargo test -p fuxx-git` and `cargo test -p fuxx worktrees_go_only` → PASS.
- [x] **Step 8: Gate, commit** `feat: make a worktree, or nothing at all (M11bn)`.

### Task 3: The form

**Files:** Create `fuxx-ui/src/components/select.rs`, `worktrees_panel/{new,new_view}.rs` (+ `new_tests.rs`). Modify `view.rs` (the +,
the empty state), `mod.rs` (one field), `preferences/font_menu.rs` (onto `select`), `new_tab_menu.rs` (its `AgentRow`s made in
one shared function), `ui_shots/worktrees.rs`, `ui_shots/registry.rs`.

**Interfaces:**

```rust
// fuxx-ui
pub struct SelectRow { pub label: SharedString, pub face: Option<SharedString> }
pub struct SelectLook { pub width: Option<f32> /* none: fills */, pub height: f32, pub radius: f32, pub list_width: f32 }
pub struct Select<'a> { pub id: &'static str, pub rows: &'a [SelectRow], pub chosen: usize, pub open: bool, pub look: SelectLook }
pub fn select(s: Select, ui: UiColors, toggle: impl Fn(..), pick: impl Fn(usize, ..)) -> Stateful<Div>;
// new_tab_menu.rs
pub(crate) fn agent_rows(&self, cx: &App) -> Vec<AgentRow>;      // on Workspace; the caller asks `check_agents` when due
// new.rs
pub(super) enum Opens { Agent(usize) /* its preset */, Terminal, Nothing }
pub(super) enum Menu { From, Open }
pub(super) enum Said { Name(String), Form { line: String, left: Option<PathBuf> } }
pub(super) struct Form { pub project: PathBuf, pub name: Entity<NameInput>, pub offer: Option<Offer>, pub from: usize,
    pub opens: Opens, pub menu: Option<Menu> /* the one unfolded */, pub making: bool, pub said: Option<Said> }
pub(super) fn choices(agents: &[AgentRow]) -> Vec<(Opens, String)>;   // found ones, in the presets' order, Terminal, Nothing
pub(super) fn first_choice(agents: &[AgentRow], last: &str) -> Opens;
pub(super) fn hint(name: &str, copies: &[PathBuf]) -> String;
pub(super) fn words(no: &NotMade, name: &str) -> Said;
```

- [x] **Step 1: Failing tests.** `hint` with no name, 0, 1, 2 and 5 files; `words` for every `NotMade` and `BadName`, exactly;
  `choices_leave_out_what_isnt_installed` (still checking counts as there); `the_agent_used_last_is_chosen`, else the first found,
  else Terminal; `leaving_the_name_box_keeps_the_form` (`NameInputEvent::Cancel` with the focus gone) and `escape_closes_it`
  (an open list first); `the_form_goes_with_its_project`, but not while `making`; `plus_needs_a_main_folder` (bare: no +).
- [x] **Step 2: Run** `cargo test -p fuxx worktrees_panel::new` → FAIL.
- [x] **Step 3: Implement the state.** + opens it with Name focused, or closes it, and takes a delete's question away; `offer` is
  read off the UI thread (From shows `…` until then). Typing takes the words under Name away, as `refuse` does already.
- [x] **Step 4: Draw it** to the mockup: under the header, margin 4/10/10, padding 12, radius 10, gap 10, fill `side_field`; labels
  52 wide; fields 28 high, radius 7; hint 11 px dim; Cancel quiet, Create filled. Create is dim while the name is empty, From is
  unread or it is `Creating…`.
- [x] **Step 5: No worktrees yet.** With only the main folder and no form, the card (tile 42, `Icon::Fork`, title, sentence,
  **New worktree**) stands under the main folder's row and the foot goes *(my call: the mockup has no row there, but it says who
  works in that folder)*.
- [x] **Step 6: Scenes:** `worktrees-new` and `worktrees-none` (both themes), `worktrees-new-taken`, `worktrees-new-from-open`,
  `worktrees-new-creating`, `worktrees-new-failed`, `worktrees-new-narrow`. `worktrees-main-only` becomes `worktrees-none`. Look at
  each beside the mockup.
- [x] **Step 7: Run** the tests, these scenes and Preferences' font ones → PASS, the font pictures unchanged.
- [x] **Step 8: Gate, commit** `feat: the new worktree form (M11bn)`.

### Task 4: Create, and what opens in it

**Files:** Create `worktrees_panel/new_run.rs` (+ `new_run_tests.rs`). Modify `refresh.rs`, `delete.rs` and `delete_run.rs` (one
being made), `new_tab_menu.rs` (`new_preset_tab` takes a folder), `workspace_homes.rs`.

**Interfaces:** Consumes `make`, `Form`, `new_agent_like`, `terminal_in_folder`. Produces:

```rust
/// Worktrees being made, whichever window makes them: no row, never deleted. A gpui global.
pub(crate) struct Making(HashSet<PathBuf>);
fn new_preset_tab(&mut self, pane: PaneId, n: usize, in_terminal: bool, folder: Option<PathBuf>, window: .., cx: ..);
```

- [x] **Step 1: Failing tests.** `one_being_made_has_no_row` and `clean_up_leaves_one_being_made` (another window too);
  `an_agent_starts_in_the_new_folder` (its cwd is the worktree, its group the project's, at once);
  `an_agent_without_tabs_of_its_own_runs_in_a_terminal_there`; `nothing_shows_the_new_row` (open, Not in use unfolded, no tab);
  `a_closed_pane_gives_way_to_the_focused_one`; `a_bad_name_comes_back_under_the_field` with the text kept;
  `a_failure_waits_for_its_project` (another project shown meanwhile: seen on coming back); `a_second_create_waits` (+ is dim
  while one is made, its tooltip `Creating ⟨name⟩…`).
- [x] **Step 2: Run** `cargo test -p fuxx worktrees_panel::new_run` → FAIL.
- [x] **Step 3: Implement.** Create, or Enter in Name: `making`, the path into `Making`, `make` off the UI thread, then on the UI
  thread the path out of `Making`, the worktree's project told to `workspace_homes` (so the tab doesn't start in a group of its
  own), the form closed, a fresh pass, and the tab in the pane that had the focus at Create. It takes the focus, as New agent
  does. Cancel while it is made isn't offered; the rest of the panel works.
- [x] **Step 4: What to say after.** `said` or `left_out` show as the panel's one notice, with Close, and the tab opens anyway.
- [x] **Step 5: Run** → PASS; the + menu's own tests unchanged. **Step 6: Gate, commit** `feat: a new worktree with an agent in
  it (M11bn)`.

### Task 5: In the real app, and closing

- [x] **Step 1: Live, in a hidden dev build with its own home folder, on throwaway repositories** (Claude on Haiku), git's own
  list compared after each: Claude, a terminal and nothing; the agent's `pwd`, Files and Changes are the new folder's; `.env` is
  there; the tab is in the project's group from the start; a taken name, a failing hook, a failing checkout; made, then deleted
  from the tab; a repository of 50,000 files, the panel used meanwhile, its longest pause written down.
- [x] **Step 2:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model, given this plan's Review
  Focus; one fix wave; the full screenshot run again.
- [x] **Step 3: Docs.** Note 124 (what was built, what was seen, "Your check"), Roadmap, Scope ("Built …"), [[11 - Features]],
  `STRUCTURE.md`, Plan Tracker, Progress Log. Throwaway repositories, their sessions and pictures deleted.
- [x] **Step 4: Gate, commit** `docs: M11bn built`. Merge and push on your word.
