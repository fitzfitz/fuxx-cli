---
tags: [milestone, architecture]
---

# 102 - Milestone Arch 2a - Cores

**Status:** ✅ **built, reviewed, checked by you and merged to master 2026-12-10** (not pushed). Nothing a user sees
changes; it ships with the next release.

Your words: "list down the todos on arch 2a" → "yes, write the plan" → "yes" → "all good" (the three checks).

- Design: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2, first half)
- Plan: [[Arch2a Plan - Cores]]
- Before it: [[101 - Milestone Arch 1 - Groundwork]]

## What it is

The first half of the cores phase: four parts of the app that never needed GPUI are their own crates now, with the
places where they reached back into GPUI code cut. `fuxx-plugins`, `fuxx-wire`, `fuxx-text` and `fuxx-git` build and
test on their own; the app uses them. Typed ids live in `fuxx-base`, and `cargo deny check bans` in the gate fails if a
core crate ever pulls GPUI in.

## Checklist

- [x] Task 1 — baseline, typed ids, cargo-deny (2026-12-10)
- [x] Task 2 — `fuxx-plugins` (2026-12-10)
- [x] Task 3 — `fuxx-wire` (2026-12-10)
- [x] Task 4 — `fuxx-text` (2026-12-10)
- [x] Task 5 — `fuxx-git` (2026-12-10)
- [x] Task 6 — measure, screenshots, review, fix wave, docs, your checks ("all good"), merge (2026-12-10)

## What was built (2026-12-10)

| Crate | What moved in | Depends on |
|---|---|---|
| `fuxx-plugins` | `plugin_{manifest,source,fetch,store,settings,shell,themes}` → `manifest`, `source`, `fetch`, `store`, `settings`, `shell`, `themes`; shared test builders (`test_support`, feature `test-support`) | `fuxx-base` |
| `fuxx-wire` | `api` → `scripting`, `api_events` → `events`, `mux_proto` → `daemon`, `private_socket`; the agent `Status` enum → `status` | — |
| `fuxx-text` | `highlight` (now takes `CodeColors`), `color` (contrast, mix), `lines`, `metrics`, `palette_match` → `fuzzy`, `code_outline` → `outline`, `live_lines`, `edit_ledger` (no GPUI), `row_map` (with `FileMode`), `diff/` (the diff model from `git_status`, `diff_view` → `rows`, `diff_cards` → `cards`), `markdown/` (`agent_markdown`, `md_reader` → `reader`, `mermaid`) | `fuxx-base` |
| `fuxx-git` | `git_branch`'s runner → `run`, `git_status` → `status`, `git_stage` → `stage`, `git_commit` → `commit`, `git_graph` → `graph`, `graph_layout`, `branch_git` → `branches`, `branch_list`, `branch_sync` → `sync` | `fuxx-base`, `fuxx-text` |
| `fuxx-base` | `ids` (`WorkspaceId`, `PaneId`, `TabId`), `config::DEFAULT_CHOICE` | — |

The cuts, in the app: `answer_action` → `workspace_api.rs`, `key_bytes` → `keys.rs`, `socket_path` beside the
protocol; `Theme::code_colors()`; the edit ledger's GPUI global and agent marks → `edit_ledger_global.rs`; `git_branch`'s
Workspace part → `workspace_git.rs` (Places, subjects, due, `impl Workspace`, `is_this_mac`), its kernel lookup →
`process_cwd.rs`; theme-driven highlight tests → `theme_code_tests.rs`; plugin end-to-end tests →
`plugins_flow_tests.rs`. The plugin calls run under the one capped runner (curl 70 s, above curl's own 60 s; local
tools 30 s). Each crate went cut → move (`git mv`) → paths; the four paths commits are in `.git-blame-ignore-revs`.

**Numbers, before → after:** tests 3,556 → 3,567 (none lost; 11 new: the pins and the split ones); clippy warnings
not raised (29 unique), the four new crates clean under the workspace lints; files over 800 lines 83 → 82; a warm
one-file rebuild: `status.rs` 3.3 s → 3.3 s, `highlight.rs` 2.8 s → 3.0 s (now its crate rebuilds, then the app
relinks), `file_tab/mod.rs` 2.6 s. Real gains wait for the app itself to split (Arch 3–4). cargo-deny 0.22.3
(`cargo install --locked cargo-deny`).

**Pins written before the moves** (insta, fixed names): the scripting socket's path, replies and every event's JSON;
the daemon's frame bytes and protocol versions; file-tab syntax colours (default theme and Dracula) and a diff's
dimmed colours. All passed untouched after the moves, with each crate built alone.

## Rulings made while building

