---
tags: [milestone]
---

# 107 - Milestone 11bh - Flying fuxx

**Status:** ✅ **done 2026-12-14**: built, reviewed and fixed; **your check on the real Mac and phone passed**; merged to
master and pushed (your "all good, merge it and push"); **released in v0.16.0** (2026-12-14, your "can we release it to
try on telegram?"). Your words: "start m11bh" → "yes add all of them" → "go". **Chore 2026-12-14** (below): Telegram's
`/` menu, `/clear` and `/compact` from the phone, a clearer pair hint and guide — built on master, **released in
v0.16.1** (the updater fix in **v0.16.2**); your check on the phone passed (2026-12-15). **Chore 2026-12-15**
(below): a typing sign while a tab works, answers formatted — built on master, reviewed and fixed, **released in
v0.16.3**; waiting for your check on the phone. **Chore 2026-12-19** (below): agent sessions in the right
sidebar — built on master, reviewed and fixed, **released in v0.16.4**; waiting for your check on the Mac.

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
- [x] Task 6 — review, one fix round, the screenshot runs; your check on the real Mac and phone (passed)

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

## Chores (2026-12-14)

Your "all good but it's confusing on the setup, maybe the guide is not clear enough.. also there are no slash commands
suggestion popover in the telegram chat" → "do it now as a chore", "Wording + code hint in Remote", then "also include
`/clear` and `/compact`" → "go ahead". Design `docs/superpowers/specs/2026-12-14-flying-fuxx-setup-chores-design.md`,
plan `docs/superpowers/plans/2026-12-14-flying-fuxx-setup-chores.md`.

- **What went wrong first:** pairing "failed" because the code wasn't sent as a message in the group (your "where do
  I type it?"). Checked against your real bot: delivery, Topics, the bot's admin rights with Manage topics, the member
  count, fuxx's own poll and group check, and the clock — all fine; it paired once the code went into General.
- **Telegram's `/` menu:** the nine phone commands (`MENU` beside `Phone` in `fuxx-remote`, one list — a test keeps it
  and `parse` the same) set with `setMyCommands`, scoped to the paired group only; set at pairing and at each launch
  while paired (old pairings get it too), deleted on Unpair; a failure is only logged.
- **`/clear` and `/compact` from the phone:** no longer refused; in a remote tab's topic they run the tab's own shared
  command (`ToTab::Run`, `run_from_phone`) — `/clear` starts fresh in the same tab, which stays remote — and the topic
  hears "Starting a fresh conversation." / "Compacting the conversation.", or "… isn't available in this tab right
  now." when the tab doesn't offer it. In General, the usual "Type in a tab's topic" reply.
- **The pair hint:** "In Telegram, send FLY-0000 as a message in your group's General topic. The code works for 10
  minutes."
- **The guide:** eight steps, one action each, saying where (Telegram or fuxx) and what you'll see; the commands listed.
- Checks: `fuxx-remote` 115 tests, the gate, the `preferences` screenshot scene pass.
- **Review** (Opus, the whole change): with fixes — 1 Important fixed test-first (a phone `/compact` on a conversation
  open in the classic view said "Compacting" while nothing compacted; it now says the classic view has it), two
  misplaced doc comments fixed. Deferred Minors: `MENU` and `parse` are two lists (the test's reverse check is a third,
  hardcoded list); the menu stays in the old group after Forget token or Pair again from a trouble state, and an Unpair
  right after launch can race the set (cosmetic); "isn't available in this tab right now" doesn't say why.

- **The updater cut every download off after 10 s** (found 2026-12-14 when 0.16.0 → 0.16.1 failed twice with "the
  download failed"; the half zip was written for exactly 10 s each time). Arch 2c Task 6c (`4fd486db`) put every
  process under a cap and gave the download curl the 10 s `LOCAL_CAP` meant for `plutil` / `codesign`, so any zip
  slower than 10 s never arrived (0.15.0–0.16.1). Now `cap_for` gives curl `DOWNLOAD_CAP` (630 s, past its own
  `--max-time 600`); the test `the_download_outlives_curls_own_limit` (failed first) reads curl's limit from
  `download_args` and keeps the cap above it. Fixed in 0.16.2; 0.16.0/0.16.1 must be replaced by hand once.

**Your check on the phone (passed 2026-12-15, your "I checked and all good"):** pair hint while pairing; the guide;
in a topic, `/` shows the nine commands; `/compact` and `/clear` in a remote tab's topic; Unpair removes the menu.

## Chores (2026-12-15): a typing sign, formatted answers

Your "is it possible when the agent is loading/cultivating/orchestrating, it shows typing on the telegram chat? (put
the same behaviour in discord plan if possible)" and "it doesn't format good in the chat" (raw `**` and `1.` in an
answer) → "approved, go ahead as chore". Design `docs/superpowers/specs/2026-12-15-flying-fuxx-typing-and-formatting-design.md`,
plan `docs/superpowers/plans/2026-12-15-flying-fuxx-typing-and-formatting.md`; built on master with
superpowers:executing-plans (4 tasks, the gate after each).

