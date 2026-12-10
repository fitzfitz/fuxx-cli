# Arch 2a — Cores (part 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** four GPUI-free core crates — `fuxx-plugins`, `fuxx-wire`, `fuxx-text`, `fuxx-git` — cut out of the app
with the back-edges that tied them to GPUI code removed, typed ids in `fuxx-base`, and cargo-deny proving GPUI stays
out of them — with nothing a user sees changed.

**Architecture:** six tasks, each ending green. Task 1 records the baseline and adds the guards (typed ids,
cargo-deny). Tasks 2–5 each extract one crate in the same rhythm: **cut** (logic edits in the app that remove the
crate's back-edges), **move** (`git mv` plus only what compiling needs, with root aliases in `main.rs` so callers
stay untouched), **paths** (callers rewritten to the crate's paths, aliases dropped; mechanical, listed in
`.git-blame-ignore-revs`). Order follows the dependencies: plugins (no core deps) → wire → text → git (git uses
text). Task 6 measures, reviews and writes the docs.

**Tech Stack:** Rust 2024, Cargo workspace (`[workspace.dependencies]`, `[workspace.lints]`), cargo-deny (bans
only), insta, syntect, similar, alacritty_terminal (for `vte::ansi::Rgb` only), GPUI pinned and untouched.

**Spec:** `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2, first half; "The target" for
each crate's contents). Arch 1's leftovers: [[101 - Milestone Arch 1 - Groundwork]] "Left for later parts".

## Global Constraints

- **No behaviour change.** No UI, setting, file-format, protocol, socket path or wording change. Proof: the same
  tests (moved tests mapped by name), and the full screenshot run differing from `tests/ui-shots-ref/` in exactly the
  20 known `agent-box` scenes and no other ("a scene that looks different is a failure to explain and fix").
- **Every commit builds and passes the tests.** A move commit carries only the edits the move needs (paths, `mod`
  lines, visibility, `use` aliases, `Cargo.toml`); logic edits go in their own commits. Use `git mv`.
- **Runs alone.** No other branch in flight. At the start, list local branches and worktrees (2026-12-10: 8 local
  branches, all fully merged into master; no extra worktree) and ask the user before deleting any.
- Branch `arch2a-cores` off master; merge to master at the end (push only on the user's word).
- Stage files by name (other sessions edit the vault); never `git add -A`.
- GPUI stays at rev `1d2a4b3f7f194184dccadfa7a091d16a06482752`; no dependency version changes. A dependency that two
  or more members now use moves to `[workspace.dependencies]` at its current version.
- New crates: folder name = crate name (`crates/fuxx-<name>`); `[lints] workspace = true`; `lib.rs` with a `//!`
  header is the only door (`pub mod` for what the app uses, plain `mod` for the rest); tests in `*_tests.rs`
  siblings; no GPUI in `cargo tree -p <crate>`; at most 3 folder levels; a folder only for 3+ files.
