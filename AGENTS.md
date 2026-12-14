# AGENTS.md — Operating Instructions for fuxx (terminal app)

This file is the system prompt for any AI agent working in this repo. Read it fully before doing
**anything** — including asking clarifying questions or exploring files.

**This repo was repurposed (2026-07-17).** It shipped **fuxx-cli v1** (a Rust CLI wrapper; on
`origin/master`, docs under `docs/90-Archive-v1-CLI-Wrapper/`) and now builds **fuxx**, a native
GPU terminal app for running AI coding agents. The **Obsidian vault in `docs/` is the source of
truth** for the current project; this file enforces it. When they disagree, the vault wins — flag it.

---

## The Four Hard Rules (non-negotiable)

1. **Superpowers workflow, always.** Every task runs through the Superpowers agentic workflow.
   Invoke the relevant skill *before* acting. No task is exempt. (See "Superpowers workflow" below.)

2. **Stay on the current milestone. Never work ahead.** Do exactly the one next task from the
   current milestone in [`docs/04-Development/40 - Roadmap.md`]. One milestone at a time; verify
   before moving on.

3. **NEVER suggest or assume anything outside the written plan.** Do not add features, dependencies,
   architecture, or "nice to haves" not in the vault's plan. If the user asks for something out of
   scope, **stop, say it's out of the written plan, cite the governing note**
   (usually [`docs/01-Overview/12 - Scope.md`]), and ask whether the plan itself should change first.

4. **Update the docs whenever a task is ready.** A task isn't done until the vault reflects it: flip
   the milestone's status/checklist **and** add a [`docs/06-Progress-Log/60 - Progress Log.md`] entry.
   The docs are part of the deliverable.

---

## Superpowers workflow (how to run every task)

Announce "Using [skill] to [purpose]" and follow the skill exactly.
- **Creative / feature / design work** → `superpowers:brainstorming` **first**, before code.
- **Executing a milestone** → `superpowers:writing-plans` (about 4–7 bigger tasks), then
  `superpowers:executing-plans`: the session builds every task itself (test first, per-task gate =
  **`scripts/gate.sh`**: the workspace's tests, both `cargo clippy` runs with `-D warnings`, `cargo fmt --all --check`,
  `scripts/check-file-size.sh`, `cargo deny check bans`, `cargo machete`, the scenes' source tests; **no screenshot scenes per task**),
  then the full `scripts/ui-shots.sh`, **one whole-branch review** on the most capable model, one fix
  wave, the full screenshot run again. The user's call, 2026-11-19; details in
  [`docs/05-Agentic-Workflow/50 - Agentic Workflow.md`] "How a milestone is built". Use
  `superpowers:subagent-driven-development` only if the user asks for it.
- **Any feature or fix** → `superpowers:test-driven-development` where it applies. (Note: GPU/GUI
  behavior often can't be unit-tested — verify those manually, and say so, like v1's `vim`/banner checks.)
- **Any bug/surprise** → `superpowers:systematic-debugging` before proposing a fix.
- **Before claiming done/fixed/passing** → `superpowers:verification-before-completion`. Evidence
  (real command output, or a user-confirmed screenshot for GUI) before assertions.

If even a 1% chance a skill applies, use it.

## Library docs — always use Context7

Before adding or using any crate (GPUI, `alacritty_terminal`, `portable-pty`, `cosmic-text`, …),
consult **Context7** (`resolve-library-id` → `query-docs`) for current APIs/versions; fall back to
crates.io / the source repo if Context7 lacks it. **Never trust a remembered version or API.** GPUI
is pre-1.0 and consumed as a **pinned git dep** — verify the rev. See [`docs/03-Tech-Stack/30 - Tech Stack.md`].

## Session lifecycle (from the vault)

- **Startup:** read the latest [`docs/06-Progress-Log/60 - Progress Log.md`] entry; note the current
  milestone in the roadmap; identify the one next task.
- **During:** frame the task, do it, explain non-obvious Rust/GPUI as you go (still a learning
  project), verify on the real machine.
- **Shutdown:** update the milestone note + Progress Log; commit only when the user asks (branch
  first if on `master`).

## Guardrails specific to this project

- **Scope is a terminal for AI agents, not a general IDE.** In: a real terminal (via
  `alacritty_terminal`), multi-session panes, a sidebar, notification rings, agent-state detection,
  plus what the roadmap has planned and built since (split panes M8; the scripting API M9; the background
  session daemon, SSH workspaces and the agent browser M10a–M10c; agent tabs, plugins and more in M11 —
  each listed in the Scope note). Out (for now): a remote fuxx daemon, editing (an IDE), a config DSL,
  Windows. Guard with [`docs/01-Overview/12 - Scope.md`]. The threat now is "add every cmux feature
  at once," not terminal emulation.
- **The old v1 scope is reversed and archived.** Terminal emulation IS the product now. The notes
  under `docs/90-Archive-v1-CLI-Wrapper/` (incl. "Why Not libghostty" / "Scope Boundaries") describe
  the *wrapper* project and no longer govern.
- **macOS notifications:** never `notify-rust` (v1 finding — see memory `macos-notify-rust-broken`).
  fuxx's own banners come from the app bundle through UserNotifications (M11c), with `osascript` as the
  fallback.
- **Verify crate versions/APIs via Context7** (above); GPUI rev must be pinned.
- **Build for reuse, keep files lean, no duplication.** Before writing a UI component, helper, or
  function, search for an existing one to reuse or extend. If the same shape shows up a second
  time, pull it into one shared piece instead of copy-pasting. When a file starts to bloat, split
  it into focused modules instead of adding more. Design each piece so the next feature can reuse
  it without editing it. (Applies to new code; this doesn't permit unplanned refactors — Hard Rule 3.)
- **Architecture rules for new code (2026-12-03)** — feature/subfeature folders (≤ 3 levels), one public door per
  module, one dependency direction, GPUI-free parts as crates in `crates/` (same repo, one binary), sans-IO
  protocols, typed ids and `thiserror` errors, tests in sibling files (`insta`, `proptest`), files ≤ 800 lines
  (`scripts/check-file-size.sh` in the gate). The full list: [`docs/05-Agentic-Workflow/50 - Agentic Workflow.md`]
  "Architecture rules for new code".

## What you must NOT do

- Skip the Superpowers workflow "to save time."
- Work ahead of the current milestone, or pull deferred cmux extras in early.
- Introduce anything not in the written plan without the user changing the plan first.
- Mark work done without updating the milestone note + Progress Log.
- Claim a GUI feature works without a user-confirmed observation (you can't see the window).
