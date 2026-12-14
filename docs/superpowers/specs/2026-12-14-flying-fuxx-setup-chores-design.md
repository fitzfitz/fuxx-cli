# Flying fuxx setup chores — design (2026-12-14)

A chore under M11bh (note 107). The user's words: "all good but it's confusing on the setup, maybe the guide is not
clear enough.. also there are no slash commands suggestion popover in the telegram chat"; approved "do it now as a
chore" and "Wording + code hint in Remote", then "yes" to this design.

## Why

Pairing failed for the user until they learned the code goes into the Telegram group as a message (they asked "where
do I type it?"). Every other link worked (checked against the real bot: delivery, Topics, admin rights, the clock).
And on the phone, typing `/` in a topic showed nothing: the phone commands exist but Telegram doesn't know them.

## Goals

1. **Telegram's `/` menu.** The bot registers the seven phone commands (`/status`, `/tasks`, `/subagents`, `/model`,
   `/mode`, `/land`, `/list`), each with a one-line description, scoped to the paired group only
   (`BotCommandScope::Chat`). Set when pairing succeeds and again at each launch while paired (idempotent; it covers
   pairings made before this chore). Removed on Unpair. A failure is logged and changes nothing else — the menu is a
   convenience, never a reason to refuse or stop remote.
2. **The code hint** under the pair code: "In Telegram, send FLY-0000 as a message in your group's General topic. The
   code works for 10 minutes."
3. **The setup guide**: one action per step, saying where (Telegram or fuxx) and what you'll see; the closing
   paragraph gains "In a topic, type / to see the commands."
4. **`/clear` and `/compact` on the phone** (the user: "also include `/clear` and `/compact`"). Until now the phone
   refused them ("do this at the Mac"). In a remote tab's topic they run the tab's own shared command, exactly as typed
   at the Mac (`run_shared(Shared::Clear | Shared::Compact)`: `/clear` starts a fresh conversation in the same tab — the
   tab stays remote, same topic; `/compact` compacts it). When the tab doesn't offer it now (`offered_now` — in a lane,
   no compact for this agent, still starting), the topic hears "/clear isn't available in this tab right now." (or
   `/compact`). Otherwise it hears "Starting a fresh conversation." / "Compacting the conversation." Both join the
   menu (nine commands). Outside a tab's topic they get the same "use this in a tab's topic" reply as `/status`.

## Non-goals

No new commands, no menu outside the paired group, no change to pairing itself, no new crate (`frankenstein 0.54.0`
already has `SetMyCommandsParams` / `DeleteMyCommandsParams` / `BotCommandScope::Chat`, checked in its source —
Context7 isn't authorized in this session).

## Approaches

- **Chat-scoped menu, set at pairing + launch, deleted on unpair (chosen):** only the paired group sees it; the launch
  re-set heals old pairings; unpair cleans up.
- Default-scope menu set once at Paste token: simpler, but it shows in every chat the bot is in (DMs too), where the
  commands mean nothing.
- Set only at pairing: leaves existing pairings without a menu.

## Left to the builder

The command list and descriptions live next to `Phone` in `fuxx-remote` (one list, so a new command can't miss the
menu); `Bot` gets `set_commands(chat)` / `clear_commands(chat)`; the app calls them off the UI thread.
