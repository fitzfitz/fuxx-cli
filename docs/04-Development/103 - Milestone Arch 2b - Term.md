---
tags: [milestone, architecture]
---

# 103 - Milestone Arch 2b - Term

**Status:** ✅ **built and reviewed 2026-12-13, merged to master and pushed 2026-12-13** (`72aebad`). **Your three checks on the real
app passed 2026-12-14** ("all good"). Nothing a user sees changes; it ships with the next release.

Your words: "2c right after 2b, go" (2026-12-13) → "keep going". The scope ("`fuxx-term` only; `fuxx-agent` becomes
Arch 2c") was yours on 2026-12-11.

- Design: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2, second part)
- Plan: [[Arch2b Plan - Cores]]
- Before it: [[102 - Milestone Arch 2a - Cores]]. Next: **Arch 2c — `fuxx-agent`** (plan written when it starts).

## What it is

The terminal core is its own GPUI-free crate, `crates/fuxx-term`: the engine and its screen, the child on a
pseudo-terminal, what the output says (marks, blocks, command names, status), keys, mouse and links, the background
service with its sessions and client, and SSH. It builds and tests on its own (`cargo test -p fuxx-term`;
`cargo tree -p fuxx-term | grep gpui` finds nothing). Its ties back into the app are cut: it draws with `TermColors`,
not the app's `Theme`, and the service's banners, sound, banner clicks and "open fuxx" go through a `DaemonHost` the
app implements.

## Checklist

- [x] Task 1 — baseline and pins (`terminal_cell_colours_are_unchanged`, `vt_snapshot_bytes_are_unchanged`) (2026-12-13)
- [x] Task 2 — the small back-edges cut: `plain_text` → `fuxx_base::text`, the word helpers → `command_name`,
  `TermColors`, `term_dims`, the temp-folder claim (2026-12-13)
- [x] Task 3 — the daemon's banners and sounds behind `DaemonHost` (2026-12-13)
- [x] Task 4 — five big files split in place, history kept (2026-12-13)
- [x] Task 5 — `fuxx-term`: move, lint clean-up, callers' paths (2026-12-13)
- [x] Task 6 — measure, screenshots, review, fix wave, docs, merge (2026-12-13)
- [x] Your checks on the real app (below) (2026-12-14, "all good")

## What was built (2026-12-13)

