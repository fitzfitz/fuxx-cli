# Arch 2c — Cores (part 3): fuxx-agent Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Scope note:** split off Arch 2b on 2026-12-11 (your word), slotted right after it on 2026-12-13 ("2c right after
2b"). Measured 2026-12-13: the providers import 12 agent-core modules; with six small ties cut, that set closes on
itself (no other app module, no GPUI). This milestone moves **those 12 modules** — the providers and the conversation,
activity, process, lanes, shells, items, compaction and presets they need. The rest of what the design lists under
`fuxx-agent` (steps, step words, phases, turns, ledger, subagents) imports `agent_tab`, `agent_chat` and other UI
modules today; it stays in the app until Arch 4 lifts the agent UI out. If you want them in this milestone, say so
and the plan grows a cut task.

**Goal:** the providers and the agent cores they stand on become the GPUI-free crate `fuxx-agent`, with their ties
back into the app cut and every file ≤ 800 lines of code, and nothing a user sees changed.

**Architecture:** five tasks, each ending green. Task 1 records the baseline and pins what a user would notice
(how every recorded agent stream reads as a conversation; every agent's launch line). Task 2 cuts the six small ties
and moves the tests that need app code to the app. Task 3 splits the five big files in place. Task 4 moves the set into
`crates/fuxx-agent` (move commit, lint commit, paths commit). Task 5 measures, reviews and writes the docs. Same
cut → split → move → paths rhythm as Arch 2a and 2b.

**Tech Stack:** Rust 2024, Cargo workspace (resolver 3), serde_json, insta, `fuxx-acp` / `fuxx-codex` (existing crates),
GPUI untouched.

**Spec:** `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2; "The target": `fuxx-agent/`;
"Provider quirks stay in provider files"). Before it: [[Arch2b Plan - Cores]], [[103 - Milestone Arch 2b - Term]]
("Left for Arch 2c").

## What moves (measured 2026-12-13)

| Module | Lines (tidy) | Ties to cut first |
|---|---|---|
| `providers/` (claude, agy, codex, gemini, opencode, acp, protocol, fixtures) | ≈ 13.4k with tests | `logos::Logo`, `temp_files::INSTRUCTION`, `activity::civil_date`; tests: `agent_ask`, `agent_view_cache`, `new_tab_menu`, `workspace_agent`, `agent_detect`, `prefs` |
| `agent_conversation` | 1,640 | tests: `agent_chat::rows_of` |
| `agent_activity`, `agent_activity_checks`, `agent_activity_command` (918) | | `agent_ask::cut` |
| `agent_process`, `agent_compaction` (+ `agent_compaction/tests.rs`), `agent_shells`, `presets` | | — |
| `agent_items` | | `agent_tool_modal::parent_of` |
| `agent_lanes` | | `ui_tokens::hue_of` (via `lane_hue`); tests: `theme` |

Over 800 (to split in Task 3): `providers/claude.rs` 2,806 · `agent_conversation.rs` 1,640 · `providers/mod.rs` 1,384
· `providers/agy.rs` 1,182 · `agent_activity_command.rs` 918.

Note 103's other leftovers, checked against this set: **no uncapped `.output()` call** is in it (`agent_process`
spawns the long-lived agent, not a capped one-shot call); **two direct `$HOME` reads** are (`claude.rs` `history`,
`agy.rs` `here_gemini_dir`) and switch to `fuxx_base::paths::home()` in Task 2; no `cli::tildify`. The plugin unpack
cap and the deferred Arch 2b review minors are not in this set and stay listed.

## Global Constraints

- **No behaviour change**, with one listed exception: the two `$HOME` reads switching to `fuxx_base::paths::home()`
  treat an **empty** `HOME` as unset (today an empty `HOME` reads `.claude/…` relative to the working folder). No UI,
  setting, file-format, protocol, argv or wording change. Proof: the same tests (moved tests mapped by name), the
  Task 1 pins untouched, and the full screenshot run differing from master's binary only in the known noisy scenes
  (`agent-box-mode-reported`, the clock-driven `shell-cards` / `shell-cards-select`; note 103 "Screenshots"); any
  other "looks different" is a failure to explain.
- **Every commit builds and passes the tests**, also with `--features ui-shots`. A move commit carries only the edits
  the move needs; logic edits go in their own commits. Use `git mv`. **Before each commit, `git diff --cached --stat`**
  (`git mv` stages renames at once).
- **Runs alone**: list branches and worktrees first; nothing else builds in this repo until it merges.
- Branch `arch2c-agent` off master; merge to master at the end (push only on your word). Commits as
  `fitzgeralmedia@gmail.com` (the repo's own `user.email`). Stage files by name; never `git add -A`.
- GPUI stays at rev `1d2a4b3f7f194184dccadfa7a091d16a06482752`; no dependency version changes.
- New crate: `crates/fuxx-agent`, `[lints] workspace = true`, `lib.rs` with a `//!` header as the only door, tests in
  `*_tests.rs` siblings, no GPUI in `cargo tree -p fuxx-agent`, ≤ 3 folder levels, a folder only for 3+ files.
  `serde_json` with `features = ["preserve_order"]` asked for by the crate itself (Arch 2a lesson). Module names keep
  their names (`fuxx_agent::agent_conversation`, `fuxx_agent::providers`), as Arch 2b did.
- **`cfg(test)` in a moved file no longer fires for the app's tests.** Every `cfg(test)` / `cfg!(test)` /
  `feature = "ui-shots"` gate in the moved set (today: `agy.rs:108`, `providers/mod.rs:582`, `agent_conversation.rs:1501`,
  `agent_shells.rs:188`) becomes `any(test, feature = "test-support")` / gains the crate's own `ui-shots` feature;
  the app's `[dev-dependencies]` turn on `fuxx-agent/test-support` and the app's `ui-shots` feature turns on
  `fuxx-agent/ui-shots`. A release build has neither.
- Pins are insta file snapshots with `prepend_module_to_snapshot => false`; accept with `INSTA_UPDATE=always` after
  watching them fail with no snapshot.
- A clippy warning on moved code is fixed in its own commit after the move; a task may not raise the unique warning
  count (25 at Arch 2b's end).
- Per-task gate: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets`,
  `cargo clippy -p fuxx --all-targets --features ui-shots`, `cargo fmt --all --check`, `scripts/check-file-size.sh`,
  `cargo deny check bans`, `cargo test -p fuxx --features ui-shots ui_shots::`, then `scripts/prune-target.sh`.
  Known: the two `ssh_control` socket tests fail on a long `$TMPDIR` (`SUN_LEN`).
- Never share one `target/` between two checkouts of this workspace.
- Provider quirks stay in provider files; never "ACP" in user-facing words (this milestone adds none).

## Review Focus

1. **A recorded agent stream reads differently** (items, lanes, statuses, questions) after the translators and the
   conversation move and split — Task 1 pin `fixture_conversations_are_unchanged`.
2. **An agent starts or resumes with different flags** (argv, `--resume`, model, mode) — Task 1 pin
   `provider_launch_lines_are_unchanged`.
3. **The app's tests or screenshot scenes read your real agent folders** once a moved `cfg(test)` stops firing for
   them (agy's Gemini folder: the fixtures' scrubbed `/Users/me` stands in today) — Task 4 test
   `agy_dir_is_scrubbed_for_the_apps_tests` (in the app).
4. **A logo draws differently** (Codex's mark in the theme's text colour, opencode's dark/light mark) once `tone`/`svg`
   leave the enum for the app's `LogoArt` — the existing `logos/tests.rs` tests move unchanged onto the trait; the
   agent-tab scenes in the screenshot run.
5. **A screenshot scene or test can't find its fixture** after `providers/fixtures/` moves (`include_str!` paths in
   `ui_shots/agent_ask.rs`, `agent_conversation_tests.rs`, scene `sources`) — the gate's
   `cargo test -p fuxx --features ui-shots ui_shots::` and the full screenshot run in Task 5.

---

### Task 1: Baseline and pins

**Files:**
- Create: `crates/fuxx/src/providers/pins_tests.rs` (declared from `providers/mod.rs` as `#[cfg(test)] #[path =
  "pins_tests.rs"] mod pins_tests;`), snapshots under `crates/fuxx/src/providers/snapshots/`

- [x] **Step 0: Branches and baseline.** List branches/worktrees (expect only master); branch `arch2c-agent`. Into
  `target/arch2c/`: test name lists (`cargo test --workspace -- --list --format terse | sort`, and with
  `-p fuxx --features ui-shots`), warm rebuild times for `touch crates/fuxx/src/providers/claude.rs` and
  `touch crates/fuxx/src/agent_conversation.rs` (`cargo build -p fuxx`), `cargo xtask tidy` counts, the unique clippy
  warning count.
- [x] **Step 1: Write the pins** on today's code:
  - `fixture_conversations_are_unchanged`: for every `providers/fixtures/*.jsonl` whose name starts with a provider's
    name (`claude-`, `agy-`, …; skip `*.stderr`, `.json`, `.txt` and transcripts a test feeds as history), feed its
    lines through `by_name(prefix).translator()` into a fresh `Conversation` the way `claude_tests.rs`'s
    `conversation_of` does, and `insta::assert_debug_snapshot!(fixture_stem, conversation.items())` — one snapshot per
    fixture.
  - `provider_launch_lines_are_unchanged`: for each provider in `providers::all()`: its name, `program()`,
    `info().logo`, `argv(&start)` for one fixed `Start` (a cwd `/Users/me/proj`, a model, a resume id, a mode — every
    field set), and `classic_argv("abc123")`; one `assert_debug_snapshot!`.
- [x] **Step 2: Run** them → FAIL (no snapshot); accept with `INSTA_UPDATE=always`; run again → PASS. Commit
  "Arch 2c Task 1: pin fixture conversations and launch lines".

### Task 2: Cut the ties; tests that need the app move to the app

**Files:**
- Create: `crates/fuxx/src/providers/logo.rs`, `crates/fuxx-base/src/dates.rs` (+ `dates_tests.rs`)
- Modify: `logos.rs` (+ `logos/tests.rs`), `temp_files/mod.rs`, `crates/fuxx-base/src/temp_files/` (its door),
  `crates/fuxx-base/src/text.rs` (+ `text_tests.rs`), `crates/fuxx-base/src/lib.rs`, `activity.rs` (+ tests),
  `graph_panel.rs`, `agent_sessions/tidy.rs`, `providers/codex.rs`, `agent_ask.rs`, `agent_activity_command.rs`,
  `agent_items.rs`, `agent_tool_modal.rs`, `agent_lanes.rs` (+ tests), `ui_tokens.rs` (+ tests), `agent_tab/mod.rs`,
  `agent_tab/tests.rs`, `providers/claude.rs`, `providers/agy.rs`, `providers/acp/adapter.rs`, and the test files
  listed in Step 3 (h)

**Interfaces:**
- Produces:
  - `providers::logo::Logo` — the enum as today (`Claude, Antigravity, Codex, Gemini, OpenCode`, same derives),
    re-exported as `providers::Logo`; `logos.rs` keeps the drawing: `pub use crate::providers::Logo;` and
    `pub trait LogoArt { fn tone(self, theme: &Theme) -> u32; fn svg(self, tone: u32) -> String; fn id(self) -> &'static str; }`
    implemented for `Logo` with today's bodies (callers of `.tone`/`.svg`/`.id` import the trait).
  - `fuxx_base::temp_files::INSTRUCTION: &str` (today's text, unchanged; `pub`); the app's `temp_files` no longer
    defines it.
  - `fuxx_base::dates::civil_date(day: i64) -> (i64, u32, u32)` (today's body); `activity.rs` keeps `local_day` and
    imports `civil_date`; its four `civil_date` asserts move to `dates_tests.rs`.
  - `fuxx_base::text::cut(text: &str, max: usize) -> String` (today's `agent_ask::cut`; `cut_words` stays where it is).
  - `agent_items::parent_of(item: &Item) -> Option<&str>` (moved from `agent_tool_modal`, which imports it).
  - `ui_tokens::{LANE_HUE_MIN, lane_hue}` (moved from `agent_lanes`, beside `hue_of`; `agent_tab` calls it there;
    its tests move to `ui_tokens`' tests). `agent_lanes` no longer uses `alacritty_terminal`.

- [x] **Step 1: Write the failing tests** `cut_keeps_short_text_and_ends_long_text_in_an_ellipsis` in
  `crates/fuxx-base/src/text_tests.rs` (`cut("abc", 3) == "abc"`, `cut("abcdef", 4) == "abc…"`) and
  `civil_date_counts_from_1970` in `crates/fuxx-base/src/dates_tests.rs` (today's four asserts:
  `20_768 → (2026, 11, 11)`, `0 → (1970, 1, 1)`, `-1 → (1969, 12, 31)`, `11_016 → (2000, 2, 29)`).
- [x] **Step 2: Run** `cargo test -p fuxx-base` → FAIL (missing).
- [x] **Step 3: Cut commits**, each gated: (a) `cut` → `fuxx_base::text`; (b) `civil_date` → `fuxx_base::dates`;
  (c) `INSTRUCTION` → `fuxx_base::temp_files`; (d) `Logo` → `providers::logo` + `LogoArt`; (e) `parent_of` →
  `agent_items`; (f) `lane_hue` → `ui_tokens`; (g) the two `$HOME` reads → `fuxx_base::paths::home()` (its own
  commit, the listed exception); (h) **tests that need app code move to the app**, one commit, names unchanged:
  `agent_ask::answer_message`'s test from `providers/agy_tests.rs` → `agent_ask_tests.rs`; the `agent_chat::rows_of`
  tests from `agent_conversation_tests.rs` → `agent_chat_tests.rs`; from `providers/acp/tests/`: `agents.rs`'s
  `workspace_agent` / `new_tab_menu` / `agent_detect` tests → `workspace_agent_tests.rs` / `new_tab_menu`'s tests,
  `agents_toggle.rs` and `native_name.rs`'s `prefs::agent_protocol_values` tests → `prefs`' tests,
  `subagent_rows.rs`'s `ViewCache` tests → `agent_view_cache`'s tests. A helper they share from
  `providers/acp/tests/mod.rs` becomes `#[cfg(any(test, feature = "test-support"))] pub` in a non-test module of
  `providers/acp/` (the feature arrives in Task 4; until then `cfg(test)`).
- [x] **Step 4: Check:** a walk from `providers` following `crate::x` in non-test code reaches only the 12 modules;
  `grep -rn "crate::"` over their test files names only those 12. Run the two tests → PASS; the pins pass untouched;
  gate.

### Task 3: Split the big files in place

**Files (each becomes files ≤ 800 lines of code, by responsibility; names are the plan's, the builder may adjust
within the rules):**
- `providers/claude.rs` (2,806) → `providers/claude/mod.rs` (the `Provider` impl and its door) beside the existing
  `sessions.rs`, `shells.rs`, `activity.rs`, plus e.g. `translate.rs` (stream events → `Event`s), `history.rs`
  (transcripts for resume, config dirs), `args.rs` (argv, flags, models)
- `providers/agy.rs` (1,182) → `providers/agy/mod.rs` beside `activity.rs`, plus e.g. `translate.rs`
- `providers/mod.rs` (1,384) → `mod.rs` (the `Provider`/`Translator` traits, `all`, `by_name`, the door) plus e.g.
  `event.rs` (`Event`, `Action`, `ChangeKind`, `ToolDetail`, `Question`, `QAnswer`, `PlanDraft`, `Picture`, `LaneEnd`),
  `limits.rs` (`RateLimit`, `UsageLimit`, `LimitState`, `ImageLimit`)
- `agent_conversation.rs` (1,640) → `agent_conversation/` (`mod.rs`: `Conversation` and its door; `item.rs`: `Item`,
  `Lane`, `LaneStatus`; `apply.rs`: applying events)
- `agent_activity_command.rs` (918) → two files (a folder only if three)

- [x] **Step 1:** for each file: `git mv` it to `<name>/mod.rs` first (history follows; `claude_tests.rs` →
  `claude/tests.rs`, likewise agy and the conversation), then a pure move of items into the new files, only
  `mod`/`use`/visibility edits; re-exports from the door keep every caller's path. Gate after each; commit
  "Arch 2c Task 3: split <name>" each. Pins untouched.
- [x] **Step 2:** `cargo xtask tidy` lists none of these five over 800.

### Task 4: `fuxx-agent`

**Files:**
- Create: `crates/fuxx-agent/{Cargo.toml, src/lib.rs, src/lib_tests.rs}`
- Move (each with its tests and snapshots, folders whole): `providers/` (with `fixtures/`), `agent_conversation/`,
  `agent_activity.rs`, `agent_activity_checks.rs`, `agent_activity_command*`, `agent_process.rs`,
  `agent_compaction.rs` + `agent_compaction/`, `agent_items.rs`, `agent_shells.rs`, `agent_lanes.rs`, `presets.rs`
- Modify: root `Cargo.toml` (`fuxx-agent` workspace dependency), `crates/fuxx/Cargo.toml` (dependency;
  `[dev-dependencies]` `fuxx-agent = { workspace = true, features = ["test-support"] }`; `ui-shots` gains
  `"fuxx-agent/ui-shots"`), `main.rs` (aliases, then gone), every caller (paths commit), `include_str!` fixture paths
  outside the crate (`ui_shots/agent_ask.rs`, …) and scene `sources` (to `crates/fuxx-agent/src/providers/fixtures/…`),
  `.git-blame-ignore-revs` (the paths commit)

**Interfaces:**
- Produces: `fuxx_agent::{providers, agent_conversation, agent_activity, agent_activity_checks, agent_activity_command,
  agent_process, agent_compaction, agent_items, agent_shells, agent_lanes, presets}` with today's public items.
  Features `test-support = []`, `ui-shots = []`. Depends on `fuxx-base`, `fuxx-term`, `fuxx-text`, `fuxx-git`,
  `fuxx-acp`, `fuxx-codex`, `serde`, `serde_json` (`preserve_order`), `futures`, and whatever else the compiler names.

- [x] **Step 1: Write the failing tests** `agent_builds_alone` in `crates/fuxx-agent/src/lib_tests.rs` (Claude's
  translator fed the smallest Claude text fixture gives a conversation whose last item is an agent reply), and
  `agy_dir_is_scrubbed_for_the_apps_tests` in an app test file (the app's test build asks agy for its Gemini folder
  and gets the one under `/Users/me`; make the asking function `pub` under `test-support` if it is private).
  **Step 2:** `cargo test -p fuxx-agent` → FAIL (no package).
- [x] **Step 3: Move commit:** the crate, `git mv` of the list, aliases in `main.rs` (`use fuxx_agent::x;`), the
  `cfg` gates per the Global Constraints, `pub(crate)` → `pub` only where the app needs it. Check `git diff --cached
  --stat`. `cargo test -p fuxx-agent` → PASS (pins included, the crate built alone); both new tests PASS; gate;
  `cargo tree -p fuxx-agent | grep -c gpui` → 0; commit "Arch 2c Task 4a: fuxx-agent (move)".
- [x] **Step 4:** clippy-clean the crate under the workspace lints (its own commit, if any).
- [x] **Step 5: Paths commit:** callers to `fuxx_agent::…`, aliases gone (mind multi-line `use crate::{…}` imports and
  attribute lines above removed aliases); fixture paths and scene `sources` to the new paths; gate including the
  scene tests; commit "Arch 2c Task 4c: callers use fuxx_agent paths"; its hash into `.git-blame-ignore-revs`.

### Task 6: Close every open item (your word, 2026-12-14)

"Ensure to leave no open task for later, fix everything that are still open … fix the root cause and have it
scalable." Your answers: the plugin unpack cap is **2 minutes**; the run-loop move (Arch 3) and the agent UI modules
(Arch 4) **stay in their milestones**. Built after Task 5's Steps 1–2, before its review; each item its own commit,
test first.

- [x] **6a — Scratch that fits a socket, the same in every shell.** Root cause of the two `ssh_control` failures: tests'
  and scenes' scratch lives under `$TMPDIR` (fuxx gives each tab a 62-byte one), so socket paths pass macOS's 104 bytes
  and a scene's drawn path depends on the shell that ran it. `fuxx_base::test_temp` gets one short, fixed root
  (`/tmp/fuxx-t-<uid>`); test `the_run_folder_leaves_room_for_a_socket` (the run folder ≤ 40 bytes).
- [x] **6b — The plugin unpack cap:** `tar` / `ditto` through `fuxx_base::proc` with a 2-minute cap; test
  `a_hung_unpack_is_stopped_at_the_cap` (the cap injected short).
- [x] **6c — Every remaining uncapped process call** in the app (`updater`, `main`, `agent_tab`, the scene helpers) goes
  through `fuxx_base::proc`; a tidy check names any new `.output()` outside it.
- [x] **6d — `$HOME` and `~`:** every direct `HOME` read asks `fuxx_base::paths::home()`; `cli::tildify` gives way to
  `paths::home_relative`; a tidy check names any new direct read.
- [x] **6e — No long function left behind an `allow`:** the 8 functions Arch 2c moved and the 3 Arch 2b moved are split
  by responsibility (the Task 1 pins and their own tests unchanged).
- [x] **6f — Arch 2b's deferred review items:** no silent default host for the service (`Tuning` asks for one);
  `frame_queue` private; the stale `allow(dead_code)` notes gone.
- [x] **6g — The screenshot chore:** `shell-cards` drawn at a fixed clock; references for `agent-tab-wide` and
  `link-opens-split`; every reference refreshed once the branch is shown to change no picture against master.

### Task 5: Measure, review, docs

**Files:**
- Create: `docs/04-Development/104 - Milestone Arch 2c - Agent.md`
- Modify: `STRUCTURE.md`, `docs/04-Development/40 - Roadmap.md` (Arch 2c built; M11bg next),
  `docs/04-Development/Plans/00 - Plan Tracker (Start Here).md`, `docs/06-Progress-Log/60 - Progress Log.md`,
  this plan's boxes

- [x] **Step 1: Proof:** test names against the baseline (none missing; moved ones mapped; new ones listed); rebuild
  times side by side; `cargo xtask tidy` before → after; `cargo deny check bans` → ok.
- [x] **Step 2: Full screenshot run** (`scripts/ui-shots.sh`) → against master's binary (built in its own worktree with
  its own `target/`, run within the same minute), only the known noisy scenes differ; any other is explained.
- [x] **Step 3: One whole-branch review** on the most capable model against the spec's phase 2 and this plan; one fix
  wave; re-check; full screenshot run again.
- [x] **Step 4: Docs:** note 104 (what moved where, the cuts, the splits, timings, rulings, what stays for Arch 4),
  Roadmap, Plan Tracker, Progress Log.
- [x] **Step 5: Merge** `arch2c-agent` into master (push only on your word); `scripts/prune-target.sh`; remove
  `target/arch2c/`; delete the branch.
- [x] **Step 6: Your checks on the real app** (passed 2026-12-14) (built from master after the merge): start a Claude agent tab and an agy
  one, send a message each, then quit and reopen fuxx — both resume with their history and their logos.
