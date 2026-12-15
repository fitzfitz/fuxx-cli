# M11bh — Flying fuxx (agent tabs from Telegram) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** away from the Mac, each agent tab you turned remote with `/flying-fuxx` is its own topic in your private
Telegram group: you type there as in its agent box; its final outputs, errors and decisions come to you; `/status`
`/tasks` `/subagents` `/model` `/mode` `/land` `/list` answer on request.

**Architecture:** a GPUI-free crate `fuxx-remote` holds the chat-agnostic core (sans-IO: pairing, tab ↔ topic,
what to post, what an incoming message or tap means, staleness, first answer wins) and a Telegram adapter
(`frankenstein` types + its `trait-sync` `TelegramApi` implemented on `/usr/bin/curl` with the token on curl's stdin)
plus the Keychain (`/usr/bin/security`). The app's `flying_fuxx` feature runs two threads (long poll, ordered
sender), feeds the core from the Workspace's existing per-tab choke points, and adds `/flying-fuxx`, the ✈ marks and
Settings → Remote. Six tasks; the last is the real-Telegram check and the docs.

**Tech Stack:** Rust 2024 (workspace crates, `serde`, `serde_json`, `thiserror`; `proptest`, `insta`), new crate
**`frankenstein` 0.54.0** (`default-features = false, features = ["trait-sync"]`: types + the blocking trait only; its
required deps are `bon`, `macro_rules_attribute`, `paste`, `serde`, `serde_with`, `thiserror` — no HTTP client, no
tokio; checked on crates.io and Context7 2026-12-14), GPUI (pinned rev, untouched), `/usr/bin/curl`,
`/usr/bin/security`, `/usr/bin/caffeinate`.

**Spec:** `docs/superpowers/specs/2026-12-10-flying-fuxx-design.md` (approved 2026-12-10). **Built, merged and released
in v0.16.0 (2026-12-14).** Checked against master
after M11bj (2026-12-14): it still fits. Terminal Agentic and Native tabs are the same `AgentTab` with the same
`Conversation` and `AgentTabEvent`s, so one path serves both.

## Global Constraints

- Only **you** (the paired Telegram user) in **the one paired group** reach fuxx; everything else is ignored silently.
- The group must be a forum (Topics on): pairing refuses otherwise and says why. The bot must be an admin with
  **Manage topics** (that also lets it see plain messages); pairing checks it and says so if not.
- Pair code `FLY-` + 4 digits, valid 10 minutes, one use, shown in Settings → Remote.
- Every tab is remote **off** by default and after every restart; remote is never turned on from the phone; plain
  terminal sessions, lanes' own boxes, the browser and files are never part of it.
- Sent by itself, only: the turn's **final output** (> 3500 characters → a `.md` file with the first 300 as caption),
  a turn ending in an **error** or unexpected stop (sent as its final output, saying so), **permission** questions
  with [Allow] [Deny] only, the agent's **questions** (options as buttons), a **finished plan** as a `.md` file with
  [Approve] [Keep planning]. No tool steps, progress or streaming. Formatted (Telegram HTML; was plain text only, no `parse_mode`, until the
  2026-12-15 chore, note 107), and a typing sign while the tab works.
- On request in a topic: `/status`, `/tasks`, `/subagents`, `/land`, `/model [x]`, `/mode [x]`; in General: `/list`.
  Every other `/` word is refused: "Do this at the Mac." A trailing `@botname` is ignored.
- A message is **dropped with a reply** when its Telegram `date` is > **600 s** before it arrives; every update that
  waited while fuxx wasn't running is dropped at start (`deleteWebhook` with `drop_pending_updates`). Taps carry no
  date: a tap in the first batch after a **poll gap > 120 s** (the Mac slept or was offline) is dropped with a reply.
- First answer wins: a card answered on one side shows how on the other and stops taking taps.
- Topic name `✈ {tab title} · {agent}`, capped to Telegram's 128 characters; renamed with the tab.
- Lifecycle texts (exact): off → `✈ landed: remote off` then close; tab closed → `✕ tab closed` then close; quit →
  `fuxx quit: remote off` then close (blocking, ≤ 3 s total; what misses is closed at next start); crash → nothing,
  closed at next start from `~/Library/Application Support/fuxx/flying-topics.json`.
- The bot token: Keychain only (service `fuxx.flying-fuxx`, account `telegram`); never in argv, a file, a log or
  `Debug` output. curl gets it in its config on stdin (`-K -`); `security` gets it in `-i` mode on stdin.
- While any tab is remote, `caffeinate -i -w <fuxx pid>` runs (lid close still sleeps); stopped when none is.
- No `tokio`/`reqwest`/`ureq`; network calls never on the UI thread. One new crate: `frankenstein`.
- Architecture rules (note 50): `fuxx-remote` `[lints] workspace = true`, `version.workspace = true`, one door
  (`lib.rs`), newtype ids, `thiserror`, sibling `tests.rs`, `//!` headers, files ≤ 400 lines (cap 800), no `gpui`
  (`deny.toml`). Processes only through `fuxx_base::proc`, time only from `fuxx_base::clock`, home only from
  `fuxx_base::paths::home`, test scratch from `fuxx_base::test_temp::dir` (source scans fail the gate otherwise).
