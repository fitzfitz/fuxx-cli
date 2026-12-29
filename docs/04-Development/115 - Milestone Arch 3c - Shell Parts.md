---
tags: [milestone, architecture]
---

# 115 - Milestone Arch 3c - Shell Parts

**Status:** 🟡 **merged to master 2026-12-26** (`9c1d4daf`, your "merge ke master di lokal dan push") and pushed; released in v0.18.0 (2026-12-29, your "langsung tag aja").
Built and reviewed on branch `arch3c-shell-parts` (see "Built"); waiting for your check on the Mac. Built with executing-plans, the gate after each task, one
whole-branch review at the end. Your words: "gas mulai desain Arch 3c, lu yang pilih aja", "oke gas, tulis plan terus
langsung bangun Arch 3c".

- Design: `docs/superpowers/specs/2026-12-26-arch3c-shell-parts-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3c Plan - Shell Parts]] (7 tasks)
- Before it: [[114 - Milestone Arch 3b - Tab Registry]]. Next: [[117 - Milestone Arch 3d - Behind the Shell]], then M11bf.

## What it is

The rest of what the shell shows becomes open lists, as Arch 3b did for tabs. The terminal tab joins the registry and
`TabKind` goes; the layout model moves into `fuxx-workspace`; the 13 overlays share one slot; the right sidebar's panels
and the status bar's items are lists a feature adds itself to. Nothing you see changes, and `sessions.json` stays byte
for byte the same.

## My calls (your "lu yang pilih aja")

- **What was left for 3c is about two milestones**, so it splits: Arch 3c is what the shell shows, Arch 3d what sits
  behind it (`Appearance` by feature with the `Setting` trait, one status fact as the event bus's first event, the
  per-kind state off `Workspace`).
- Lists of plain function records plus one slot for the one open overlay, not a view per panel and menu: the same
  drawing and caching as today.
- No `Session` trait: since 3b the shell asks a tab for its facts, so the trait would have no caller.
- One function puts terminals' views in their tabs, on every path (open, reconnect, restore, the background service
  coming back), and it never moves the keyboard.
- The status bar keeps its order of giving way, checked against today's rule by a random test before that rule goes.

## Checklist

- [x] Design, builder-checked
- [x] Your word on the design
- [x] Plan
- [x] Task 1 — baseline; split tree, drag gaps, group keys into the crate
- [x] Task 2 — the terminal tab; `TabKind` goes; the drag type
- [x] Task 3 — the layout model into the crate
- [x] Task 4 — overlays: one slot
- [x] Task 5 — panels: a list; the Files panel in its own folder
- [x] Task 6 — status items: a list and one fit rule
- [x] Task 7 — measure, screenshots, review, docs
- [ ] Your check on the real Mac

## My calls while building

All in the plan's ledger; the ones that change what Arch 3c is:

- **The terminal's and the agent's layout rules are traits on the model** (`TerminalLayout`, `AgentLayout`, as 3b's
  `FileLayout`), so the model names no kind and the callers read as before.
- **A panel has one hook the design didn't list, `follow`**: each time the sidebar follows a tab's folder, never while
  drawing. Without it the frame would name the Agents panel.
- **Each panel keeps its own state** in `Workspace.panels`; the frame's state names no panel.
- **An overlay about something gone falls in one place**, at each `sync`: a tab's menu, a workspace's menu, the + menu,
  the rename box. Its keyboard goes to the focused tab (the review's finding, below).
- **With Changes or Agents chosen but Files standing in**, Files is what refreshes at once when the folder changes (with
  Changes it waited up to 2 s before).

## Built (2026-12-26)

Commits `204c0124` (design), `504547b4` (plan), `a2839a89`, `8890338c`, `dcc76786`, `d2d9d1e3`, `b7723834`, `d6b40961`,
`faada498`, `132f0f1f`, `33d79d39`, `44647605`, then the fix pass `abeabed9`.

- **The terminal tab is on the registry** (`terminal_tab_item.rs`); `TabKind` is gone. One function puts terminals' views
  in their tabs (`workspace_seats.rs`), and a session leaves the list together with its view.
- **The layout model is in `fuxx-workspace`** (`model/`, no GPUI), with the split tree, drag gaps and group rows.
- **Overlays:** 13 fields became one slot (`Workspace::overlay`); each says itself how it draws, when it falls and
  whether it keeps the keyboard.
- **Panels:** the right sidebar's panels are a list (`workspace_panels.rs`); `right_sidebar/` is only the frame, the Files
  panel lives in `files_panel/`.
- **Status items:** the bar is a list with one fit rule (`fuxx_workspace::status::fit`), checked against the old rule on
  4096 random bars before the old one went.
- **Gate rules** (`source_scan`): the chrome, the root's render and the sidebar's frame name no tab kind, the frame names
  no panel, the bar names no item, the root names no overlay; a session goes with its view, a restore starts with none,
  seating never moves the keyboard. Each was seen failing on planted lines.

| A new … | needs |
|---|---|
| overlay | its own module with `impl Overlay<Workspace>`, opened through `close_overlay()` then `overlay.open(..)`; one line in the `overlays` scene |
| panel | its own module with `KEY` and `panel()`; one line in `workspace_panels.rs`, and a field in `Panels` if it keeps state |
| status item | one file in `status_bar/` with `item()`; its `mod` line and one entry in `ITEMS` |

Measured against the start: a touch rebuild of `workspace.rs` 2.55 s (2.76 s before), of the right sidebar 2.65 s (2.56 s);
files over 800 lines 67 (70 before). After the fix pass: gate green, suite 4273/4273 (4233 before), screenshots
482/482 with all 841 parts the same.

### Review and fixes

One whole-branch review (Opus): no Critical, one Important, six Minor.

- **Important, fixed:** a rename box whose workspace, terminal or tab went under it (an SSH session connecting again by its
  timer, an agent closing a workspace's last page) left the keyboard with nobody, so keys went nowhere until a click. Now
  the focused tab takes it. New scene `overlay-falls`, seen failing first.
- **Minor, fixed:** three gate rules were too loose (order of steps, whole files exempted), the kind rule didn't read the
  root's render nor all of `right_sidebar/`, the Agents panel marked the Files panel's state, and stale words.
- **Minor, kept (my call):** the sidebar asks for the focused tab's whole facts once a frame to read one field; the tab
  bar builds the same for every tab it draws.

### Found, not fixed (as before this milestone)

- With an agent tab followed, then a file or browser tab focused, choosing Agents shows an empty list until the agent tab
  is focused again. Read from the code, not seen on screen.
- Three process tests in `fuxx-base` (`exit_code_and_output_come_back`, `git_options_kill_the_whole_group_at_the_cap`,
  `the_short_forms_keep_their_shapes`) failed once each while the Mac was busy and passed when run again. This branch doesn't touch them.

### Your check

Nothing should look or act differently. On the real Mac:

- **Terminals:** open, split, close with ×, ⌘W and the menu; drag a tab to another pane and a file onto an agent tab's
  pill; an SSH session dropping and connecting again while you type in another pane; quit and reopen (every tab back).
- **Boxes and menus:** ⌘K, ⌘P, Rename, the address box, the host picker, the branch switcher, Help, Preferences, each
  opened over another and closed with Escape; then type: the keys land in the focused tab.
- **Right sidebar:** Files, Changes, Activity and Agents; switch, close and reopen it; follow a terminal, then an agent tab.
- **Status bar:** narrow the window until it gives way piece by piece; open the usage, ports and resources popovers.
