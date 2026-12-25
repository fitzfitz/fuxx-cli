---
tags: [milestone, architecture]
---

# 113 - Milestone Arch 3a - UI Kit

**Status:** 🟡 **in progress since 2026-12-25.** Designed and planned on branch `arch3a-ui-kit`; built with
executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut Arch 3a" → "lu yang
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

- [ ] Task 1 — baseline, the crate, the foundation pieces
- [ ] Task 2 — the theme, one global
- [ ] Task 3 — the components
- [ ] Task 4 — the kit's settings and the platform
- [ ] Task 5 — one popup
- [ ] Task 6 — one stepper, one matcher
- [ ] Task 7 — measure, screenshots, review, docs
- [ ] Your check on the real Mac
