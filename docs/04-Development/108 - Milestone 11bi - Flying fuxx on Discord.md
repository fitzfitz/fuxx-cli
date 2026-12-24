---
tags: [milestone]
---

# 108 - Milestone 11bi - Flying fuxx on Discord

**Status:** 🟡 **planned 2026-12-24** — design approved (your "oke sikat, lanjut plan"), plan written; building next on
branch `m11bi-flying-fuxx-discord`. Your words: "lanjut M11bi" → "komunitasku lebih banyak di discord, samain aja kayak
telegram" → a private server of your own ("A") → our own adapter ("1 aja, sesuai saranmu") → "oke sikat, lanjut plan".

- Design: `docs/superpowers/specs/2026-12-24-flying-fuxx-discord-design.md` (approved 2026-12-24, builder-checked)
- Plan: [[M11bi Plan - Flying fuxx on Discord]] (6 tasks)
- Before it: [[107 - Milestone 11bh - Flying fuxx]]. Scope: [[12 - Scope]] "Flying fuxx — Discord".

## What it is

Flying fuxx from your own private Discord server, behaving exactly as on Telegram: each agent tab you turn remote with
`/flying-fuxx` is a thread in one channel; you type there as in its agent box; final answers, errors, permission
questions, questions and finished plans come there with buttons; `/status`, `/tasks`, `/subagents`, `/model`, `/mode`,
`/clear`, `/compact`, `/land` and `/list` answer on request. Settings → Remote picks Telegram or Discord, one at a time.

## Checklist

- [ ] Task 1 — the core speaks threads, 64-bit ids and per-app limits
- [ ] Task 2 — one `ChatApp` shape; tokens, Keychain and error words per app
- [ ] Task 3 — the Discord Gateway (sans-IO, on `tungstenite` + `native-tls`)
- [ ] Task 4 — the Discord bot: threads, posts, buttons, commands, catch-up
- [ ] Task 5 — Settings → Remote picks the app; Discord's guide; scenes
- [ ] Task 6 — review, one fix pass, the screenshot runs; your check on the real Mac and phone; docs
