---
tags: [milestone]
---

# 107 - Milestone 11bh - Flying fuxx

**Status:** 🟡 **built, reviewed and fixed 2026-12-14**; waiting for **your check on the real Mac and phone** (below).
Branch `m11bh-flying-fuxx`, not merged or pushed. Your words: "start m11bh" → "yes add all of them" → "go".

- Design: `docs/superpowers/specs/2026-12-10-flying-fuxx-design.md` ("approved", 2026-12-10)
- Plan: [[M11bh Plan - Flying fuxx]] (written 2026-12-14; the nine edge cases added at your "yes add all of them")
- Before it: [[106 - Milestone 11bj - One Door]]. Next: **M11bi — Flying fuxx: Discord**.
- Scope: [[12 - Scope]] "Flying fuxx — agent tabs from Telegram".

## What it is

Away from the Mac, each agent tab you turn remote with `/flying-fuxx` is its own topic in a private Telegram group
with only you and your own bot. You type there as in the tab's agent box; its final answers, errors, permission
questions ([Allow] [Deny]), questions and finished plans ([Approve] [Keep planning]) come to the phone; `/status`,
`/tasks`, `/subagents`, `/model`, `/mode`, `/land` and `/list` answer on request; every other `/` command is refused.

## Checklist

- [x] Task 1 — `fuxx-remote` core: pairing, topics, incoming
- [x] Task 2 — pushes: final output, decisions, replies
- [x] Task 3 — the Telegram adapter on curl (`frankenstein` 0.54.0 types only) and the token in the Keychain
- [x] Task 4 — the app's host (poll and send threads) and Settings → Remote
- [x] Task 5 — `/flying-fuxx`, the ✈ marks, and agent tabs on the phone
- [x] Task 6 — review, one fix round, the screenshot runs; [ ] your check on the real Mac and phone

## What was built

- **`crates/fuxx-remote`** (GPUI-free; 108 tests). The core decides everything and does no I/O: who and where it
  obeys (one person, one forum group), each tab's topic (`✈ {title} · {agent}`, reopened when remote goes on again,
  closed when it lands, the tab closes or fuxx quits), what is posted by itself and what an incoming message or tap
  means. Cards carry this run's random mark and answer only from their own tab's topic, so a card from an earlier run
  never answers a live one. A message over 10 minutes late (on Telegram's clock, from each reply's `Date`) is dropped
  with a reply; a tap in the first batch after the Mac was away over two minutes is dropped too. Each turn's end is
  posted once (its place in the conversation). The Telegram adapter runs `frankenstein`'s blocking `TelegramApi` on
  `/usr/bin/curl` with the URL (the token) and body in curl's config on stdin; the token is kept in the Keychain
  through `security -i` on stdin. No token in any argv, file or log.
- **The app** (`crates/fuxx/src/flying_fuxx/`): a poll thread and a send thread (offline waited out in order; Telegram's
  "slow down" honoured; renames of one topic collapse); each link's events carry its generation, so a replaced link
  is never heard. Only a failure in the paired group stops remote (token revoked, the bot removed or no longer an
  admin, the group upgraded, another program reading the bot); someone joining the group stops it too, and the
  pairing must be redone. Launch checks the group again. Quitting posts "fuxx quit: remote off" and closes each topic
  within 3 s; a crash's topics close at the next launch. While any tab is remote, `caffeinate -i -w <fuxx pid>` keeps
  the Mac from idle-sleeping.
- **Settings → Remote** (before Plugins): Paste token (the clipboard; the token is never shown), Pair (a `FLY-0000`
  code to send in the group), Paired with {group} / Unpair, Forget token, the reason it stopped and Pair again, and
  the setup guide.
- **In the tabs:** `/flying-fuxx` in every agent tab's fuxx section (before pairing it opens Settings → Remote); a ✈
  after the tab's title and in its workspace's sidebar row; the tab's notice says remote on or off and "Answered from
  Telegram".
- **Review** (Fable, the whole branch): "with fixes" — 1 Critical (an earlier run's card could answer a live one), 7
  Important (someone joining didn't stop remote; offline posts lost; a false "another program" after Cancel then Pair;
  a stranger's chat could end the pairing; the ✈ stayed after Unpair; a turn's end missed or sent twice; namespaced
  commands not refused), plus "not admin" raised from Minor (the plan lists it). All fixed in one round, each with a
  test that failed first. The Minors are deferred (below).

## Deferred (the review's Minors)

A fresh tab's first message (and `/clear`) posts "— new conversation —" (twice on `/clear`); retry memory isn't cleared
after a success; a phone message to a tab that's gone gets no reply; a failed drop of waiting updates at start isn't
counted as a gap; no limit on wrong `FLY-` guesses; curl hardening (`-q`, quoting the form path, the token out of a
reply excerpt); no real-curl test of the file upload; "Allowed from the phone" stays if the tab then says it was
already answered; `flying-outgoing/` left after a crash mid-send; `/model` says "no models" while the list loads.

## Your check on the real Mac and phone

You, with your own bot (I can't see either):

1. Settings → Remote: the setup guide; Paste token shows `@yourbot`; a group without Topics is refused with why;
   a group with a third member is refused; Pair with the code; "Paired with …".
2. `/flying-fuxx` in a Claude tab (Terminal Agentic) and a Native tab: ✈ in the tab and its sidebar row; a topic
   `✈ … · claude` each.
3. From the phone: a message runs; the final answer arrives (a long one as `.md`); a permission as [Allow] [Deny] —
   answer once on the phone and once at the Mac (the other side shows it); a question with options; a plan with
   Approve, and Keep planning with a note.
4. `/status`, `/tasks`, `/subagents`, `/model`, `/model <x>`, `/mode`, `/list` in General, `/new` refused, `/land`.
5. Rename a remote tab → its topic renames; close one → "✕ tab closed"; quit → "fuxx quit: remote off"; relaunch →
   every tab off. A message sent while the Mac slept over 10 minutes is dropped with a reply.
6. Close a remote tab's topic in Telegram, then finish a turn → it reopens and the answer arrives; send a photo → the
   text-only reply; Unpair and Forget token → the ✈ go.
7. During a poll `ps -o args= -p $(pgrep -x curl)` shows no token; `pmset -g assertions` shows caffeinate while a tab
   is remote and not after `/land`.