- **The raw `**` wasn't a bug:** the M11bh plan said "Plain text only (no `parse_mode`)". That line now says formatted.
- **Typing:** `Out::Typing { topic }` and `Remote::typing(now_ms)` (`typing.rs`): a sign every 4 s for each remote
  tab that is Working with nothing waiting on you; the app ticks it once a second (`flying_fuxx::start`,
  `host::typing_tick`, no topics-file write); Telegram's `sendChatAction` `typing` in the topic. A sign is never
  retried, never turns into a failed post or a stop, is dropped when its topic gets a post in the same batch, and a
  batch keeps one per topic (signs that queued during "slow down" or offline don't run ahead of posts).
- **Formatting:** every `Out` text is markdown. `telegram/html.rs` reads it with fuxx's own reader (`fuxx-text`) and
  writes Telegram's HTML (bold, italic, code, code blocks with their language, web links, quotes; headings bold,
  bullets `•`, a table a fixed-width block, a rule `———`), fitted to 4096 / 1024 characters with every tag closed
  and `…`; `parse_mode: HTML` on posts, edits and captions; if Telegram refuses the formatting, the same message goes
  once as plain text. fuxx's own words go through `md::plain` (`Draft::text`, the app's `host::post`), so
  `my_file_name`, `rm *.tmp` or `1. step` show as written; a multi-line permission command and the tool's details
  show as a code block.
- **Review** (Fable, whole change): 0 Critical, 2 Important — stale typing signs piling up behind a wait, and a
  multi-line permission losing its indentation; both fixed test first. Deferred Minors: a message of exactly the
  limit loses one character to `…`; a message that renders to nothing (only an empty fence or an image) is dropped; a
  link to a file path shows only its text; a question part ending in an open fence swallows its reply hint; the
  300-character caption of a long output can cut inside markdown; one log line per failed sign while offline.
- **Calls made:** a heading followed by one newline, not a blank line; a link that isn't a web address shows as its
  text; the limit counts characters; the plain fallback writes a web link as `text (url)`; escaping is the default
  (`Draft::text`), the agent's final output opts in (`Draft::markdown`); typing state kept after landing (the tab is
  observed again when turned on).
- **Discord (M11bi):** the same typing sign; Discord shows markdown itself, so text goes as written (the Roadmap and
  the Flying fuxx design say so).

**Released in v0.16.3** (2026-12-15, your "release it"): `chore(release): 0.16.3` (`e7036f8`), tag `v0.16.3`, run
49449653315 (every job passed first time), `fuxx-0.16.3.zip`.

**Your check on the phone (open, with 0.16.3):** "typing…" in a working tab's topic, gone when it answers or asks; an
answer with bold, a list, code with a language and a link shows formatted; `## **Summary**` and a quote inside a quote
(Telegram may refuse those: then the answer arrives as plain text); two or three tabs working at once (no "slow down"
in the log); a permission for a multi-line command keeps its indentation; a task named `my_file_name` in `/tasks`.

## Chores (2026-12-19): agent sessions in the right sidebar

Your words: "kalo lagi aktif di agent tab, akan muncul 1 icon tambahan di samping folder … icon agents (multiple
users) dan disitu akan di list session2 sebelumnya tergantung lagi aktif agent apa … 2 tab lagi, project / all, jika
tab all, akan tampil accordion (dengan transisi) semua sesi group berdasarkan project, dan jika tab project, akan
tampil list saja di aktif project", then "pilih A, kerjakan sebagai chore", "pastiin bisa manage session juga ya di
sana" and "sikat". Design `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-design.md`, plan
`docs/superpowers/plans/2026-12-19-agent-sessions-sidebar.md`; built on master with superpowers:executing-plans (5
tasks, the gate after each), one whole-change review and its fix pass.

- **The tab.** A fourth icon, Agents (Lucide `users`), after Files · Changes · Activity, only while the sidebar follows
  an agent tab whose sessions fuxx records (Claude, Codex, Gemini, opencode; not agy or added agents). Agents saved but
  a terminal focused: Files shows; the agent tab again: Agents.
