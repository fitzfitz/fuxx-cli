---
tags: [moc, workflow, ai]
---

# 50 - Agentic Workflow

How to use AI assistance to build fuxx **without losing understanding or progress**.
This is a workflow for *delegating tasks*, not for delegating *comprehension*.

## The core stance

You are learning Rust. AI is a fast pair-programmer and a patient tutor. It can write a
milestone's code, explain a compiler error, or suggest a design — but the loop only
works if *you* end each task able to explain what changed. A codebase you can't
understand is one you can't debug when it breaks. And it will break.

See [[51 - Delegation Principles]] for the rules that keep this true.

## The loop (repeat per task)

1. **Pick one task** from a milestone in [[40 - Roadmap]].
2. **Write a handoff** using [[53 - Task Handoff Template]] — goal, context, done-check.
3. **Delegate** to the AI assistant.
4. **Review**: read every line, ask the AI to explain anything unclear.
5. **Verify**: run it; confirm the milestone's success check. For UI work, that includes the
   screenshot gate below.
6. **Record**: add an entry to [[60 - Progress Log]] (what changed, what you learned,
   what's next). This is how progress survives across sessions.

## Checking UI work

fuxx draws its views off screen and checks them in the screenshot scenes
(`scripts/ui-shots.sh`). Each scene lists the app files it covers, so a task only needs the
scenes its change touches.

- **Per task: no screenshot scenes** (your call, 2026-11-19). Each task runs **`scripts/gate.sh`** (since Arch 2c,
  2026-12-14: the whole gate in one command, each step PASS/FAIL, outputs in `target/gate/`, and both clippy runs
  with `-D warnings`: the workspace has no warning, so a new one fails the task). What it runs: `cargo test --workspace`,
  `cargo clippy --workspace --all-targets`, `cargo clippy -p fuxx --all-targets --features ui-shots`,
  `cargo fmt --all --check` and `scripts/check-file-size.sh` (since Arch 1, 2026-12-09: the app is `crates/fuxx`,
  the repo root a virtual workspace; before, `cargo test --bin fuxx` and the two clippy runs at the root).
  Since Arch 2a (2026-12-10) also `cargo deny check bans` (`deny.toml`: GPUI only as a direct dependency of the
  app and zed's platform crates, so no core crate pulls it in; cargo-deny 0.22.3, `cargo install --locked cargo-deny`).
  `scripts/ui-shots.sh --changed <base>` stays available for looking at one scene while working on it
  (`--png` writes the pictures to `target/ui-shots/`), but it is not part of the task's gate.
- **Once per milestone, twice:** the full `scripts/ui-shots.sh` right before the whole-branch review, and
  again after its fix wave, before the milestone is called done.
- **Any display** (2026-11-23): the scenes always shoot at 2x, whichever display is attached or main, so the
  reference fingerprints in `tests/ui-shots-ref/` hold on any Mac. `UI_SHOTS_SCALE=1 scripts/ui-shots.sh`
  checks the scenes at 1x (no fingerprints compared then; `--update-refs` refuses it).
- **The rule:** logic that doesn't need a real window (what a view would show, positions from
  geometry, labels, state transitions) goes in plain functions tested by `cargo test`. A scene
  is for what needs a window: layout, pixels, real mouse and key events, focus.

## Writing the code: reuse, lean files, no duplication (your call, 2026-11-24)

Every UI component, helper or function is written with scale, clarity and reuse in mind ("We don't want
bloated files and we don't want code duplications").

- **Search before writing.** Look for an existing piece to reuse or extend before adding a new one.
- **Extract on the second repeat.** If the same shape shows up a second time, pull it into one shared piece
  instead of copy-pasting.
- **Split a file before it bloats.** Break it into focused modules instead of growing it.
- **Build for the next caller.** Shape each piece so the next feature can reuse it without editing it.
- **Checked in the review.** The whole-branch review flags duplication and oversized files.

This covers the code being written. It doesn't permit refactors outside the plan; propose those first.

## Architecture rules for new code (your call, 2026-12-03)

Your words: "learn from our mistakes, I want the architecture strong from now on. I don't want a bloated file"
→ "categorize by features/subfeatures as well" → "love all these". Why: `src/` had 215 files flat in one folder and
94 files over 1,000 lines (`file_tab.rs` 12.4k, `agent_tab.rs` 8.1k), much of it tests inside the code files.
These rules govern **new code** from M11av on; existing files move only in a milestone planned for it.

1. **Feature first, then kind.** `src/<feature>/<subfeature>/<kind>/file.rs`, at most 3 folder levels under `src/`
   (deeper means split the feature). No top-level `helpers/` or `utils/` drawers. Kinds inside a (sub)feature:
   `wire/` (parse and write external formats), `session/` or `model/` (pure state), `host/` or `services/` (side
   effects: disk, processes, PTYs, network), `views/` (GPUI views that own state), `components/` (GPUI pieces that
   only draw), `tests/` + `fixtures/`. Shared, kept small: `src/ui/` (reusable components, theme tokens),
   `src/platform/` (macOS specifics), `src/util/` (tiny generic helpers named by subject, never `misc.rs`).
2. **When a folder is earned.** A subfeature gets a folder only with 3+ files and a public door of its own; a kind
   folder only with 2+ files of that kind. Otherwise flat files.
3. **One door.** A (sub)feature's `mod.rs` (or a crate's `lib.rs`) is its only public API; the rest is
   `pub(super)` / `pub(crate)`. Siblings talk only through each other's door.
4. **One direction.** views → services/host → model/wire. Models depend on nothing; components never do I/O; pure
   code stays GPUI-free.
5. **Crates for hard boundaries.** A self-contained, GPUI-free part becomes a crate in `crates/` (a Cargo workspace,
   same repo, built into the one `fuxx` binary; nothing published). Its tests run alone (`cargo test -p <crate>`).
   First one: `crates/fuxx-acp` (M11av).
6. **Sans-IO protocols.** Protocol logic is a pure state machine (lines in → events and lines out); the app does the
   I/O and feeds results back.
7. **Typed at the edge.** JSON becomes typed structs in `wire/`; no `serde_json::Value` past it. Ids are newtypes
   (`SessionId`, `ToolCallId`, …), not `String`.
8. **Typed errors.** `thiserror` enums per crate/feature; errors become your words only at the UI edge.
9. **Traits only at real seams** (several implementations, or a test stand-in); a closed set is an enum.
10. **Tests beside, not inside.** Unit tests in a sibling `tests.rs` (`#[cfg(test)] mod tests;`); whole-flow tests in
    a crate's `tests/`; `insta` snapshots for "fixture in → events out"; `proptest` for parsers and pure helpers.
11. **Size budget.** A code file: soft cap 400 lines, hard cap 800 (tests excluded). `scripts/check-file-size.sh`
    in the per-task gate fails a file **created** on the branch over 800 lines, and an existing file that grows by
    more than 50 lines in a milestone (new logic goes in a new file). A `//!` header in every module says what it
    owns and what it must not do.
12. **Lints.** New crates carry a `[lints]` table (`unreachable_pub`, `clippy::too_many_lines`,
    `clippy::cognitive_complexity`); the app crate's lints stay as they are until its cleanup. `cargo machete` (unused
    dependencies) is a step of `scripts/gate.sh` since M11bg (2026-12-14), so a stale one fails the task that left it.