| | |
|---|---|
| **`crates/fuxx-term`** | `terminal/` (mod, `io`, `replica`, `screen`), `grid`, `colors`, `term_colors`, `term_dims`, `vt_snapshot`, `pty`, `procs`, `process_cwd`, `detector`, `shell_marks`, `shell_integration`, `blocks/` (mod, `parse`, `model`), `command_name`, `status`, `stall_watch`, `keys`, `mouse`, `links`, `daemon/` (mod, `notify`, `input`, `conn`, `client`), `daemon_session`, `frame_queue`, `daemon_client/` (mod, `stream`, `spawn`, `test_support`), `session_name`, `ssh_target`, `ssh_hosts`, `ssh_control`. Depends on `fuxx-base`, `fuxx-wire`, `fuxx-text`, `fuxx-git` (`procs` caps git as git is capped), `alacritty_terminal`, `portable-pty`, `objc2` (the service's run loop). Version: the workspace's (the service reports it). Feature `test-support` for the app's tests. |
| **App side** | `Theme::term_colors()`; `daemon_host.rs` (`AppHost`: `notifier::fire`, the banner sound, `native_notify::hear_clicks`, `open -b`); `main` calls `pty::set_temp_root(temp_files::root)` first thing; `TerminalView` keeps its own `theme`. |
| **Cuts** | `TermColors` (the `Theme` fields the engine reads, plus `selection_text` for selected glyphs); `fuxx_base::text::plain_text`; `is_assignment`/`unquote` in `command_name`; `TermDims`/`CellPx` in `term_dims` (no terminal ↔ daemon client loop); `should_notify`/`message` next to `Status`; `auto_name` in `session_name`; `native_notify::Terminal` is now `daemon::Terminal`. |
| **Splits** | `terminal.rs` 2,431 → 4 files (largest `io.rs` 537) plus its inline tests lifted to files; `daemon.rs` 1,717 → 5 (largest `conn.rs` 631); `daemon_client.rs` 1,262 → 3 plus tests; `blocks.rs` 1,190 → 3 (largest `parse.rs` 525); `daemon_session.rs` 940 → 767 plus `frame_queue.rs`. Each was first `git mv`'d alone, so `git log --follow` keeps the history. |

### Measured

- **Tests:** none missing against the baseline. 8 kept their names under a new module path (the `should_notify` /
  `message` tests now under `status`, `auto_name`'s under `session_name`, the selection-ink test and the colour pin
  under `theme` because they need the app's themes, the rerun test under `block_view`). New: the two pins,
  `plain_text_keeps_newlines_and_tabs`, `term_colors_match_the_theme`, `daemon_banner_goes_through_the_host`,
  `term_builds_alone`, `the_scan_covers_the_terminal_core`. Workspace: all passed, 0 failed.
- **Rebuild after touching one file** (warm, `cargo build -p fuxx`): the terminal 18.8 s → 2.6–2.8 s, `status.rs`
  2.8 s → 2.6 s. The 18.8 s was a single first run right after the test build, probably inflated; the honest claim is
  "no slower".
- **`cargo xtask tidy`:** 82 → 77 code files over 800 lines. `cargo deny check bans`: ok. Clippy: 25 unique warnings
  before and after (29 → 23 with `ui-shots`).

## Rulings made while building

All in the ledger; the ones worth knowing:

- **Order:** Arch 2c (`fuxx-agent`) right after this, before M11bg (your word, 2026-12-13).
- **The temp-folder claim** asks a root *function* the app sets once (`temp_files::root` follows the current
  screenshot scene, so it must be asked per claim).
- **Tests that need app code stay in the app** (the colour pin and selection-ink test in `theme_tests.rs`, the rerun
  test in `block_view_tests.rs`), moved in their own commit before the move.
- **Test helpers the app's tests use** sit behind a `test-support` feature (a release build never has them).
- **Shared dependencies** (`portable-pty`, `futures`, `memchr`, `objc2`, `objc2-foundation`, `block2`) moved to the
  workspace's list, same versions.
- **Lints:** seven `Default` impls that call `new()`; three long functions moved as they were carry an `allow` with
  the reason (splitting them is a logic change, not part of a move).
- **Scene sources** for split files name their folders (`crates/fuxx-term/src/terminal/`).

## The review (2026-12-13)

One whole-branch review on a fresh model: **ready to merge**, no Critical or Important. One finding was re-graded up
and fixed: the guard that stops tests from making folders in the system temp folder scanned only the app, so the 12k
moved lines had dropped out of it. `the_scan_covers_the_terminal_core` failed first, then passed. Deferred (yours to
schedule; none changes what you see):

- The service's default host in `Tuning` is the silent `Quiet` (only tests use it today).
- The service's run-loop code (objc2) sits in `fuxx-term`; the design puts platform code in `fuxx-ui` (Arch 3).
- `pub mod frame_queue` is public though only the crate uses it.
- Two stale `allow(dead_code)` comments came along with the move.

## Screenshots

Full run before the fix: 454 passed, 2 failed (`agent-tab-wide`, `link-opens-split`: no references, as before).
268 shots "look different" from `tests/ui-shots-ref/`, **and master's binary, run the same day in its own worktree,
differs in the same set** except for six shots that move on both sides (`agent-box-*`, the clock-driven
`shell-cards-*`, `codex-usage`). The references are stale since the chores after Arch 1, not changed by this
milestone. Refreshing them is the screenshot chore already on your list.
The second full run after the fix: the same 454 passed and 2 failed; against master, only `agent-box-mode-reported`
and the clock-driven `shell-cards` / `shell-cards-select` differ, as in note 102.

## Your checks (on the real app, built from master after the merge)

1. **A banner from a closed window:** with persistent sessions on, start `sleep 5` in a terminal and close the window
   (fuxx's service keeps running). A "fuxx — sleep / Done in 5s" banner with its sound; clicking it opens fuxx on that
   session.
2. **SSH:** open an SSH workspace to a host you use; it connects and its terminal works.
3. **A session survives:** quit fuxx with a long command running in a persistent session, then open fuxx again: the
   same screen, the command still running.

## Left for Arch 2c

**All closed in Arch 2c (2026-12-14)**, each at its root: see [[104 - Milestone Arch 2c - Agent]] "The open items
closed". What follows is the list as it stood.

- `fuxx-agent`: the providers (about 9.5k lines) and their back-edges into `agent_tab`, `new_tab_menu`,
  `workspace_agent`, `logos`.
- Uncapped process calls still in the app's files, and the plugin unpack cap (from note 102; the cap value is yours).
- Direct `$HOME` reads and `cli::tildify`, as their files move.
- The deferred review minors above.
