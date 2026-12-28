---
tags: [milestone, architecture]
---

# 120 - Milestone Arch 4b - Terminal Out

**Status:** 🔨 **being built** on branch `arch4b-terminal-out`; designed and approved 2026-12-28.
Your words: "gas, split it, write the terminal design".

- Design: `docs/superpowers/specs/2026-12-28-arch4b-terminal-out-design.md`; parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4)
- Before it: [[119 - Milestone Arch 4a - Browser Out]], whose recipe it follows. Next: Arch 4c (files).

## What it is

The terminal leaves the app crate for one of its own, `fuxx-terminal-ui`. First the parts it shares go down: the font, the
letter size and the cursor's drawing to the UI kit; Copy and two more actions to the shell's crate; the rules for dropped
SSH sessions to `fuxx-term`. After that, files and agent tabs need nothing from the terminal. Nothing you see changes.

## My calls

- **Phase 4 is five milestones** (your split): 4a Browser, 4b terminal, 4c files, 4d agent tabs, 4e the shell. What older
  notes call 4c (agent tabs) is 4d, and what they call 4d (the shell) is 4e.
- `TerminalView` is divided by file and stays one type; its two longest functions are divided too, a commit each.
- The font becomes a setting of its own in the kit; themes and plugin folders stay in the app.
- The background service's code and the Activity panel stay in the app until 4e: they are the shell's.
- Every action gets a test that it is registered, before the first one moves.
- Speed is measured with the benchmark before and after, five runs each. It opens a fuxx of its own in front, so I ask you
  before each round.

## Known for 4e

The sidebar, status bar and menus use the terminal's layout rules, and the shell's crate may name no feature.

## Checklist

- [x] Design written, checked by a fresh reader
- [x] Your word on the design ("approved, write the plan and build it")
- [x] Plan: [[Arch4b Plan - Terminal Out]] (7 tasks)
- [ ] Built, reviewed
- [ ] Your check on the Mac
