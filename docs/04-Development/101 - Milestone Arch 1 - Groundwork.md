---
tags: [milestone, architecture]
---

# 101 - Milestone Arch 1 - Groundwork

**Status:** ✅ **built, reviewed and merged to master 2026-12-09** (`3234a17`; not pushed); review below. Nothing a user sees
changes, so there is no on-screen check; it ships with the next release.

Your words: "I want to make our codebase the best practice, easy to read, file not bloated, clear categorization and
separation, clear intent and reusable" → "fold both in" → "keep the prefix, write the design doc" → "yes, M11bf after
the shell phase" → "yes delete both, then start Arch 1".

- Design: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 1)
- Plan: [[Arch1 Plan - Groundwork]]

## What it is

The first of the cleanup's parts: the ground the later ones stand on. The repo is a virtual Cargo workspace with the
app in `crates/fuxx/`; every test sits beside its code instead of inside it; the files the big tabs pulled in with
`#[path]` are real folders; a first foundation crate, `fuxx-base`, holds pieces every part uses; and `cargo xtask`
checks the size budget (understanding moves) and reports what the architecture rules still flag.

## Checklist

- [x] Task 1 — the baseline, and `cargo xtask size` / `tidy` (2026-12-09)
- [x] Task 2 — the app moves to `crates/fuxx/` (2026-12-09)
- [x] Task 3 — tests into sibling files, `#[path]` children into folders (2026-12-09)
- [x] Task 4 — `fuxx-base` (2026-12-09)
- [x] Task 5 — measure, review, docs, merge (2026-12-09; your "A, merge it and refresh the refs")

## What was built (2026-12-09)

- **The workspace.** The root `Cargo.toml` is a virtual manifest: members `crates/*` and `xtask`, the default member
  `crates/fuxx` (so `cargo build` / `run` / `test` at the root act on the app), `[workspace.package]` (the version a
  release bumps), `[workspace.dependencies]` (one version per shared dependency, internal crates too) and
  `[workspace.lints]` (rule 12's table; `fuxx-acp`, `fuxx-codex`, `fuxx-base` and `xtask` use it, the app keeps its own
  until its cleanup). `crate::repo_root()` names the repo for what lives there (`target/ui-shots`,
  `tests/ui-shots-ref`, `assets/`, `examples/`). Scene source lists are repo-relative (`crates/fuxx/src/…`), as git's
  paths and `file!()` are. Scripts, the release workflow and the gate commands follow (`cargo pkgid fuxx`,
  `-p fuxx --features ui-shots`, `cargo test --workspace`).
