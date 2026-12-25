---
tags: [milestone, architecture]
---

# 113 - Milestone Arch 3a - UI Kit

**Status:** 🟡 **merged to master 2026-12-25** (`9547310a`, your "merge ke master dan push") and pushed;
released in v0.17.0 (2026-12-26, your "push dan rilis"). Built and reviewed on branch `arch3a-ui-kit` (see "Built"); waiting for your check on the Mac. Built with executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut Arch 3a" → "lu yang
pilih aja, ambil keputusan terbaik. pastikan kita selalu mengutamakan scalability, performance dan the best code
architecture".

- Design: `docs/superpowers/specs/2026-12-25-arch3a-ui-kit-design.md` (builder-checked); parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3)
- Plan: [[Arch3a Plan - UI Kit]] (7 tasks)
- Before it: [[112 - Milestone 11be - Disk Footprint]]. Next: Arch 3b (`fuxx-workspace`).

## What it is

The app's shared GPUI pieces become the crate `fuxx-ui`: the theme (one global, read as `cx.theme()`), tokens, icons,
status marks, the components (text input, overlay shell, filter box, scrollbar, …) and the macOS platform pieces
(banners, sounds, reduce motion, drag out), with the settings they need as the kit's own globals. One popup, one list
stepper and one plain-filter matcher replace the copies (17 popup kinds, 14 steppers, 4 substring filters), and gate
rules keep them single. Nothing you see changes.

## My calls (your "lu yang pilih aja")

- The kit first (Arch 3a), the shell second (Arch 3b): `fuxx-workspace` draws with the kit.
- The theme and the kit's settings leave `Appearance` (one source of truth); a kit module parses its own keys (the shape
  Arch 3b's `Setting` wraps).
- The daemon's run-loop slice goes to `fuxx-base::platform` (GPUI-free), closing Arch 2b's deferred item.
- The web view stays with the browser (Arch 4); `mark_view` stays until Arch 3b.
- Screenshot references refreshed from master first, so the branch must show 0 differences.

## Checklist

- [x] Task 1 — baseline, the crate, the foundation pieces
- [x] Task 2 — the theme, one global
- [x] Task 3 — the components
- [x] Task 4 — the kit's settings and the platform
- [x] Task 5 — one popup
- [x] Task 6 — one stepper, one matcher
- [x] Task 7 — measure, screenshots, review, docs
- [ ] Your check on the real Mac

## Built (2026-12-25)

Commits `26b63309`, `359c649a` (Task 1), `ef815271`, `d7d37130`, `461e5a43`, `20933d78` (2), `11a8523f`,
`6eabddef`, `521ffb7a` (3), `8a0f44c6`, `06f94866` (4), `70f8b2e1`, `cc36db9b`, `23fce311`, `c4204f11` (5),
`e1dbbb46`, `240a3965`, `7f7c8a20` (6), then the fix pass `dd5eda93` and `bb2b7813`.

- **`fuxx-ui`** (layer 2, one door: `lib.rs`): theme/, icons/, marks/, components/, platform/, settings.rs (map in
  STRUCTURE.md). The app keeps the logos, the agent-tab drag link and `mark_view` (Arch 3b).
- **One theme global**, read as `cx.theme()`; `Appearance` has no theme. Setting a different theme redraws every
  window; the same theme is quiet.
- **The kit's own settings** (`KitPrefs`: theme, festive, cursor shape and glow, reduce motion, sounds), each parsed
  by its own module from the config's entries; six fields left `Appearance`.
- **One popup** (`components::popup`): a `Placement` builder over GPUI's anchored (corner, offset, snap, over), the
  flip-and-clamp for menus, the top-centre panels, the backdrop and press-outside rules, `ClosedAt` for the opener
  button. Every menu, popover, panel, tip and top panel uses it; `anchored()` anywhere else fails the gate.
- **One stepper** (`components::list::step`, shared `WRAP` and `CLAMP`, `keep_by_key`): every list's arrow keys and
  the workspace, tab, switcher, palette-scope and mode cycles; stepping by hand fails the gate (a short written
  allowlist for the non-lists).
- **One plain filter** (`fuxx_text::fuzzy::Needle`): the host picker, file tree, help lists, the palette's shortcut
  keys, browser history, plan progress and Flying fuxx's choices; a hand-written case-blind filter fails the gate.
- **`fuxx-base::platform`**: the daemon's run-loop slice (Arch 2b's deferred item); `fuxx-term` no longer names
  `NSRunLoop`.

Measured at `7f7c8a20` against master: tests 4205 (from 4166); a touch rebuild of the theme 2.99 s vs 2.71 s
(+10 %, the design allowed 25 %), of `agent_tab` 2.64 s vs 2.67 s; files over 800 lines 73 → 71. After the fix
pass: gate green, suite 4205/4205, screenshots 481/481 with every part the same as master's.

### Review and fixes

One whole-branch review (Opus): no Critical, seven Minor. Fixed in the one fix pass, each with a test seen to fail
first where one can exist:

- **Important (re-graded):** the plain filter could miss a row with a final capital sigma or a letter that lowercases
  to two (now exactly as before for any non-ASCII row); an open browser window's address bar kept the old colours
  after a theme change (the Workspace now listens to the theme too; no unit test, the bars are native windows).
- **Minor:** three thin helpers gone (the host picker's `move_selection`, the empty `fuxx_ui::init`, the popup's
  `closes_unless_busy`); four case-blind filters the design's count missed moved onto `Needle`, with the gate rule
  the design asked for.
- Kept as designed (my calls): the rewind list still builds its choosable rows per arrow key (tens of rows); the
  clamped lists (`/`, @, ask) count a stale or empty choice the kit's way (one rule for every list).

### Your check

Nothing should look or act differently. On the real Mac: switch the theme in Settings (every window and an open
browser window's address bar follow at once); open menus, popovers, the palette, the host picker and the branch
switcher, and click outside each (it closes; the branch switcher stays while git works); arrow keys in lists wrap
as before; filter the host picker, file tree and help; cursor shape and glow, sounds and reduce motion still apply.
