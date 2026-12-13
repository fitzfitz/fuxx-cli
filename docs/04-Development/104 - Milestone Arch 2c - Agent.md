---
tags: [milestone, architecture]
---

# 104 - Milestone Arch 2c - Agent

**Status:** ✅ **built, reviewed and fixed 2026-12-14, merged to master** (`168c2bd`) **and pushed 2026-12-14** (`bec8a1a`). **Your checks on the real app passed
2026-12-14** ("all good, push it"). Nothing a user sees changes except one listed fix (an empty `HOME`) and the plugin unpack cap you
chose.

Your words: "start arch 2c" → "yes go" (2026-12-13); then "ensure to leave no open task for later, fix everything that
are still open … fix the root cause and have it scalable" (2026-12-14), with your answers: the unpack cap is **2
minutes**; the run-loop move (Arch 3) and the agent UI modules (Arch 4) **stay in their milestones**.

- Design: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 2, third part)
- Plan: [[Arch2c Plan - Agent]] (Task 6 added for the open items, your word)
- Before it: [[103 - Milestone Arch 2b - Term]]. Next: **M11bg — Usage ping**.

## What it is

The agent core is its own GPUI-free crate, `crates/fuxx-agent`: the providers (Claude, agy, the native agents) and
fuxx's event language, the conversation, activity, lanes, shells, items, compaction, the agent process and the
presets. It builds and tests on its own (`cargo test -p fuxx-agent`; no GPUI in its tree). Then every item left open by
Arch 2a, Arch 2b and this milestone's review was closed at its root, and the screenshot suite became deterministic.

## Checklist

- [x] Task 1 — baseline and pins: every recorded stream as a conversation, every provider's launch lines (2026-12-13)
- [x] Task 2 — six ties cut (`Logo`/`LogoArt`, the temp-folder instruction, `civil_date`, `cut`, `parent_of`,
  `lane_hue`), `answer_message` to `providers::answers`, tests needing app code moved to the app (2026-12-13)
- [x] Task 3 — five files over 800 split in place (`providers/mod.rs`, `claude`, `agy`, `agent_conversation`,
  `agent_activity_command`) (2026-12-14)
- [x] Task 4 — `fuxx-agent`: move, lints, callers' paths (2026-12-14)
- [x] Task 5 — measure, screenshots, one review (on a fresh model), fix wave (2026-12-14)
- [x] Task 6 — every open item closed (below) (2026-12-14)
- [x] Your checks on the real app (below) (2026-12-14, "all good")

## What was built

