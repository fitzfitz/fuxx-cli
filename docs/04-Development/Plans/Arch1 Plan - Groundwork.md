# Arch 1 — Groundwork Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** the repo becomes a virtual Cargo workspace with the app in `crates/fuxx/`, tests out of code files, no
`#[path]` children, a rename-aware size check and a report-only `cargo xtask tidy`, and a first foundation crate
`fuxx-base` (paths, the one process runner, temp files core, config reader, test scratch) — with nothing a user sees
changed.

**Architecture:** five tasks, each ending green. Task 1 builds the tooling the moves need (xtask: size + tidy) and
records the baseline. Task 2 moves `src/` to `crates/fuxx/src/` and fixes every path that assumed the crate sat at
the repo root. Task 3 moves tests and `#[path]` children mechanically. Task 4 extracts `fuxx-base`. Task 5 measures,
reviews and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspaces (virtual manifest, `[workspace.package]`, `[workspace.dependencies]`,
`[workspace.lints]`), GPUI (pinned rev, untouched), bash scripts, GitHub Actions.

**Spec:** `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 1).

## Global Constraints

- **No behaviour change.** No UI, setting, file-format, protocol or wording change. Proof: the same tests (by name;
  moved tests mapped), the full screenshot run matching `tests/ui-shots-ref/` with zero "looks different".
- **Every commit builds and passes the tests.** A move commit carries only the edits the move needs to compile
  (paths, `mod` lines, visibility); logic edits go in their own commits. Use `git mv`.
- **Runs alone.** Before Task 1, ask the user about `m11ai-task9-wip` (2 unmerged commits) and the merged
  `.worktrees/m11ba-idle-tabs` worktree; no other session builds in this repo until Arch 1 merges.
- Branch `arch1-groundwork` off master; merge to master at the end (push only on the user's word).
- Stage files by name (other sessions edit the vault); never `git add -A`.
- GPUI stays at rev `1d2a4b3f7f194184dccadfa7a091d16a06482752`; no dependency version changes.
- `fuxx-base` has no GPUI in its dependency tree.
- New crates (`xtask`, `fuxx-base`) take the lint table of rule 12 through `[workspace.lints]`; `crates/fuxx` keeps
  its lints as they are (rule 12: "the app crate's lints stay as they are until its cleanup").
- Per-task gate, from Task 2 on: `cargo test --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo clippy -p fuxx --all-targets --features ui-shots`, `cargo fmt --all --check`, `scripts/check-file-size.sh`,
  then `scripts/prune-target.sh`. (Task 1 uses today's commands plus `cargo test -p xtask`.) No screenshot scenes per
  task, except Task 2's one full run (it changes the screenshot runner's paths).
- Calls made for this plan (beyond the spec): typed ids join `fuxx-base` in Arch 2a, when the first crate needs one;
  the `Setting` trait comes with Arch 3; the ~30 uncapped `.output()` calls move onto the runner when their files move
  (Arch 2), not here; cargo-deny arrives with the first core crates (Arch 2a).

## Review Focus

1. **Screenshots written or references read from `crates/fuxx/…` instead of the repo root** after the move: PNGs
   must land in `target/ui-shots/` and refs come from `tests/ui-shots-ref/` — Task 2 test
   `shots_and_refs_live_at_the_repo_root`.
2. **`scripts/ui-shots.sh --changed master` plans nothing after the move** (git paths `crates/fuxx/src/…` vs scene
   sources `src/…`) — Task 2 test `a_changed_source_plans_its_scenes`.
3. **The release path breaks at a virtual root** (`cargo pkgid`, `--features` without `-p`, the workflow's path
   filter): Task 2 verification runs `scripts/check-release-tag.sh v0.14.3` and `scripts/bundle-mac.sh --app-only`.
4. **A test silently lost by the extraction** (a body cut at a `}` inside a string, a module that isn't the file's
   tail) — Task 3 xtask tests `keeps_braces_inside_strings` and `refuses_a_module_that_is_not_the_tail`, plus the
   before/after test-name comparison.
5. **git or `ssh -G` behaving differently after the runner merge** (group kill at the cap, ETXTBSY retry, the 1 s wait
   for output after exit) — Task 4 test `ssh_options_keep_the_callers_session` and the moved tests of both runners.

---

### Task 1: Baseline, and the xtask (size check + tidy report)

**Files:**
- Create: `xtask/Cargo.toml`, `xtask/src/main.rs`, `xtask/src/size.rs`, `xtask/src/size_tests.rs`,
  `xtask/src/tidy.rs`, `xtask/src/tidy_tests.rs`, `.cargo/config.toml` (or extend it)
- Modify: `Cargo.toml` (members `["crates/*", "xtask"]`; add `[workspace.lints]` with rule 12's table;
  `crates/fuxx-acp` and `crates/fuxx-codex` switch to `[lints] workspace = true`), `scripts/check-file-size.sh`

**Interfaces:**
- Produces: `cargo xtask size [BASE]` (same rules, output lines and exit code as today's script, plus renames);
  `cargo xtask tidy [--strict]`; in `xtask/src/size.rs`:
  `pub enum ChangeKind { Added, Modified, Renamed { from: PathBuf } }`,
  `pub struct Change { pub path: PathBuf, pub kind: ChangeKind, pub lines_before: Option<usize>, pub lines_after: usize }`,
  `pub enum Verdict { Ok, Warn(String), Fail(String) }`, `pub fn judge(change: &Change) -> Verdict`;
  in `xtask/src/tidy.rs`: `pub struct Report { pub over_800: Vec<(PathBuf, usize)>, pub no_header: Vec<PathBuf>,
  pub inline_tests: Vec<PathBuf>, pub path_children: Vec<PathBuf> }`, `pub fn scan(files: &[(PathBuf, String)]) -> Report`.

- [x] **Step 1: Record the baseline** (before any change, on master's tree):
  `cargo test -- --list --format terse 2>/dev/null | sort > target/arch1/tests-before.txt` and the same with
  `--features ui-shots` into `tests-before-shots.txt`; `cargo test -p fuxx-acp -p fuxx-codex -- --list` into
  `crates-before.txt`; `cargo build --timings` (keep `target/cargo-timings/cargo-timing.html` as
  `target/arch1/timings-before.html`); a warm one-file rebuild: `touch src/status.rs && time cargo build` (note the
  wall seconds); `scripts/ui-shots.sh` (full) reports no scene that looks different. Write the numbers into the
  Task 5 note draft.
- [x] **Step 2: Write the failing tests** in `xtask/src/size_tests.rs`:
  `added_over_800_fails` (Added, 801 → Fail), `added_over_400_warns` (Added, 401 → Warn), `test_files_are_exempt`
  (`a/tests.rs`, `a/foo_tests.rs`, `a/tests/x.rs` at 5000 → Ok), `existing_file_growing_51_fails`
  (Modified 100 → 151 → Fail), `renamed_file_is_judged_against_its_old_size` (Renamed from `src/a.rs`, 1200 → 1200 →
  Ok; 1200 → 1251 → Fail), `renamed_file_shrinking_is_ok`. In `tidy_tests.rs`: `finds_inline_test_module`,
  `finds_path_child_but_not_path_tests` (`#[path = "x_tests.rs"]` is fine, `#[path = "x_child.rs"]` is listed),
  `missing_doc_header_is_listed` (first non-blank line not `//!`), `counts_code_lines_without_tests_files`.