13. **One door each for the process, home, clock and recordings** (Arch 2c, 2026-12-14). A process fuxx waits on goes
    through `fuxx_base::proc` (capped); your home folder is read by `fuxx_base::paths::home` and shown with
    `home_relative`; the time comes from `fuxx_base::clock` (the screenshot scenes freeze it); no recording or snapshot
    names a real home (`/Users/me`, `/Users/you` stand in). `source_scan` (the app's tests) fails any line in any crate
    that goes around them, so a new one is caught by the gate, not a later milestone. Every crate takes the app's
    version (`version.workspace = true`). Since Arch 3a (2026-12-25) the UI has three more: a popup is placed and
    dismissed by `fuxx_ui::components::popup` (GPUI's `anchored()` nowhere else), a list's arrow keys step through
    `fuxx_ui::components::list::step` (no index wrapping by hand, bar a written allowlist), and a plain filter asks
    `fuxx_text::fuzzy::Needle`; `source_scan` holds all three. Since Arch 3b (2026-12-26) a tab is one door too: a
    tab kind registers itself in `fuxx_workspace::tab` (`TabItem`, `Kind::new` and its hooks) and answers the chrome
    through `TabFacts`; the chrome (tab bar, pane tab menu, palette, the right sidebar's follow, the pane render) names
    no kind's view, `KIND`, predicate, helper or state, no code compares a tab's kind with a saved name, and
    `fuxx-workspace` may use no fuxx crate beyond the base and the kit; `source_scan` holds all three. Since Arch 3c (2026-12-26) so
    is the rest of what the shell shows, each a door in `fuxx_workspace`: what opens over the window is an
    `overlay::Overlay` in the one slot (`Workspace::overlay`), and the root's render, `focus_active` and a session's
    removal name none; a right-sidebar panel is a `panel::PanelKind` in `workspace_panels.rs`, and `right_sidebar/` names
    none; a status bar item is a `status::StatusItem` in `status_bar/mod.rs`'s list, giving way by its forms' numbers,
    and neither the bar's drawing nor Escape names one; the layout model (`fuxx_workspace::model`) names no GPUI;
    `source_scan` holds these too. A hook on one of these records is a question the shell asks at a moment of its own,
    never one only a single feature could answer. Since Arch 3d (2026-12-27) what sits behind the shell has doors too: a
    feature reads its own settings (`fuxx_ui::settings::Setting`, one line in `settings_file::app_settings`), a key is read
    in one file, and a row on the Settings page is a `SettingRow` its feature describes, placed in
    `preferences/pages.rs`; a status changes only through `status_change`, which tells one fact on the
    `fuxx_workspace::events::EventBus` to the listeners in `listeners.rs`, in the order written there; and a feature's
    state is a struct of its own, one field on `Workspace`, which has at most 70. `source_scan` holds these as well.
    Since Arch 4a (2026-12-27) a feature can be a crate of its own, `fuxx-<feature>-ui` (Browser is the first): it lists no
    other feature and not the app, only the app files on a list that gets shorter may name it, what needs the
    `Workspace` waits in one folder of the app (`browser_host/`) until Arch 4e, and a word for a shell is quoted by
    `fuxx_base::shell::sh_quote`; `feature_crates_tests.rs` holds these. How a feature leaves:
    [[119 - Milestone Arch 4a - Browser Out]] "The recipe".

## How a milestone is built (your call, 2026-11-19)

Chosen to cut the wall-clock time per milestone ("I'd go with your 3 suggestions… do this 3 suggestions in
the next milestone"). Applies from the milestone after M11q.

1. **Fewer, bigger tasks.** A plan has about 4–7 tasks, each a whole piece a person would notice or a
   reviewer could reject on its own. Setup, scaffolding, small helpers and docs fold into the task that
   needs them; no task exists only for baselines or only for docs (baselines go in the first task, docs
   and the hand-off in the last).
2. **Built in the session, not by subagents.** After the plan is approved, the assistant in the session
   builds every task itself with `superpowers:executing-plans`: test first (`superpowers:test-driven-development`),
   the per-task gate above, a commit per task. No implementer or per-task reviewer subagents. As each
   task finishes, its `- [ ]` boxes in the plan file are ticked (`- [x]`), with the task's commit or the
   next one (chore 32, 2026-11-26: the plan tab reads the boxes first; a plan left unticked shows a
   built task as still going).
3. **One review at the end.** When every task is in, the full screenshot run, then one fresh reviewer on
   the most capable model available reads the whole branch against the design and the plan; one fix wave;
   a short re-check of the fixes; the full screenshot run again. Then the milestone note, the Roadmap and
   the Progress Log, and the merge.
4. **Keep the build folder small** (your call, 2026-11-23). `scripts/ui-shots.sh` ends by running
   `scripts/prune-target.sh` (it deletes the object files no current fuxx binary uses; each rebuild otherwise
   leaves a set on macOS); run it after a gate too. At a milestone's end, if `du -sh target` is over 30 GB,
   `cargo clean`. Dev builds keep only line tables (`[profile.dev]` in `Cargo.toml`); `--profile debugging`
   gives the debugger full info.

The trade: no independent review until the end, and a broken look is found at the end rather than at the
task that broke it.

## Why the log matters most

AI assistants don't remember previous sessions. The [[60 - Progress Log]] IS the memory.
If you keep it current, any new session (with any assistant) can be caught up in seconds
by reading the last entry. Skipping the log is how projects get lost.

## Related

- [[51 - Delegation Principles]] · [[52 - Known Risks and Gotchas]]
- [[53 - Task Handoff Template]] · [[54 - Session Startup Checklist]] · [[55 - Releasing]]
