# Flying fuxx on Discord (M11bi) — design

Status: **approved 2026-12-24** (your "oke sikat, lanjut plan"; builder-checked; your picks: a private server "A", our own adapter "1"). In [[12 - Scope]] "Flying fuxx — Discord" and [[40 - Roadmap]] as
**M11bi**, right after M11bh. It builds on the approved Telegram design
(`docs/superpowers/specs/2026-12-10-flying-fuxx-design.md`) and on what M11bh and its chores built
([[107 - Milestone 11bh - Flying fuxx]]).

## Why

Your words: "komunitasku lebih banyak di discord, samain aja kayak telegram" — you live in Discord more than in
Telegram, so the phone side of Flying fuxx should be there, and it should behave **the same as Telegram does today**.
The why of Flying fuxx itself is unchanged (the Telegram design's "Why": continue your agent tabs from the phone
while away from the Mac).

## What success looks like

Away from the Mac, in **your own private Discord server** (only you and your bot in it), each agent tab you turned
remote is its own thread in one channel. You open a thread, type, and that tab's agent gets it as if you'd typed it in
its agent box. Its final answers, errors, permission questions ([Allow] [Deny]), questions and finished plans
([Approve] [Keep planning]) come there; `/status`, `/tasks`, `/subagents`, `/model`, `/mode`, `/clear`, `/compact`,
`/land` and `/list` answer on request. Everything you know from Telegram works the same way; only the app is
different.

## Goals

1. **Same behaviour as Telegram.** Every goal of the Telegram design, and every chore since (the `/` menu, `/clear`
   and `/compact`, the pair hint, the typing sign, formatted answers), holds on Discord, mapped as below. Where this
   document is silent, Telegram's behaviour is the rule.
2. **A private server of your own** (your pick "A", 2026-12-24). fuxx pairs only in a server whose members are you
   and the bot; someone else joining stops remote (as someone joining the Telegram group does), and the pairing must
   be redone. A channel inside a community server is **not** supported: its admins can read every channel.
3. **One app at a time** (unchanged). Settings → Remote picks Telegram or Discord; one is paired at a time per Mac.
4. **Same safety rules**: one person in one place is obeyed; the bot token lives in the Keychain and never appears
   in an argv, a file or a log; nothing sent while fuxx wasn't running runs; messages and taps over 10 minutes late
   are dropped with a reply; remote is off after a restart; the Mac is kept from idle sleep while a tab is remote.

## Non-goals

- A channel in a community server; several servers; several chat apps at once.
- Anything the Telegram design leaves out: starting tabs or turning remote on from the phone, terminal sessions,
  live progress or streaming, a fuxx server or relay, remote in the background daemon.
- Discord voice, DMs with the bot, slash-command options beyond what the Telegram commands take.

## Anti-goals (a failure even if it works)

