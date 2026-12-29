---
tags: [milestone, agents]
---

# 100 - Milestone 11ba - Idle Agent Tabs

**Status:** 🟨 **built 2026-12-07**, merged to master; **released in v0.14.0** (2026-12-07, with the chore below).
Waiting for your on-screen check (items 1–14).

Your words: "worried a quiet tab spends my AI usage" → "when the agent done work on stuff, I want it to be idle. if I
change model, effort, etc it will do nothing, only when I start the chat again, it continues to not idling and all of
the changes applied after idle such as the change of model or effort or mode" → "I meant the tab idle, not the app
idle" → "yes, go with 5 minutes and write the design" → "approved, write the plan" → "build M11ba".

- Design: `docs/superpowers/specs/2026-12-07-idle-agent-tabs-design.md`
- Plan: [[M11ba Plan - Idle Agent Tabs]]

## What it is

A finished agent tab does nothing and sends nothing. A model, effort or mode picked between turns is held until your
next message, which applies them and then goes. After 5 quiet minutes the agent's process is ended and the tab reads
**Idle**; your next message starts it again on the same conversation.

## Checklist

- [x] Task 0 — facts from the real agents (2026-12-07)
- [x] Task 1 — held changes (2026-12-07)
- [x] Task 2 — the quiet rule and the agent's own processes (2026-12-07)
- [x] Task 3 — falling asleep, and the word Idle (2026-12-07)
- [x] Task 4 — waking on your message (2026-12-07)
- [x] Task 5 — scenes, the full screenshots, the whole-branch review and its fix wave, docs (2026-12-07)

## Task 0 — what the real agents showed (2026-12-07)

Each agent started as fuxx starts it, in scratch folders under the build folder, with only its handshake (`initialize`
and a new session; for Codex `initialize` and its usage read) — no prompt, no AI usage. Then left quiet for 10
minutes, sampled every 30 seconds. The scratch sessions this made (two opencode, two Gemini) were deleted afterwards;
Claude and agy wrote none.

**While quiet, with the process up:**

| Agent | Its processes at start (stayed the same) | Network while quiet | Output while quiet |
|---|---|---|---|
| Claude 2.1.x, stream | 7 (your MCP servers and their helpers) | new HTTPS connections every 2–3 minutes: four to Google Cloud hosts, one to Anthropic's API host | none |
| Claude, `claude-agent-acp` | 8 (the same, plus its `claude`) | the same, from its `claude` child | its command list, twice |
| agy (`agy acp`) | 2 (language-server helpers) | two connections to a Google host, once | none |
| Gemini (`--acp`) | 1 | none | none |
| opencode (`acp`) | 0 | none | none |
| Codex (`app-server`) | 0 | none | none |

- What Claude's quiet connections carry can't be read from outside (no prompt went, and no turn followed). Ending the
  process stops all of it, which is what this milestone does.
- **Codex usage** read before and after the 10 minutes: unchanged (3 % of its 24-hour window, 1 % of the week).
  Claude, agy, Gemini and opencode have no usage read that doesn't itself make a call, so theirs wasn't read.
- **Gemini writes a session file on `session/new`** with no prompt (an empty chat in its `tmp/<project>/chats/`).
- **The descendant baseline holds:** every agent's child processes were the same at the start and 10 minutes later,
  so "a process newer than its start" is a sound sign of something a turn left running.

**Resuming:** every agent can — Claude stream (`--resume`), Codex (`thread/resume`), and the Native ones answer
`loadSession: true` in `initialize` (Claude's ACP agent, agy, Gemini, opencode). So every agent tab kind gets Idle; no
`Provider::sleeps()` is needed. A resume itself wasn't run on one of your conversations (it would touch your own
session files); it is the same start and handshake as above, which sent nothing.

**Prompt-cache windows (documented):**

- Claude: 5 minutes, refreshed on each use (a 1-hour option exists at extra cost).
- OpenAI (Codex): about 5–10 minutes in memory, up to an hour; newer models keep it longer (typically ~30 minutes, up
  to 24 hours).
- Gemini: implicit caching, no window documented. opencode: whichever model provider it runs.
- So 5 minutes stands. A window longer than 5 minutes costs nothing here: the cache lives on the provider's side,
  keyed by the conversation, so a resumed conversation still finds it.

**Claude's prompt suggestions** (`--prompt-suggestions true` while Settings' "Prompt suggestions" is on): fuxx gets the
suggestion right after a turn's result, so its call happens at the turn's end, long before the 5 minutes. Left to that
setting, as the design says.

## What was built (2026-12-07)

On branch `m11ba-idle-tabs`, merged to master.

- **Held changes.** A model, effort, mode or folder picked between turns (or mid-turn, where the agent can't take it
  then) is held: nothing restarts and nothing is written. The box shows the pick at once (the model chip too). Your
  next message applies each held change first (live where the agent takes it, else a restart on the same
  conversation with its "Switched to …" row) and then goes. A message typed mid-turn takes them with it at that turn's
  end. Every send path does this first: the box, a lane's box, `/new`, `/compact` and the other shared commands.
- **Quiet.** A tab is quiet when no turn runs, nothing waits for you (a permission or a question), no subagent lane
  is live, no tool or background shell runs, nothing is queued, no `/new` or `/compact` is held, nothing is starting,
  and no Rewind or Fork waits for its first message.
- **The agent's own processes.** 20 seconds after each start fuxx reads the agent's processes (its MCP servers and
  helpers) once. Anything newer under it, or still in its process group (a dev server a turn left behind), keeps the
  tab awake. If the process list can't be read, it stays awake.
- **Idle.** After 5 quiet minutes the agent's process is ended, as "Open in classic view" ends it (no exit row). The
  pill, the chat's status line, the sidebar row, the status bar and the tab's tooltip read **Idle**. The status
  underneath (Done) is kept for marks and notifications.
- **Waking.** Your next message runs the same check as a paused tab: another fuxx tab on the conversation ("… is
  open on this conversation in another fuxx tab — close it there first"), or another app holding it (today's
  notice). Either way your text stays in the box. If it's free, the agent starts on the same conversation with the
  held changes as its start settings, then your message goes. Enter again while that check runs does nothing more.
- **Code.** `src/agent_idle.rs` (the rule, the timer, the sleep, the wake) with `src/agent_idle_tests.rs`;
  `step_for` in `src/agent_box.rs` (`Step::Held` in place of `AfterTurn`); the word sites in `sidebar.rs`,
  `status_bar.rs`, `tab_bar.rs` and `agent_status_view.rs`; `Holder::FuxxTab` in `workspace_agent.rs`.
- **Scenes.** `agent-idle` (both themes: a Claude tab asleep with a held Example 4 · Low, its pill and its row
  Idle) and `agent-idle-held` (agy: a pick and a message mid-turn go change first, then message; a later pick waits).
  Ten older scenes now expect held picks.
- **Checks.** App 3348 tests. Clippy is at master's counts (31 and 35). Screenshots 439 of 440 (`agent-tab-wide` needs a screen at least 1600 pt wide).

## The review and its fix wave

One whole-branch review (Opus). No Critical, 2 Important; I re-graded one Minor to Important. All 3 are fixed, each
with a check that failed first:

1. **A Rewind or Fork asleep before its first message lost its branch.** The wake would have resumed the old
   conversation (or, for a fork, an empty one). A branch not yet made now keeps the tab awake. Check: in
   `agent-rewind`'s flow.
2. **The sleep ended a process left in the agent's process group.** For example, `npm run dev &` whose shell
   exited. Its parent is then launchd, so the parent-chain check missed it, but the group kill reached it. Processes
   in the group now count as the agent's too. Test: `a_process_left_in_its_group_keeps_it_awake`.
3. **A model picked mid-turn, then a message sent mid-turn (Claude takes it at once), waited one message more.** The
   message now marks it, and that turn's end applies the pick (a set request, no prompt). Check:
   `agent-box-change-waits`; test `a_message_sent_mid_turn_takes_the_held_change`.

**Rulings I made** (each with its cost if wrong):