- **`cargo xtask`.** `size [BASE]`: the size budget, now judging a moved file against its old size (also a move git
  can't see because the file lost most of its lines to its tests), with test files exempt from both rules;
  `scripts/check-file-size.sh` runs it. `tidy [--strict]`: lists files over 800 lines, files without a `//!` header,
  inline `mod tests {` and non-test `#[path]` children (report-only; strict from Arch 4b).
- **Tests beside the code.** 205 inline test modules moved verbatim into `*_tests.rs` siblings (`tests.rs` for a
  `mod.rs`); the 32 `#[path]` children became folders: `agent_tab/` (with `shared/`, `idle/`, `done_card/` inside),
  `file_tab/`, `agent_box/`.
- **`fuxx-base`** (no GPUI anywhere in its tree): `config` (the settings file's reader, was `settings.rs`),
  `test_temp`, `temp_files::{model, store}` (the rules; the app keeps the door that picks the root), `paths::{home,
  home_relative}` (the two `home_dir` copies are gone), and `proc`: the one capped runner, git's and `ssh -G`'s merged,
  with `RunOptions::git` (own session, the cap kills the group) and `RunOptions::plain` (the caller's session, a retry
  on "text file busy", 1 s for output after exit) keeping each caller's behaviour.

**Numbers, before → after:** inline test modules 205 → 0; `#[path]` children 32 → 0; code files over 800 lines
121 → 83; test names identical (3,394 in the app; the 29 that moved are 28 in `fuxx-base` and one source scan that
stayed in the app); a warm one-file rebuild 4 s → 3 s (touching a `fuxx-base` file: 3 s).

## Rulings made while building (the plan's calls, and why)

- **One commit for the move and its path fixes** (the plan had a move-only commit first): after a bare move, `file!()`,
  the logos test, the plugin tests and the scene-source check fail, and every commit must pass.
- **The screenshot proof compares with master's own run, not with zero:** master's full run already reports 469
  scenes "looking different" from `tests/ui-shots-ref/` and 2 failing scenes (`agent-tab-wide`, `link-opens-split`).
  After every task the same 469 differ and the same 2 fail; scores move only in chat and card scenes (`agent-box`,
  `shell-cards`, one `agent-tab` scene), shown to move between two runs of unchanged code. **The stale references are
  an issue of their own** (not this milestone's call).
- **Environment-only exceptions in this session:** two `ssh_control` tests can't make a Unix socket under this
  session's long `$TMPDIR` ("path must be shorter than SUN_LEN") and were skipped here; this session's Homebrew `cargo`
  has no x86_64 standard library, so the universal bundle was proven with the arm slice only (CI builds both).
- `temp_files`' door stays in the app: its root depends on the app's own `cfg(test)` / `ui-shots`.
- The `Setting` trait waits for Arch 3, typed ids and cargo-deny for Arch 2a.
- Commits 4a and 4b build only with tests or `ui-shots` (a stray `cfg` landed on `mod theme`); fixed in 4c, not
  rewritten.

## Left for later parts

- Three test modules with other names stay inline (`agent_markdown` `file_tests`, `providers/claude` `branch_tests`,
  `terminal` `daemon_tests`), and a few more small `#[cfg(test)] mod …` blocks: they leave with their files' phase.
- About 16 direct `$HOME` reads keep their own rules (no empty check, a raw value, an absolute check); about 30
  `.output()` calls have no cap; `agent_process.rs` has its own ETXTBSY retry; `cli::tildify` stays beside
  `paths::home_relative`. Each joins `fuxx-base` when its file moves (Arch 2).
- 83 files over 800 lines and 8 without a `//!` header (`cargo xtask tidy` lists them).

## The review (2026-12-09)

One fresh reviewer (Opus) read the whole branch against the design's phase 1 and the plan: **ready to merge with
fixes**, nothing critical. It checked the runner merge line by line against both old runners (faithful; the one
change is an improvement: the old ssh runner left a child behind when its pipe couldn't be taken), the test inventory
(nothing lost), the repo-root paths and the release path (all hold), and noted the move fixed a quiet bug: scenes
whose sources live in `crates/fuxx-acp` were never planned by `--changed` before.

Fixed (one wave, `62b4b4c`):
- **`--changed` planned every scene for any test-file edit** (the 205 new `*_tests.rs` files are claimed by no
  scene): test files now plan nothing (`a_test_file_plans_nothing`, red then green).
- **`.git-blame-ignore-revs`** (the design asked for it; the plan had dropped it): the three mechanical commits.

**Yours to decide:** the design says a scene that "looks different" is a failure to fix. Master itself already has
469 scenes that differ from `tests/ui-shots-ref/` and 2 that fail, so this milestone was proven against master's own
run instead (same 469, same 2, scores moving only in chat and card scenes that move between two runs of unchanged
code). My proposal: accept that for Arch 1, and refresh the references on master as a chore before Arch 2a, so later
parts are proven against zero.

Minors left for later (the reviewer's): rebuild commits 4a–4b so each builds without tests (they need tests or
`ui-shots` to compile; fixed in 4c); `run_plain` could take its `Command` by value; the `home()` test re-states the
function (a pure `home_from` would test an empty `$HOME`); `fuxx_base::test_temp` is always compiled (a `test-support`
feature would bring back the old guard); the `temp_dir()` source scan covers only the app; the planner's wording still
says `src/`.

## Chore after Arch 1: the screenshot references refreshed (2026-12-09)

Your words: "A, merge it and refresh the refs". `scripts/ui-shots.sh --update-refs` (unfiltered: every scene, every
theme) rewrote `tests/ui-shots-ref/` from master after the merge: 562 references updated, 49 added (scenes that had
none), none removed. A normal full run then reports **20 scenes "looking different" (was 469), all `agent-box`**, the
family whose scores move between runs of unchanged code. Still failing, as before and outside this chore:
`agent-tab-wide` and `link-opens-split` (they have no references; `link-opens-split` expects a temp path starting
`/private`, which this session's `$TMPDIR` isn't). From Arch 2a on, a part is proven against these references.