- **The list.** The M11az record (approach A: sessions fuxx started or resumed, not the agents' own folders), for the
  followed tab's agent: **Project** (its folder, a plain list) or **All** (each project a fold with the fold motion,
  the tab's project open first; folds kept for the run). Saved as `right_sidebar_agents_scope`.
- **Managing.** A row's click resumes it in a new tab; its tick and Delete ask first with count and size; Clean asks
  first; right-click: Resume, Delete… (both off while open in a tab). "open" and "from your setup" as in Settings;
  the rules of what may be deleted unchanged.
- **One set of pieces.** Settings' Show sessions and the panel share the tick, marker, foot, question and Resume
  (`agent_sessions/views/shared.rs`); the panel is a second `SessionsGroup` the workspace points at the followed tab
  (`right_sidebar_agents.rs`, from `follow_terminal`, never while drawing).
- **The review** (Fable, whole change): 2 Critical — a Native tab's id (`codex+native`) never matched the record's
  plain name, so the panel was empty for Codex, Gemini, opencode and Claude Native; and the list couldn't see the
  sessions open in its own window (GPUI can't read a window while it draws or handles a click), so the tab's own
  session could be ticked and deleted — this was M11az's too, in Settings — both fixed with a check that failed first;
  3 Important — the menu's Resume skipped the delete guard (now one guard for every list, in `resume_session`), a
  question could land under another agent after a tab switch (dropped now), the Review Focus untested (two scene
  checks and a unit test added). The five Minors, fixed after your "ya perbaikin 1-5" (2026-12-20): the list is made
  only once the Agents panel shows (no second size pass while it's unused); whether an agent tab is followed is worked
  out once per draw, without copying its name and folder; Files refreshes at once when it stands in for Agents; one
  `agent_unfold::start` for the agent tab's folds and the sidebar's (no second copy); a fold re-opened by a folder
  change mid-fold turns back with motion instead of popping open.
- **Tests:** app 3918; new scenes `agent-sessions-sidebar-project`, `-all`, `-ask`, `-menu`, `-empty` (both themes;
  the open check seen to fail without its fix); the changed scenes before the review: 463 of 464 (the one,
  `right-panel-comfortable`, expected a fourth tab laid out — fixed).

**Released in v0.16.4** (2026-12-20, your "rilis aja sebagai patch"): `chore(release): 0.16.4` (`4168de63`), tag
`v0.16.4`, run 50642623579 (every job passed first time), `fuxx-0.16.4.zip`.

**Your check on the real Mac (open, with 0.16.4):** a Claude tab and a Codex tab each show the Agents icon and list their own
sessions; the focused tab's session reads "open" and can't be ticked; Project ↔ All, a fold opening and shutting
smoothly (instant with Reduce motion); a row's click opens a tab on that session; tick two, Delete, the question, Yes;
right-click Resume / Delete…; Clean leaves open sessions and yours; a terminal focused → Files, the agent tab → Agents
again; quit and relaunch → Project / All as left.

## Chores (2026-12-21): the Agents panel redesigned

Your words: "tinggal UInya masih hancur banget, tolong redesign tab subagents di right sidebar... bikin mockupnya dulu"
→ of three mockups "A tapi poles lagi" → "oke mantap" → "kalo ada session yang udah kebuka trus di klik, langsung ke
sesi itu? di this project dan all projects?" → the right-click menu agreed → "tambah open in classic view" → Clean up's
scope "A" → "oke sikat" → "oke gas". Design `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md`, plan
`docs/superpowers/plans/2026-12-21-agents-panel-redesign.md`; built on master with superpowers:executing-plans (5
tasks, the gate after each).

- **The look (mockup A, polished).** A header with the agent's badge, name and count ("4 sessions", "3 in fuxx-cli");
  a full-width **This project · All projects** switch; quiet 46 px rows — a green dot and "Open now" for an open one,
  `when · size · your setup` dim under the title, no tick boxes; folds with a "this tab" pill on the followed folder;
  the foot "<size> on disk" and **Clean up…**; the empty panel centred with the Users icon.
- **Hover:** ↻ Resume and 🗑 Delete… on a closed row, ↗ Go to tab on an open one.
- **Go to tab:** an open row's click (and its menu's Go to Tab) shows the tab that runs it — its project, pane and
  tab, in another fuxx window too (it comes forward); closed meanwhile, it resumes.
- **Picking:** ⌘-click or the menu's Select; picked rows in the selection wash; the foot "2 selected · 16.4 MB",
  Clear and Delete…, then the two-line question (Cancel · Delete in red). The pick only holds what you see: another
  scope, folder or agent empties it, a shut fold drops its rows, and Delete… trims it to the rows on screen.
- **Right-click:** closed — Resume · Open in Classic View · Select · Delete…; open — Go to Tab · Open in Classic View
  · Delete… (off); on a picked row with two or more picked — Delete n Sessions… · Clear Selection.
- **Open in Classic View:** an agent tab's own (it pauses, asking first when busy); a classic terminal already open,
  shown; else, once no other process holds the session, a terminal tab in the focused pane on the agent's resume
  command with the session's account. Such a terminal counts as open while it's there (Go to tab reaches it). Held:
  the panel says "Another process already runs this session, so no classic view opened."
- **Clean up… follows the switch** (your "A"): This project cleans the followed folder only; Settings still cleans
  every project.
- **Pieces:** `agent_sessions/side.rs` (row click, picks, menu case), `side_words.rs` (the words),
  `context_menu/session.rs` (the menu per case), `views/side_row.rs` and `views/side_foot.rs` (drawing),
  `workspace_sessions.rs` (the workspace's reach to a session, `session_classics`).
- **Tests:** unit tests for every rule (row click, pick, trim, Clean's ids, the counts, empty words, sizes, the
  question's lines, the row's line, the menu per case, `reach_of`); scenes `agent-sessions-sidebar-picked`, `-goto`,
  `-classic`, `-classic-held` beside the five, both themes, each asserting before it shoots.
- **The review** (Fable, whole change): no Critical. Fixed in one pass, each seen to fail first: a Clean or Delete
  question outlived a scope, folder or fold change (it now goes with what it named); Open in Classic View twice
  during the process check opened two terminals (now one: `session_classic_opening`); a classic view opened from
  an agent tab wasn't counted as open (now noted in `session_classics` too). Suite 3938/3938, gate green,
  changed scenes 468/468.
- **Its minors, fixed too** (your "minor yang ditunda, fix dulu", each seen to fail first): the panel's classic
  terminal is forgotten when it closes (not pruned later); the pick trims itself as it draws (an opened or hidden
  session never stays picked, so the foot and the menu count what shows); a refused classic view names the fuxx
  terminal that runs the session ("Claude already runs this session in api — quit it there…", else "another
  terminal"), "couldn't check" has its own words, a failed open says so ("Couldn't open a classic view — try
  again."), and the line goes with the next thing asked of the panel; across windows Go to tab takes an agent tab
  first and Open in Classic View the classic terminal there is (`reach_in`); scene `agent-sessions-sidebar-menu-open`
  draws an open session's menu; the pick rules moved to `side_pick.rs` and the header to
  `right_sidebar_agents_header.rs` (both files back under +50 over the chore). Suite 3938/3938, gate green (its size
  step against the chore's start, `cdc490be`), changed scenes 469/469.

**Your check on the real Mac (open):** hover a row (↻ 🗑; an open one ↗); click an open row → its tab, also from another
window; ⌘-click two, Delete…, the question, Delete; right-click each case; Open in Classic View on a closed session (a
terminal tab on `claude --resume …`, the row then "Open now") and on an open one (the tab pauses); This project's
Clean up… leaves other folders; both themes.

## Calls made while building (the ledger's rulings, each with its cost)

- T1→T2 (view types, Remote, Out): TabView now made in T1 (plan edited). Ruling: Out carries no `retried` field; the sender hands a failed Out back with `retried: bool` to `post_failed` — keeps Out a pure description — cost if wrong: one extra arg.
- Task 1: Ruling: added `Out::Leave { chat }` (not in the plan's Out list) — edge case 2 says the bot leaves other chats; the core decides, the adapter runs it — cost if wrong: one variant.
- Task 1: Ruling: `Out`/`ToTab`/`Step`/`Look` live in `out.rs`, not `remote.rs` — keeps remote.rs under 400 lines — cost: none.
- Task 1: Ruling: serde_json/insta/proptest left out of fuxx-remote until a task uses them — `cargo machete` fails the gate on unused deps.
- Task 2: Ruling: no `Remote::posted`/`card_message` — the sender thread runs Outs in order and keeps card→message itself, so an EditCard always follows its Post — cost if wrong: Task 4 adds a map to the core.
- Task 2: Ruling: `post_failed(out, why)` without a `retried` flag; the core remembers retried posts by (text, card) (last 32) — matches the pre-flight ruling's intent with a simpler call — cost: a post with identical text twice in a row retries once in total.
- Task 2: Ruling: card edits keep the card's text and add the line ("…\n\nAnswered at the Mac: Denied") rather than replacing it — you still see what was asked — cost: none.
- Task 2: Ruling: a phone answer doesn't clear the carded ask; it stays until the tab shows it gone (cards already settled are skipped then) — avoids re-carding an ask the app hasn't applied yet — cost: none.
- Task 2: Ruling: text typed while a permission card is open goes to the tab as typed (the box denies with it as the reason) and the card later says "Answered by your message: …".
- Task 3: Ruling: Context7 had only frankenstein's changelog for the 0.54 types; the shapes were read from the 0.54.0 source in the cargo registry (the AGENTS.md fallback) — cost: none.
- Task 3: Ruling: `Bot::poll(offset, paired)` takes the paired chat (the plan's had only offset) — needed to tell "bot added elsewhere" from the bot being added to the group you're about to pair — cost: one arg.
- Task 3: Ruling: `Bot::new(api, bot_id, scratch)`; a post's file is written 0600 in a 0700 folder under `scratch` and removed after sending (curl can't take a file body on stdin, which holds its config) — cost: a short-lived file on disk.
- Task 3: Ruling: `Done::Posted(card, Sent { message, file })` and `sent_of` instead of `message_of`: a file post's card is edited through its caption (editMessageCaption) — cost: none.
- Task 3: Ruling: `RemoteError::TooFast { wait }` added for 429 `retry_after`; `days_from_civil` added to fuxx_base::dates (its home) for the HTTP Date header.
- Task 3: Ruling: `questions.rs` split from `cards.rs` (it reached 473 lines; plan cap 400).
- Task 4: Ruling: Settings → Remote is one dynamic row (`Control::RemoteTelegram`, a `RemotePage` view like Agent sessions) instead of the plan's three controls — its buttons change with the pairing state — cost: none.
- Task 4: Ruling: Remote sits before Plugins in the section list — note 76 (and its test) keeps Plugins last — cost: none.
- Task 4: Ruling: the pairing file also keeps the group's name (`"group"`), read once with `Bot::group_name` (getChat) when pairing, for "Paired with {group}" — cost: one field.
- Task 4: Ruling: Flying fuxx quits through its own `on_app_quit` (blocking ≤ 3 s) rather than `Workspace::flush_on_quit` — keeps the workspace untouched; the global owns the bot — cost: none.
- Task 4: Ruling: `tabs.rs` is a placeholder until Task 5 (no tab can be remote before `/flying-fuxx` exists).
- Task 4: Ruling: no separate app test `another_chat_is_left` — the core emits `Out::Leave` (Task 1 test) and the sender runs every `Out` through `Bot::run` (Task 3 `ack_and_leave`); nothing app-side between them.
- Task 4: Ruling: a refused pairing's reason is also posted in that group, so you see why on the phone — cost: one message.
- Task 5: Ruling: a remote tab's closing is caught by `observe_release` on its view (kept in `Workspace::flying`, whose keys are also the ✈ set), not in `sync` — `sync` has no app context and tabs close by many roads — cost: a release that comes late posts "✕ tab closed" late.
- Task 5: Ruling: no `typed_route` refactor of `submit`; the core already turns phone text into a plan's note or a question's answer, and `send_from_phone` covers a waiting permission (Deny with the text) and the rest — keeps agent_tab/mod.rs within +50 — cost: a second place that orders typed text.
- Task 5: Ruling: phone messages go through `send`, so they are kept in ↑ prompt history like the box's (the plan said not) — avoids changing `send` — cost: phone lines in ↑ history.
- Task 5: Ruling: `/status`'s step reads the tab's kept ledger only while Main is shown (`ledger_of` is test-only) — cost: no step line while you look at a lane.
- Task 5: Ruling: tab-side reading and mapping are pure functions over the Conversation (turn_end_of, open_ask_of, settled_of, todos_of, ask_is, phone_answer, chose_line), tested; the AgentTab methods around them (send_from_phone keeping attachments and view, the held-switch reply) are GPUI and go to your on-screen check.
- Task 5: Ruling: `/flying-fuxx` is offered when `fresh` (an agent tab with an agent) and not in a lane — an error tab has nothing to reach.
- Task 5: Ruling: scenes in a new `flying` area (agent-slash-flying, chrome-flying-marks) using shared_commands' and chrome's helpers (made pub(super)); Settings → Remote is shot paired inside the existing preferences scene (no separate unpaired shot) — cost: the no-token page isn't shot.
- Final: Ruling: I2's third part (topics a crash left open, closed at launch while offline): those closes are now retried while fuxx runs, but the topics file is rewritten from the live set, so if fuxx quits again before they go they stay open — cost: an old closed-state topic left open in a rare double failure.
