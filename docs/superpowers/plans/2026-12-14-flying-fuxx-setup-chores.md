# Flying fuxx setup chores Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Telegram's `/` menu for the phone commands in the paired group, `/clear` and `/compact` from the phone, a clearer pair-code hint, and a step-by-step setup guide.

**Architecture:** `fuxx-remote` owns the menu (one list beside `Phone`) and two `Bot` calls (`setMyCommands` /
`deleteMyCommands`, chat-scoped). The app calls them off the UI thread at pairing, at launch while paired, and at
Unpair; a failure is only logged. The copy changes live in `flying_fuxx/page.rs` and `flying_fuxx/guide.rs`.

**Tech Stack:** Rust, GPUI, `frankenstein =0.54.0` (`SetMyCommandsParams`, `DeleteMyCommandsParams`,
`BotCommand`, `BotCommandScope::Chat(BotCommandScopeChat)` — checked in the crate source).

**Spec:** `docs/superpowers/specs/2026-12-14-flying-fuxx-setup-chores-design.md`

## Global Constraints

- Built on master as an M11bh chore; no new crate; gate = `scripts/gate.sh`.
- Commands scoped to the paired group only (`BotCommandScope::Chat`), never the default scope.
- A menu failure never refuses pairing, never stops remote, never shows in Settings — `eprintln!("[fuxx] flying fuxx: …")` only.
- No "ACP" in any user-facing text.

## Review Focus

1. A command `parse` knows but the menu lacks (or the reverse) — the menu must list exactly the non-refused words; pinned in Task 1.
2. Telegram's rules for a `BotCommand`: the word 1–32 chars of `a-z`, `0-9`, `_`, no `/`; the description 1–256 chars — pinned in Task 1.
3. Setting the menu while offline at launch — logged, remote still starts (Task 2, by construction: spawned, result only logged).
4. Unpair while the menu call is still running — fire-and-forget, the chat id copied before `remote` is cleared (Task 2).
5. A code hint that still doesn't say where to type — the hint must name Telegram and the General topic; pinned in Task 4.
6. `/clear` or `/compact` in General, in a topic that isn't remote, or in a tab that can't do it now — the same "use it in a tab's topic" reply as `/status`, or "isn't available in this tab right now"; pinned in Task 2.

---

### Task 1: The menu and the two Bot calls (`fuxx-remote`)

**Files:**
- Modify: `crates/fuxx-remote/src/commands.rs` (add `MENU`), `crates/fuxx-remote/src/lib.rs` (export it)
- Modify: `crates/fuxx-remote/src/telegram/bot.rs` (add `set_commands`, `clear_commands`)
- Test: `crates/fuxx-remote/src/commands_tests.rs`, `crates/fuxx-remote/src/telegram/bot_tests.rs`

**Interfaces:**
- Produces: `pub const MENU: [(&str, &str); 9]` (word without `/`, description), exported from `fuxx_remote`;
  `Bot::set_commands(&self, chat: ChatId) -> Result<(), RemoteError>`;
  `Bot::clear_commands(&self, chat: ChatId) -> Result<(), RemoteError>`.

- [ ] **Step 1: Write the failing tests**

`commands_tests.rs`:
- `menu_lists_exactly_the_phone_commands`: every `MENU` word, as `/word`, parses to `Some(p)` with `p != Phone::Refused`;
  and for each of `status tasks subagents land list model mode clear compact`, the word is in `MENU`; `MENU.len() == 9`.
- `menu_follows_telegrams_rules`: each word is 1–32 chars of `[a-z0-9_]`; each description is 1–256 chars.

`bot_tests.rs`:
- `set_commands_scopes_the_menu_to_the_group`: `bot(Fake::default()).set_commands(CHAT)` is `Ok`; call 0 is
  `"setMyCommands"` with `params["scope"] == json!({"type":"chat","chat_id":CHAT.0})` and
  `params["commands"][0] == json!({"command":"status","description":MENU[0].1})`, `commands` length 9.
- `clear_commands_deletes_the_groups_menu`: call 0 is `"deleteMyCommands"` with the same `scope`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p fuxx-remote menu`
Expected: FAIL to compile (`MENU`, `set_commands`, `clear_commands` not found).

- [ ] **Step 3: Implement**

`MENU`, in this order and with this copy:
`status` "What this tab's agent is doing", `tasks` "The agent's task list", `subagents` "The agent's running
subagents", `model` "Show or switch the model", `mode` "Show or switch the mode", `land` "Stop sending this tab to the
phone", `list` "The tabs on the phone", `clear` "Clear the conversation and start fresh", `compact` "Compact the conversation"
(the last two are Task 2's; Task 1 lists them now and adds `Phone::Clear` / `Phone::Compact` to `parse` so the menu test holds — `requested` maps them to `Step::default()` until Task 2). Update `commands.rs`'s module doc to mention the menu.
`set_commands` / `clear_commands`: build `BotCommandScope::Chat(BotCommandScopeChat::builder().chat_id(chat.0).build())`
once (a private helper), then `api.set_my_commands` / `api.delete_my_commands`. Update `bot.rs`'s module doc line.

- [ ] **Step 4: Run them to verify they pass**

Run: `cargo test -p fuxx-remote`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/fuxx-remote/src/commands.rs crates/fuxx-remote/src/commands_tests.rs crates/fuxx-remote/src/lib.rs crates/fuxx-remote/src/telegram/bot.rs crates/fuxx-remote/src/telegram/bot_tests.rs
git commit -m "feat(remote): the phone commands as Telegram's / menu, scoped to the paired group"
```

