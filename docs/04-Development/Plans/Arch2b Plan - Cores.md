# Arch 2b — Cores (part 2): fuxx-term Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Scope note (confirmed by you 2026-12-11; Arch 2c slotted right after this 2026-12-13):** the Roadmap's Arch 2b holds `fuxx-term` and `fuxx-agent`. Measured
2026-12-10, the two together are over twice Arch 2a (`fuxx-term` ≈ 12k lines with five files over 800 to split;
`fuxx-agent` ≈ 9.5k lines of providers plus its own back-edges into `agent_tab`, `new_tab_menu`, `workspace_agent`,
`logos`). This plan is **`fuxx-term` only**; `fuxx-agent` becomes **Arch 2c** (its plan written when its turn comes).
The design allows it ("a phase may take more than one milestone (2a, 2b, …)"). If you'd rather keep both in one
milestone, say so and this plan gains the agent tasks.

**Goal:** the terminal core — engine, pty, scanning, blocks, snapshots, process facts, local/daemon/SSH sessions and
the session daemon — becomes the GPUI-free crate `fuxx-term`, with its back-edges into app code cut and every file
≤ 800 lines of code, and nothing a user sees changed.

**Architecture:** six tasks, each ending green. Task 1 records the baseline and pins what a user would notice. Tasks
2–3 cut the back-edges in the app (colours, small helpers, the dims loop; then the daemon's banners and sounds behind
a trait). Task 4 splits the big files in place. Task 5 moves them into `crates/fuxx-term` (move commit, then paths
commit). Task 6 measures, reviews and writes the docs. Same cut → move → paths rhythm as Arch 2a.

**Tech Stack:** Rust 2024, Cargo workspace, alacritty_terminal (already a workspace dependency), insta, GPUI untouched.

**Spec:** `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2; "The target": `fuxx-term/`).
Before it: [[Arch2a Plan - Cores]], [[102 - Milestone Arch 2a - Cores]] (its rulings and leftovers).

## Global Constraints

- **No behaviour change.** No UI, setting, file-format, protocol, socket path or wording change. Proof: the same tests
  (moved tests mapped by name) and the full screenshot run differing from `tests/ui-shots-ref/` only in the known
  noisy scenes (20 `agent-box`, the clock-driven `shell-cards-*`, the `changes-graph-card` and
  `agent-corner-tabs-needs-you` flakes — note 102 "Screenshots"); any other "looks different" is a failure to explain.
- **Every commit builds and passes the tests**, also with `--features ui-shots`. A move commit carries only the edits
  the move needs; logic edits go in their own commits. Use `git mv`. **Before each commit, `git diff --cached --stat`**:
  `git mv` stages renames at once, so a commit "by name" also carries them (Arch 2a's `afff9f0`).
- **Runs alone**: list branches and worktrees first; nothing else builds in this repo until it merges.
- Branch `arch2b-term` off master; merge to master at the end (push only on your word). Commits as
  `fitzgeralmedia@gmail.com` (the repo's own `user.email`).
- Stage files by name; never `git add -A`.
- GPUI stays at rev `1d2a4b3f7f194184dccadfa7a091d16a06482752`; no dependency version changes.
- New crate: `crates/fuxx-term`, `[lints] workspace = true`, `lib.rs` with a `//!` header as the only door, tests in
  `*_tests.rs` siblings, no GPUI in `cargo tree -p fuxx-term`, ≤ 3 folder levels, a folder only for 3+ files. A crate
  that relies on a dependency feature asks for it itself (Arch 2a: `serde_json`'s `preserve_order` came only through
  other crates).
- Pins are insta file snapshots with `prepend_module_to_snapshot => false` (fixed names; the `snapshots/` folder moves
  with `git mv`); accept with `INSTA_UPDATE=always` after watching them fail with no snapshot (no `cargo-insta`).
- A clippy warning on moved code (workspace lints) is fixed in its own commit after the move; the gate counts unique
  warnings and a task may not raise them (Arch 2a ruling; 29 at its end).