- [x] **Step 3: Run them:** `cargo test -p xtask` → FAIL (functions missing).
- [x] **Step 4: Implement `judge` and `scan`, and the two subcommands.** `size` collects changes with
  `git diff --find-renames --numstat` and `--name-status -M` against `git merge-base HEAD BASE` (default `master`),
  plus untracked `.rs` files, over `crates/**/*.rs`, `src/**/*.rs` and `xtask/**/*.rs`; same messages as the script
  (`FAIL <path>: <n> lines (new file, cap 800)`, `WARN … (new file, soft cap 400)`,
  `FAIL <path>: grew by <n> lines (existing file, cap +50)`, `file sizes ok`), exit 1 on any FAIL. `tidy` walks the
  same trees, prints the four lists with counts, exits 0 (or 1 with `--strict` when any list is non-empty).
  `.cargo/config.toml`: `[alias] xtask = "run --quiet --package xtask --"`. `scripts/check-file-size.sh` becomes
  `exec cargo xtask size "$@"` (its header comment kept, pointing at the xtask).
- [x] **Step 5: Run** `cargo test -p xtask` → PASS; `scripts/check-file-size.sh` → `file sizes ok`;
  `cargo xtask tidy` prints the lists (≈204 inline test modules, 32 `#[path]` children).