- Existing files grow ≤ 50 net lines each (`agent_tab/mod.rs`, `workspace_agent.rs`, `preferences.rs`,
  `tab_bar.rs`, `sidebar.rs`, `workspace.rs` especially): new logic goes in new files.
- No "ACP" user-facing. Example names in tests: `api-refactor`, `/Users/me/fuxx-cli`, made-up ids.
- Per-task gate `scripts/gate.sh`; no screenshot scenes per task; stage by name; branch `m11bh-flying-fuxx`.
- **Edge cases (added 2026-12-14, your "yes add all of them"):**
  1. *Only you can read it:* pairing refuses a group whose member count (`getChatMemberCount`) isn't 2 (you + the
     bot): "Anyone in this group could read your agents. Use a group with only you and the bot." Someone joining
     later (a `new_chat_members` message or a `chat_member` update) → every tab lands, the topics get `✈ landed:
     someone joined this group`, Settings shows `Trouble`, and pairing must be redone.
  2. *Other groups:* the bot added to any other chat (`my_chat_member`) leaves it at once (`leaveChat`), no reply.
  3. *A topic you closed or deleted in Telegram:* a post refused as closed → `ReopenTopic` and post again; as gone
     (thread not found) → `MakeTopic` (a new topic for the tab) and post again; never more than once per post.
  4. *Token or rights gone:* 401 (token revoked), 403 / kicked / not admin, or 400 with `migrate_to_chat_id` →
     polling stops, every tab lands (no posts — they'd fail), Settings shows why (`Trouble`); no retry loop.
  5. *The bot used elsewhere:* 409 from `getUpdates` → polling stops, Settings: "Another program is reading this
     bot's messages (fuxx on another Mac?). Stop it, then Pair again." No fighting over it.
  6. *A wrong Mac clock:* staleness is judged on Telegram's clock: each reply's HTTP `Date` header (curl
     `-w '%header{date}'`) gives `offset = server − local`; "now" in the 600 s rule is `local + offset`.
  7. *Not text:* a photo, file, voice note, sticker etc. → reply "Only text for now — send it as a message.";
     an edited message (`edited_message`) → "Edits aren't sent to the agent — send it again."
  8. *`/clear` or `/new` at the Mac:* the tab's conversation id changes → its topic gets `— new conversation —`.
  9. *Fast renames:* queued `RenameTopic`s for one topic collapse to the last one in the sender's queue.
- Calls made for this plan (beyond the spec's "left to the builder"): crate name `fuxx-remote` (Discord in M11bi
  is a second adapter beside `telegram/`); the token is set with a **Paste token** button (reads the clipboard,
  never shown — `NameInput` has no masked mode); `/flying-fuxx` is offered in every agent tab's main box, and
  before pairing it opens Settings → Remote; the sidebar ✈ marks a workspace with any remote tab (rows are per
  workspace); a question with several parts is one card per part, multi-select parts toggle ☑ and send on [Done];
  phone text goes through the box's own order (a waiting plan takes it as the Keep-planning note, a waiting
  permission as Deny with that reason — as at the Mac); `/model x` matches id or label, case-insensitive, unique
  prefix; poll `getUpdates` `timeout=25`, curl `--max-time 35`, back-off 1 → 60 s doubling; 429 waits
  `retry_after`.

## Review Focus

1. **The Mac slept with a permission card open; a tap queued for hours arrives on wake** — it must not answer.
   Task 1 test `taps_after_a_poll_gap_are_dropped`.
2. **Mac and phone answer the same permission at once** — one answer applies; the other side only shows it. Task 2
   test `a_tap_on_a_settled_card_only_says_how`; Task 5 test `answer_from_phone_checks_the_ask_id`.
3. **Someone else in the group, or another group the bot was added to, types or taps** — ignored, no reply. Task 1
   test `strangers_and_other_chats_are_ignored`.
4. **A pasted token with a trailing newline or spaces; a curl or `security` failure** — trimmed and checked; the
   token never in argv, logs or `Debug`. Task 3 tests `token_is_trimmed_and_checked`, `the_token_never_reaches_argv`,
   `token_debug_is_redacted`.
5. **The tab closes (or lands) while its topic is still being created** — queued posts dropped, the topic closed
   once its id arrives. Task 2 test `a_tab_closed_before_its_topic_exists`.

---

### Task 1: `fuxx-remote` core — pairing, topics, incoming

**Files:**
- Create: `crates/fuxx-remote/Cargo.toml` (copy `crates/fuxx-ping/Cargo.toml`; deps `fuxx-base`, `fuxx-wire`,
  `serde`, `serde_json`, `thiserror`; dev `insta`, `proptest`), `src/lib.rs`, `src/ids.rs`, `src/error.rs`,
  `src/pairing.rs`, `src/incoming.rs`, `src/remote.rs`, `src/commands.rs`, `src/view.rs` (the `TabView` types
  listed under Task 2, defined here since `Look` returns them), sibling `*_tests.rs`.
- Modify: root `Cargo.toml` `[workspace.dependencies]` (`fuxx-remote = { path = "crates/fuxx-remote" }`).

