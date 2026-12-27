---
tags: [milestone, architecture]
---

# 119 - Milestone Arch 4a - Browser Out

**Status:** 🟡 **being built since 2026-12-27** (design approved the same day: "approved"). Branch `arch4a-browser-out`. Your
words: "mantap? start design", "oke gas" (option 1: features first, the shell last).

- Design: `docs/superpowers/specs/2026-12-27-arch4a-browser-out-design.md`; parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4)
- Plan: [[Arch4a Plan - Browser Out]] (7 tasks)
- Before it: [[118 - Milestone 11bf - Agent Tab Calls]]. Next: Arch 4b (files and terminal).

## What it is

The first feature leaves the app crate. The small parts features share (the tooltip, the panels' sizes, selectable text,
…) go down to the UI kit; then Browser moves into two crates, one without a window (`fuxx-browser`: page scripts,
addresses, the open shims) and one with (`fuxx-browser-ui`). Nothing you see changes.

## My calls

- **Phase 4 is four milestones**, not two or three: 4a shared parts and Browser, 4b files and terminal, 4c agent tabs,
  4d `Workspace`, Git and the small screens.
- **Browser is two crates**: the command line, agent tabs and terminals need its window-free part.
- What Browser does to the workspace waits in one folder, `browser_host/`, until 4d.
- Running a page command stays in the app until 4d: moving it now would change what a command sees on a tab just closed.
- The right-click menu, the font and the cursor's painting wait for 4b, where they must be redesigned anyway.

## The recipe (for 4b and 4c)

How a feature leaves the app, as it was done here. Each step compiles, passes the gate and is a commit.

1. **Baselines first:** the test count, the screenshots, each self-test's output, the rebuild after a touched file, and
   `cargo xtask cycle`. Every later check compares with them.
2. **Shared parts go down before the feature goes out.** What two features use moves to the kit (`fuxx-ui`) or a core,
   one kind per commit. The feature can't leave while it reaches sideways.
3. **The part without a window is a crate of its own** if the command line or another feature needs it
   (`fuxx-browser`). `cargo deny` keeps GPUI out of it.
4. **The rest moves from the leaves in:** settings and history, then the page and its window, then the pane, then the
   tab, and last the rules that were mixed into `impl Workspace`. A file over 800 lines is split on the way.
5. **Rules leave, wiring stays.** A function that takes plain values goes. A method that reads a workspace field stays, in
   one folder (`browser_host/`), which says when it goes.
6. **Tests go with what they test**, names and assertions as they were. Where a test's layout needs another kind of tab,
   the crate has a stand-in (`tests_kit::Other`). A test that needs terminals or agents stays in the app.
7. **Fields the app used to reach become methods.** What only the app's tests need sits behind `test-support`.
8. **Repoint, never re-export:** callers name the new path, scene `sources` and the gate's file lists too.
9. **Rules last:** the list of files that may name the crate, the names its files had, and its line in `deny.toml`.

What to expect:

- The new crate's lints are stricter than the app's: long functions, `Default` for a `new()`, `pub` nobody can reach.
- `cargo fix` tidies the imports, but only once the crate compiles.
- An overlay's `impl Overlay<Workspace> for …` can't leave: Rust wants the trait's parameter or the type to be local.
- A self-test that prints a type's name shows its new crate in it.

## Found on the way (not fixed here; your call)

- **The build folder isn't pruned any more.** Since cargo 1.100 a build's objects are in `target/debug/build/<crate>/`,
  not `target/debug/deps/`, so `scripts/prune-target.sh` finds nothing ("removed 0 stale object files") and the folder
  grew to 53 GB in this milestone. Until it is fixed, `cargo clean` does it.

## Checklist

- [x] Design
- [x] Builder check (8 findings, settled as my calls in the design)
- [x] Your word on the design
- [x] Plan
- [ ] Built, reviewed
- [ ] Your check on the real Mac