- [x] **Step 6: Gate** (today's commands + `cargo test -p xtask`), commit
  `git add xtask .cargo/config.toml Cargo.toml Cargo.lock crates/fuxx-acp/Cargo.toml crates/fuxx-codex/Cargo.toml scripts/check-file-size.sh`
  → `git commit -m "Arch 1 Task 1: xtask size (rename-aware) and tidy (report-only); baseline recorded"`.

### Task 2: The app moves to `crates/fuxx/` (virtual manifest)

**Files:**
- Move: `src/` → `crates/fuxx/src/` (`git mv`, its own commit)
- Create: `crates/fuxx/Cargo.toml` (today's `[package]`, `[dependencies]`, `[dev-dependencies]`, `[features]`;
  `version.workspace = true`, `edition.workspace = true`, `license.workspace = true`)
- Modify: `Cargo.toml` (virtual: `[workspace] members = ["crates/*", "xtask"]`, `default-members = ["crates/fuxx"]`,
  `resolver = "3"`; `[workspace.package] version = "0.14.3"`, `edition = "2024"`, `license`;
  `[workspace.dependencies]` for the internal crates and the deps two or more members use, each member keeping its
  own features; profiles stay here), every `include_str!`/`include_bytes!` that leaves `src/`, the repo-root uses of
  `CARGO_MANIFEST_DIR`, `crates/fuxx/src/ui_shots/{harness,registry,mod}.rs` and every scene's `sources`,
  `scripts/ui-shots.sh`, `scripts/bundle-mac.sh`, `scripts/check-release-tag.sh`, `.github/workflows/release.yml`,
  `AGENTS.md`, `docs/05-Agentic-Workflow/50 - Agentic Workflow.md`, `docs/05-Agentic-Workflow/55 - Releasing.md`,
  `STRUCTURE.md` (top-level tree only: `src/` now under `crates/fuxx/`)
- Test: the harness's and the registry's existing test modules under `crates/fuxx/src/ui_shots/`

**Interfaces:**
- Produces: `crate::repo_root() -> &'static std::path::Path` in the app (`concat!(env!("CARGO_MANIFEST_DIR"),
  "/../..")`, normalised); every runtime path that means the repo (target/ui-shots, tests/ui-shots-ref, examples/,
  assets/) goes through it. Scene `sources` and the registry's `AREAS` files are **repo-relative**
  (`crates/fuxx/src/…`), matching both `file!()` in a workspace member and git's paths.

- [x] **Step 1: Write the failing tests:** `shots_and_refs_live_at_the_repo_root` (`shots_dir()` is
  `<repo>/target/ui-shots` where `<repo>/Cargo.toml` has `[workspace]`; `refs_dir()` is `<repo>/tests/ui-shots-ref`
  and exists); `a_changed_source_plans_its_scenes` (the `--changed` planner given the git path
  `crates/fuxx/src/sidebar.rs` selects at least the sidebar area's scenes; given `docs/x.md`, none). Written against
  the post-move layout, so they fail before the move.
- [x] **Step 2: Run** `cargo test --features ui-shots shots_and_refs a_changed_source` → FAIL.
- [x] **Step 3: The move commit:** `git mv src crates/fuxx/src`; split `Cargo.toml` as above; fix
  `include_str!`/`include_bytes!` paths that leave `src/` (add `../../`; paths inside `src/` unchanged — the compiler
  names every miss); build and test green; commit "Arch 1 Task 2a: the app moves to crates/fuxx (virtual manifest)".
- [x] **Step 4: Repo-root paths:** add `repo_root()`; route `harness::shots_dir`, `harness::refs_dir`,
  `plugin_fetch` tests' `examples/plugins/*`, `logos/tests.rs` `assets/logos`, and `ui_shots/mod.rs`'s source-exists
  check through it; prefix every scene `sources` entry and the registry's `src/ui_shots/` assertion with
  `crates/fuxx/`. Uses that mean the crate itself (`src/`, its `Cargo.toml`) stay on `CARGO_MANIFEST_DIR`.
- [x] **Step 5: Scripts and CI:** `cargo pkgid` → `cargo pkgid fuxx` (bundle, tag check, workflow);
  `--features ui-shots` → `-p fuxx --features ui-shots` (ui-shots.sh, docs); the `--changed` "nothing to run" rule
  looks at `crates/`, `assets/`, `Cargo.*`; release.yml path filter `src/**` → `crates/**` and `xtask/**`, its
  `cargo test` → `cargo test --workspace`; AGENTS.md and notes 50/55 get the new gate commands (version still bumped
  in the root `Cargo.toml`, now under `[workspace.package]`).
- [x] **Step 6: Run** the two tests → PASS; the gate; then the proof:
  test names equal to the baseline (fresh lists `diff`ed against `target/arch1/tests-before*.txt` — identical);
  `scripts/check-file-size.sh` → ok (renames); `scripts/check-release-tag.sh v0.14.3` → exit 0;
  `scripts/bundle-mac.sh --app-only` → builds `fuxx.app`; `scripts/ui-shots.sh` (full) → every scene matches its
  reference; `scripts/ui-shots.sh --changed master` → plans scenes.
- [x] **Step 7: Commit** (by name) "Arch 1 Task 2b: repo-root paths, scene sources, scripts and CI for the
  workspace layout".

### Task 3: Tests into sibling files, `#[path]` children into folders

**Files:**
- Create: `xtask/src/extract_tests.rs`, `xtask/src/extract_tests_tests.rs` (removed again in Step 7)
- Modify: ~204 code files under `crates/fuxx/src/` and `crates/fuxx-*/src/` (each gains a `*_tests.rs` sibling);
  `crates/fuxx/src/{agent_tab,file_tab,agent_shared,agent_idle,agent_done_card,agent_box}.rs` → `…/<name>/mod.rs`
  with their `#[path]` children renamed into the folder (e.g. `file_tab_preview.rs` → `file_tab/preview.rs`)

**Interfaces:**
- Produces (temporary): `pub fn extract(file_name: &str, source: &str) -> Result<(String, String), Refusal>` —
  returns (the code file ending in `#[cfg(test)] #[path = "<stem>_tests.rs"] mod tests;`, the tests file holding the
  module's body one indent level less); `mod.rs` → `tests.rs` with a plain `#[cfg(test)] mod tests;` (refuses when
  `tests.rs` or `tests/` already exists); `main.rs` → `main_tests.rs`.

- [x] **Step 1: Write the failing tests:** `moves_the_tail_test_module` (body, `use super::*;`, nested items and
  doc comments land in the sibling verbatim, one indent less); `keeps_braces_inside_strings` (a `"}"`, a `'{'` and a
  raw string `r#"{ } }"#` inside the module); `keeps_extra_attributes` (`#[cfg(test)] #[allow(clippy::x)] mod tests {`
  → both attributes kept on `mod tests;`); `refuses_a_module_that_is_not_the_tail` (an item after the module's
  closing brace → `Refusal::NotTail`); `mod_rs_goes_to_tests_rs`; `refuses_when_tests_rs_exists`.
- [x] **Step 2: Run** `cargo test -p xtask extract` → FAIL.
- [x] **Step 3: Implement `extract`** with a small tokenizer that skips strings, raw strings, chars and comments when
  matching the module's braces (no new dependency); add `cargo xtask extract-tests <files…>` that writes both files
  and prints refusals.
- [x] **Step 4: Run** `cargo test -p xtask` → PASS. Then run it over every file `cargo xtask tidy` lists; fix the
  refusals by hand (expected: the ~9 files with items after the module, e.g. `plan_progress.rs`,
  `shell_integration.rs`, `browser_js.rs`); test modules not named `tests` (`branch_tests`, `equivalence`, …) stay
  inline and are listed in the milestone note for the phase that moves their file.
- [x] **Step 5: Gate + proof:** test names identical to Task 2's list; commit (by name, the moved pairs)
  "Arch 1 Task 3a: tests out of code files (mechanical)".
- [x] **Step 6: `#[path]` children:** for each of the six parents, `git mv x.rs x/mod.rs` and each child into
  `x/<child>.rs` (its `*_tests.rs` too), drop the `#[path]` lines; scene `sources` follow the new paths; gate;
  `cargo xtask tidy` lists 0 `#[path]` children; commit "Arch 1 Task 3b: #[path] children into folders".
- [x] **Step 7: Remove the extract subcommand and its files** (one-shot), gate, commit.

### Task 4: `fuxx-base`

**Files:**
- Create: `crates/fuxx-base/Cargo.toml` (no GPUI; `[lints] workspace = true`), `crates/fuxx-base/src/lib.rs` (the
  door: `pub mod paths; pub mod proc; pub mod config; pub mod temp_files; pub mod test_temp;`), the modules and their
  `*_tests.rs`
- Move from the app: `settings.rs` → `config.rs`; `test_temp.rs`; `temp_files/{model,store}.rs` and the GPUI-free
  functions of `temp_files/mod.rs`; `git_branch.rs`'s `Ran` and `run_capped*` (with its `setsid`) and
  `ssh_hosts.rs`'s `run_capped` + `spawn_retrying` → `proc.rs`; `workspace::home_dir`, `main.rs`'s copy and
  `sidebar::home_relative` → `paths.rs`
- Modify: every call site (`crate::settings::` → `fuxx_base::config::`, `crate::test_temp` → `fuxx_base::test_temp`,
  the ~20 `std::env::var_os("HOME")` reads → `fuxx_base::paths::home()`, both runners' callers); the app's
  `temp_files` keeps only `row.rs` and `start_sweeping`

**Interfaces:**
- Produces:
  - `fuxx_base::paths::home() -> Option<PathBuf>` (`$HOME`; unset or empty → `None`, as today);
    `fuxx_base::paths::home_relative(path: &Path, home: Option<&Path>) -> String` (sidebar's, verbatim).
  - `fuxx_base::proc::Ran<Out = String>` (as today); `pub struct RunOptions { pub cap: Duration, pub capture_stderr:
    bool, pub own_session: bool, pub retry_text_busy: bool, pub output_grace: Option<Duration> }` with
    `RunOptions::git(cap)` (own session, no retry, no grace — today's git runner) and `RunOptions::plain(cap)` (no
    new session, ETXTBSY retry, 1 s grace — today's ssh runner); `pub fn run(command: Command, input: Option<&[u8]>,
    opts: &RunOptions) -> Ran<(Vec<u8>, Vec<u8>)>`; today's `run_capped_outcome`, `run_capped_bytes`,
    `run_capped_streams` kept on top of it with their signatures.
  - `fuxx_base::config::*` = today's `settings` API unchanged (`Entry`, `parse`, `set_key`, `write_atomic`,
    `settings_path`, `load`, `choice_from_entries`).
  - `fuxx_base::temp_files::{INSTRUCTION, root, dir_for, dir_for_tab, tmpdir_value, claim, clean, sweep, size, Keep,
    size_label, Tidied, size_of}`; `fuxx_base::test_temp::dir` (as today).
- Consumes: nothing from the app.

- [x] **Step 1: Write the failing tests** in `crates/fuxx-base/src/proc_tests.rs`:
  `git_options_kill_the_whole_group_at_the_cap` (`sh -c 'sleep 30 & sleep 30'` under a 200 ms cap → `TimedOut`, and
  no `sleep` of its group left), `ssh_options_keep_the_callers_session` (under `RunOptions::plain` the child's session
  id from `ps -o sess= -p <pid>` equals the test process's), `exit_code_and_output_come_back` (`run` of `printf hi; exit 3` with
  `RunOptions::git` → `Exited(Some(3), (b"hi".to_vec(), Vec::new()))`), plus `ssh_hosts`' ETXTBSY test moved here as `plain_retries_text_busy`. In
  `paths_tests.rs`: `empty_home_is_none` and `home_relative`'s existing cases (moved).
- [x] **Step 2: Run** `cargo test -p fuxx-base` → FAIL (crate empty).
- [x] **Step 3: Move the modules** (`git mv` first, then the edits the move needs), implement `run` so both option
  sets reproduce their old runner exactly; switch call sites; delete the two old runners and the `home_dir` copies.
  `cli::tildify` moves onto `home_relative` only if its existing tests pass unchanged; otherwise it stays and is listed
  in the note. The source-scanning tests in `test_temp.rs` and `stroke_stamps.rs` stay in `crates/fuxx` and keep
  scanning `crates/fuxx/src`.
- [x] **Step 4: Run** `cargo test -p fuxx-base` → PASS; `cargo tree -p fuxx-base | grep -c gpui` → 0; the gate;
  test-name proof (moved tests mapped by name, none missing).
- [x] **Step 5: Commit** (by name) "Arch 1 Task 4: fuxx-base (paths, one process runner, config, temp files core,
  test scratch)".

### Task 5: Measure, review, docs

**Files:**
- Create: `docs/04-Development/101 - Milestone Arch 1 - Groundwork.md`
- Modify: `docs/04-Development/40 - Roadmap.md`, `docs/04-Development/Plans/00 - Plan Tracker (Start Here).md`,
  `docs/06-Progress-Log/60 - Progress Log.md`, `docs/05-Agentic-Workflow/50 - Agentic Workflow.md` (the rules point
  at `crates/fuxx` and `cargo xtask`), this plan's checkboxes

- [x] **Step 1: Measure after:** `cargo build --timings` and the same warm one-file rebuild
  (`touch crates/fuxx/src/status.rs`); both runs side by side in the note; `cargo xtask tidy` counts before → after.
- [x] **Step 2: Full screenshot run** → every scene matches its reference.
- [x] **Step 3: One whole-branch review** on the most capable model against the spec's phase 1 and this plan; one fix
  wave; re-check the fixes; full screenshot run again.
- [x] **Step 4: Docs:** the milestone note (what moved, the calls above, leftovers: non-`tests` test modules,
  `tildify` if kept, the uncapped calls for Arch 2), Roadmap (Arch 1 built, Arch 2a next), Plan Tracker, Progress Log
  entry, note 50's rules and gate commands.
- [ ] **Step 5: Merge** `arch1-groundwork` into master (push only on the user's word); `scripts/prune-target.sh`;
  remove `target/arch1/`.