### Task 2: `/clear` and `/compact` from the phone

**Files:**
- Modify: `crates/fuxx-remote/src/out.rs` (`ToTab::Run`, `PhoneRun`), `crates/fuxx-remote/src/replies.rs` (`requested`), `crates/fuxx-remote/src/lib.rs` (export `PhoneRun`)
- Modify: `crates/fuxx/src/flying_fuxx/tabs.rs` (apply `ToTab::Run`), `crates/fuxx/src/agent_tab/remote.rs` (`run_from_phone`)
- Test: `crates/fuxx-remote/src/replies_tests.rs` (or `remote_tests.rs`, wherever `/status` replies are tested), `crates/fuxx/src/flying_fuxx/tests.rs`

**Interfaces:**
- Consumes: `Phone::Clear`, `Phone::Compact` (Task 1).
- Produces: `pub enum PhoneRun { Clear, Compact }` and `ToTab::Run { tab: TabId, run: PhoneRun }` in `fuxx-remote`;
  `pub(crate) fn run_from_phone(&mut self, run: PhoneRun, cx: &mut Context<Self>) -> String` on the agent tab;
  `pub(crate) fn phone_run_line(run: PhoneRun, offered: bool) -> &'static str` beside it (pure, tested).

- [ ] **Step 1: Write the failing tests**
- core: `clear_and_compact_in_a_remote_topic_run_in_the_tab`: `/clear` in a remote tab's topic gives
  `to_tab == [ToTab::Run { tab, run: PhoneRun::Clear }]` and no `out`; the same for `/compact`.
- core: `clear_in_general_gets_the_same_reply_as_status`: `/clear` in General gives the `IN_GENERAL` reply.
- app: `phone_run_line_says_what_happens`: `(Clear, true)` → "Starting a fresh conversation.", `(Compact, true)` →
  "Compacting the conversation.", `(Clear, false)` → "/clear isn't available in this tab right now.", `(Compact, false)`
  → "/compact isn't available in this tab right now."

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p fuxx-remote clear` and `cargo test -p fuxx --bin fuxx phone_run_line`
Expected: FAIL to compile.

- [ ] **Step 3: Implement** — `requested`: `Phone::Clear` / `Phone::Compact` → `Step { to_tab: vec![ToTab::Run { tab, run }], ..Step::default() }`.
  `run_from_phone`: map to `Shared::Clear` / `Shared::Compact`; `offered = self.offered_now(cx).contains(&which)`;
  when offered, `self.run_shared(which, cx)`; return `phone_run_line(run, offered).into()`. `tabs.rs`: `ToTab::Run`
  like `ToTab::Choose` — `find(tab)`, `run_from_phone`, `tell(tab, &line)`.

- [ ] **Step 4: Run them to verify they pass**

Run: `cargo test -p fuxx-remote` and `cargo test -p fuxx --bin fuxx flying_fuxx`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/fuxx-remote/src/out.rs crates/fuxx-remote/src/replies.rs crates/fuxx-remote/src/lib.rs crates/fuxx-remote/src/replies_tests.rs crates/fuxx/src/flying_fuxx/tabs.rs crates/fuxx/src/agent_tab/remote.rs crates/fuxx/src/flying_fuxx/tests.rs
git commit -m "feat(flying-fuxx): /clear and /compact from the phone run the tab's own command"
```

### Task 3: The app sets and clears the menu (`flying_fuxx/host.rs`, `pairing.rs`)

**Files:**
- Modify: `crates/fuxx/src/flying_fuxx/host.rs` (`loaded`, `unpair`, a new `menu` helper)
- Modify: `crates/fuxx/src/flying_fuxx/pairing.rs` (`paired`)

**Interfaces:**
- Consumes: `Bot::set_commands`, `Bot::clear_commands` (Task 1).
- Produces: `pub(super) fn menu(cx: &mut App, chat: ChatId, on: bool)` in `host.rs`: takes `cx.global::<Flying>().bot`
  (returns if `None`), spawns on the background executor `bot.set_commands(chat)` when `on`, else
  `bot.clear_commands(chat)`, and `eprintln!("[fuxx] flying fuxx: the / menu: {e}")` on `Err`. Detached.

