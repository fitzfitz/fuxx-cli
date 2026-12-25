---
tags: [milestone]
---

# 108 - Milestone 11bi - Flying fuxx on Discord

**Status:** ✅ **done 2026-12-24** — built, reviewed, fixed (and its seven minors), your check on the Mac and phone
passed ("udah gw cek, aman"), merged to master and pushed. Released in v0.17.0 (2026-12-26, your "push dan rilis"). Tasks 1–5 built on
branch `m11bi-flying-fuxx-discord` with the gate after each; one whole-branch review (Opus), one fix pass, the full
screenshot run again. Your words: "lanjut M11bi" → "komunitasku lebih banyak di discord, samain aja kayak telegram" →
a private server of your own ("A") → our own adapter ("1 aja, sesuai saranmu") → "oke sikat, lanjut plan" → "oke gas".

- Design: `docs/superpowers/specs/2026-12-24-flying-fuxx-discord-design.md` (approved 2026-12-24, builder-checked)
- Plan: [[M11bi Plan - Flying fuxx on Discord]] (6 tasks)
- Before it: [[107 - Milestone 11bh - Flying fuxx]]. Scope: [[12 - Scope]] "Flying fuxx — Discord".

## What it is

Flying fuxx from your own private Discord server, behaving exactly as on Telegram: each agent tab you turn remote with
`/flying-fuxx` is a thread in one channel; you type there as in its agent box; final answers, errors, permission
questions, questions and finished plans come there with buttons; `/status`, `/tasks`, `/subagents`, `/model`, `/mode`,
`/clear`, `/compact`, `/land` and `/list` answer on request. Settings → Remote picks Telegram or Discord, one at a time.

## Checklist

- [x] Task 1 — the core speaks threads, 64-bit ids and per-app limits
- [x] Task 2 — one `ChatApp` shape; tokens, Keychain and error words per app
- [x] Task 3 — the Discord Gateway (sans-IO, on `tungstenite` + `native-tls`)
- [x] Task 4 — the Discord bot: threads, posts, buttons, commands, catch-up
- [x] Task 5 — Settings → Remote picks the app; Discord's guide; scenes
- [x] Task 6 — review, one fix pass, the screenshot runs, docs
- [x] Your check on the real Mac and phone (below) — passed 2026-12-24 ("udah gw cek, aman")

## Built (2026-12-24)

Commits `0e9210ae` (Task 1), `54f838f5` (2), `74a0a088` (3), `8ded8cb6` (4), `efedcaed` (5), then the fix pass
`57c07a61` and `8ce13b9d`.

- **The core** speaks places as a chat and an optional thread (64-bit ids), with each app's limits (message length,
  buttons per row, typing interval). `ChatApp` is the one shape both apps' bots have; the token and its Keychain entry
  are per app; errors read in each app's words.
- **Discord's Gateway** is sans-IO (`gateway.rs`: hello, identify or resume, heartbeats, close codes) on a
  `tungstenite` socket with a bounded connect (10 s for TCP, TLS and the handshake).
- **The Discord bot**: a thread per remote tab in the paired channel, you added to each thread, posts without pings,
  buttons in Discord's rows, taps and `/` commands answered at once, archived threads reopened, the paired server or
  channel gone (or someone else joining) stops remote. After a fresh session it catches up over REST from the newest
  id seen.
- **Settings → Remote** picks Telegram or Discord (one at a time; switching while paired asks to unpair first), with
  Discord's guide; scene `remote-discord` (4 states × 2 themes).

### Review and fixes

One whole-branch review (Opus): 1 Critical, 7 Important, 8 Minor. All Critical and Important fixed in one pass, each
test seen to fail first:

- The catch-up read from id 0 (the channel's whole past): the cursor now starts at the moment fuxx connected.
- `/list` linked Telegram on Discord: a thread button is now `Button::Thread`, each app builds its own link.
- A link preview counted as "edited": only an update with `edited_timestamp` does.
- An error mid-poll lost what it had read, and a failed catch-up wasn't tried again: both are kept for the next poll; a
  deleted thread is skipped.
- The clock offset was taken before the answer arrived: now on arrival.
- Reconnects could burn identifies: 1–5 s before a fresh identify, closes in a row back off (1 s doubling to 60 s), and
  4010–4013 stop remote.
- No connect timeout: 10 s.
- A link replaced mid-poll swallowed what it read: it goes back to the bot for the next poll.
- Found while ruling on the reviewer's "declined to judge" list: an empty PUT or POST went out without
  `Content-Length` (Discord answers 411): now `Content-Length: 0`.

The seven minors, fixed after your "minor yang ditunda, fix dulu" (2026-12-24), each test seen to fail first:

- Switching apps while a token check or pairing runs now waits (`AppChoice::Wait`).
- A server the bot was added to while fuxx was off no longer turns the launch check into Trouble: the Gateway lists it
  and fuxx leaves it, as it would live.
- A 403 without a Discord code (an edge block) is an API error, not "removed" (which forgets the pairing); an unknown
  server (404 10004) is.
- Editing a card in a thread Discord archived for quiet reopens it and edits again, as a post does.
- Past Discord's 25 buttons, the core's last row stays (a multi-pick's Done).
- The catch-up reads a page of 100 at a time, up to 10 pages per place.
- Discord's own notes (a thread made, a channel renamed, a pin) aren't read as your messages; a reply is.

### Your check (passed 2026-12-24)

On the real Mac and phone: make the bot and a private server (the guide), paste the token, pair with the code, turn a
tab remote with `/flying-fuxx`, send a message from the phone, get an answer, tap a permission button, a finished plan,
`/status`, rename the tab, `/land`, close the tab, quit fuxx; someone joining the server stops it.