- Code behind `cfg(any(test, feature = "ui-shots"))` (or used by the app's tests) that moves gets a `test-support`
  feature in its crate: `cfg(any(test, feature = "test-support"))`; the app enables it from its `ui-shots` feature
  and its `[dev-dependencies]`.
- A clippy `too_many_lines` / `unreachable_pub` warning on moved code is fixed in its own commit after the move
  (split the function; narrow the visibility), never silenced. Every moved file ends ≤ 800 lines of code.
- Per-task gate: `cargo test --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo clippy -p fuxx --all-targets --features ui-shots`, `cargo fmt --all --check`, `scripts/check-file-size.sh`,
  and from Task 1 on `cargo deny check bans`; then `scripts/prune-target.sh`. No screenshot scenes per task.
- Back-edges cut here: `git_branch`'s runner vs its `impl Workspace`; `file_tab`'s text helpers; `api` →
  `agent_conversation` and `api` → `keys`; the core files' pulls on `theme`, `ui_tokens`, `layout_model`,
  `providers`, `links`, `prefs`. Left for Arch 2b with their crates: `status` → `cli`, `terminal` ↔
  `daemon_client`. "config imports feature types" waits for the `Setting` trait (Arch 3).

## Review Focus

1. **The `fuxx` CLI or an MCP client can no longer reach a running app** (socket path or JSON shape drifted in the
   move) — Task 3 pins `socket_path_is_unchanged` and `replies_and_events_json_are_unchanged` before moving.
2. **A daemon started by the previous fuxx refuses the new app or garbles a session** (frame bytes or protocol
   versions drifted) — Task 3 pins `daemon_frames_encode_as_before` before moving.
3. **File tabs or diffs show different syntax or change-bar colours** after the highlighter stops taking `Theme` —
   Task 4 pins `highlighted_spans_are_unchanged` and `dimmed_diff_colours_are_unchanged` before the cut.
4. **A plugin install on a slow network now fails early** because the new process cap fires before curl's own
   `--max-time 60` — Task 2 test `curl_cap_outlasts_curl_max_time`.
5. **The sidebar stops following a terminal's branch** after `impl Workspace` leaves `git_branch` — Task 5 keeps the
   `due` / `subjects` / `Places` tests beside their code, and Task 6 asks the user to confirm on the real app
   (switch branch in a terminal; the sidebar shows it within 5 s).

---

### Task 1: Baseline, typed ids, cargo-deny

**Files:**
- Create: `crates/fuxx-base/src/ids.rs`, `crates/fuxx-base/src/ids_tests.rs`, `deny.toml`
- Modify: `crates/fuxx-base/src/lib.rs` (`pub mod ids;`), `crates/fuxx/src/layout_model.rs` (the three id structs
  leave; `pub use fuxx_base::ids::{PaneId, TabId, WorkspaceId};` keeps every `crate::layout_model::…Id` path),
  `AGENTS.md` and `docs/05-Agentic-Workflow/50 - Agentic Workflow.md` (the gate gains `cargo deny check bans`)

**Interfaces:**
- Produces: `fuxx_base::ids::{WorkspaceId, PaneId, TabId}` — each `pub struct X(pub u64)` with today's derives and
  impls, unchanged.
- Produces: `deny.toml` with only `[bans]`:
  `deny = [{ crate = "gpui", wrappers = ["fuxx", "gpui_platform", …zed's own crates that cargo-deny reports…] }]`.

- [ ] **Step 0: Branches and baseline.** List branches/worktrees, ask the user about deleting the 8 merged ones;
  branch `arch2a-cores`. Record into `target/arch2a/`: `cargo test --workspace -- --list --format terse | sort` →
  `tests-before.txt` (and `-p fuxx --features ui-shots` → `tests-before-shots.txt`); `cargo build --timings` →
  `timings-before.html`; warm one-file rebuild times for `touch crates/fuxx/src/status.rs` and
  `touch crates/fuxx/src/highlight.rs`; `scripts/ui-shots.sh` (full) → exactly the 20 known `agent-box` scenes
  differ. The numbers go into the Task 6 note draft.
- [ ] **Step 1: Write the failing test** `ids_keep_their_number_and_order` in `ids_tests.rs`: `WorkspaceId(3).0 == 3`,
  `WorkspaceId(3) < WorkspaceId(7)`, `PaneId(1) == PaneId(1)`, a `HashSet<TabId>` given `TabId(2)` twice has len 1.
- [ ] **Step 2: Run** `cargo test -p fuxx-base ids` → FAIL (module missing).
- [ ] **Step 3: Move the three structs** (and any impls on them) into `ids.rs`; the re-export in `layout_model`.
- [ ] **Step 4: Run** `cargo test -p fuxx-base ids` → PASS; the gate (without deny yet).
- [ ] **Step 5: cargo-deny.** Context7 first (`/embarkstudios/cargo-deny`: a `bans.deny` entry's `wrappers` are the
  crates allowed a direct dependency). `cargo install --locked cargo-deny` (its version into the note); write
  `deny.toml`; run `cargo deny check bans`; add to `wrappers` each reported parent that comes from the zed git source,
  nothing else. Proof it bites: temporarily add the gpui git dependency to `crates/fuxx-base/Cargo.toml` →
  `cargo deny check bans` fails naming `fuxx-base`; revert. The gate lines in AGENTS.md and note 50 gain
  `cargo deny check bans`.
- [ ] **Step 6: Commit** (by name) "Arch 2a Task 1: typed ids in fuxx-base; cargo-deny keeps GPUI out of the cores".

### Task 2: `fuxx-plugins`

**Files:**
- Create: `crates/fuxx-plugins/{Cargo.toml, src/lib.rs}`
- Move (each with its `*_tests.rs`): `plugin_manifest.rs` → `manifest.rs`, `plugin_source.rs` → `source.rs`,
  `plugin_fetch.rs` → `fetch.rs`, `plugin_store.rs` → `store.rs`, `plugin_settings.rs` → `settings.rs`,
  `plugin_shell.rs` → `shell.rs`, `plugin_themes.rs` → `themes.rs`. `plugins.rs` (GPUI) stays in the app.
- Modify: `crates/fuxx-base/src/config.rs` (gains `DEFAULT_CHOICE`), `crates/fuxx/src/prefs.rs`
  (`pub use fuxx_base::config::DEFAULT_CHOICE;`), `crates/fuxx/src/main.rs`, both `Cargo.toml`s, the callers

**Interfaces:**
- Consumes: `fuxx_base::proc::{run, RunOptions::plain, Ran}`, `fuxx_base::config::DEFAULT_CHOICE`.
- Produces: `fuxx_plugins::{manifest, source, fetch, store, settings, shell, themes}` with today's public items; in
  `fetch.rs`: `pub(crate) const CURL_CAP: Duration = Duration::from_secs(70)` (curl's own `--max-time 60` stays the
  real limit), `pub(crate) const LOCAL_CAP: Duration = Duration::from_secs(30)` (tar, zipinfo, shasum, lipo), and
  `fn curl_args(url: &str, to: Option<&Path>) -> Vec<OsString>` (the arg lists `latest` and `download` pass today).

- [ ] **Step 1: Write the failing test** `curl_cap_outlasts_curl_max_time` in `plugin_fetch_tests.rs`:
  `CURL_CAP > Duration::from_secs(60)`, and both `curl_args(url, None)` and `curl_args(url, Some(path))` contain
  `"--max-time"` followed by `"60"`.
- [ ] **Step 2: Run** `cargo test plugin_fetch` → FAIL.
- [ ] **Step 3: Cut commit:** the six uncapped `.output()` calls (`plugin_fetch.rs` ×5, `plugin_manifest.rs` ×1) go
  through `fuxx_base::proc::run` with `RunOptions::plain(CURL_CAP)` / `RunOptions::plain(LOCAL_CAP)`;
  `Ran::TimedOut` and `Ran::Failed` map to today's spawn-failure result (`FetchError::Offline`, `None`, `false`).
  `DEFAULT_CHOICE` moves to `fuxx_base::config`. Run → PASS; gate; commit "Arch 2a Task 2a: plugin calls under the
  one runner".
- [ ] **Step 4: Move commit:** create the crate (deps as the seven files use: `fuxx-base`, `serde`, `serde_json`);
  `git mv` the seven files and their tests; `main.rs` swaps each `mod plugin_x;` for `use fuxx_plugins::x as
  plugin_x;`; `pub(crate)` items the app uses become `pub`; fixture paths to `examples/plugins/` become
  `concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/plugins")`. Gate; `cargo tree -p fuxx-plugins | grep -c gpui`
  → 0; commit "Arch 2a Task 2b: fuxx-plugins (move)".
- [ ] **Step 5: Paths commit:** `crate::plugin_x::` → `fuxx_plugins::x::` everywhere, aliases gone; gate; commit
  "Arch 2a Task 2c: callers use fuxx_plugins paths".

### Task 3: `fuxx-wire`

**Files:**
- Create: `crates/fuxx-wire/{Cargo.toml, src/lib.rs, src/status.rs}`, the pin tests below
- Move (each with its tests): `api.rs` → `scripting.rs`, `api_events.rs` → `events.rs`, `mux_proto.rs` →
  `daemon.rs`, `private_socket.rs` → `private_socket.rs`
- Modify: `crates/fuxx/src/status.rs` (the `Status` enum with `as_str`/`parse` leaves; `pub use
  fuxx_wire::status::Status;` keeps `crate::status::Status`), `keys.rs` (gains `key_bytes`), `workspace_api.rs`
  (gains `answer_action`), `api_server.rs` and `api_client.rs` (use the moved `socket_path`), `cli.rs`, `main.rs`,
  the callers

**Interfaces:**
- Produces: `fuxx_wire::scripting::{METHODS, BROWSER_METHODS, Request, ApiError, reply, Target, parse_target,
  SessionRef, resolve, not_a_terminal, WaitFor, parse_wait, wait_met, socket_path}`;
  `fuxx_wire::events::{Subject, EventSession, Event, event_json, Watch, Outcome, Wait, wait_reply, WaitTable}`;
  `fuxx_wire::daemon::*` (today's `mux_proto`: `PROTO_MIN`, `PROTO_MAX`, `PROTO_PROGRAMS`, `MAX_FRAME`, `Frame`,
  `encode`, `Decoder`, `negotiate`, the frame structs); `fuxx_wire::private_socket::*` (today's);
  `fuxx_wire::status::Status` (4 variants, `as_str`, `parse`).
- Stays in the app: `answer_action(text: &str) -> Answer` (in `workspace_api.rs`, its only user);
  `key_bytes(name: &str, app_cursor: bool) -> Option<Vec<u8>>` (in `keys.rs`, beside `key_to_bytes`; `cli.rs` and
  `workspace_api.rs` call it there); the socket server (`api_server`) and the client (`api_client`).

- [ ] **Step 1: Pin tests first, on today's code** (they move with the files and must pass unchanged after):
  `socket_path_is_unchanged` (`socket_path(Path::new("/h"))` == `/h/Library/Application Support/fuxx/fuxx.sock`);
  `replies_and_events_json_are_unchanged` (insta snapshots of `reply` for an Ok and an `ApiError`, and of
  `event_json` for every `Event` variant with and without an `EventSession`, `ts = 1`);
  `daemon_frames_encode_as_before` (insta snapshot of `encode` in hex for one value of every `Frame` variant, plus
  `(PROTO_MIN, PROTO_MAX, PROTO_PROGRAMS, MAX_FRAME)`). Accept the snapshots; commit "Arch 2a Task 3a: pin the wire
  formats".
- [ ] **Step 2: Cut commit:** `answer_action` → `workspace_api.rs`, `key_bytes` → `keys.rs` (their tests follow),
  `socket_path` → `api.rs`. `api.rs` now imports from the app only `status::Status`. Gate; commit "Arch 2a Task 3b:
  the scripting protocol stops importing agent and key code".
- [ ] **Step 3: Move commit:** create the crate (deps: `serde`, `serde_json`; `insta` as a dev-dependency); the
  `Status` enum lifts into `fuxx-wire/src/status.rs` and `status.rs` re-exports it; `git mv` the four files;
  `main.rs` aliases (`use fuxx_wire::scripting as api;`, `use fuxx_wire::events as api_events;`,
  `use fuxx_wire::daemon as mux_proto;`, `use fuxx_wire::private_socket;`). Gate; the pins pass untouched;
  `cargo tree -p fuxx-wire | grep -c gpui` → 0; commit "Arch 2a Task 3c: fuxx-wire (move)".
- [ ] **Step 4: Paths commit** as in Task 2 ("Arch 2a Task 3d: callers use fuxx_wire paths").

### Task 4: `fuxx-text`

**Files:**
- Create: `crates/fuxx-text/{Cargo.toml, src/lib.rs, src/color.rs, src/lines.rs, src/metrics.rs,
  src/diff/mod.rs}`, `crates/fuxx/src/edit_ledger_global.rs`
- Move (each with its tests): `highlight.rs`; `palette_match.rs` → `fuzzy.rs`; `code_outline.rs` → `outline.rs`;
  `live_lines.rs`; `edit_ledger.rs` (its GPUI-free part); `row_map.rs`; `diff_view.rs` → `diff/rows.rs`;
  `diff_cards.rs` → `diff/cards.rs`; `agent_markdown.rs` → `markdown/mod.rs` (its inline `file_tests` module goes
  to a sibling first); `md_reader.rs` → `markdown/reader.rs`; `mermaid.rs` → `markdown/mermaid.rs`
- Modify: `theme.rs` (gains `fn code_colors(&self) -> CodeColors`; `mix` re-exported from `fuxx_text::color`),
  `ui_tokens.rs` (re-exports `MARK_MIN`, `TEXT_MIN`, `contrast`, `ensure_contrast` from `color`, and
  `code::{CARD_GAP, CARD_TITLE}`, `reader::{FRONT_ROWS, JUMP_ROOM}` from `metrics`), `layout_model.rs`
  (`pub use fuxx_text::row_map::FileMode;`), `file_tab/mod.rs` (`TAB_WIDTH`, `LONG_LINE`, `expand_tabs`,
  `thousands` leave for `lines.rs`), `links.rs` (uses `fuxx_text::markdown::trim_url`), `git_status.rs` (its diff
  model leaves for `diff/mod.rs`; it keeps running git), `file_tab/mod.rs`'s two `try_global::<Ledger>()` reads, the
  7 `Highlighter::load` / `with_theme` callers, `main.rs`, the callers

**Interfaces:**
- Produces: `fuxx_text::color::{mix, contrast, ensure_contrast, MARK_MIN, TEXT_MIN}` (today's bodies, over
  `alacritty_terminal::vte::ansi::Rgb`);
  `fuxx_text::highlight::{CodeColors, Highlighter, Span, Viewable, classify, PLAIN_ABOVE, REFUSE_ABOVE}` with
  `pub struct CodeColors { pub foreground: Rgb, pub background: Rgb, pub palette: <Theme::palette's type> }`,
  `Highlighter::load(colors: &CodeColors) -> Highlighter`, `Highlighter::with_theme(&self, colors: &CodeColors) ->
  Highlighter`; `fuxx_text::lines::{TAB_WIDTH, LONG_LINE, expand_tabs, thousands}`;
  `fuxx_text::metrics::{CARD_GAP, CARD_TITLE, FRONT_ROWS, JUMP_ROOM}` (today's values);
  `fuxx_text::diff::{LineChange, FileDiff, LineChanges, parse_hunks, hunk_counts}` (from `git_status`);
  `fuxx_text::row_map::{FileMode, …}`; `fuxx_text::fuzzy::*` (today's `palette_match`);
  `fuxx_text::markdown::{…, trim_url}`; `fuxx_text::edit_ledger::{Ledger, AgentMark, agent_key, …}` without GPUI.
- Stays in the app, in `edit_ledger_global.rs`: `struct LedgerGlobal(Ledger)` with `impl gpui::Global` (the orphan
  rule forbids `impl Global for fuxx_text::…::Ledger`); `pub fn update(cx: &mut gpui::App, f: impl FnOnce(&mut
  Ledger, Instant))` (same signature, 11 callers); `pub fn ledger(cx: &gpui::App) -> Option<&Ledger>` (replaces
  `file_tab`'s two `try_global::<Ledger>()`); `pub fn agent_mark_for(name: &str) -> AgentMark` (asks
  `providers::by_name`). `mermaid_render.rs` stays; `MERMAID_JS` moves to it when parsing doesn't use it, else its
  `include_str!` path gains one `../`.

- [ ] **Step 1: Pin tests first, on today's code:** `highlighted_spans_are_unchanged` (insta snapshot of the spans
  for a 6-line Rust snippet and a 4-line Markdown snippet under `Theme::default()` and one built-in dark theme);
  `dimmed_diff_colours_are_unchanged` (snapshot of `diff_view`'s dim colour for the 16 palette colours on the
  default background). Commit "Arch 2a Task 4a: pin highlight and diff colours".
- [ ] **Step 2: Cut commits**, each gated: (a) the `color`, `metrics` and `lines` items gathered in the app and
  re-exported from their old homes; `highlight` takes `CodeColors` (callers pass `theme.code_colors()`); (b)
  `FileMode` and the diff model move beside `row_map` / `diff_view`, re-exported from `layout_model` /
  `git_status`; `trim_url` moves into `agent_markdown`; (c) `edit_ledger` loses GPUI and `providers` (the app file
  above). After these, the files to move import nothing from the app. Commit "Arch 2a Task 4b: text code stops
  importing app code".
- [ ] **Step 3: Move commit:** the crate (deps: `fuxx-base`, `syntect`, `similar`, `alacritty_terminal`; the shared
  ones into `[workspace.dependencies]`; a `test-support` feature for `mermaid`'s `cfg(any(test, feature =
  "ui-shots"))` items); `git mv`; aliases. Gate; the pins pass untouched; `cargo tree -p fuxx-text | grep -c gpui` →
  0; every moved file ≤ 800 lines of code; commit "Arch 2a Task 4c: fuxx-text (move)".
- [ ] **Step 4: Paths commit** ("Arch 2a Task 4d: callers use fuxx_text paths").

### Task 5: `fuxx-git`

**Files:**
- Create: `crates/fuxx-git/{Cargo.toml, src/lib.rs, src/run_tests.rs}`, `crates/fuxx/src/workspace_git.rs`
- Split `git_branch.rs` (still in the app): `impl Workspace`, `Places`, `subjects`, `due`, `REFRESH`, `CHECK` →
  `workspace_git.rs`; `process_cwd` (libproc FFI) → `procs.rs`; `is_this_mac`, `this_hostname` → `ssh_target.rs`;
  their tests follow each part. What is left is the runner.
- Move (each with its tests): `git_branch.rs` → `run.rs`, `git_status.rs` → `status.rs`, `git_stage.rs` →
  `stage.rs`, `git_commit.rs` → `commit.rs`, `git_graph.rs` → `graph.rs`, `graph_layout.rs`, `branch_git.rs` →
  `branches.rs`, `branch_list.rs`, `branch_sync.rs` → `sync.rs`
- Modify: `changed_files.rs`, `right_sidebar.rs`, `workspace.rs`, `ui_shots/chrome_parts.rs`, `main.rs`, callers

**Interfaces:**
- Consumes: `fuxx_text::highlight::{classify, Viewable, PLAIN_ABOVE, REFUSE_ABOVE}`, `fuxx_text::diff::*`,
  `fuxx_text::fuzzy::*`, `fuxx_base::proc::*`.
- Produces: `fuxx_git::run::{GIT_CAP, SWITCH_CAP, FETCH_CAP, Head, parse_head, short_sha, git_program, find_git,
  branch_at, run_git, run_git_outcome, run_git_bytes, run_git_stdin_outcome, run_git_checked, run_git_checked_all}`
  (the `run_git*` family becomes `pub`); `fuxx_git::{status, stage, commit, graph, graph_layout, branches,
  branch_list, sync}` with today's public items. Dependency direction: `fuxx-git` → `fuxx-text` → `fuxx-base`, never
  back.

- [ ] **Step 1: Write the failing test** `run_needs_no_workspace` in `crates/fuxx-git/src/run_tests.rs`:
  `find_git()` is `Some`; in a `fuxx_base::test_temp::dir` after `git init -b arch`, `branch_at(&git, &dir)` ==
  `Some("arch".into())` (plus `parse_head` / `short_sha` cases moved from `git_branch_tests.rs`).
- [ ] **Step 2: Run** `cargo test -p fuxx-git` → FAIL (crate missing).
- [ ] **Step 3: Cut commit:** split `git_branch.rs` as above; gate; commit "Arch 2a Task 5a: the git runner apart
  from the Workspace code".
- [ ] **Step 4: Move commit:** the crate (deps: `fuxx-base`, `fuxx-text`); `git mv` the nine files; aliases;
  `branch_list` uses `fuxx_text::fuzzy`, `status` uses `fuxx_text::{highlight, diff}`. Run `cargo test -p fuxx-git`
  → PASS; gate; `cargo tree -p fuxx-git | grep -c gpui` → 0; commit "Arch 2a Task 5b: fuxx-git (move)".
- [ ] **Step 5: Paths commit** ("Arch 2a Task 5c: callers use fuxx_git paths"); then one commit adding the four
  paths-commit hashes (Tasks 2c, 3d, 4d, 5c) to `.git-blame-ignore-revs`.

### Task 6: Measure, review, docs

**Files:**
- Create: `docs/04-Development/102 - Milestone Arch 2a - Cores.md`
- Modify: `STRUCTURE.md` (the crate list), `docs/04-Development/40 - Roadmap.md`,
  `docs/04-Development/Plans/00 - Plan Tracker (Start Here).md`, `docs/06-Progress-Log/60 - Progress Log.md`, this
  plan's checkboxes

- [ ] **Step 1: Proof:** test lists against `target/arch2a/tests-before*.txt` — the same count plus this plan's new
  tests, every old name present after the module renames; `cargo build --timings` and the warm rebuilds (plus
  `touch crates/fuxx-text/src/highlight.rs`) side by side with the baseline; `cargo xtask tidy` counts before →
  after; `cargo deny check bans` → ok.
- [ ] **Step 2: Full screenshot run** → only the 20 known `agent-box` scenes differ.
- [ ] **Step 3: One whole-branch review** on the most capable model against the spec's phase 2 (first half) and
  this plan; one fix wave; re-check; full screenshot run again.
- [ ] **Step 4: User check on the real app** (Review Focus 1, 2, 5): the `fuxx` CLI's `list` against the running
  app; a daemon session from before survives the upgrade; the sidebar follows a branch switch within 5 s.
- [ ] **Step 5: Docs:** note 102 (what moved where, the cuts, the cargo-deny version, timings, leftovers for 2b:
  `status` → `cli`, `terminal` ↔ `daemon_client`, the remaining uncapped calls and `$HOME` reads by file), Roadmap
  (Arch 2a built, Arch 2b next), Plan Tracker, Progress Log entry.
- [ ] **Step 6: Merge** `arch2a-cores` into master (push only on the user's word); `scripts/prune-target.sh`; remove
  `target/arch2a/`.