- Clippy isn't warning-free on master: the gate counts unique warnings and a task may not raise them (not `-D
  warnings`).
- Two `ssh_control` tests fail only in this session (`SUN_LEN`, the long `$TMPDIR`), as in Arch 1.
- `serde_json`'s `preserve_order` reached the wire and plugin code only through other crates; `fuxx-wire`,
  `fuxx-plugins` and `fuxx-text` ask for it themselves now (the wire pins caught it with the crate built alone).
- `is_this_mac` / `this_hostname` went to `workspace_git.rs` (with Places, their user), not `ssh_target.rs` (which
  says it is pure); `process_cwd` got its own module because `procs.rs` would have grown past +50 lines.
- Tests that need app code stayed in the app beside it (theme colours, `cli::render`, plugin installs through the
  shell integration, a git end-to-end diff test now in `git_status_tests.rs`).
- `run_git_outcome` / `_stdin_outcome` / `_checked` / `_checked_all` stayed `pub(crate)`: the app doesn't need them.
- **Two commits don't build on their own:** `d453399` (it also carries the wire move's staged renames) and `29f263b`
  (with `--features ui-shots` only; fixed by `9bf2bee`). Rewriting history is blocked in this setup, so they stay.
- Another session committed its M11bg plan onto this branch (shared folder) and re-made it on master; master was
  merged in with its text kept.

## The review (2026-12-10)

One fresh reviewer (Opus) read the whole branch against the design's phase 2 and the plan: **ready to merge with
fixes**, nothing critical. It checked each review-focus item (socket path and JSON, frame bytes and versions, colours,
the curl cap, branch following) against the old code, and built and tested each core crate alone (52 + 85 + 169 + 105
tests pass).

Fixed (one wave, `275f353`): **23 screenshot scenes named sources at their old paths**
(`every_scene_source_is_a_real_file` was red; `--changed` couldn't match a core file to its scenes).

Minors left (the reviewer's): the frame pin lacks `ExitCode` and `Show`; some headers and comments still use old
module names; `RowMap::diff` collects each unchanged line's rows into a `Vec`; the diff types reachable both from
`fuxx_git::status` and `fuxx_text::diff`; the temp-folder guard test scans only the app, not the new crates;
cargo-deny bans only a direct `gpui` (not `gpui_platform`). Worth a gate line: `cargo test -p fuxx --features ui-shots
ui_shots::` (nothing in the gate runs the scene tests today).

## Screenshots

Both full runs: the 20 known `agent-box` scenes, and 13 `shell-cards-*` shots that **also differ on master**: their
cards show the real start time (a block's `t0` is the wall clock), so they drift every minute from the references made
2026-12-09. Proven by alternating master's and this branch's binaries: identical scores to three decimals within a
minute, different across the minute. `changes-graph-card` differed in both full runs and matches whenever it runs alone (a
load flake); the second run also had `agent-corner-tabs-needs-you-mocha` (0.011), which a few minutes later matched with
both master's and this branch's binaries (it drifts with time, on master too). `agent-tab-wide` and
`link-opens-split` fail as before (no references). Giving `shell-cards` a fixed clock is yours to decide.

## Your checks (on the real app, built from `arch2a-cores`) — passed 2026-12-10 ("all good")

1. The `fuxx` CLI reaches the running app (e.g. `fuxx list`).
2. A daemon session started by the previous build survives the upgrade (persistent sessions on, open a terminal,
   quit, start the new build).
3. The sidebar follows a branch switch: `git switch` in a terminal, the row shows the new branch within 5 s.

## Chore on this branch: the tab stayed "Cultivating…" after the turn (2026-12-10)

Your words: "are you still working on something? it says cultivating and task list is in progress.. fix this first as
chores in this branch". The session had ended its turn ("Done · 61:50"), yet the tab kept the "Task 6/6 · Cultivating…"
row, Stop and "Add a note…".

**Why:** this tab runs Claude through `claude-agent-acp` (ACP). When a background task or a subagent's hand-back comes
in, Claude Code runs a turn of its own; no `session/prompt` asked for it, so no prompt response ever ends it, and fuxx
counted Main as working from its first words until your next message. (The adapter reports such turns as tasks only
to clients that advertise JetBrains' `asyncTasks` extension, which fuxx doesn't.) Found by: the transcript (nothing
after the reply but the Stop hooks), the process tree (fuxx → `claude-agent-acp` → Claude), recorded streams of a
background shell and a background subagent, and the adapter's source (0.114.0: a `usage_update` at every turn's
`result`).

**Fix** (`fuxx-acp`): Main speaking with no prompt open marks a turn of the agent's own; the next `usage_update` ends
it (`TurnDone`, end of turn). A prompt's own turn still ends only at its response. Tests: `tests/own_turns.rs`
(red → green, 3). Takes effect in a new build, for the next turn of an agent tab started there.

**The task list** ("5 of 6", Task 6 half done) is right: it reads this note's checklist, and Task 6 waits for your
checks and the merge.

## Left for Arch 2b

- `status` → `cli` (`plain_text`), `terminal` ↔ `daemon_client` (with `fuxx-term`); `fuxx-agent`.
- Uncapped process calls still in the app's files (≈24 `.output()`), and the plugin unpack calls (`tar -x`, `ditto -x`,
  no cap yet: unpacking up to 500 MB may take long; a cap value is yours to choose).
- Direct `$HOME` reads (≈16) and `cli::tildify`, as their files move.