- The cache window is kept at 5 minutes, even though OpenAI's newer models keep the cache longer. The cache lives on
  the provider's side, so ending the process loses nothing. Cost: one uncached first message after Idle on Codex.
- Resume wasn't run on one of your conversations; the start and handshake measured stand for it. Cost: an agent
  whose resume itself calls the model would spend once per wake.
- No `Provider::sleeps()`: every agent resumes.
- A pick that starts a new conversation is held too, before the first message. Cost: none seen.
- A held restart blocks sends only during a turn. Between turns it waits for your message, and every send path
  applies it first. Cost: a path that writes without doing so sends to the old settings.
- `/new` with a held restart applies it first (a resume start), then asks for the fresh session. Cost: a few seconds
  on that `/new`.
- "Waiting" also counts an open question while Done shows. A held `/new` or `/compact` counts. So does a start or end
  in flight.
- The agent's own processes are read 20 seconds after each start, not when it says it started (Claude says so only
  with the first message). Cost: a dev server a turn starts within 20 seconds of a start counts as the agent's own,
  and the tab may sleep while it runs.
- Asleep, the sidebar row looks as Idle does today (a faint dot, no age). The tab bar's dot and unseen mark keep the
  status; only the tooltip says Idle. The status bar says "Idle" without the Done check. A collapsed group's header
  loses its Done ✓ once its tabs sleep. Cost: a finished tab you never looked at shows a dot after 5 minutes.
- Enter again while waking waits; it isn't queued (that would send the same words twice).
- The wake lives in the process start, so every start path wakes the tab. A lane's box or `/compact` on an asleep
  tab starts it without the holder check. Cost: those rare paths could start a second writer if another app resumed
  the session meanwhile.
- "Another fuxx tab" is its own notice, checked before the process look, in every window.
- A pick made while asleep is held. Waking turns it into start settings, each with its line.
- A never-messaged tab wakes on its conversation as is: Native agents resume their empty session; Claude's stream
  starts a new one.
- The model chip shows a held pick.
- The chat's status line says "Idle" with a hollow dot while asleep.
- Ten scenes were changed from "applies at once" to "held until your message".
- The review's Minor 4 was re-graded to Important (above).
- A failed start on wake shows your message as sent, followed by the start's error row, as any failed start does
  today. Cost: a message looks sent that wasn't.
- Waking a never-messaged Native tab resumes its empty session, which costs a handshake (no prompt). Cost: a small
  call on wake.
- Sleep isn't saved across fuxx restarts: a restored tab starts as today and sleeps again after 5 quiet minutes.
  Since 2026-12-30 it starts when you open it (note 126 "Chores (2026-12-30)").
  Cost: up to 5 minutes of a quiet process after a restart.

**Deferred minors:**

1. Enter again while waking is ignored, not queued. If you edited the box meanwhile, the first text can go again.
2. If the wake's check can't find the tab's kind or its agent (an added agent removed in Settings while asleep), the
   tab stays "waking" and later Enters do nothing.
3. A lane's box, `/compact` and a login retry start an asleep tab without the holder check.
4. `/new` with a held change, on an agent whose `/new` restarts, starts with the old settings, then restarts again.
5. The agent's own processes are read once. A helper the agent starts lazily later (an on-demand MCP or language
   server) keeps the tab awake forever. Needs your check (item 7).
6. A folder change on a never-messaged Native tab while asleep resumes the empty session opened in the old folder.

## On-screen check (yours)

1. A Claude tab: finish a turn, change the model and effort: nothing restarts, the box shows the picks; send: the
   reply comes from the new model.
2. Leave a tab 5 minutes: it reads Idle and its process is gone (`ps`); send: it starts on the same conversation and
   answers.
3. A tab with a background shell running: it doesn't go Idle until the shell ends, plus 5 minutes.
4. Idle, then resume the same session in Terminal, then send from the tab: it says where the session is open and
   keeps your text.
5. A Native Codex tab and an opencode tab: same as 1 and 2.
6. A Codex tab whose turn started a dev server (`npm run dev`) that keeps running: it doesn't go Idle while the
   server runs.
7. A Claude tab that used an MCP tool, then left 5 minutes: does it go Idle? If it stays awake, an MCP server
   started on first use is why (deferred minor 5).

## Chore after M11ba: the review's six minors (2026-12-07)

Your words: "fix the deferred minors as a chore". All six are fixed, each with a check that failed first:

1. **Enter twice while waking.** When the check says yes, the first message goes, then only what you added after
   it. Without the second Enter, the box works as before: cleared if unchanged, an edit kept whole (R13). Scene
   `agent-idle-wake`; test `a_second_enter_keeps_only_what_was_added`.
2. **A wake whose agent is gone** (an added agent removed in Settings). Your message now gets the "Couldn't check …"
   notice and your text stays; before, nothing happened and later Enters did nothing either. Scene
   `agent-idle-gone`.
3. **Every start goes through the check.** A lane's box, `/compact` and a login retry on an Idle tab wait for the
   same check as your message, then go. Scene `agent-idle-wake` (`/compact`).
4. **`/new` with a held pick** starts the new conversation with it, and nothing is left to restart it again. Scene
   `agent-idle-new`.
5. **Helpers the agent starts later** (an MCP server started on first use) no longer keep a tab awake forever. Test
   `a_helper_the_agent_starts_later_lets_it_sleep`.
6. **A never-messaged tab wakes like a restart:** on the conversation it was opened on, never the empty session
   its first start made. A folder picked meanwhile gets a new session there. Test
   `a_never_messaged_tab_wakes_on_a_new_conversation`.

The process rule moved into `src/agent_idle_procs.rs`, and the scenes are in `src/ui_shots/agent_idle_wake.rs`. App
3351 tests; clippy at master's counts. The scenes using the changed files: 441 of 443 pass. `agent-tab-wide` fails on
screen width, as on master. `agent-tab-runs` failed on item 1's first version and passes since (ruling 1 below).

**Rulings I made** (cost if wrong):

1. The box is trimmed, and what you added sent, only when Enter was pressed again. An edit with no second Enter
   stays whole, as R13 says for classic view. Cost: an edited box still holds the first text, and Enter later sends
   it again.
2. An agent's own helper is a process directly under it, in its process group, that isn't a shell, with everything
   under it. On this machine Claude's MCP servers sit in its group, and its tool commands run under `zsh -c` in a
   group of their own. Cost: an agent that runs a tool's command directly (no shell) would have that command treated
   as its own helper, so the tab could sleep and end it.
3. A never-messaged tab wakes on the conversation it was opened on. This reverses M11ba's ruling that Native agents
   resume their empty session: they now open a new one, the same as a restart. Cost: one more empty session in
   Gemini's chat folder per such wake.
4. The removed-agent case uses the existing "Couldn't check whether … still runs this conversation elsewhere — send
   again to retry" notice. Cost: sending again won't help there, so the words mislead a little.
5. `/new` with a held pick leaves no "Switched to" row: the chat is new.
6. Built on branch `chore-after-m11ba` in the M11ba worktree, then fast-forwarded onto master. The main checkout had
   another session's uncommitted `src/ui_shots/harness.rs` change that broke every scene, and I left it untouched.

**On-screen check (yours), added:**

8. On an Idle tab: send, type more and press Enter again before it answers. Both go once, and nothing is repeated.
9. On an Idle tab: `/compact`. The agent starts, then compacts.
10. Item 7 again: a Claude tab that used an MCP tool goes Idle after 5 minutes.

## Chore after M11ba: the screenshot run's memory (2026-12-07)

Your words: "can you tell me how when I run the full screenshot run, takes my memory very high" → "yes, do it as a
chore".