- [ ] **Step 1: Implement `menu`** and call it: in `loaded` right after `start_link(cx, bot, Some(pairing.chat))`
  (`on = true`); in `pairing::paired` after the state becomes `Paired` (`on = true`); in `unpair`, read the chat from
  `f.remote` **before** it is cleared, then call with `on = false`.

This is GPUI glue with no unit seam (the existing host tests cover pure helpers only); it is verified on the real
phone in Task 4.

- [ ] **Step 2: Gate**

Run: `scripts/gate.sh`
Expected: all green.

- [ ] **Step 3: Commit**

```bash
git add crates/fuxx/src/flying_fuxx/host.rs crates/fuxx/src/flying_fuxx/pairing.rs
git commit -m "feat(flying-fuxx): set the / menu at pairing and launch, clear it on Unpair"
```

### Task 4: The code hint, the guide, the docs, the real check

**Files:**
- Modify: `crates/fuxx/src/flying_fuxx/page.rs` (the `Pairing` line), `crates/fuxx/src/flying_fuxx/guide.rs` (`GUIDE`)
- Test: `crates/fuxx/src/flying_fuxx/tests.rs`
- Docs: `docs/01-Overview/12 - Scope.md` (Flying fuxx entry), `docs/04-Development/107 - Milestone 11bh - Flying fuxx.md`
  (a chores section), `docs/06-Progress-Log/60 - Progress Log.md`

**Interfaces:**
- Produces: `pub(super) fn pair_hint(code: &str) -> String` in `page.rs`; `pub(super) const GUIDE` in `guide.rs`
  (visibility only, for the test).

- [ ] **Step 1: Write the failing tests** in `tests.rs`:
- `pair_hint_says_where_to_send_the_code`: `pair_hint("FLY-0421") ==
  "In Telegram, send FLY-0421 as a message in your group's General topic. The code works for 10 minutes."`
- `guide_says_where_the_code_goes_and_how_to_see_the_commands`: `GUIDE` contains `"General topic"`,
  `"send that code as a message"` and `"type / to see the commands"`.

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p fuxx --bin fuxx flying_fuxx::tests`
Expected: FAIL to compile.

- [ ] **Step 3: Implement** `pair_hint` (used by the `Pairing` arm) and the new `GUIDE`, exactly:

```text
1. In Telegram, open @BotFather, send /newbot and follow its steps. Copy the token it gives you.
2. In Telegram, make a new group with your bot as the only other member.
3. In the group's settings, turn Topics on.
4. In the group's members, make your bot an admin with Manage topics.
5. Here in fuxx, choose Paste token. Settings shows your bot's name.
6. Choose Pair. fuxx shows a code like FLY-1234.
7. In Telegram, open the group's General topic and send that code as a message. Settings switches to Paired, and the bot says so in the group.
8. In any agent tab, type /flying-fuxx: that tab gets its own topic. Type /flying-fuxx again (or /land on the phone) to turn it off.

Your phone gets each turn's final answer and the agent's questions; you can type to the agent there. In a topic, type / to see the commands: /status, /tasks, /subagents, /model, /mode, /clear, /compact, /land and /list. While a tab is remote, fuxx keeps the Mac from idle-sleeping (closing the lid still sleeps it). The token stays in your Keychain, and nothing goes through a fuxx server.
```

- [ ] **Step 4: Run the tests, then the gate**

Run: `cargo test -p fuxx --bin fuxx flying_fuxx` then `scripts/gate.sh`
Expected: PASS, all green.

- [ ] **Step 5: Screenshots** — `scripts/ui-shots.sh preferences-remote` (the only scene on this page; it shows the
  Paired state, so it should be unchanged). Expected: passes.

- [ ] **Step 6: Docs** — Scope's Flying fuxx entry gains "Telegram's `/` menu lists the phone commands in the paired
  group; `/clear` and `/compact` work from the phone (chore 2026-12-14)" and its "every other `/` command refused"
  stays true for the rest; note 107 gets a "Chores (2026-12-14)" section (the three changes, the debugging finding:
  pairing failed because the code wasn't sent in the group); a Progress Log entry.

- [ ] **Step 7: Commit**

```bash
git add crates/fuxx/src/flying_fuxx/page.rs crates/fuxx/src/flying_fuxx/guide.rs crates/fuxx/src/flying_fuxx/tests.rs "docs/01-Overview/12 - Scope.md" "docs/04-Development/107 - Milestone 11bh - Flying fuxx.md" "docs/06-Progress-Log/60 - Progress Log.md" docs/superpowers/specs/2026-12-14-flying-fuxx-setup-chores-design.md docs/superpowers/plans/2026-12-14-flying-fuxx-setup-chores.md
git commit -m "feat(flying-fuxx): a code hint and a guide that say where the code goes; docs"
```

- [ ] **Step 8: Real check (the user)** — with the new build: Settings → Remote shows the new hint while pairing;
  the guide reads as above; in the paired group, typing `/` in a topic shows the nine commands; `/compact` and `/clear`
  in a remote tab's topic compact / start fresh at the Mac and the tab stays remote; Unpair removes the menu.