- Per-task gate: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets`,
  `cargo clippy -p fuxx --all-targets --features ui-shots`, `cargo fmt --all --check`, `scripts/check-file-size.sh`,
  `cargo deny check bans`, **and `cargo test -p fuxx --features ui-shots ui_shots::`** (scene sources must exist:
  Arch 2a's 23 stale paths), then `scripts/prune-target.sh`. Known in this session: the two `ssh_control` socket tests
  fail on the long `$TMPDIR` (`SUN_LEN`); they move into `fuxx-term` with that note.
- Never share one `target/` between two checkouts of this workspace (Arch 2a: a master worktree's `fuxx-base`
  replaced the branch's).

## Review Focus

1. **Terminal colours or selection change** after the engine stops taking `Theme` (palette, cursor, selection ink) —
   Task 1 pin `terminal_cell_colours_are_unchanged`.
2. **A daemon session no longer survives the window closing, or its banner/sound stops** once the daemon's
   notifications go behind a trait — Task 3 test `daemon_banner_goes_through_the_host`; Task 6 asks you to check a
   banner from a closed window on the real app.
3. **Reattaching to a daemon session shows a different screen** (the VT snapshot bytes) — Task 1 pin
   `vt_snapshot_bytes_are_unchanged`.
4. **An agent's status (working / waiting / done) reads differently** after `status.rs` moves and `plain_text` leaves
   `cli` — the existing status tests move unchanged; Task 2 test `plain_text_keeps_newlines_and_tabs`.
5. **SSH sessions stop connecting** (`ssh_target`'s argv, `ssh_hosts`, `ssh_control`) — their tests move unchanged;
   Task 6 asks you to open an SSH workspace on the real app.

---

### Task 1: Baseline and pins

**Files:**
- Create: pins in `crates/fuxx/src/grid_tests.rs` and `crates/fuxx/src/vt_snapshot_tests.rs` (they move with their
  files), snapshots under `crates/fuxx/src/snapshots/`

- [x] **Step 0: Branches and baseline.** List branches/worktrees; branch `arch2b-term`. Into `target/arch2b/`: test
  name lists (`cargo test --workspace -- --list --format terse | sort`, and with `-p fuxx --features ui-shots`), warm
  rebuild times for `touch crates/fuxx/src/terminal.rs` and `touch crates/fuxx/src/status.rs`, `cargo xtask tidy`
  counts, the unique clippy warning count.
- [x] **Step 1: Write the pins** on today's code:
  `terminal_cell_colours_are_unchanged` (insta snapshot: the foreground/background of every cell of a small screen —
  plain text, the 16 ANSI colours, bold, inverse, a selection — under the default theme and one built-in light theme,
  as hex per cell); `vt_snapshot_bytes_are_unchanged` (snapshot, as hex, of `vt_snapshot`'s bytes for a fixed screen
  with colours, a cursor position and a title).
- [x] **Step 2: Run** them → FAIL (no snapshot); accept with `INSTA_UPDATE=always`; run again → PASS. Commit
  "Arch 2b Task 1: pin terminal colours and the VT snapshot".

### Task 2: Cut the small back-edges (colours, helpers, the dims loop)

**Files:**
- Create: `crates/fuxx/src/term_colors.rs`, `crates/fuxx/src/term_dims.rs`, `crates/fuxx-base/src/text.rs` (+ tests)
- Modify: `colors.rs`, `grid.rs`, `terminal.rs`, `daemon.rs`, `daemon_client.rs`, `daemon_session.rs`,
  `shell_integration.rs` (use `TermColors`, not `Theme`); `theme.rs` (gains `fn term_colors(&self) -> TermColors`;
  re-exports `parse_color`, `selected_ink`); `status.rs` and `cli.rs` (`plain_text` from `fuxx_base::text`);
  `command_name.rs` and `agent_detect.rs` (the word helpers); `pty.rs`, `daemon_client.rs` (temp-folder claim);
  `crates/fuxx-base/src/lib.rs` (`pub mod text;`)

**Interfaces:**
- Produces: in `term_colors.rs` `pub struct TermColors { pub foreground: Rgb, pub background: Rgb, pub palette:
  [Rgb; 16], pub cursor: Option<Rgb>, pub cursor_text: Option<Rgb>, pub selection_background: Option<Rgb>,
  pub selection_foreground: Option<Rgb> }` (the fields of `Theme` the terminal reads, same names and types; the builder
  adds any other field a caller reads), with `parse_color` and `selected_ink` moved beside it; the terminal holds
  `Arc<Mutex<TermColors>>` where it holds `Arc<Mutex<Theme>>` today (`terminal.rs:459`).
  `fuxx_base::text::plain_text(text: &str) -> String` (`cli.rs:794`'s, unchanged; its callers use it).
  `is_assignment` and `unquote` move from `agent_detect.rs` into `command_name.rs` (`agent_detect` imports them).
  `pub struct TermDims` and `pub struct CellPx` move from `terminal.rs:68-80` into `term_dims.rs` (`terminal` and
  `daemon_client` both import it; the loop between them is gone).
  The temp-folder claim (`pty.rs:138`, `daemon_client.rs:314`) calls `fuxx_base::temp_files::claim` with the root
  the caller passes in, as the app's wrapper does today.

- [x] **Step 1: Write the failing tests** `plain_text_keeps_newlines_and_tabs` in `crates/fuxx-base/src/text_tests.rs`
  (`plain_text("a\tb\nc\u{1b}[0m\u{7}")` == `"a\tb\nc[0m"`) and `term_colors_match_the_theme` in `theme_tests.rs`
  (`Theme::default().term_colors()` carries the theme's foreground, background, palette, cursor and selection).
- [x] **Step 2: Run** → FAIL (missing).
- [x] **Step 3: Cut commits**, each gated: (a) `plain_text` → `fuxx_base::text`; (b) the word helpers →
  `command_name`; (c) `TermColors` + `Theme::term_colors()` and every terminal-side caller; (d) `term_dims`;
  (e) the temp-folder claim. After them, the files of Task 5's list import no app module except each other.
- [x] **Step 4: Run** the two tests → PASS; the pins pass untouched; gate.

### Task 3: The daemon's banners and sounds behind a trait

**Files:**
- Create: `crates/fuxx/src/daemon_host.rs` (the app's implementation)
- Modify: `daemon.rs` (no `native_notify`, `notifier`, `sounds`, `groups` imports), `main.rs` (`run_daemon` passes the
  host); `notifier.rs`'s pure `should_notify` moves next to `status.rs` if `notifier.rs` has GPUI or app ties (else it
  moves with Task 5's list)

**Interfaces:**
- Produces: in `daemon.rs` `pub trait DaemonHost: Send + Sync` with what the daemon asks of the platform today — show a
  banner about a session, play the banner sound, listen for banner clicks, open the app window (`open -b` the bundle id
  when bundled) — and `pub fn run_command(path: &Path, host: Arc<dyn DaemonHost>) -> i32`; the app's
  `daemon_host.rs` implements it with today's `native_notify`, `notifier` and `sounds` calls, so what the daemon does
  is unchanged. Method names and signatures are the builder's, one per call site in `daemon.rs` today (`:554`,
  `:615-630`, `:732`, `:810`).

- [x] **Step 1: Write the failing test** `daemon_banner_goes_through_the_host` in `daemon_tests.rs`: a recording host;
  a session's status goes Working → Waiting with no window attached → one banner for that session and one sound; with
  a window attached → none.
- [x] **Step 2: Run** → FAIL. **Step 3:** cut as above (the trait, the app host, `main.rs`). **Step 4:** run → PASS;
  gate; commit "Arch 2b Task 3: the daemon's banners and sounds behind DaemonHost".

### Task 4: Split the big files in place

**Files (each becomes a folder of files ≤ 800 lines of code, by responsibility; names are the plan's, the builder
may adjust within the rules):**
- `terminal.rs` (2,431) → `terminal/` (`mod.rs`: the `Terminal` type and its door; `io.rs`: pty and daemon streams;
  `screen.rs`: snapshots, scrollback, search; `input.rs`: keys, mouse, paste, focus)
- `daemon.rs` (1,717) → `daemon/` (`mod.rs`: `run_command` and the listener; `sessions.rs`; `notify.rs`: status →
  host)
- `daemon_client.rs` (1,262) → `daemon_client/` (`mod.rs`, `stream.rs`, `control.rs`)
- `blocks.rs` (1,190) → `blocks/` (`mod.rs`, `parse.rs`, `model.rs`)
- `daemon_session.rs` (940) → two files (a folder only if three)

- [x] **Step 1:** for each file: `git mv` it to `<name>/mod.rs` first (history follows), then a pure move of items
  into the new files, only `mod`/`use`/visibility edits; its `*_tests.rs` moves beside `mod.rs` as `tests.rs`. Gate
  after each; commit "Arch 2b Task 4: split <name>" each.
- [x] **Step 2:** `cargo xtask tidy` lists none of these five over 800.

### Task 5: `fuxx-term`

**Files:**
- Create: `crates/fuxx-term/{Cargo.toml, src/lib.rs, src/lib_tests.rs}`
- Move (each with its tests, folders whole): `terminal/`, `grid.rs`, `keys.rs`, `mouse.rs`, `links.rs`, `colors.rs`,
  `term_colors.rs`, `term_dims.rs`, `pty.rs`, `detector.rs`, `status.rs`, `shell_marks.rs`, `shell_integration.rs`,
  `blocks/`, `vt_snapshot.rs`, `procs.rs`, `process_cwd.rs`, `command_name.rs`, `stall_watch.rs`, `daemon/`,
  `daemon_client/`, `daemon_session*`, `ssh_target.rs`, `ssh_hosts.rs`, `ssh_control.rs` (and `notifier`'s pure part
  if Task 3 left it there). `stroke_stamps.rs` (GPUI drawing) and `scroll_trace.rs` stay in the app unless only moved
  files use them. `include_str!`/`include_bytes!` paths (e.g. the shell-integration scripts in `assets/`) gain the
  `../` the new depth needs.
- Modify: root `Cargo.toml` (`fuxx-term` workspace dependency), `crates/fuxx/Cargo.toml`, `main.rs` (aliases, then
  gone), every caller (paths commit), `crates/fuxx/src/ui_shots/**` scene `sources` (to `crates/fuxx-term/src/…`),
  `.git-blame-ignore-revs` (the paths commit)

**Interfaces:**
- Produces: `fuxx_term::{terminal, grid, keys, mouse, links, colors, term_colors, term_dims, pty, detector, status,
  shell_marks, shell_integration, blocks, vt_snapshot, procs, process_cwd, command_name, stall_watch, daemon,
  daemon_client, daemon_session, ssh_target, ssh_hosts, ssh_control}` with today's public items; `status` re-exports
  `fuxx_wire::status::Status`. Depends on `fuxx-base`, `fuxx-wire`, `alacritty_terminal`, and what the moved files use
  (`serde_json` with `preserve_order` if any JSON keeps key order).

- [x] **Step 1: Write the failing test** `term_builds_alone` in `crates/fuxx-term/src/lib_tests.rs` (a `Terminal`
  fed `"hi\r\n"` through its parser shows `hi` on its grid). **Step 2:** `cargo test -p fuxx-term` → FAIL (no package).
- [x] **Step 3: Move commit:** the crate, `git mv` of the list, aliases in `main.rs` (`use fuxx_term::x;`),
  `pub(crate)` → `pub` only where the app needs it (from the compiler's private-item errors). Check `git diff --cached
  --stat`. `cargo test -p fuxx-term` → PASS (pins included, the crate built alone); gate; `cargo tree -p fuxx-term |
  grep -c gpui` → 0; commit "Arch 2b Task 5a: fuxx-term (move)".
- [x] **Step 4:** clippy-clean the crate under the workspace lints (its own commit).
- [x] **Step 5: Paths commit:** callers to `fuxx_term::…`, aliases gone (mind multi-line `use crate::x::{\n self, …}`
  imports and attribute lines above removed aliases); scene `sources` to the new paths; gate including the scene
  tests; commit "Arch 2b Task 5c: callers use fuxx_term paths"; its hash into `.git-blame-ignore-revs`.

### Task 6: Measure, review, docs

**Files:**
- Create: `docs/04-Development/103 - Milestone Arch 2b - Term.md`
- Modify: `STRUCTURE.md`, `docs/04-Development/40 - Roadmap.md` (Arch 2b built; Arch 2c `fuxx-agent` next, if you
  confirmed the split), `docs/04-Development/Plans/00 - Plan Tracker (Start Here).md`,
  `docs/06-Progress-Log/60 - Progress Log.md`, this plan's boxes

- [x] **Step 1: Proof:** test names against the baseline (none missing; the new ones listed); rebuild times side by
  side; `cargo xtask tidy` before → after; `cargo deny check bans` → ok.
- [x] **Step 2: Full screenshot run** → only the known noisy scenes differ; any other is explained (alternate master's
  and the branch's binaries within one minute, as in note 102, never a shared `target/` across checkouts).
- [x] **Step 3: One whole-branch review** on the most capable model against the spec's phase 2 and this plan; one fix
  wave; re-check; full screenshot run again.
- [x] **Step 4: Your checks on the real app** (passed 2026-12-14, note 103) (Review Focus 2 and 5): a banner from a session while the window is
  closed (persistent sessions on); an SSH workspace connects; a session survives quitting and reopening.
- [x] **Step 5: Docs:** note 103 (what moved where, the cuts, the splits, timings, rulings, leftovers for Arch 2c),
  Roadmap, Plan Tracker, Progress Log.
- [x] **Step 6: Merge** `arch2b-term` into master (push only on your word); `scripts/prune-target.sh`; remove
  `target/arch2b/`; delete the branch.
