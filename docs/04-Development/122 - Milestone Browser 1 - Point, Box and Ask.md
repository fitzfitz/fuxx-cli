---
tags: [milestone, browser]
---

# 122 - Milestone Browser 1 - Point, Box and Ask

**Status:** ⬜ **planned 2026-12-28, nothing built; waiting for your OK on the plan.** Your words: "ga cuma tunjuk tapi sqare
blok, kita bisa tanya ke agent"; "block -> ask to chat -> langsung ke current active chat agent"; "setuju, update scope dan
roadmap".

- Design: `docs/superpowers/specs/2026-12-10-agentic-browser-design.md` (§1, §2 with its "Changed 2026-12-28", §7)
- Plan: [[Browser1 Plan - Point, Box and Ask]] (6 tasks)
- Before it: [[121 - Milestone 11bl - Background Work]]. Next: Browser 2 (the agent drives).

## What it is

In a browser tab you click an element, or drag a box over any part of the page, and press **Ask**: it sits in the box of the
agent tab you used last, with its screenshot, selector, component, file and line. You write the question and send it.
**Comment** keeps notes on the page instead, to send together.

## Tasks

- [ ] 1. The engine boundary
- [ ] 2. From a page's answers to the agent's text
- [ ] 3. Pick mode in the page
- [ ] 4. Ask
- [ ] 5. Comments
- [ ] 6. An agent reads them, and the whole thing in the real app

## Checked before planning (2026-12-28)

In real WebKit, on a React 19.3 + Vite page: a component's file and line can be found, a page can't reach the picker or read
what is typed in it, and a cropped screenshot is right at any zoom (the plan's table). The test was deleted.
