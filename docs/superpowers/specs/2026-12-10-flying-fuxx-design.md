# Flying fuxx (remote agent tabs from Telegram) — design

Status: **approved 2026-12-10** ("approved"). In [[12 - Scope]] "Flying fuxx — agent tabs from Telegram" and
[[40 - Roadmap]] as **M11bh**, right after Arch 2b; Discord is **M11bi**, right after it. The plan is written when it's next. **Discord is recorded as
the milestone after it** (same core, a Discord adapter). Slack is out (your word: "strip off slack").

## Why

Your words: "I want to be able to remote my activity or sessions on other app on maybe telegram or slack or other chat
platform"; "so im away from my mac, I have a couple of agents running under different folder workspace and different
workspace. I would be able to continue the sessions from my phone like I would be able to continue the chat just like
usual. I can tell it to work on this or that, see working status or subagents or plans."

Today, once you leave the Mac, the agent tabs you have running are out of reach: a question or a finished turn waits
until you're back.

## What success looks like

Away from the Mac, in a private Telegram group on your phone, each agent tab you allowed is its own topic. You open a
topic, type, and that tab's agent gets it exactly as if you'd typed in its agent box. You get its final output when the
turn ends and its permission questions as buttons, and nothing else unless you ask (`/status`, `/tasks`,
`/subagents`). Tabs you didn't allow can't be seen or reached.

## Goals

1. **Per-user bot, no fuxx server.** Settings → Remote: pick the app (Telegram now; Discord in the next milestone),
   paste your own bot token (kept in the macOS Keychain), add the bot to a private group with Topics on, then pair:
   fuxx shows a one-time code (e.g. `FLY-4821`), you send it in the group, and from then on fuxx obeys only your
   Telegram account in that one group. Everything else is ignored. A short setup guide sits next to it. One app at a
   time per Mac.
