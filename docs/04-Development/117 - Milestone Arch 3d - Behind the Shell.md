---
tags: [milestone, architecture]
---

# 117 - Milestone Arch 3d - Behind the Shell

**Status:** 🟡 **merged to master 2026-12-27** (`a252c9f4`, your "ya gass") and pushed; released in v0.18.0 (2026-12-29, your "langsung tag aja"). Built and reviewed on
branch `arch3d-behind-the-shell` (see "Built"); waiting for your check on the Mac. Built with executing-plans, the gate after each task, one whole-branch
review at the end. Your words: "gas mulai desain Arch 3d, lu yang pilih aja", "oke gas, tulis plan terus langsung bangun
Arch 3d".

- Design: `docs/superpowers/specs/2026-12-26-arch3d-behind-the-shell-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3d Plan - Behind the Shell]] (7 tasks)
- Before it: [[115 - Milestone Arch 3c - Shell Parts]] (and [[116 - Milestone 11bk - Agent Updates]] in between). Next: M11bf.

## What it is

What sits behind the shell. Each feature reads its own settings and has its own rows on the Settings page; "a status
changed" is one fact that whoever cares listens to, in place of two copies of the same long function; and each feature's
state leaves `Workspace` for a struct of its own. Nothing you see changes, and `sessions.json` stays byte for byte the same.

## My calls (your "lu yang pilih aja")

- **One milestone**, seven tasks; its three parts barely touch each other.
- One typed settings group per feature, as the UI kit already does; the kit and the app share one list, so it lives in
  `fuxx-ui`, not `fuxx-workspace` as the parent design had it.
- The Settings page's order stays one list in Preferences: a new switch is two places in place of about 13 edits.
- A small typed event bus that calls its listeners at once, in a fixed order, not GPUI's events, which arrive later.
  Its only event for now is "status changed".
- State moves, methods stay: `Workspace` goes from 116 fields to at most 70. Splitting its methods is Arch 4.
- In the log only: with several wrong settings, their warnings come feature by feature.

## Checklist

- [x] Design, builder-checked
- [x] Your word on the design
- [x] Plan
- [x] Task 1 — baseline; one settings list, the kit's settings on it
- [x] Task 2 — the app's settings by feature; the settings file's own module
- [x] Task 3 — the Settings page in its own folder, its rows described by the features
- [x] Task 4 — one "status changed" fact on a bus
- [x] Task 5 — agent tabs keep their own state
- [x] Task 6 — the other features' state off `Workspace`
- [x] Task 7 — measure, screenshots, review, docs
- [ ] Your check on the real Mac

## My calls while building

All in the plan's ledger; the ones that change what Arch 3d is:

- **Two reporters, not one**: a terminal and an agent tab each build the fact themselves (`terminal_status`,
  `set_agent_status`); what differs between them is theirs, and everything after the fact is shared.
- **A choice row holds a typed list of options** (`Options<T>`) instead of hand-written functions per row. The few rows
  that draw themselves (theme tiles, sounds, plugins) say so.
- **`AgentTabs` takes any slot type**, so its rules are tested without a window.
- **The places' two refresh flags moved too** (into `Places`): they weren't in the design's list, but the field budget
  needed them out and they are its own.

## Built (2026-12-27)

Commits `fc14067d` (design), `efef7153` (plan), `df4cc122`, `102c39e8`, `e606c320`, `1516c429`, `d863f2eb`, `76a6b8be`,
`b81e6f5b`, `f8cb65bd`, then the fix pass `e824a16b`.

- **Settings:** each feature reads its own keys into its own global (`Setting`), listed once in
  `settings_file::app_settings`. `appearance.rs` is only the font and the themes (133 lines, 554 before). A changed
  setting reaches whoever reads it and nobody else: only a font or Wrap change measures an open file tab again.
- **The Settings page:** `preferences/`; a row is described beside its setting and placed in `pages.rs`.
- **Status:** `status_change/` tells one fact, and its listeners run in the order written in `listeners.rs`.
- **State:** `Workspace` has 69 fields (116 before) and 3797 lines (4471). Its features' state is in `agent_tabs.rs`,
  `programs.rs`, `marks_state.rs`, `link_opens.rs`, `browser_tabs_state.rs`, `scripting_state.rs`, `service_state.rs`,
  `status_bar/usage_state.rs` and the + menu's, each with private fields behind named methods.
- **Gate rules** (`source_scan`): the settings file's module names no key, a key is read in one file, a status is told in
  one place, the remote chat's watch outlives its tab's slot, `Workspace` has at most 70 fields. Each was seen failing.

| A new … | needs |
|---|---|
| switch | its feature's `*_settings.rs` and a line in `preferences/pages.rs`, plus two test lists (before: three shared files, one of them in about six places) |
| thing to do when a status changes | a function in `status_change/listeners.rs` and its place in the list |
| state for a feature | a struct of its own, one field on `Workspace` |

Measured against the start: a touch rebuild of `appearance.rs` and of `workspace.rs` 2.5 s, the same as master; the
redraw counts of the chrome scenes the same; files over 800 lines 66 (67 before). After the fix pass: gate green, suite
4368/4368 (4352 before), screenshots 492/492 with all 878 parts the same.

### Review and fixes

One whole-branch review (Opus): no Critical, no Important, six Minor, all fixed.

- **A gate rule had lost a word:** the chrome could have read the browser tabs' titles unseen. Seen failing on a planted line.
- **A plugin that brings a theme, or choosing another theme, measured every open file tab again.** Now only the font
  does. `settings-reload` has both steps, seen failing first.
- **The state structs' fields were open**, against the design. They are private now, behind named methods.
- **Words only a switch understands did nothing on a choice row.** Such a row no longer builds.
- Repeated lookups of an agent tab's slot are one method, and three comments were stale.

### Found, not fixed (not this branch's)

- `end_all_ends_a_term_ignoring_agent` (`fuxx-agent`) failed once with "never spawned" in a gate run and passed in the
  next seven; the branch doesn't touch that crate.

### Your check

Nothing should look or act differently. On the real Mac:

- **Settings:** turn a few switches in each section, change the font's size and the theme with a Markdown file open;
  quit and reopen: everything as you set it. A theme from a plugin shows and works.
- **Status:** a command that finishes in another tab and an agent that finishes or asks while you look elsewhere: the
  mark, the unseen dot, the 🔔 and one banner each; a click on the banner brings you there.
- **Agent tabs:** open, fork, Open in Classic View, close; quit and reopen. A tab reached from Telegram or Discord says
  so there when you close it.
- **Links and browser tabs:** a link opens beside the terminal, the next in the same pane with its pill flashing; Pop Out.