- Anyone but you seeing a tab's output, or a tap or message from anyone else reaching a tab.
- Leaving a server the bot was in before you paired it.
- The token on a command line, in a file, in a log, or in a URL fuxx builds.
- A ping to anyone else: agent output can contain `@everyone`, role or user mentions, and none of them may notify
  anyone. (You are notified of your own threads' posts as on Telegram — by being in each thread, not by a mention.)
- A second chat-app core: Telegram and Discord must share one `fuxx-remote` core; the adapters differ, the
  decisions don't.

## Mapping Telegram → Discord

| Telegram (M11bh) | Discord (M11bi) |
|---|---|
| A private group with Topics on, only you and the bot | Your own server, only you and the bot; one text channel fuxx posts in |
| A topic per tab (`✈ {title} · {agent}`), renamed with the tab | A public thread per tab in that channel, same name, renamed with the tab |
| General topic (`/list`, pairing, "fuxx quit") | The channel itself |
| Topic closed (landed / tab closed / quit); reopened on remote again | Thread archived and locked; unlocked and unarchived on remote again |
| Pair: send `FLY-0000` in the group | Pair: send `FLY-0000` in the channel; fuxx learns the server, channel and you |
| "Topics must be on" refusal | Refusal when the server has anyone but you and the bot, the channel isn't a text channel, or the bot lacks a permission it needs (named) |
| Inline keyboard buttons | Message buttons (components); a tap is acknowledged at once |
| Bot command menu (`setMyCommands`) | Server slash commands registered in your server (`/status`, …, `/list`); a typed `/status` as plain text works too |
| Typing sign every 4 s | Discord's typing call, which lasts about 10 s; sent on the same rule, at Discord's pace |
| Formatted answers (HTML from markdown) | Markdown sent as written (Discord renders it) |
| Long answers as `output.md` over 3500 characters | Discord's limit is 2000 characters per message: long answers as `output.md` above Discord's own limit |
| `getUpdates` polling | The Gateway (Discord's live connection), since taps can only arrive over it without a server |
| Token in the URL, through curl's config on stdin | Token in the `Authorization` header, through curl's config on stdin; on the Gateway, in the identify message over TLS |

## Approaches

Discord delivers button taps only over its Gateway (a WebSocket kept open) or to a public HTTPS endpoint; Flying
fuxx has no server, so fuxx must keep the Gateway open itself. The Mac's `/usr/bin/curl` (8.7.1) has no WebSocket
support, and the build has no WebSocket, TLS or async runtime today.

1. **Our own adapter, as Telegram's (picked, 2026-12-24 — your "1 aja, sesuai saranmu").** Sends go over Discord's
   REST API through `/usr/bin/curl` like Telegram's; the Gateway is read with `tungstenite` (blocking WebSocket) on
   `native-tls` (macOS's own TLS), on a thread where the Telegram poll thread sits. The few Discord JSON shapes are
   our own serde types. Heartbeat, resume and reconnect are a sans-IO state machine with its own tests. Adds two
   crates (and theirs); fits the codebase (core without I/O, plain threads, the token never in an argv).
2. **`serenity`, a full Discord library.** Gateway, REST and models done, but it brings `tokio`, `reqwest` and
   `rustls` — the app's first async runtime and a second HTTP client beside curl — and holds the token in-process.
   Fastest to a first message, foreign to the codebase. Not picked.
3. **Poll REST, replace buttons with typed replies.** Not the same as Telegram, and taps would still need the
   Gateway. Dropped.

## How (as decided)

- **One core.** `fuxx-remote`'s core stops speaking Telegram: its places (today `TopicId`, `ChatId`, "General") become
  chat-neutral, and what each app can do differently (message length, typing pace, how a closed place reopens) is
  the adapter's. The core's decisions and their tests stay; Telegram's behaviour must not change.
- **The Discord adapter** sits beside `telegram/` in `fuxx-remote`, sans-IO where it decides (the Gateway's state
  machine, the JSON shapes, what to send) and with its I/O in the app's host, as Telegram's.
- **New crates:** `tungstenite` with `native-tls` (versions checked on Context7 / crates.io when planned). Nothing else
  new. No async runtime.
- **The app's host** (`crates/fuxx/src/flying_fuxx/`) runs either adapter behind one shape: a receive thread (the
  Gateway for Discord, `getUpdates` for Telegram) and a send thread. Everything around it — offline waited out in
  order, "slow down" honoured (Discord's 429 `retry_after`), renames of one place collapsing, each link's events
  carrying its generation — is shared, not copied.
- **Acknowledging taps.** A tap must be answered within 3 seconds; the host acknowledges it at once (Discord's
  "update the message later"), then the core's answer edits the card as on Telegram.
- **No pings.** Every message fuxx posts sets "allowed mentions: none".
- **Your phone buzzes as on Telegram** (my call, from "same as Telegram"; the builder check asked). Discord notifies
  you only of threads you're in, so fuxx adds you to each thread it makes and again when it reopens one; the guide
  says to set the server's notifications to "All messages". No mentions are used.
- **Nothing you send is lost** (my call, from "same as Telegram": Telegram keeps updates while fuxx is away). The
  Gateway replays what was missed only when a connection resumes; after a fresh connection fuxx reads each open
  thread's and the channel's history since the last message it saw, and treats it as Telegram's late updates (under
  10 minutes: it runs; older: the "late" reply). Nothing sent while fuxx wasn't running is read (as on Telegram).
- **The bot in other servers** (my call; the builder check asked). Discord lists every server the bot is in at each
  connection. fuxx refuses to pair while the bot is in any server but yours (and names them); once paired, a server
  it is added to later is left (Telegram's "added elsewhere" rule). It never leaves a server on its own at pairing.
  The guide says to make a new bot for fuxx and turn "Public Bot" off.
- **Intents.** The bot needs Discord's Message Content and Server Members intents (both toggled on in the Developer
  Portal; no review for a personal bot). The setup guide says so; fuxx names a missing one when it can tell.
- **Stops remote** (as Telegram's list, mapped): the token revoked (the Gateway refuses it), the bot removed from the
  server, a permission it needs taken away, someone else joining the server, the channel deleted. Discord lets one
  token hold several connections, so "another program reading the bot" isn't detected; noted, not a goal.
- **Settings → Remote:** a Telegram / Discord choice above what's there today; the rest of the page (Paste token,
  Pair, Paired with …, Unpair, Forget token, the reason it stopped, the guide) reads the same for both, with each
  app's own words and guide. Choosing the other app while paired asks to unpair first.
- **The token's Keychain entry** is per app (a Discord token and a Telegram token can both be stored; one is used).

## Left to the builder

- Names (the neutral place type, the adapter shape, module names), the Gateway's resume and back-off timings within
  Discord's rules, how slash commands are registered (once at pairing, or at each start), how a tap's 3-second
  acknowledgement is wired, the exact Discord permission list, how a thread Discord archived for inactivity is
  reopened before posting, and the setup guide's words.
- Verifying every Discord shape against the current docs (Context7), and the crate versions.

## Testing

- The core's tests keep passing unchanged for Telegram; the neutral names get the same cases for Discord where they
  differ (message limit, typing pace, reopen).
- The Discord adapter: its JSON shapes (recorded fixtures, scrubbed of real ids and names), the Gateway state machine
  (hello → identify → ready; heartbeat and missed acks; resume; invalid session; close codes that stop remote; the
  catch-up after a fresh connection, with the late rule),
  what each `Out` becomes as a REST call (curl config, the token never in an argument), rate limits.
- Scenes for Settings → Remote with Discord chosen (not paired, pairing, paired, stopped).
- **Your check on the real Mac and phone**: pair a private server, a tab remote, a message, an answer, a permission
  tap, a plan, `/status` and the other commands, rename, land, close, quit; someone joining stops it.