| | |
|---|---|
| **`crates/fuxx-agent`** | `providers/` (mod: the `Provider`/`Translator` traits, `all`, `by_name`, `here_home`; `event`; `commit_message`; `answers`; `logo`; `claude/` (mod, history, tools, usage, translate, wire, activity, sessions, shells); `agy/` (mod, translate, activity); `acp/`; codex, gemini, opencode, protocol; `fixtures/`; `snapshots/`), `agent_conversation/` (mod, item, apply, lanes), `agent_activity`, `agent_activity_checks`, `agent_activity_command/` (mod, shell), `agent_items`, `agent_lanes`, `agent_shells`, `agent_compaction`, `agent_process`, `presets`, `fixtures/checks`. Features `test-support` (the app's tests) and `ui-shots` (scenes). |
| **App side** | `logos::LogoArt` draws a provider's `Logo`; `ui_tokens::lane_hue`; tests needing app code live in the app. |
| **Measured** | Tests 3,603 → 3,626 (none lost: 10 moved or renamed, mapped below; 33 new). Touch-one-file rebuild of an agent file 2.3–2.4 s → 2.5–3.1 s (the crate, then the app relinks). `cargo xtask tidy`: 77 → 72 files over 800. `cargo deny check bans`: ok. Clippy: 29 warnings → **0**. |

Moved tests (same names, new homes): `a_relay_shows_in_main_and_its_lane` → `agent_chat`; the lane-ink test →
`ui_tokens`; `a_native_only_preset_offers_run_in_terminal` → `new_tab_menu`; `agent_protocol_values_write_the_choice`,
`no_user_text_says_acp` → `prefs`; the three `subagent_rows` tests → `agent_view_cache`. Renamed:
`home_is_shortened_to_tilde` → `paths::a_folder_beside_home_keeps_its_path`; `no_fixture_names_a_real_home` →
`source_scan::no_recording_names_a_real_home` (now every crate).

## The open items closed (Task 6 and the review), each at its root

| What was open | Root cause | The fix that scales |
|---|---|---|
| Two `ssh_control` tests failing on a long `$TMPDIR` | Test and scene scratch lived under `$TMPDIR` (fuxx gives each tab a 62-byte one): socket paths passed macOS's 104 bytes | `fuxx_base::test_temp` uses one short private base, `/tmp/fuxx-t-<uid>` (0700, owner checked); `link-opens-split` passes for the same reason |
| Plugin unpack had no cap | `tar`/`ditto` waited forever | Through the runner, `UNPACK_CAP` = 2 min (yours), a clear message when stopped |
| ~24 uncapped process waits | Each caller spawned and waited itself | All through `fuxx_base::proc` (`run_ok`, `open`, `alive` added); `source_scan` fails any new `.output()`/`.status()` outside it |
| 13 direct `$HOME` reads, `cli::tildify` | Each caller read the variable | `paths::home` (empty or relative = unset), `home_relative`; `source_scan` rule |
| 43 wall-clock reads, 9 timezone reads, 4 copies of "now" | Each caller read `SystemTime` | `fuxx_base::clock` (`now`, `now_unix_ms`, `utc_offset`, `freeze`); `source_scan` rule; the duplicates gone |
| 42 stale `allow(dead_code)` | Leftovers from M10a and scene-only code | All removed; scene/test-only items built only there; dead ones deleted; a banner's failure reason logged (it was only in `Debug`) |
| 11 long functions behind an `allow` (8 here, 3 from Arch 2b) | Moved as is | Split by responsibility: `apply` a dispatcher, `convert`/`encode`/`system` a method per case, `TranscriptReader`, `Scan`, `Lexer`, the six key steps (same bytes on all 4,032 key/modifier cases), the tagger per mark, the connection per frame |
| 29 clippy warnings | Never gated | Fixed; **`scripts/gate.sh`** is the gate, clippy with `-D warnings` (AGENTS.md and note 50 point at it) |
| Arch 2b: silent default service host, public `frame_queue` | `Tuning: Default` | `Tuning::new(host)`; `frame_queue` private |
| Review: pins carried the runner's home | Translators read the real `$HOME` mid-decode | `providers::here_home()` / `SCRUBBED_HOME`: every provider sees `/Users/me` in tests and scenes |
| Review: native agents told version 0.1.0 | Crates on their own version | Every crate `version.workspace = true`; a test guards it |
| Review: pins missed native streams and status | — | 36 native recordings pinned, status in every snapshot; this exposed ids from a process-wide counter (now numbered per tab run, I6) and a real home in a `fuxx-acp` recording (scrubbed; the guard covers every crate) |
| Screenshots: 267 "look different", 2 failing | Stale references, and four sources of drift: the wall clock and timezone, animations caught mid-way (real time), state one scene taught the next (Claude's learned windows), windows the screen capped | Scenes freeze the clock, draw animations settled (scenes about motion opt in), forget learned state before each scene; the harness refuses a capped window; references refreshed |

## The review (2026-12-14)

One whole-branch review on a fresh model: "with fixes". Critical (pins carry the runner's home) and Important (ACP
client version) fixed at their root with failing tests first; the minors fixed too (scene sources name the split
files' folders, pins cover native streams and status, `here_gemini_dir` private again). The ledger's two "tests:"
lines quoted the doc-test summary; the real counts were 2,511 (app) and 472 (`fuxx-agent`).

## Screenshots

Before: master's binary and the branch's (each in its own `target/`) differed only in the scenes that moved run to run;
the branch changed no picture. After the root fixes and one refresh of the references: **two full runs, 456 passed, 0
failed, 807 shots the same, 0 different.** Five scenes were sized to fit every Mac screen (the harness found them
capped at this one's 1512 pt); two hide the sidebar for the room their layout needs.

## Rulings worth knowing

- The `$HOME` switch is the one behaviour change: an empty `HOME` counts as unset for Claude's history.
- Native card ids are numbered per tab run (`Translator::set_run`), the requirement I6 states, not per process.
- In test builds Claude's learned context windows are per test thread; scenes forget them before each run.
- `fuxx-text`'s two `single_range_in_vec_init` allows stay (documented false positives); the app's own lint adoption
  stays Arch 4's (rule 12).
- The full list is in the plan's ledger, summarised in the Progress Log.

## Your checks (on the real app, built from master)

1. **Agents:** start a Claude agent tab and an agy one, send a message each, then quit and reopen fuxx: both resume
   with their history and logos.
2. **A native agent:** open Codex, Gemini or opencode; answer a permission card; stop it and start it again (a new
   run): an old card can't be answered.
3. **Plugins:** install a plugin from its link (the unpack now runs under the 2-minute cap).
4. **Banners and sounds:** a finished command's banner (and its sound) still comes when fuxx isn't in front.