**Interfaces:**
- Produces (`fuxx_remote::…`):
  - ids: `ChatId(pub i64)`, `UserId(pub u64)`, `TopicId(pub i32)`, `MessageId(pub i32)`, `CardId(pub u32)`; tabs are
    `fuxx_base::ids::TabId`.
  - `RemoteError` (`thiserror`): `TopicsOff`, `NotAdmin`, `NotAlone`, `BadToken`, `Offline`, `TokenRevoked`
    (401), `Kicked` (403 / not admin), `Moved(ChatId)` (`migrate_to_chat_id`), `Conflict` (409), `TopicClosed`,
    `TopicGone`, `Api { code: u16, about: String }`, `Keychain(String)`.
  - `PairCode` (`fn new(random: [u8; 2], now: u64) -> PairCode`, `fn text(&self) -> String` = `FLY-NNNN`, valid
    600 s); `Pairing { chat: ChatId, user: UserId }` (serde).
  - `Incoming { chat: ChatId, user: UserId, topic: Option<TopicId>, date: u64, chat_is_forum: bool, kind: Kind }`,
    `Kind::{Text(String), Tap { tap: String, card: CardId, choice: u8 }, NotText, Edited, Joined, AddedElsewhere}`;
    callback data is `"{card}:{choice}"`. `now` passed to `incoming` is already Telegram's clock (local + offset).
  - `Remote::trouble(&mut self) -> Vec<Out>` (every tab off, no posts; used for edge cases 1 and 4) and
    `Remote::someone_joined(&mut self) -> Vec<Out>` (edge case 1: the landed post then close, for every tab).
  - `Remote` (the state machine), `Out`, `ToTab`, `Place`, `Button`, and the `view.rs` types (Task 2 adds the push
    side): `Remote::new(pairing: Pairing) -> Remote`; `fn tab_on(&mut self, tab: TabId, title: &str, agent: &str) ->
    Vec<Out>`; `fn tab_off(&mut self, tab) -> Vec<Out>`; `fn tab_renamed(&mut self, tab, title, agent) -> Vec<Out>`;
    `fn tab_closed(&mut self, tab) -> Vec<Out>`; `fn topic_made(&mut self, tab, topic: TopicId) -> Vec<Out>`;
    `fn quit(&mut self) -> Vec<Out>`; `fn open_topics(&self) -> Vec<TopicId>`; `fn remote_tabs(&self) -> Vec<TabId>`;
    `fn incoming(&mut self, msg: Incoming, now: u64, gap: bool, look: &impl Look) -> Step`, where
    `Step { out: Vec<Out>, to_tab: Vec<ToTab> }` and `trait Look { fn view(&self, tab: TabId) -> Option<TabView>; }`.
  - `Out::{MakeTopic { tab, name }, RenameTopic { topic, name }, CloseTopic { topic }, ReopenTopic { topic },
    Post { to: Place, text: String, file: Option<(String, String)>, buttons: Vec<Vec<Button>>, card: Option<CardId>
    }, EditCard { card, text, buttons }, Ack { tap: String, text: Option<String> }}`; `Place::{General,
    Topic(TopicId)}`; `Button::{Tap { label, card, choice: u8 }, Link { label, url }}`.
  - `ToTab::{Send { tab, text }, Answer { tab, id: String, answer: PhoneAnswer }, AnswerQuestion { tab, id: String,
    answers: Vec<(Vec<String>, Option<String>)> }, Choose { tab, pick: Pick }, Land { tab }}`;
    `PhoneAnswer::{Allow, Deny, Approve, KeepPlanning(String)}`; `Pick::{Model(String), Mode(String)}`.
  - `commands::parse(text: &str) -> Option<Phone>`: `Phone::{Status, Tasks, Subagents, Land, List, Model(Option<
    String>), Mode(Option<String>), Refused}` (strips `@botname`; `None` = not a `/` command).
- Consumes: `fuxx_base::ids::TabId`, `fuxx_wire::Status`.

- [x] **Step 1: Write the failing tests** (`remote_tests.rs`, `pairing_tests.rs`, `commands_tests.rs`):
  - `pair_code_reads_fly_and_four_digits` (`PairCode::new([0x12, 0x34], 0).text()` matches `^FLY-\d{4}$`),
    `pair_code_expires_after_ten_minutes`, `pairing_needs_a_forum` (`Err(TopicsOff)` when `!chat_is_forum`),
    `pairing_binds_the_sender_and_the_group`.
  - `tab_on_makes_a_topic_named_after_the_tab` (`MakeTopic { name: "✈ api-refactor · claude" }`),
    `topic_names_are_capped_at_128_chars`, `off_then_on_reopens_the_same_topic` (`[Post "✈ landed: remote off",
    CloseTopic]` then `[ReopenTopic]`, no second `MakeTopic`), `closing_a_tab_posts_and_closes`
    (`"✕ tab closed"`), `quit_closes_every_open_topic` (`"fuxx quit: remote off"`), `rename_renames_the_topic`.
  - `strangers_and_other_chats_are_ignored` (other user or other chat → empty `Step`, no reply),
    `text_in_a_topic_goes_to_its_tab` (`ToTab::Send`), `text_in_a_landed_topic_is_refused`,
    `a_message_over_ten_minutes_late_is_dropped_with_a_reply` (`date = now − 601`), `taps_after_a_poll_gap_are_dropped`
    (`gap = true` → `Ack` with a reply, no `ToTab`), `land_turns_remote_off` (`/land` → `ToTab::Land` + the landed
    lifecycle), `other_slash_words_are_refused` (`/new`, `/clear`, `/compact`, `/effort`, `/usage`, `/plan`,
    `/frobnicate` → `"Do this at the Mac."`), `bot_suffix_is_ignored` (`/status@my_bot`), `list_in_general_links_each_tab`
    (`Button::Link` to `https://t.me/c/{chat without -100}/{topic}`).
  - Edge cases: `someone_joining_lands_every_tab` (`Joined` → `"✈ landed: someone joined this group"` + close per
    tab, `remote_tabs()` empty), `trouble_lands_every_tab_without_posting`, `photos_and_stickers_get_a_text_only_reply`
    (`NotText`), `edits_are_not_sent` (`Edited` → the edit reply, no `ToTab`), `added_elsewhere_is_left_silently`
    (`AddedElsewhere` from another chat → no reply; the app leaves it).
