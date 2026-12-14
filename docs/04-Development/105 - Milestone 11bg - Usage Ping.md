---
tags: [milestone]
---

# 105 - Milestone 11bg - Usage Ping

**Status:** ✅ **built, reviewed and fixed 2026-12-14; the Worker is live** (telemetry.fuxx.fitzfitz.site). **Your
on-screen check passed 2026-12-14**; merged to master, pushed, and the site shipped with its FAQ entry (your "all
good, merge it, push then ship it"). **Released in v0.15.0** (2026-12-14): the first release that sends the ping.

Your words: "start m11bg" → "yes go" (2026-12-14); "Deploy the Worker"; "all good, merge it, push then ship it".

- Design: `docs/superpowers/specs/2026-12-10-usage-ping-design.md` ("cool approved", 2026-12-10)
- Plan: [[M11bg Plan - Usage Ping]] (refreshed against Arch 2a–2c before building)
- Before it: [[104 - Milestone Arch 2c - Agent]]. Next: **M11bj — one door: plans, subagents, shells**.
- Scope: [[12 - Scope]] "Usage ping".

## What it is

A bundled fuxx records each UTC day it is open and, once a day on the updater's timing, sends the days waiting (at
most 30) with its version, macOS's version and a random id made on this Mac — those four fields and nothing else. It
is on by default and told honestly: a one-time notice, a Settings switch (off forgets the waiting days and records
nothing), and "Show what's sent" with the next ping's exact data. The server is a Cloudflare Worker with D1 that keeps
the id, the first and last day it heard from it, its versions and the days — no IP, no time of day, no request logs.

## Checklist

- [x] Task 1 — `crates/fuxx-ping`: the id, UTC days, the four-field body, the reply, the state file (no I/O)
- [x] Task 2 — the app's `usage_ping`: the state file, recording, sending through curl on the updater's timing;
  `fuxx_base::os` (`macos_version` moved, `random_bytes` shared with `new_uuid`)
- [x] Task 3 — the switch, the one-time notice, "Show what's sent"
- [x] Task 4 — the Worker and the site's entry (fuxx-landing)
- [x] Task 5 — deploy (your word), live check, screenshots, one review, the fix wave, docs
- [x] Your on-screen check (below) (2026-12-14)
- [x] Merged to master, pushed, the site shipped (2026-12-14)

## What was built

| | |
|---|---|
| **`crates/fuxx-ping`** | `MachineId` (16 random bytes, 32 hex), `UtcDay` (strict `YYYY-MM-DD`), `PingState` (record, prune to today − 29 … today, at most 30, `due`, `acknowledge`, `forget_days`, JSON v1), `PingBody` (exactly four fields; an insta snapshot pins it), `read_reply` (only a 2xx that is the ping's reply clears days). GPUI-free. |
| **App `usage_ping/`** | `host` (the state file in `~/Library/Application Support/fuxx/usage-ping.json`, one lock around every change, curl capped at 25 s), `schedule` (the record tick at 5 s then hourly, the send tick at 10 s then daily; one log line per outcome), `notice` (the notice sheet, the Show sheet), `prefs_row` (the button). Bundled app only. |
| **Settings** | General › Usage ping: "Send a daily usage ping" and "What's sent" › Show what's sent; ⌘K finds both. The tips card's button style became `preferences::row_button`, shared. |
| **Worker** | fuxx-landing `workers/usage-ping`: `validate` (four fields, each in its shape; days outside the window refused, not saved), `handle` (POST /ping only, 4 KB cap), D1 `fuxx-usage` (`machines`, `days`), logs off. 13 tests. |
| **Site** | inventory `j-usage-ping` on the "Updates itself" card; FAQ "Does fuxx collect data?". Not shipped yet. |

## The review (2026-12-14)

One whole-branch review on a fresh model: "ready to merge with fixes", 0 Critical, 1 Important, 7 Minor. Your rule —
leave nothing open, fix at the root — put all eight in the fix wave, each with a failing test first where a test can
see it:

| Finding | The fix |
|---|---|
| Off still recorded days (sent after turning it back on) | The record tick reads the switch too: off records nothing |
| Changes to the state file could overwrite each other | One lock; every change through `host::update`; `save` private so nothing writes around it |
| The notice counted as seen when put up | Counted when answered; unanswered, it shows again |
| The unwritable-folder case untested | A read-only folder test |
| The Worker kept the ping's exact time | It keeps the UTC day only |
| Worker request logs not pinned off (new Workers log by default) | `observability` off in its config; redeployed |
| The Worker read a body before checking its size | Refused on its declared size first |
| A newer fuxx's state file would get a new id | Left alone (`OtherVersion`) |

## Screenshots and the milestone-end checks

- Full run after the fixes: **456 passed, 0 failed, 807 same, 0 different** (General's two shots, with the new group,
  refreshed after I looked at them). An earlier run stopped at its cap because the Mac slept, not the code.
- `cargo machete` (note 50's rule 12) found five dependencies the Arch moves left behind (`fuxx-codex`: `serde`,
  `thiserror`; the app: `similar`, `memchr`, `two-face` — each now lives in the crate that uses it). Removed, and
  `cargo machete` is now a step of `scripts/gate.sh`, so a stale one fails the task that leaves it.
- Tests 3,626 → 3,656, 0 failed.

## Rulings worth knowing

- The ping runs only in the bundled app; tests and `cargo run` never touch your real Application Support (every
  function takes the folder; tests use scratch folders).
- "Show what's sent" and the send build the body the same way (`schedule::versions()`, the same prune and `body`);
  a test checks they are byte-for-byte equal.
- The notice waits while the welcome is up; then it shows after the next send tick, and the first ping goes the
  tick after you've answered it.
- The first deploy ran with Cloudflare's default request logs on for about 40 minutes; only my two test pings went
  through it.
- The full list is in the plan's ledger, summarised in the Progress Log.

## Your on-screen check (a bundled fuxx built from this branch) — passed 2026-12-14

Watched live: the state file appeared on launch (today waiting), the notice was answered (`notice_shown` true), and 11 s
after reopening the ping went out and the day was acknowledged; the Worker held this Mac's id with the day only
(`2026-12-14`, no time), fuxx 0.14.6, macOS 26.5.2; the rows were then deleted. Your "all good" came first, but the file
wasn't there yet (the build hadn't been opened), so the ping was checked with you before the merge.

1. **The notice:** open the bundled fuxx (no welcome up). About 10 s in, a sheet "fuxx sends an anonymous daily
   ping" lists the four fields; Settings… opens Settings on General. Quit and reopen: it doesn't come back.
2. **The first ping:** after reopening (about 10 s), the Worker has this Mac's id and today (I check D1, then delete
   the rows).
3. **Show what's sent:** Settings › General › Usage ping › Show what's sent shows the same id; with the switch off it
   says "The usage ping is off."
4. **Off:** turning the switch off empties the waiting days at once, and none are recorded while it stays off.