2. **`/flying-fuxx` per tab.** A new shared fuxx command (M11ay's "fuxx" section of the `/` menu) in every agent tab —
   every agent, Terminal Agentic and Native. Typing it turns remote on for that tab; again turns it off. A remote tab
   shows a ✈ mark in its tab and sidebar row. Every tab is off by default. Remote is never turned on from the phone.
   Plain terminal sessions are not part of it.
3. **One topic per tab, made automatically.** The first `/flying-fuxx` on a tab creates its topic, named after the tab
   (e.g. `✈ api-refactor · claude`); renaming the tab renames it. Switching agents on the phone = opening another
   topic. **Topics must be on:** fuxx refuses to pair with a group without them and says why.
4. **What is sent by itself — only:**
   - the agent's **final output** at the end of each turn (very long ones as a `.md` attachment);
   - **decisions**: permission questions with [Allow] [Deny] only ("Always allow" stays Mac-only, so no lasting
     permission is granted from afar); the agent asking you something (its options as buttons when it gives them);
     and a **finished plan** as a `.md` file with [Approve] [Keep planning] (Keep planning takes your next message
     as the note). Whichever answers first — the Mac or the phone — wins; the other side shows it was answered;
   - a turn that ends in an **error** or stops unexpectedly, sent as a final output that says so.
   No tool steps, no live progress, no streaming.
5. **On request, typed in a topic:** `/status` (working / waiting / done, how long, current step), `/tasks` (the
   plan / task list with ticks), `/subagents` (running and finished), `/land` (turn remote off for this tab). In the
   General topic: `/list` (all remote tabs, with buttons to jump to each). Also **`/model` and `/mode`** (your words:
   "I can do slash model or slash mode to change the model or mode"): alone, they answer with the tab's choices as
   buttons (only what that agent offers, as in fuxx's own menus); with an argument (`/model opus`) they switch
   directly. **Every other `/` command** typed on the phone is refused with a short reply ("do this at the Mac") —
   no `/new`, `/clear`, `/compact`, `/effort`, `/usage`, `/plan`, agent skills or the agent's own commands from afar.
6. **Your messages = the agent box.** A message typed in a topic goes to that tab exactly as typing it in its agent
   box at that moment would (including whatever the box does when a turn is already running).
7. **Topic lifecycle:**
   - remote off (at the Mac or `/land`) → "✈ landed: remote off", topic **closed** (history readable);
   - remote on again for the same tab → the **same topic reopens** (fuxx remembers tab ↔ topic);
   - tab closed → "✕ tab closed", topic closed, kept (you delete old ones in Telegram yourself);
   - fuxx quits → every open topic gets "fuxx quit: remote off" and closes; remote is **off after a restart**;
   - fuxx crashes / offline → nothing posted; topics are closed when fuxx comes back.
8. **Nothing stale runs.** Anything sent while fuxx wasn't running (Telegram keeps updates up to 24 h) is dropped on
   startup. While fuxx runs, a message or button tap older than **10 minutes** when it arrives (by Telegram's own
   message date — e.g. after the Mac slept) is dropped too, with a reply saying so; a tap on a card already answered
   only shows how it was answered.
9. **Topics live for one run.** fuxx remembers tab ↔ topic while it runs (so off/on reopens the same topic); after a
   restart a tab gets a new topic. The open topics are saved so they can be closed after a crash.
10. **The token never appears on a command line or in a log.** Telegram puts it in the URL, so curl gets it through
    its config on stdin, not as an argument.

## Non-goals

- Starting new agent tabs (or anything else) from the phone. Turning remote on from the phone.
- Plain terminal sessions, the browser, files.
- Live progress, tool steps, streaming text. (A wordless typing sign while a tab works was added 2026-12-15, note
  107; Discord gets it too, with markdown sent as written.)
- Slack. Discord (next milestone). Several chat apps at once.
- A fuxx server or relay; anything running when the fuxx app isn't.
- Remote in the background daemon (agent tabs live in the app).

## Anti-goals (a failure even if it works)

- Anyone but you — or any tab you didn't allow — can send to an agent or see its output.
- A message sent hours ago runs on an agent now.
- A permission gets approved twice, or approved on one side while the other still asks.
- The phone buzzes for working noise.
- The bot token in a plain file or a log.

## Constraints

- The fuxx app must be running and the Mac awake and online. Agent tabs live in the app, not the daemon.
- **Reverses a Scope line:** M11ba keeps "scripts sending to agent tabs" out; this milestone sends to agent tabs from
  the phone, by your choice, only for tabs you allowed. Scripts (`fuxx` command, `fuxx mcp`) still can't.
- No `tokio` / `reqwest` in fuxx; network calls stay off the UI thread like the updater's (`/usr/bin/curl`).
- Architecture rules for new code: the remote core as a GPUI-free crate, sans-IO (decides what to send and what an
  incoming update means; the adapter and fuxx do the I/O), typed ids, `thiserror`, sibling tests.
- Context7 before using `frankenstein`; pin its version.
- No "ACP" in anything user-facing.

## Approaches

- **A. Built into fuxx, `frankenstein` for Telegram — picked by you ("cool picked A").** `frankenstein` maps the Bot
  API one-to-one (topics: `create_forum_topic`, `close_forum_topic`, `reopen_forum_topic`, `edit_forum_topic`,
  `message_thread_id`; inline buttons; `get_updates` long polling). Used with no HTTP client (types only, plus its
  `trait-sync` interface implemented on fuxx's own curl path), so no new runtime. Reads the agent tabs' own events
  directly. Cost: one new crate.
- **B. `teloxide`.** Built on `tokio` + `reqwest`; a whole async runtime for ~10 calls; its dialogue/dispatch
  strengths aren't needed.
- **C. A separate bridge program (OpenACP, or a script on the `fuxx` command).** OpenACP runs its own agents and can't
  see fuxx's tabs; a script needs the scripting API extended to agent tabs anyway, plus a second program and the bot
  token/pairing outside fuxx.

## Decided by you

Telegram first, Discord next, no Slack; each user's own bot; `/flying-fuxx` per tab, off by default; no starting tabs
from the phone; only final outputs and decisions sent; one topic per tab, created automatically; approach A.
After the builder check ("id lean on your suggestions. only, I can do slash model or slash mode"): **built after
Arch 2b** (it depends on `fuxx-agent`, and the Arch parts run with nothing else in flight); Allow/Deny only from the
phone; finished plans to the phone with Approve / Keep planning; `/model` and `/mode` work from the phone; every other
`/` command refused.

## My calls (correct any)

- A private **group with Topics** rather than topics in a direct chat with the bot (Bot API 9.4, Feb 2026: new, a fee
  under Telegram's terms, a recent breakage report).
- Pairing by one-time code; bound to one Telegram user and one group.
- Token in the Keychain; one chat app at a time.
- `/tasks` (not `/plan`) on the phone, so it doesn't clash with fuxx's own `/plan` (which switches plan mode).
- Errors sent as a final output; first answer wins for permissions.
- Topics of closed tabs kept closed, not deleted.
- Remote off after restart; stale updates dropped.
- **While any tab is remote, fuxx keeps the Mac from idle-sleeping** (closing the lid still sleeps it); the setup
  guide says so.
- After the builder check: Topics required (no reply-routing fallback); the 10-minute staleness rule; topics live for
  one run; token kept off command lines. New crates: `frankenstein`, plus a Keychain binding only if the system
  `security` tool can't keep the token off a command line; staying awake through `caffeinate -i -w <fuxx pid>` (no
  crate).

## Left to the builder

- Module/crate names and the adapter interface (shaped so Discord plugs in), polling interval and back-off, the
  Settings layout and setup guide wording, how `/status` / `/tasks` / `/subagents` are formatted, the long-output
  threshold, how the Mac and phone sides show "answered elsewhere".