- [x] **Step 2: Run** `cargo test -p fuxx-remote` → FAIL (crate items missing).
- [x] **Step 3: Implement** the interfaces above. `Remote` keeps `tab → TabRemote { topic: Option<TopicId>, on,
  queued: Vec<Out> }` (posts for a tab whose topic doesn't exist yet wait in `queued` and go out from `topic_made`),
  and `topic → tab` for routing. `/status` `/tasks` `/subagents` `/model` `/mode` answers come from Task 2's
  formatting; in this task they return an empty reply stub that Task 2 fills.
- [x] **Step 4: Run** `cargo test -p fuxx-remote` → PASS.
- [x] **Step 5: Gate and commit** — `scripts/gate.sh`; `git commit -m "M11bh Task 1: fuxx-remote core — pairing,
  topics, incoming"`.

### Task 2: `fuxx-remote` pushes — final output, decisions, answers on request

**Files:**
- Create: `src/push.rs`, `src/cards.rs`, `src/replies.rs` under `crates/fuxx-remote/` (+ `*_tests.rs`,
  `insta` snapshots for the reply texts).
- Modify: `src/remote.rs` (wire `observe`/`turn_ended`/taps/replies in), `src/lib.rs`.

**Interfaces:**
- Produces (the view types live in `view.rs`, made in Task 1):
  - `TabView { title: String, agent: String, conversation: String, status: fuxx_wire::Status, for_secs: u64, step: Option<String>, ask:
    Option<OpenAsk>, settled: Vec<Settled>, todos: Vec<(String, Tick)>, lanes_header: Option<String>, lanes:
    Vec<String>, models: Vec<Choice>, model_now: Option<String>, modes: Vec<Choice>, mode_now: Option<String> }`;
    `Tick::{Done, Active, Pending}`; `Choice { id: String, label: String }`; `Settled { id: String, word: String }`
    (`"Allowed"`, `"Denied"`, `"Approved"`, `"Answered"`, `"Expired"`, `"Withdrawn"`).
  - `OpenAsk::{Permission { id, what: String, detail: Option<String> }, Question { id, parts: Vec<Part> }, Plan {
    id, title: String, markdown: String }}`; `Part { text: String, options: Vec<String>, multi: bool }`.
  - `TurnEnd { text: Option<String>, error: Option<String> }`.
  - `Remote::turn_ended(&mut self, tab, end: TurnEnd) -> Vec<Out>`; `Remote::observe(&mut self, tab, view:
    &TabView) -> Vec<Out>` (diffs the open ask against the last one sent: a new one → a card; one gone → its card
    edited to `Answered at the Mac: {word}` with no buttons); `Remote::posted(&mut self, card: CardId, message:
    MessageId)`; `Remote::card_message(&self, card) -> Option<MessageId>`; `Remote::told(&mut self, tab, text:
    String) -> Vec<Out>` (a plain reply in the tab's topic, for the app's own answers such as a model switch);
    `Remote::post_failed(&mut self, out: Out, why: TopicState) -> Vec<Out>`, `TopicState::{Closed, Gone}` (edge
    case 3; an `Out` carries a `retried: bool` so it is resent once at most).
- Consumes: Task 1's `Remote`, `Out`, `ToTab`, `Look`.

- [x] **Step 1: Write the failing tests:**
  - `final_output_is_posted_in_the_topic`, `long_final_output_goes_as_a_file` (3501 chars → `file:
    Some(("output.md", …))`, caption = first 300 chars + `…`), `a_turn_with_no_words_posts_nothing`,
    `an_error_turn_says_so` (`"⚠ The turn ended with an error: …"`).
  - `a_permission_becomes_allow_deny` (buttons exactly `[Allow] [Deny]`, never "Always allow"),
    `a_question_part_with_options_becomes_buttons`, `a_multi_part_toggles_and_sends_on_done`,
    `a_finished_plan_goes_as_a_file_with_approve_and_keep_planning`, `keep_planning_takes_the_next_message_as_the_note`
    (tap → reply `"Send your note."`, next text → `ToTab::Answer { answer: KeepPlanning(note) }`).
  - `a_tap_on_a_settled_card_only_says_how` (`Ack` with `"Already answered: Allowed"`, no `ToTab`),
    `an_ask_answered_at_the_mac_edits_its_card` (`EditCard { text: "Answered at the Mac: Denied", buttons: [] }`),
    `a_tab_closed_before_its_topic_exists` (queued posts dropped; `topic_made` then yields only `CloseTopic`).
  - Edge cases: `a_new_conversation_is_marked_in_the_topic` (`conversation` changes between two `observe`s →
    `"— new conversation —"`), `a_closed_topic_is_reopened_and_the_post_sent_again`
    (`Remote::post_failed(card_or_post, TopicState::Closed)` → `[ReopenTopic, the same Post]`),
    `a_deleted_topic_is_made_again_and_the_post_sent_again` (`TopicState::Gone` → `MakeTopic`, the post queued for
    the new topic), `a_post_is_retried_once_only` (a second failure → dropped, one log line).
  - Replies (`insta`): `status_reply` (`"Working · 2:14 · Task 3/6 · Running cargo test"`), `tasks_reply` (`✓` done,
    `▸` active, `○` pending; `"No task list yet."`), `subagents_reply`, `model_alone_lists_buttons`,
    `model_with_an_arg_picks_by_id_or_label_prefix` (`/model op` → `ToTab::Choose { pick: Model("opus") }`),
    `an_ambiguous_or_unknown_model_lists_the_choices`, same three for `/mode`.
- [x] **Step 2: Run** `cargo test -p fuxx-remote` → FAIL.
- [x] **Step 3: Implement.** Cards get a `CardId` per run; each remembers its tab, ask id and the choices so a tap
  maps back; a settled card keeps its word. A plan card's [Approve] maps to `PhoneAnswer::Approve`.
- [x] **Step 4: Run** `cargo test -p fuxx-remote` → PASS; `cargo insta review` for the new snapshots only.
- [x] **Step 5: Gate and commit** — `"M11bh Task 2: fuxx-remote pushes — final output, decisions, replies"`.

### Task 3: the Telegram adapter, curl and the Keychain

**Files:**
- Create: `crates/fuxx-remote/src/telegram/mod.rs` (door), `telegram/wire.rs` (`Out` → `frankenstein` params; an
  `Update` → `Incoming`), `telegram/curl.rs` (`CurlApi: TelegramApi`), `telegram/bot.rs` (`Bot<A>` that runs an
  `Out` and gets updates), `src/token.rs`, `src/keychain.rs` (+ tests).
- Modify: root `Cargo.toml` (`frankenstein = { version = "=0.54.0", default-features = false, features =
  ["trait-sync"] }`), `crates/fuxx-remote/Cargo.toml`, `deny.toml` only if `cargo deny check bans` asks.

**Interfaces:**
- Produces:
  - `Token` (`fn parse(raw: &str) -> Result<Token, RemoteError>`: trims, must match `^\d{5,}:[A-Za-z0-9_-]{30,}$`;
    `Debug` prints `Token(…)`; `fn bot_id(&self) -> u64`).
  - `keychain::{save(token: &Token) -> Result<(), RemoteError>, load() -> Option<Token>, forget() -> Result<(),
    RemoteError>}`: `save` runs `/usr/bin/security -i` with `add-generic-password -U -s fuxx.flying-fuxx -a telegram
    -w "<token>"` on stdin; `load` runs `find-generic-password -s … -a … -w`.
  - `CurlApi::new(token: Token) -> CurlApi`, implementing `frankenstein::TelegramApi<Error = RemoteError>`;
    `fn curl_config(token: &Token, method: &str, body: &str) -> String` (pure: `url = "…/bot<token>/<method>"`,
    `header = "Content-Type: application/json"`, `data-binary = "<body with \ and " escaped>"`); documents go as
    `form = "document=@<path>"` + `form-string` fields.
  - `Bot<A: TelegramApi<Error = RemoteError>>`: `fn me(&self) -> Result<(u64, String), RemoteError>` (id,
    username); `fn check_group(&self, chat: ChatId) -> Result<(), RemoteError>` (`getChatMember` of the bot: admin
    with `can_manage_topics`, else `NotAdmin`; `getChatMemberCount` must be 2, else `NotAlone`); `fn leave(&self,
    chat: ChatId)` (`leaveChat`, edge case 2); `fn drop_waiting(&self) -> Result<(), RemoteError>`
    (`deleteWebhook { drop_pending_updates: true }`); `fn poll(&self, offset: i64) -> Result<Polled, RemoteError>`,
    `Polled { incoming: Vec<Incoming>, next: i64, clock_offset: Option<i64> }` (`timeout 25`, `allowed_updates
    ["message", "edited_message", "callback_query", "my_chat_member", "chat_member"]`; `clock_offset` = the reply's
    `Date` header − local now, edge case 6); `fn
    run(&self, chat: ChatId, out: &Out, message_of: impl Fn(CardId) -> Option<MessageId>) -> Result<Done,
    RemoteError>`; `Done::{TopicMade(TopicId), Posted(Option<CardId>, MessageId), Nothing}`.
- Consumes: Task 1/2 `Out`, `Incoming`, ids, `RemoteError`; `fuxx_base::proc::{run, RunOptions}`.

- [x] **Step 1: Context7** (`/ayrat555/frankenstein`, 0.54.0): the params builders for `sendMessage`,
  `sendDocument`, `editMessageText`, `answerCallbackQuery`, `createForumTopic`, `editForumTopic`,
  `closeForumTopic`, `reopenForumTopic`, `getChatMember`, `deleteWebhook`, `getUpdates`, and `ErrorResponse`
  (`retry_after`). Note anything that differs from this plan in the task's commit message.
- [x] **Step 2: Write the failing tests:**
  - `token_is_trimmed_and_checked` (`" 123456:AAH…\n"` ok; `"abc"` → `BadToken`), `token_debug_is_redacted`.
  - `the_token_never_reaches_argv` (the built `Command`'s args are exactly `["-sS", "--max-time", "35", "-K", "-",
    "-w", "\n%{http_code}"]`; the token appears only in `curl_config`), `curl_config_escapes_the_body`
    (proptest: any JSON string round-trips through the config escape), `a_real_curl_posts_the_body`
    (a `std::net::TcpListener` on 127.0.0.1 in the test; `CurlApi` pointed at it via a test-only base URL; asserts
    the request line `POST /bot<token>/sendMessage` and the JSON body).
  - `security_gets_the_token_on_stdin` (the built `security` command's args are `["-i"]`; the stdin line is the
    exact `add-generic-password …` text).
  - wire (`insta` JSON of the params): `post_in_a_topic_sets_message_thread_id`, `tap_buttons_carry_card_and_choice`,
    `link_buttons_are_urls`, `make_topic`, `close_and_reopen_topic`, `edit_card_clears_buttons`,
    `an_update_message_becomes_incoming`, `a_callback_query_becomes_a_tap`, `a_429_reads_retry_after`.
  - Edge cases (error bodies and updates as JSON fixtures): `a_401_is_token_revoked`, `a_403_is_kicked`,
    `a_migrate_to_chat_id_is_moved`, `a_409_is_conflict`, `a_closed_topic_error_is_topic_closed`,
    `a_missing_thread_error_is_topic_gone`, `a_photo_or_sticker_is_not_text`, `an_edited_message_is_edited`,
    `new_chat_members_is_joined`, `my_chat_member_in_another_chat_is_added_elsewhere`,
    `a_group_of_three_is_not_alone` (fake count 3 → `NotAlone`), `the_date_header_gives_the_clock_offset`
    (`"Mon, 14 Dec 2026 10:00:00 GMT"` vs local 600 s earlier → `Some(600)`); `the_token_never_reaches_argv` now
    expects the `-w` format with `%header{date}`.
- [x] **Step 3: Run** `cargo test -p fuxx-remote` → FAIL.
- [x] **Step 4: Implement.** curl through `proc::run` with `RunOptions::git(Duration::from_secs(40))` (own session,
  so the cap kills it) and the config as `input`. A 409 from `getUpdates` is `Api { code: 409, … }` (another program
  polls this bot); Settings shows it (Task 4).
- [x] **Step 5: Run** `cargo test -p fuxx-remote` → PASS; `cargo deny check bans`; `cargo machete`.
- [x] **Step 6: Gate and commit** — `"M11bh Task 3: the Telegram adapter on curl, and the token in the Keychain"`.

### Task 4: the app's remote host and Settings → Remote (pairing works end to end)

**Files:**
- Create: `crates/fuxx/src/flying_fuxx/mod.rs` (door: `start`, the `Flying` global), `flying_fuxx/threads.rs`
  (poller + sender threads, the stop guard), `flying_fuxx/topics_file.rs` (`flying-topics.json`, atomic),
  `flying_fuxx/settings.rs` (the Remote section's rows), `flying_fuxx/guide.rs` (the setup guide sheet), `+ tests`.
- Modify: `crates/fuxx/Cargo.toml` (`fuxx-remote`), `main.rs` (`flying_fuxx::start(cx)` beside
  `usage_ping::start`; drop the guard in the existing `on_app_quit`), `preferences.rs` (`Section::Remote`,
  `Control::{RemoteToken, RemotePair, RemoteGuide}` arms that call into `flying_fuxx::settings`),
  `fuxx-base/src/proc.rs` (`pub fn spawn_held(command: Command) -> Option<Child>`: stdio null, own session; for
  `caffeinate`).

**Interfaces:**
- Produces (app):
  - `flying_fuxx::start(cx: &mut App)` — loads the pairing from `~/Library/Application Support/fuxx/flying-fuxx.json`
    (`{ "app": "telegram", "chat": …, "user": … }`) and the token from the Keychain; if both, closes what
    `flying-topics.json` lists, calls `drop_waiting`, starts the threads. Bundled app only
    (`native_notify::is_bundled()`); ui-shots get a fake.
  - `Flying` (GPUI global): `fn remote(&mut self) -> Option<&mut Remote>`, `fn send(&self, outs: Vec<Out>)` (to the
    sender thread, in order), `fn hold_awake(&mut self, any_remote: bool)` (starts/stops `caffeinate -i -w <pid>`),
    `fn pairing_state(&self) -> PairingState`; `PairingState::{NoToken, Unpaired, Pairing(PairCode), Paired {
    group: String }, Trouble(String)}`.
  - Threads: `flying-fuxx-poll` (loop: `Bot::poll`, back-off 1 → 60 s, stop flag between polls, reports `gap` when
    > 120 s passed since the last good poll) and `flying-fuxx-send` (runs each `Out` with `Bot::run`, waits
    `retry_after` on 429, returns `Done`s). Both report to the UI thread over a `futures` unbounded channel pumped by
    a `cx.spawn` loop (the `Workspace::serve_requests` shape); `Incoming` while pairing goes to the pairing check,
    otherwise to `Remote::incoming` (Task 5 gives it the `Look`).
  - Settings → Remote: "Chat app: Telegram"; **Paste token** (clipboard → `Token::parse` → `Bot::me` → Keychain;
    shows `@username ✓` or the error); **Pair** (shows the code and "Send it in your group", then `Paired with
    {group}` + **Unpair**, which forgets the pairing and lands every tab); **Setup guide** (a sheet: create the bot
    with @BotFather, a private group with Topics on, add the bot as admin with Manage topics, paste the token, pair;
    "fuxx keeps the Mac from idle-sleeping while a tab is remote; closing the lid still sleeps it"); **Forget token**.
- Consumes: Tasks 1–3; `preferences::{row_button, apply}`, `fuxx_base::config::write_atomic`.

- [x] **Step 1: Write the failing tests** (`flying_fuxx/tests.rs`, `proc` test in fuxx-base):
  `topics_file_round_trips`, `a_missing_or_bad_topics_file_is_empty`, `pairing_file_round_trips`,
  `pairing_accepts_only_a_live_code` (pure pairing flow on a fake `Bot`), `a_group_without_topics_is_refused_with_why`,
  `a_bot_that_isnt_admin_is_refused_with_why`, `backoff_doubles_to_sixty`, `a_poll_gap_over_two_minutes_is_a_gap`,
  `spawn_held_runs_until_killed` (fuxx-base; `/bin/sleep 30`, killed, reaped).
  Edge cases: `a_group_with_others_is_refused_with_why` (`NotAlone` → the edge-case-1 text),
  `a_revoked_token_stops_polling_and_says_why`, `a_conflict_stops_polling_and_says_why` (the edge-case-5 text),
  `a_kicked_or_moved_bot_stops_polling_and_says_why`, `the_clock_offset_moves_now` (a Mac 15 min fast still takes a
  fresh message), `queued_renames_of_one_topic_keep_the_last` (sender queue), `another_chat_is_left` (the app calls
  `Bot::leave` on `AddedElsewhere`).
- [x] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS.
- [x] **Step 5: Gate and commit** — `"M11bh Task 4: the remote host, its threads, and Settings → Remote"`.

### Task 5: agent tabs on the phone — `/flying-fuxx`, ✈, pushes and answers

**Files:**
- Create: `crates/fuxx/src/agent_tab/remote.rs` (+ `remote_tests.rs`), `crates/fuxx/src/workspace_flying.rs`
  (`impl Workspace` hooks, the `Look`), `crates/fuxx/src/ui_shots/flying.rs`.
- Modify: `shared_commands/mod.rs` (+ `Shared::FlyingFuxx`, `ALL: [Shared; 9]`, `name` `"flying-fuxx"`, `about`
  `"Reach this tab from Telegram"`, offered when `!ab.in_lane`), `agent_tab/shared/mod.rs` (`run_shared` arm →
  `cx.emit(AgentTabEvent::Flying)`), `agent_tab/mod.rs` (the `AgentTabEvent::Flying` variant; `submit`'s routing
  order pulled into `fn typed_route(&self, text: &str, cx: &App) -> TypedRoute` so the phone uses the same one),
  `workspace_agent.rs` (one call each in `set_agent_status`, the `Question` and `Title` arms, `Flying`),
  `workspace.rs` (rename confirm, `sync`'s closed tabs), `workspace_daemon.rs` (`flush_on_quit` → `flying_quit`),
  `tab_bar.rs` (`BarTab.flying`, a `✈` before the mark slot, counted in `natural_width`), `sidebar.rs`
  (`WorkspaceFacts.flying`/`WorkspaceRow.flying`, drawn like `PIN`), the expected lists in
  `shared_commands/tests.rs`, `menu_tests.rs` and `ui_shots/shared_commands.rs`, `ui_shots/registry.rs`.

**Interfaces:**
- Produces:
  - `AgentTab`: `pub(crate) fn remote_view(&self, cx: &App) -> fuxx_remote::TabView` (conversation = the tab's
    current conversation id, so `/clear` and `/new` show as a new one; status = `shown_status()`;
    asks from `conversation.oldest_ask()`; `settled` from the last answered asks' `Answer`/`Reply`; todos from
    `conversation.todos()` — not `self.plan`, which only refreshes on render; lanes via `agent_subagents::header`;
    step from Main's ledger, not the shown view's; models from `catalog_lookup` (or `fallback_models`), modes from
    `provider.info().modes`); `pub(crate) fn turn_end(&self) -> fuxx_remote::TurnEnd` (the last Main `Item::Agent`
    with `ends_turn` since `latest_you()`, and the turn's `Item::Error`); `pub(crate) fn answer_from_phone(&mut self,
    id: &str, answer: PhoneAnswer, cx) -> Result<(), &'static str>` (only when `id` is the oldest open ask; Allow →
    `Answer::Allowed`, Deny → `Denied(None)`, Approve → `Allowed`, KeepPlanning(n) → `Denied(Some(n))`; then
    `notice("Answered from Telegram")`); `pub(crate) fn answer_question_from_phone(&mut self, id: &str, answers:
    Vec<QAnswer>, cx) -> Result<(), &'static str>` (the `Effect::Send` branch of `apply_ask`, incl. agy's
    `answer_message`); `pub(crate) fn send_from_phone(&mut self, text: String, cx)` (through `typed_route`; never
    takes the box's attachments, never switches the shown view, no prompt history); `pub(crate) fn
    choose_from_phone(&mut self, pick: Pick, cx) -> String` (via `choose(Change::…)`; says `" — from your next
    message"` when the step is held or waits for the next start).
  - `Workspace`: `fn flying_toggle(&mut self, tab: TabId, cx)` (not paired → opens Settings → Remote),
    `fn flying_observe(&mut self, tab: TabId, cx)`, `fn flying_turn_ended(&mut self, tab: TabId, cx)` (on a live
    Working/Waiting → Done), `fn flying_renamed`, `fn flying_closed`, `fn flying_quit(&mut self)` (blocking, ≤ 3 s,
    one thread per topic, then writes `flying-topics.json`), `fn flying_run(&mut self, to_tab: ToTab, cx)`.
- Consumes: Tasks 1–4.

- [x] **Step 1: Write the failing tests:** `shared_commands` — `flying_fuxx_is_offered_in_the_main_box_only`,
  the updated `offered_when_all_known` / `names_and_abouts_are_the_specs`; `agent_tab/remote_tests.rs` (with the
  existing recorded-conversation fixtures) — `turn_end_is_the_last_marked_reply`, `turn_end_after_an_error`,
  `remote_view_reads_todos_without_a_render`, `answer_from_phone_checks_the_ask_id` (a stale id → `Err`, nothing
  written), `keep_planning_from_phone_sends_the_note`, `phone_text_while_a_plan_waits_is_the_note`,
  `send_from_phone_leaves_attachments_and_view`, `a_held_model_switch_says_so`,
  `clear_changes_the_conversation_in_remote_view`; `tab_bar_tests` —
  `a_flying_tab_shows_the_plane_and_keeps_its_title_width`; `sidebar_tests` — `a_workspace_with_a_remote_tab_shows_the_plane`.
- [x] **Step 2: Run** → FAIL. **Step 3: Implement.** Remote off → `hold_awake(false)` when it was the last.
- [x] **Step 4: Scenes** (`ui_shots/flying.rs`, area `flying`): `flying-tab-mark` (tab bar + sidebar ✈, both
  themes), `flying-slash-menu` (`/fl` shows `/flying-fuxx`), `preferences-remote` comes from `Section::ALL`
  (unpaired) plus `flying-settings-paired`. Run `scripts/ui-shots.sh flying --update-refs` and
  `scripts/ui-shots.sh preferences shared-commands --update-refs`; look at each PNG.
- [x] **Step 5: Run** → PASS. **Step 6: Gate and commit** — `"M11bh Task 5: /flying-fuxx, the ✈ marks, and agent
  tabs on the phone"`.

### Task 6: the end — review, the real check, the docs

- [x] **Step 1:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model against the spec
  and this plan; one fix wave; `scripts/gate.sh`; `ui-shots.sh` again.
- [x] **Step 2: Build the bundled app** (note 55, "Releasing" — the local bundle step only) so the Keychain, the
  threads and `caffeinate` run as shipped.
- [x] **Step 3: Your check on the real Mac and phone** (you, with your own bot; I can't see either):
  1. Settings → Remote: the guide; Paste token shows `@yourbot ✓`; a group without Topics is refused with why; Pair
     with the code; `Paired with …`.
  2. `/flying-fuxx` in a Claude tab (Terminal Agentic) and a Native tab: ✈ in the tab and the sidebar; a topic
     `✈ … · claude` each.
  3. From the phone: a message runs; the final output arrives (and a long one as `.md`); a permission as [Allow]
     [Deny] — answer on the phone once, at the Mac once (the other side shows it); a question with options; a plan
     with Approve and Keep planning + note.
  4. `/status`, `/tasks`, `/subagents`, `/model`, `/model <x>`, `/mode`, `/list` in General, `/new` refused, `/land`.
  5. Rename the tab → the topic renames; close a tab → `✕ tab closed`; quit → `fuxx quit: remote off`; relaunch →
     every tab off. A message older than 10 minutes (Mac asleep) is dropped with a reply.
  6. Edge cases: close a remote tab's topic in Telegram, then finish a turn → it reopens and the output arrives;
     send a photo → the text-only reply; pairing a group with a third member is refused; Forget token → tabs land.
  7. `ps -o args= -p $(pgrep -x curl)` during a poll shows no token; `pmset -g assertions` shows caffeinate while a
     tab is remote and not after `/land`.
- [x] **Step 4: Docs** — note `107 - Milestone 11bh - Flying fuxx.md` (what was built, the findings table, your
  checks), the Roadmap entry (✅ when your checks pass), [[12 - Scope]] (Settings → Remote, the token in the
  Keychain — the Agents lede "fuxx keeps no passwords or keys" gets "except your remote bot's token, in the
  Keychain"), [[30 - Tech Stack]] (`frankenstein` 0.54.0), the Progress Log, every box here ticked. Commit
  `docs: M11bh built, reviewed, fixed (note 107, Roadmap, Scope, Tech Stack, Progress Log, plan)`. `cargo clean` if
  `du -sh target` is over 30 GB. Delete scratch files and stop anything started.