- **What it was.** Every shot opened an off-screen window that never went away. Each of the 8 shards grew to 2.3–4.6
  GB in two minutes (about 27 GB on a 24 GB Mac), almost all of it Metal surfaces (IOSurface 2.8 GB in one shard,
  with 215 windows alive after 215 shots). Three things kept them:
  - GPUI only queues a dropped window's `close` on the main queue, and the runner never turned the run loop.
  - Nothing drained an autorelease pool, so each window collected ~1,500 retains.
  - A GPUI cycle: the view holds the window state, whose AccessKit adapter holds the content view, which holds the
    view (`MacWindow::drop` never drops the adapter). The same cycle is in GPUI for any window the app closes.
- **The fix** (`src/ui_shots/teardown.rs`, the runner only; the app is unchanged). Before an app drops, its windows
  are closed: the view taken out of the content view (the cycle broken), the close animation off, the run loop
  turned until AppKit has closed them (at most 1 s). A pool around each shot and each scene frees them. Every shot's
  app is a `ShotApp`, so this happens on a failed check too; `agent-tab-cached-current`'s own app is wrapped in one.
  The terminals are still hung up before anything closes (closing first made a shot's teardown 8× slower).
- **Checked.** The runner's startup check now fails if a shot leaves its window or views alive (it failed before the
  fix, and fails again with the cycle break taken out). The full run: 438 passed, 2 failed, every shard finished;
  each shard stayed under ~850 MB and free memory at 63–70% throughout.
- **Not from this chore** (both fail on master the same way): `agent-tab-wide` (a screen at least 1600 pt wide) and
  the slide checks in `sidebar-button` and `title-bar` ("still partly in"; they time a slide by the wall clock and
  fail 2 runs in 3 on this machine now). The ui-shots unit test `every_scene_source_is_a_real_file` fails on master
  too (`payoff-1-working` names `src/agent_permission.rs`, which no longer exists). 448 shots "look different" from
  their references, master included; references not rewritten.

On-screen check:

11. Run `scripts/ui-shots.sh` with Activity Monitor open: no `fuxx` shard past about 1 GB, and the fan stays quiet
   (Docker Desktop's VM still holds about 20 GB of its own).

## Chore after M11ba: a scene source that wasn't a file (2026-12-08)

Your words: "fix the every_scene_source_is_a_real_file test as a chore".

- The four `payoff-*` scenes (Chore 40) listed `src/agent_permission.rs` among their sources; no such file has ever
  existed. Their permission card is `src/agent_permission_card.rs` (the `agent-permission` scenes list the same), so
  they now name it, and `--changed` runs them when the card changes. The ui-shots unit tests pass again (50); the
  payoff scenes pass.

No on-screen check: nothing the app shows changed.

## Chore after M11ba: the slide scenes no longer flake (2026-12-08)

Your words: "fix the sidebar-button and title-bar flakes as a chore".

- **Why they failed.** `sidebar-button-sliding` and `title-bar-sliding` set a hide slide 60 ms into its 160 ms run on
  the real clock, and the frame is drawn from the clock at draw time. "Still partly in" at x 30 needs at least 12.5 %
  shown, which ends 80 ms in, so the window had to be opened and drawn within 20 ms of the build. Idle it took about
  20 ms (passed); with every core busy 35 ms or more, and the check failed 4 runs in 4.
- **The fix** (scenes only): `slide_held_at` (harness) gives a slide showing exactly what a real one shows that far
  in, starting a minute ahead, which `Instant::elapsed` reads as 0, so it holds still however long the shot takes.
  Both scenes use it. Under the same full load they now pass 8 runs in 8.
- **References** for the two scenes rewritten (`--update-refs`, these scenes only): the held slide is exactly 60 ms
  in, where the old references caught it wherever the clock had got to; a few of their other shots had drifted too.
  Both scenes now compare "same" (8 and 30).
- **Left as it is:** `right-sidebar` still sets its slide on the real clock (20 ms back), but its checks hold from a
  few points to most of the sidebar shown; it hasn't failed.
- **Then the right sidebar's too** (your words "fix the right-sidebar slide too"): `card-slide` (`window.rs`), the
  right sidebar sliding in, now holds its slide 20 ms in (`slide_held_at(true, 20 ms)`, about a third shown) instead
  of the real clock. Its hairline lands at 852.5 every run, under full load too (3 runs in 3). Its two references
  rewritten (`--update-refs`, this scene); they compare "same".

No on-screen check: nothing the app shows changed.

## Chore after M11ba: the turn box and the Done card (2026-12-08)

Your words: "make this has a max height and make it scroll it if the content is more than the height" (an opened
"Worked for … · 12 steps" turn) and "this should be at the end of the chat's final output, not floating like this"
(the "✓ Done · 9:02 | ⧉ 2 changed | ○ checks" row over the box). Your picks: 320 pt, "A with virtualized list
inside", only the Done state moves, "a card like your example". Plan:
`docs/superpowers/plans/2026-12-08-turn-box-and-done-card.md`.

- **The turn box** (`agent_turn_box.rs`): an opened turn's steps sit in one box under its line, as tall as they are
  up to 320 pt, then it scrolls. The box is its own list (only the rows in sight are built). The wheel over it scrolls
  the box while it can move; at its top or bottom the chat scrolls on. GPUI's lists never stop a wheel event and the
  chat's hears it first, so the box takes it in the capture phase. Its height is its rows' as laid out at its width
  (GPUI's own sizing measured them unwrapped, so a short turn with long messages scrolled: the review's finding 1).
- **The Done card** (`agent_done_card.rs`): when a turn this tab watched ends, the row over the box goes and the
  turn ends with a card in the chat: "✓ Done · 9:02 · 4 files changed +6 −4 · checks passed", a row per file
  changed in the project (a click opens its diff, ⌥-click the file) and **Review** (the right sidebar opens on
  Changes; fuxx has no view of several diffs). No file changed: the header line alone. It stays when you send the
  next message; the live "Cultivating…" row still shows over the box while the agent works. `/clear` and a rewind
  forget the cards of what they cut (the review's finding 3); a turn that ends on folded calls keeps its card
  (finding 2). A restored conversation's turns get none (no ledger).
- **Scenes:** `agent-done-card`, `agent-done-card-run`, `agent-turn-box`, `agent-turn-box-short` (new);
  `agent-ledger-done` checks the card; `agent-ledger-popover`, `-files`, `-checks` open the popover from a turn
  still at work (after Done there is no row to open it from); `agent-chat-latest-prompt` checks the chat's top
  (the chat now grows at its bottom when the turn's row goes). Every scene of a changed source: 444 passed,
  `agent-tab-wide` fails as on master (a screen at least 1600 pt wide).
- **Review** (fresh reviewer, the most capable model): no critical; findings 1–3 fixed test first, 4 (these docs)
  done. Left as minors: the cards' element ids repeat (a press on one card released on another), two splice sites
  (a plan card's, an ask's) that don't reach the box, a jump back from a lane lands beside the box, a press just
  outside the box can select its clipped text, the folder tab's Done mark now shows after a turn, git facts that
  come after your next message miss the earlier card.

On-screen check:

12. Open a long "Worked for" turn: its steps in a box about 320 pt tall; scroll inside it, then past its end the
    chat moves on. A short turn's box is as tall as its steps.
13. Let a turn that changed files finish: no Done row over the box; the card under the last reply lists the files
    with +/−; a file opens its diff, Review opens the right sidebar on Changes; send the next message and the card
    stays.

## Chore after M11ba: PR #2's launch plan, the parts that fit (2026-12-08)

Your words: "review PR #2, directly do what it told based on the explanation and add if I have somethings missing";
your picks: the license files, the README fixes, an accurate `llms.txt`, and "do them except moving to fuxx-dev".
The PR's plan was written for another kind of project (a TUI, on crates.io, with Linux builds), so it was checked
against fuxx first:

- **Done:** `LICENSE-MIT` and `LICENSE-APACHE` (as fuxx-completes has them), `license = "MIT OR Apache-2.0"` in the
  three crates; the README at 0.14.0 (it said 0.13.1), a "fuxx family" section linking fuxx-completes and the landing
  page, a License section; a root `llms.txt` that says what fuxx really is; `STRUCTURE.md` lists the new files;
  launch post drafts for Show HN, r/rust and r/commandline in [[56 - Launch Posts]].
- **Not done, why:** crates.io (GPUI is a git dependency, which crates.io refuses; and fuxx is a .app, not a
  `cargo install` tool); Linux builds (out of scope: macOS only, [[12 - Scope]]); Homebrew (M13 in the roadmap, not
  now); the repo's description and topics (already there, 12 topics); moving to fuxx-dev (your call: not now). The
  three awesome lists: awesome-cli-apps is archived, awesome-rust asks for 50+ stars, awesome-tuis lists only apps
  that run inside a terminal; no PR opened. Three lists that do fit are named in note 56.
- PR #2 itself stays open as it is (you didn't pick rewriting it).

No on-screen check: nothing the app shows changed.

## Chore after M11ba: the turn box's and the Done card's small issues (2026-12-08)

Your words: "about the small issues?" Four of the review's minors from "the turn box and the Done card", each
with a scene that failed first:

- **Two cards, one click state:** every card's file rows and Review had the same ids, so GPUI kept one press for
  all of them and the second card's files never opened. The card's id now holds the message it answers
  (`agent-done-card-pair`).
- **The folder tab's Done mark:** it showed again after a turn (the Done line that hid it went into the card). It
  hides while Main's view shows the latest turn's card (`agent-done-card`).
- **A press under the box:** a press just below the box landed on a row the box cuts off and selected its text.
  Each piece of chat text now keeps its part on screen; a press lands only there, a drag still reaches the nearest
  (`agent-turn-box-clip`).
- **Two splice sites:** a plan card's, an ask's and a permission's row laid out again now go through
  `Pane::relayout`, so a card inside an opened box resizes the box too. One shared `relayout_item` replaced the
  two copies. No scene for this one (a pure routing change; the plan, ask, question and permission scenes pass).

Left as minors: a jump back from a lane lands beside the box; git facts that come after your next message miss
the earlier card. App 3354, ui-shots tests 50, the scenes of the changed sources (done, turn, ledger, chat, plan,
question, permission, select) all pass. The scenes are in the new `ui_shots/agent_turn_clicks.rs`.

On-screen check:

14. Two finished turns that changed files: a file on the first card and one on the second each open their diff;
    after a turn the folder tab shows no Done mark while its card does.

## Chore after M11ba: festive snow (2026-12-08)

Your words: "the snow falls down on the floating panel chat box but in the background and the pile of snow is at the
bottom of the panel"; "the whole chat pane and make sure its easy to remove"; "go with 2" (a separate snow layer);
"pause the animation when fuxx is not active". Design: `docs/superpowers/specs/2026-12-08-festive-snow-design.md`;
plan: `Plans/Chore Plan - Festive Snow.md`.

- **What it is.** From Dec 1 to Jan 6, snow falls behind every agent tab's chat (behind the messages and the box,
  never over them) and piles into a soft bank along the bottom that grows for a minute, then holds. Flakes are
  near-white on a dark page, pale grey-blue on a light one. All quads, no paths (`src/festive/`).
- **Off switches.** Settings → Appearance → **Festive** (on by default; `festive = off` in the config file), and in
  code one line: `festive::ON = false` takes it out entirely.
- **When it stops.** It moves only while it can be seen: the window in front, the tab shown, Animations on, in
  season. Switch to another app and it stops; come back and it carries on from where it was, no jump. With
  Animations off it shows a still scene (the bank full).
- **Cost (measured, `scripts/bench/run.py` `cpu_snow`, an agent tab in front, 5 runs each interleaved, medians):**
  at 30 fps 8.60 % against 4.79 % off — 3.81 points, over the 3-point limit; you chose 20 fps: **7.21 % against
  4.52 % — 2.69 points.** Nothing while fuxx isn't in front.
- **Your look check on the bench window** ("the pile doesn't look good, the snow make it smaller in size"): the bank
  was a row of small see-through circles whose overlaps drew grey rings; it's now opaque wide low humps that roll
  gently and fade out before the rounded corners; flakes are smaller (radius 1–2.2 pt, was 1.5–3.5).
- **The review** (one whole-branch review): the cached agent tab wasn't told when the snow starts or stops (the
  season's first and last midnight; the Festive switch worked only through the composer's observer). Fixed: the
  workspace remembers it and tells the shown agent tabs when it flips. Five minors left as they are: after ~28 h of
  shown time the flakes step 0.5 px; flakes jump while a pane is resized; a doc comment says only the snow view
  re-renders (the workspace's frame does too, cheaply); a never-reset flag if the window were gone; "Festive" shown
  twice in Settings (group and row).
- **Screenshots:** two new scenes, `agent-festive-snow` (both themes) and `agent-festive-off`; every agent scene
  passes as before (218) but `agent-tab-wide`, which asks for a 1600 pt window on this 1512 pt screen (not this
  chore).

### On-screen check (yours)

1. Snow falls behind an agent chat, never over text or the box.
2. The bank sits along the bottom behind the box and stops growing after a minute.
3. Switching to another app stops it; coming back resumes it without a jump.
4. A hidden tab's snow stops (another tab in front of it in the pane).
5. Settings → Appearance → Festive off removes it at once, and the page colour is right.
6. A light theme's flakes show.
7. Animations off shows a still snowy scene.

## Chore after M11ba: a slower, shared snow drift and the right sidebar's toggle in its strip (2026-12-08)

Your words: "make the pile of snow slowly to fill up? right now its too fast, and when I move to other tab, it reset to
20%. make the maximum a little bit less"; "when right bar shows, the toggle icon move there, when collapsed, its move
back to the original place". You approved the plan ("cool!").

- **The drift.** Each agent tab had its own drift clock, so a tab not looked at yet started from nothing and raced to
  ~20 % in 4 s: the "reset". Now one drift for the whole app (`festive::drift_height`, `snow::DriftStart`), timed
  from the first time snow showed this run, so every tab shows the same level. It rises **evenly over 30 minutes**
  (was an ease-out over 60 s) to **22 pt** (was 28: the gap under the agent box is 20, so the tallest humps only just
  tuck under it). My calls: wall time, so it keeps growing while fuxx is in the background ("it kept snowing"); it
  starts from nothing on each launch; flakes stay per tab; Animations off and the screenshots show it full.
- **The toggle.** While the right sidebar is open and drawn, its toggle sits lit at the right end of the sidebar's
  top strip, and no pane's bar has it (`BarPlace::top_right`, `bar_places(.., right_sidebar_drawn, ..)`); closed, it
  is back on the top-right pane's bar after the splits. My call: a window too narrow to draw an open sidebar keeps
  the toggle on the pane bar, so it can still be clicked.
- **Tests:** `drift_grows_then_holds` (22 pt, 30 min, even), `the_drift_starts_once`,
  `each_bar_knows_its_place_in_the_window` (no pane has the toggle while the sidebar is drawn). The `right-sidebar`
  scene now checks the toggle lit in the strip and none on the pane bars while open, and that a click on it closes
  the sidebar; `right-panels` and `right-panel-comfortable` sample the strip's empty part left of the toggle.
  App 3373 tests (the two `ssh_control` socket tests need a short `$TMPDIR`; they pass with `/tmp/`). Screenshots:
  448 of 451 scenes pass; the 3 failures were the two above (fixed, they pass) and `agent-tab-wide`, which fails the
  same on master (a 1600 pt window on this screen, as before).

### On-screen check (yours)

1. The drift grows slowly (barely visible after a minute, half at 15 min) and stops just under the agent box.
2. Switching agent tabs shows the same drift height in each.
3. Open the right sidebar: the toggle sits at the strip's right end, lit; the pane bar ends with Split Down.
4. Close it with that toggle (or ⌥⌘\): the toggle is back on the top-right pane's bar.

## Chore after M11ba: one-line step titles and a 420 pt tooltip (2026-12-08)

Your words: "fix offside as well" (a step row whose title ran over the rows below it) and "make maxwidth on
tooltip so it doesnt fill up entire screen width".

- **The cause.** Claude's ACP adapter titles a Bash call with its whole command; a heredoc's lines came through as
  they were, and a row's title (`.truncate()`, one line by design) drew every line, spilling down over its
  neighbours. Fixed where the title is made: `Activity::title` and `running_title` give one line (line breaks and
  tabs become a space), so the rows, the ledger and the column tips all get it.
- **The tooltip.** Every tooltip is the one `Tip` box, laid out by GPUI at its least width (why it never wrapped).
  It now measures its text: one line while it fits in **420 pt**, else wrapped at 420 (`TIP_MAX`, `tip_wraps`).
  Seen in a one-off picture of a long tip (removed after).
- **A flaky check fixed.** The previous chore's `right-sidebar` click on the strip's toggle failed about 3 runs in 5
  under the parallel run: the sidebar was still sliding in (106 ms of its slide) so the toggle wasn't in its place.
  The scene now waits out the slide, as it already did before its pane-icon click: 4 of 4 runs pass.
- **Tests:** `a_title_is_one_line`, `a_long_tip_wraps_at_its_max`. App 3375 tests; the 33 scenes these files touch pass.

### On-screen check (yours)

1. A step whose command spans lines (a heredoc) shows on one row, cut with "…", not over the rows below.
2. A long tooltip wraps at about 420 pt; short ones stay one line.

## Chore after M11ba: a command under Claude's CLI keeps the tab awake (2026-12-08)

Your question: "why didn't fuxx keep watching it? why it stopped?" (a release watcher I left running in the
background was lost when this tab fell asleep); then "yes go ahead".

- **The bug.** Task 0 measured Claude in its stream mode, where a tool's shell sits right under the agent. Through
  the ACP adapter the tree is `fuxx → node claude-agent-acp → claude (the CLI) → zsh -c …`: the CLI, directly under
  the agent, in its group and no shell, counted as the agent's own helper (as an MCP server does), with *everything*
  under it, so no tool command ever kept the tab awake. Five quiet minutes after my last reply the tab slept, ending
  the agent while the watcher ran; the watcher (its own process group) finished alone, and its result never reached
  the conversation.
- **The fix.** A helper's subtree stops at a shell (`closure_to_shells`): what runs in a shell is a turn's, even under
  a helper. The MCP servers (in the agent's group, no shell, seen in this tab's real tree) stay the agent's own.
- **Tests:** `a_command_under_claudes_cli_keeps_it_awake` (this tab's tree: the CLI, two MCP servers, a `zsh -c`
  running `gh`), red before the fix. App 3376 tests; screenshots 450 of 451 (`agent-tab-wide`, as before).

### On-screen check (yours)

1. In a Claude tab, have it start a long background command (e.g. a `sleep 600` in the background), wait over 5
   minutes: the tab stays Working/Done, not Idle, until the command ends.

## Chore after M11ba: fold motion, the Done card accordion, swipe latching, a bigger Files tree (2026-12-08)

Your words: the turn's expand/collapse "doesn't push any scroll to view it in the box also no transition"; the Done
card "should be accordion as well with good transition and divider line … the padding is also too much"; a swipe in
the turn box "supposed to be stop scrolling when I hit bottom/top"; "for the Done card by default folded"; "make the
file tree on the right bar slighly bigger"; "cool, build all as chores". Design
`docs/superpowers/specs/2026-12-08-fold-motion-design.md`; plan `docs/superpowers/plans/2026-12-08-fold-motion.md`
(5 tasks, built in the session, one whole-branch review and its fix pass).

- **Motion.** A turn box and a Done card open over 200 ms (eased out, fading in) and fold over 160 ms; a click
  mid-motion turns it back from where it is; instant with Animations off. Only that one chat row is laid out again
  per frame (`src/agent_unfold.rs` pure, `src/agent_unfolds.rs` in the tab).
- **Into view.** While a turn box or a card opens, the chat follows its bottom into view, never past its line or
  its header (a card's row starts at the reply above it, so its header's painted top is the limit).
- **The Done card.** Folded by default (every card): its header with a chevron opens or folds it; Review stays its
  own button. Opened: a full-width hairline, then the files; header 8 pt top/bottom and 10 pt at the sides, the list
  4 pt, rows 22 pt. `/clear` or a rewind forgets the opened marks with the cards.
- **Swipe latching.** One wheel gesture per chat: the box under the pointer takes a swipe at its first move (a touch
  that doesn't move decides nothing) and keeps it to its end, stopping dead at its top or bottom, momentum included;
  the next swipe there scrolls the chat; a swipe that started on the chat stays the chat's, even when it carries a
  box under the pointer. New gesture: a trackpad touch, or 300 ms with no wheel event (a mouse wheel).
- **The Files tree.** Rows 26 pt (was 24), names 13 (12), icons 14 (12), the indent guides down the bigger icons'
  middle; Changes and Activity keep their sizes.
- **The review** (opus, whole branch): 1 Critical (opening an older card jumped the chat: a splice reset the scroll's
  place in the top row — now remeasured), 3 Important (a card's reveal stopped at its reply's top; an off-screen box
  could take a chat swipe over; a still touch decided the owner) and one minor raised to Important (open marks kept
  after `/clear`): all fixed, each with a test that failed first. Deferred minors: a new step mid-open shows one frame
  at 320 × shown; a motion can outlive `/clear` while the chat is empty (harmless); two stale comments about the
  Files tab sharing the Git tab's sizes.
- **Tests:** app 3388; new scenes `agent-turn-reveal` and `agent-done-card-open` (each checked to fail without the
  code it covers); screenshots 452 of 453 (`agent-tab-wide`, the screen-width one, as before).

### On-screen check (yours)

1. Open and fold a "Worked for" turn: it grows and shrinks smoothly; opened near the chat's bottom it comes into view.
2. A Done card starts folded; its header opens it with the hairline and the files; Review opens Changes and leaves it.
3. In an opened turn box, one long swipe stops at its end; the next swipe scrolls the chat.
4. A swipe on the chat that carries an opened box under the pointer keeps scrolling the chat.
5. The right sidebar's Files tree reads slightly bigger; Changes looks as before.

## Chore after M11ba: PR #3's funding plan, Payhip only (2026-12-08)

Your words: "let's discuss about PR #3", "update the PR docs and add deferred + explanation to that we are not
doing", "help me setup payhip", "can we skip github sponsor?", "you go!". PR #3's plan was written for the v1 CLI
wrapper, so it was rewritten for the app first (on its branch), then merged:

- **Done:** `docs/FUNDING_AND_SIGNING_PLAN.md` (now / deferred / not doing, each with its reason); your Payhip
  listing, https://payhip.com/b/k5GcZ (pay what you want, $3 minimum, a thank-you note as the file, a goal line you
  update by hand); `.github/FUNDING.yml` (the repo's Sponsor button → Payhip); a "Support fuxx" section in the
  README under Install; Funding in [[12 - Scope]]; the M12 line in [[40 - Roadmap]] says the fund pays for it
  (start at about $105 raised).
- **Not done, why:** GitHub Sponsors (your call: Payhip is enough; one line in `FUNDING.yml` if wanted later); a
  `fuxx sponsor` command (written for the v1 CLI; fuxx is a GUI app); crates.io / `cargo install` (GPUI is a git
  dependency, which crates.io refuses, and a bare binary has no `fuxx.app`); a homebrew-core formula (GUI apps go in
  casks; M13 after signing); SignPath (Windows only, out of scope); an in-app Support link (needs its own Scope
  change). `FUNDING.yml` for fuxx-completes: not done here (that repo, if you want it).

No on-screen check: nothing the app shows changed. Check on GitHub: the repo's **Sponsor** button opens the Payhip
page.

## Chore after M11ba: the tips are a plain "buy me a coffee" (2026-12-09)

Your words: "can we change the purpose of the funding to only just Buy me a coffee to keep upgrading fuxx or
something like that?". The Payhip tips no longer pay for the Apple Developer Program; they keep fuxx improving, with
no goal. Changed: the README's "Support fuxx" section, the `FUNDING.yml` comment, `STRUCTURE.md`, the funding plan
(purpose, "now" steps, the deferred signing row, the checklist), Funding in [[12 - Scope]], and the M12 line in
[[40 - Roadmap]] (M12 starts when you decide, not at about $105 raised). Your side: the Payhip listing's title,
description and thank-you file (new text given in the chat).

Then, your words: "make the support fuxx section stands out? add coffee image if possible": the README's
"Support fuxx" is a centered block between dividers (heading ☕, two lines, a fine print), with a coffee-cup button
drawn for fuxx (`assets/badges/buy-me-a-coffee.svg`: dark with the neon-green edge, a steaming cup; original art,
not Buy Me a Coffee's logo) linking to Payhip, and a ☕ "buy me a coffee" badge in the top badge row.

Then the README's version (badge and text) to 0.14.3 (it said 0.14.0), and the landing site (fuxx-landing, its own
repo) caught up with 0.14.1–0.14.3: the Done card in "Shows its work", festive snow as a grid card, a coffee link.

No on-screen check: nothing the app shows changed. Check on GitHub: the README's coffee button and badge.

## Chore after M11ba: a turn the agent starts by itself folds on its own (2026-12-11)

Your report (a screenshot of a Claude tab, "the response is showing inside working, is it a bug?"), then "fix the bug
as a chore and directly push to master". A finished answer sat inside the "Working for 7m 51s · 2 steps" fold, and
only a later short message was shown under it.

- **Cause:** the turn fold (chore 52, `agent_turns`) started a turn only at your message. Claude also starts turns by
  itself: a background task's report coming in, or its notice. With no message of yours in between, those turns
  joined the one before, and the fold kept only the last answer shown, so the earlier answer folded away.
- **Fix:** when the agent says a turn ended (`TurnDone`), Main's last words since your latest message are marked
  (`Item::Agent::ends_turn`, kept on the item so a rewind, fork or cancel moves it along). The fold reads them as
  `Kind::Answer`: when the agent goes on after one by itself (not after your message), what follows is a turn of its
  own, with its own fold line. The Done card is unchanged (one per message of yours, at its end).
- **My calls (check them):** a turn the agent starts by itself has no clock, so its line reads "Worked · 1 step" (only
  your turns are timed); a turn with no words of its own (stopped mid-tool) marks nothing; history restored from
  before this fix folds as it did.
- **Tests:** `agent_turns` (a self-started turn folds on its own; an answer before your message or at the end starts
  nothing) and `agent_conversation` (a turn end marks Main's last words, never a subagent's, never twice). Both fail
  with the fix off. New scene `agent-turn-self-started` (your turn, a self-started turn with a step, a plain answer:
  all three answers shown); it fails with the fix off the way your screenshot did.
- **Gate:** `cargo test --workspace` passes except `ssh_control`'s two socket tests, which fail only under this
  session's long `$TMPDIR` (socket path over `SUN_LEN`) and pass with `TMPDIR=/tmp/`; both clippy runs add no warning
  (28 old ones from the current toolchain in other files); fmt, file sizes, `cargo deny check bans` ok; the turn scenes
  (`agent-turn*`, `agent-done-card*`) pass.

### On-screen check (yours)

1. In a Claude tab, ask for something that starts a background agent (or a background shell) and ends its turn
   before the report comes. When the report arrives and Claude answers it, your turn's answer stays shown, and the
   new turn gets its own "Worked · N steps" line with its answer under it.

## Chore after M11ba: a command not written yet says so, not "Terminal" (2026-12-11)

Your report (a screenshot: a running call "execute · Terminal", its command `$ Terminal`, "Cultivating… · Terminal"),
then "yess fix it as a chore and push".

- **Cause:** Claude's ACP adapter announces a command before the model has written it: `tool_call` with
  `rawInput: {}` and the title "Terminal" (recorded in `acp-claude-tools.jsonl`, lines 15–16), then a
  `tool_call_update` with the command as its title once it's written. fuxx took the placeholder for the command; for
  a long command (a script being written) it stood for seconds.
- **Fix:** `fuxx_acp::ToolCall::input_pending`: the call came with an empty `rawInput` and no input since. While it's
  set, a command's row reads "Writing the command…" with no `$ …` block (`providers/acp/tools.rs::summary`, `detail`);
  the update that brings the command (its title only) draws the command at once (a command's words changing redraws
  its detail; a diff still redraws only when its content changes). Keyed on "no input yet", not on the word
  "Terminal", so any ACP agent that announces early reads the same; Gemini (no `rawInput`) and agy (input at once)
  are unchanged. opencode's "bash" title with `{"cwd"}` is not this case and is left as it is.
- **Tests:** `fuxx-acp` `a_call_announced_before_its_input_says_so`, app `a_command_not_written_yet_says_so` (both
  failed before the fix); the Claude and agy fixture snapshots gain the field (Claude's early calls `true`).
- **Gate:** tests pass but `ssh_control`'s socket test (this session's long `$TMPDIR`, as before); clippy adds no
  warning; fmt, sizes, bans ok; the scenes reading the changed files pass except `agent-tab-wide` and
  `link-opens-split`, which fail the same on master without this change (not looked into here).

**Live output while a command runs (your second ask): not possible for Claude's commands.** Claude's SDK (0.3.333)
reports a running command only as a progress beat with `elapsed_time_seconds`, no output; the adapter (0.114.0)
sends a command's output once, with its result, on both paths. Only background shells stream: the adapter sends
their output as `terminal_output_delta` to a client that declares `_meta.terminal_output_delta`; fuxx doesn't
declare it today. Not built: it's a feature of its own (your call).

### On-screen check (yours)

1. In a Claude tab on the ACP path, ask for a long command (a script): while Claude writes it, its row reads
   "Writing the command…" with no `$ Terminal`; once written, the row shows the command.

## Chore after M11ba: the chat view uses fuxx's own prompt (2026-12-11)

Your report (a screenshot of a shell tab's composer: the first typed row stops short with a gap on its right, "sometimes
the 'timer' shows up"), then "do it as a chore", widened after the cause check ("okay, but still do it as a chore").
Design: `docs/superpowers/specs/2026-12-11-chat-view-right-prompt-design.md`; plan beside it in `plans/`.

- **Cause (checked with a real zsh and your `~/.zshrc`):** the gap is your powerlevel10k **left** prompt. The composer
  hides that prompt's cells on the first row and draws its own `❯` (2 columns) instead, while the rows under it show
  every cell, so the first row is short by the left prompt's width less 2. The timer is p10k's right prompt, cut off
  by a guess (`card_view::crop`) that sometimes misses.
- **Fix:** with the chat view on (`shell-cards`, with `command-blocks`), fuxx tells the new zsh (`FUXX_ZSH_CARDS=1`,
  read and unset by fuxx's `.zshenv`), and `fuxx-integration.zsh` sets the prompt to `❯ ` with no right prompt at every
  prompt (`_fuxx_own_prompt`, from `_fuxx_precmd` and the line-init hook, so a theme rebuilding its prompt later still
  gives way). powerlevel10k is unloaded in that shell once, with its own `powerlevel10k_plugin_unload`. Your files are
  never touched; other terminals and fuxx with `shell-cards` off keep your theme. A zsh you start by hand in the tab
  gets no flag and draws your theme (the composer's crop still handles it, so `card_view.rs` is unchanged).
- **My calls (check them):**
  - p10k is unloaded only once its instant prompt is finished (at the line-init hook on the first prompt). Unloaded
    earlier, p10k deletes the instant prompt it saved, which your other terminals share.
  - With the chat view on, fuxx no longer sets `POWERLEVEL9K_TERM_SHELL_INTEGRATION`. p10k is unloaded anyway, and
    that setting is part of p10k's config signature: with it set, p10k throws its saved instant prompt away whenever
    you switch between fuxx and another terminal (likely what happened before this chore too).
  - Switching `shell-cards` applies to new tabs; a tab open while you turn it off shows `❯ ` until you open a new one.
  - Checked against your real config: the first row runs to the edge, and `~/.cache/p10k-instant-prompt-*.zsh`
    survives a chat-view start. (My first check, before the instant-prompt fix, deleted that file; a plain start
    wrote it again.)
- **Tests:** `env_for_cards`; `own_prompt_with_cards`, `p10k_is_unloaded_once_with_cards` (once, not while the instant
  prompt is up, and a p10k without the unload function); real zsh `a_theme_that_rebuilds_its_prompt_still_gets_fuxxs`,
  `the_cards_flag_is_not_passed_on`; real p10k (ignored, `FUXX_TEST_P10K`) `real_p10k_gives_way_to_fuxxs_prompt`: a
  one-line `❯ ` prompt, blocks working, and the saved instant prompt kept. It fails with the flag off, and fails with
  the instant-prompt guard removed.
- **Review (one fresh reviewer, whole change):** no critical findings. Fixed: the line-init hook read `RPROMPT`
  unguarded and failed under your `nounset` with no right prompt (`line_init_with_your_nounset`); `❯` counted as
  three columns in the C locale (fuxx.app opened from the Finder, your files set no `LANG`), now `%{❯%G%}`
  (`own_prompt_is_two_columns_in_the_c_locale`). Both tests failed first. **Known limitation:** themes that redraw their prompt
  asynchronously (pure, spaceship: a callback after the prompt is up) can put theirs back until the next prompt; it
  was already broken in the composer before this chore, and the line-init hook covers themes that rebuild in precmd.
- **Gate:** `TMPDIR=/tmp/ cargo test --workspace --no-fail-fast` 3576 passed (`ssh_control`'s socket tests fail only
  under this session's long `$TMPDIR`, as before); both clippy runs add no warning; fmt, sizes, `cargo deny check bans`
  ok; ui-shots `--changed` 454 scenes ok except `agent-tab-wide` and `link-opens-split`, the two that fail on master
  too (previous chore).

### On-screen check (yours)

1. Open a new shell tab (chat view on): the composer reads `❯` and your typing; type past the end of a row: the
   first row reaches the box's right edge like the rows under it, and no time or `✔` shows on the right.
2. Run a few commands: the cards and the composer work as before (completion, ⌃R, autosuggestions).
3. Open Ghostty or Terminal: your powerlevel10k prompt is unchanged, both sides, and starts as fast as before.
4. Settings → turn the chat view off, open a new tab: your powerlevel10k prompt is back in fuxx.

## Chores after M11ba: the Done card waits for subagents and counts a script's files (2026-12-11)

Your question on a screenshot of a Done card ("3 files changed +163"): does it appear only when everything is done
(cultivating and orchestrating), with every file Main and the subagents changed in the round? Then "go ahead make it as
chores". Reading the code, neither held:

1. **It came when Main stopped.** The card was taken when Main's own status was Done (`note_done_card`,
   `self.status()`), so a background subagent still running ("Orchestrating…") didn't hold it back. Now it waits for
   Done as the tab shows it (`shown_status()`: no subagent live). New scene `agent-done-card-waits` (Main done with
   a subagent running: no card; the subagent ends: the card); it fails with the fix off.
2. **It counted only the agents' own edit calls.** Main's ledger already covers every subagent's calls, but the
   header and the card's rows kept only files changed by edit/write calls and the shell commands fuxx reads as edits
   (`sed -i`, `>`, `tee`, `cp`, `mv`, `rm`). Files a script touched (`python3 - <<EOF …`, the round in your picture:
   11 files, 3 counted) were left out. Now a script's file counts when git says it changed, with git's +/−
   (`FileRow::counts_as_changed`, one rule for the header, the card's rows and the status row's popover); a file a
   script only named (git: unchanged) stays a "script" row, uncounted. Tests:
   `files_a_script_changed_count_with_gits_counts`, `a_row_counts_as_changed_by_the_turn_or_a_script_git_saw_change`,
   and `the_picture_groups_src_once` now counts the script's file (3, was 2). They failed first.

- **My calls (check them):** the card's time ("Done · 23:42") is still Main's turn, not until the last subagent ends
  (changing the turn clock touches the "Worked for" line too); a file a script changed and the round then committed
  reads unchanged to git, so it isn't counted (as before for those); files changed by programs fuxx can't read
  (a formatter, a build) aren't counted.
- **Gate:** `TMPDIR=/tmp/ cargo test --workspace --no-fail-fast` 3578 passed; both clippy runs add no warning; fmt,
  sizes, bans ok; ui-shots `--changed` 16 scenes ok (all `agent-done-card*` among them).

### On-screen check (yours)

1. Ask Claude for something that starts a background subagent and ends its own turn first: no Done card while
   "Orchestrating…" shows; it comes when the subagent ends.
2. A round where the agent edits files with a script (a `python3` heredoc): the card's "N files changed" counts them,
   and its rows list them with +/−.


## Chores after M11ba: a subagent's steps in its lane, tracks that fit their card, a command's own words, the stray dots (2026-12-11)

Your report (a screenshot of a Claude tab on the ACP path): while Main ran a foreground subagent that ran ~44 Bash
commands, Main showed "Working for 3m 51s · 2 steps" and under it an activity card "44 actions · 0 files · 3:45 ·
+20 earlier" whose Commands track ran past the card's edge; the "Ran" tooltip ran to the window's edge; a glyph
showed under the card; the status line read "Cultivating… · G=~/.gemini/antigravity; f=$G/conversations/…".

1. **A subagent's steps showed in Main.** Not the order of the link (checked with a new recording of
   `claude-agent-acp` 0.114.0, `acp-claude-subagent.jsonl`: the task message still comes before the child's calls,
   and every child call already reached the app with its lane as its parent). The cause was in the app: Main hid a
   step only when a call named like its lane was there (`agent_chat::rows_of`, `ViewCache::sync`), as Claude's Task
   row is in the stream path. Over ACP the Agent call that starts a subagent never reaches fuxx and the lane is the
   child's session, so no such call ever came and every subagent step stayed in Main as well as in its lane (agy over
   ACP the same, by the code; the tests use Claude's recordings). Now a lane can say no call stands for it (`LaneControls::without_call`, set by the ACP
   adapter at its start and at each resume), and `Conversation::steps_leave_main` is the one rule. Main still shows
   the subagent's running command on its status line, as before (Main's ledger covers its subagents' calls).
2. **The Commands track ran past the card.** A step showed its latest 24 calls whatever the card's width; in a chat
   column just wide enough for tracks (about 560–700 pt) they ran out of the card and squeezed the summary to
   nothing. The card's body is now measured as it lays out, and it shows the latest columns that fit beside the
   label and an 80 pt summary, in steps of six, at most 24 (`tracks::fit_columns`); "+N earlier" holds the rest.
3. **The "Ran" tooltip was too wide.** A column's tooltip is the call's words, and over ACP those were Claude's whole
   command, so a long script wrapped at the 420 pt most. Fixed with 4: it reads the call's description now.
4. **The status line read a raw shell line.** Over ACP a command's activity took the call's title (the whole
   command). A written command now takes its input's description when it has one, and fuxx's short readable form
   of the command otherwise (`read_command`, as the stream providers do), so the rows, the status line and the
   column tips read "List transcript 43" instead of `G=~/…`.
5. **The glyph under the card: not reproduced.** The new scene draws the same turn (two folded steps, 44 commands,
   the last running) at 640 and 1100 pt and nothing shows under the card, before the tracks fix or after (Claude's
   stream events, not ACP's). It was likely part
   of 1 (the subagent's other rows drawn in Main) but I couldn't show it; please look for it again.

6. **The four stray dots (the same screenshot): not a bug, it's the festive snow.** Dec 1 to Jan 6 snow falls behind
   every agent chat (the chore of 2026-12-08, on by default; your config has no `festive` line). Its flakes are
   round quads of radius 1–2.2 pt, near-white on a dark page at 45–90 % (`festive/snow.rs`: `RADIUS`, `ALPHA`,
   `flake_rgb`), anywhere in the chat's pane, behind the rows: one shows through the space between "The" and
   "docs", others in the empty gaps by the fold line and over the box. The `agent-festive-snow` scene draws exactly
   such dots. The box's sweep can't make them: its stamps (`stroke_stamps::paint` from `agent_box::paint_sweep`)
   lie only along the box's rim, plus the glow at the head on the rim, and it runs one lap (1.26 s) after a send.
   Nothing changed. Settings → Appearance → Festive off (or `festive = off`) removes it; fewer or none while the
   agent works would be a change to that chore's plan (your call).
7. **One time format: "3m 51s" (your word, 2026-12-11: "fix #9 and go with 3m 51s").** The same screenshot read
   "3m 51s" (the turn's header), "3:45" (the activity card) and "0:00" (the status line). Every chat clock but the
   header's went through `agent_lanes::clock` ("3:51"); it now returns the header's own words
   (`command_name::ran_label`): "3m 51s", "1m 2s", "45s", "0s", "1h 2m". One change reaches the status line, the
   card's header and its column tips, a subagent's row, pill, divider and closing bar, the shells tab, popover and
   banner, and the Done card. Test `elapsed_stops_when_the_lane_ends` failed first ("3:51" for "3m 51s"); 13 tests
   and 3 lane scenes held the old form and now hold the new one. The status line's 0:00 (a call that had just
   started, or a clock that didn't turn) wasn't looked into. Gate: tests 3586 passed, 0 failed; clippy 28 / 32
   warnings, as before; fmt, sizes, bans ok; ui-shots `--changed HEAD` 31 passed.
- **My calls (check them):** the summary's 80 pt and the steps of six are mine; with every column shown ("+N
  earlier" clicked) the card scrolls sideways as before. A command over ACP without a description reads as fuxx's
  short form ("Ran ls -la $f"), the same words a Claude command gets on the stream path.
- **Tests:** `subagent_rows` (the new recording and the older one through a Claude ACP tab: the child's calls are
  its lane's rows and none of Main's; a resumed lane too), `command_words` (a command reads as its description,
  else fuxx's short form; one not written yet still says so), `the_columns_shown_fit_the_card`,
  `a_step_shows_its_latest_columns_or_all`; the view cache's random-edit test now also starts lanes no call stands
  for. They failed first (Main drew both child calls; the raw line; the missing fit). New scene
  `agent-tracks-commands-fit` (at 640 pt the latest column now ends inside the card; before, it ended 40 pt past its
  edge; at 1100 pt the latest 24 as before; the tooltip names the call by its description).
- **Gate:** `TMPDIR=/tmp/ cargo test --workspace --no-fail-fast` 3586 passed, 0 failed; both clippy runs add no
  warning; fmt, sizes, bans ok; ui-shots `--changed master` 455 scenes ok, `agent-tab-wide` failed (the box-centring
  check, one of the two this note records failing on master too).

### On-screen check (yours)

1. In a Claude tab on the ACP path, ask for one foreground subagent that runs a few commands: Main shows no card of
   the subagent's commands; they're in the subagent's view (its pill), and Main's status line names the running one
   by its description.
2. A step with many commands in a narrow window (just wide enough for tracks): every icon stays inside the card, the
   summary reads, "+N earlier" counts the rest.
3. Hover a column of such a step: the tooltip is one short line (the call's description), not a whole script.
4. Look under such a card for the stray glyph you saw; tell me if it's still there (with Festive off, so a
   snowflake can't pass for it).
5. Turn Settings → Appearance → Festive off: the four stray dots go (they were snowflakes).
6. While an agent works and after it's done: the turn's header, the activity card, the status line, a subagent's row
   and the Done card all say times one way ("3m 51s", "45s"), none as "3:51".

## Chore after M11ba: one fold per message of yours, its first answer and last words shown (2026-12-12)

Your report (a screenshot of a Claude tab: "Worked for 12m 50s · 20 steps", then ten short lines each under its own
"Worked · 1 step"), "because our fix before, the chat is bloated with the outputs that should be inside the worked
accordion", then your pick of three: **"One fold, first + last shown"**.

- **Cause:** the chore "a turn the agent starts by itself folds on its own" (2026-12-11, v0.14.4) started a new turn
  after every answer the agent ended a turn with. Claude ends a turn each time it waits on background work ("still
  running, I'll go on when it reports"), so one message of yours became a run of one-step turns, each with its
  waiting line shown. fuxx can't tell a real answer from a waiting line: both are the words that ended a turn.
- **Fix:** a turn runs again from your message (or an answered plan) to your next. Folded, it keeps shown its last
  words (as before) and its **first** answer, when the agent went on by itself after it (`agent_turns::Turn::kept`);
  the answers between (the pauses) fold with the steps. Opened, the box draws every row as before, the kept answer
  among them. Your 2026-12-11 case stays fixed: that answer is the turn's first, so it stays shown.
- **My calls (check them):** an answer straight after your message, with no step before it, stays above the fold
  as today, and what the agent does by itself after it folds as a turn of its own ("Worked · N steps", no clock),
  its last words shown; the turn's line is timed again for the whole span ("Worked for 1h 12m"), as before v0.14.4.
- **Tests:** `pauses_fold_into_your_turn_with_its_first_answer_kept` and
  `an_answer_straight_after_your_message_stays_above_the_fold` (`agent_turns`) replace
  `a_turn_the_agent_starts_itself_folds_on_its_own`; both failed first. Scene `agent-turn-self-started` now checks
  your turn's answer and the last words shown, the pause's words and the steps folded, one line for both steps.
- **Gate:** see the Progress Log entry. ui-shots `--changed HEAD`: 95 passed; `agent-rewind` and
  `agent-chat-latest-prompt` "look different" by the same amount on master without this change.

### On-screen check (yours)

1. In a Claude tab, ask for something that waits on a background task or agent more than once (a test run in the
   background, then a review). After it's done: one "Worked for …" line for your message, Claude's first answer and
   its last words under it, and no "Worked · 1 step" lines between.
2. Open the line: every step and every waiting line is in the box, in order.

## Chore after M11ba: no "Finished" banners for old runs when fuxx opens again (2026-12-12)

Your report: "I exited fuxx and when I reopen it, I get so many notifications from fuxx on older agent runs" (the
banners read "— Finished").

- **Cause:** a restored agent tab on the ACP path (`claude+native`, `agy+native`) gets its history from the agent
  itself (`session/load`), gathered into one `Event::History` when the session starts. That batch went through
  `on_events` as news (`live: true`), so the tab went Idle → Done as a live change and the M4 rule told it: no
  Working before it, so no "worked" time and no `QUIET_UNDER` cut, one banner per restored tab (all but the one you
  look at). A stream tab reads its history itself and already said it with `live: false`; the replay path didn't.
  The fuxx log shows no terminal status change at that start, so it was the agent tabs only.
- **Fix:** `agent_tab::news(events)`: a batch that carries a `History` is not news; `on_events` tells its status
  with `live: false` (no banner, no 🔔 entry, no pop, no Activity entry), as a stream tab's history.
- **The second gap (your "should we close the gaps?"):** a question agy asked without waiting on it stays open in
  its history (only you close it), so a restored agy tab said "agy asked a question" again: `AgentTabEvent::Question`
  had no `live`. It now carries `Status`'s `live`, and `notifier::tells_asked(new, live, looking)` tells only a new,
  live one. Checked, not changed: terminals (the fuxx log shows no status change while they come back) and a
  background shell's end (only a live agent says it; a replayed history never does).
- **Tests:** `a_replayed_history_is_not_news` (`agent_tab`) and `an_asked_question_is_told_only_as_news`
  (`notifier`), both failed first. No scene: the banner is the OS's.
- **Gate:** see the Progress Log entry.

### On-screen check (yours)

1. With a few Claude tabs open on the ACP path (some finished long ago), quit fuxx and open it again: no "Finished"
   banners and no new 🔔 entries for them; an agy tab with a question you left unanswered doesn't ask it again.
2. Send a message in one and look at another tab while it works: its "Finished" banner still comes.
