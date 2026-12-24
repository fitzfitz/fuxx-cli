# M11bi — Flying fuxx on Discord Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** Flying fuxx works from your own private Discord server exactly as it does from Telegram: a thread per remote
agent tab in one channel, the same pushes, buttons, commands, typing sign and safety rules.

**Architecture:** `fuxx-remote`'s core is made chat-neutral (threads, not topics; 64-bit ids; per-app `Limits`) and
both apps sit behind one `ChatApp` trait. A Discord adapter beside `telegram/` sends over Discord's REST API on
`/usr/bin/curl` (the token in a header in curl's config on stdin) and reads the Gateway with `tungstenite` on
`native-tls` inside `ChatApp::poll`, so the app's existing poll and send threads run either app unchanged. Settings →
Remote gains a Telegram / Discord choice. Six tasks; the last is the review, the screenshots, your check and the docs.

**Tech Stack:** Rust 2024, `serde`/`serde_json`/`thiserror`, `insta`/`proptest`; new crates **`tungstenite` 0.30.0**
(`default-features = false, features = ["handshake", "native-tls"]`) and **`native-tls` 0.2.18** (macOS Secure
Transport; checked on crates.io and Context7 2026-12-24); `/usr/bin/curl`, `/usr/bin/security`; GPUI untouched.

**Spec:** `docs/superpowers/specs/2026-12-24-flying-fuxx-discord-design.md` (approved 2026-12-24). Builds on
`docs/superpowers/specs/2026-12-10-flying-fuxx-design.md` and [[M11bh Plan - Flying fuxx]]. Branch
`m11bi-flying-fuxx-discord`. Milestone note [[108 - Milestone 11bi - Flying fuxx on Discord]].

## Global Constraints

- Telegram's behaviour does not change: every existing `fuxx-remote` and `flying_fuxx` test passes in every task.
- Where the spec is silent, Telegram's behaviour is the rule (spec Goal 1).
- Discord: your own server, only you and the bot (spec Goal 2); one paired app per Mac (Goal 3).
- The token never appears in an argv, a file, a log, a URL fuxx builds or a `Debug` print. REST: `header =
  "Authorization: Bot …"` in curl's config on stdin. Gateway: only in the identify payload.
- Every Discord post, edit, follow-up and command reply sets `"allowed_mentions": {"parse": []}`.
- No async runtime, no second HTTP client: REST is curl, the Gateway is `tungstenite` blocking.
- Gateway: `wss://gateway.discord.gg/?v=10&encoding=json`; intents `GUILDS | GUILD_MEMBERS | GUILD_MESSAGES |
  MESSAGE_CONTENT` = `1 | 2 | 512 | 32768` = **33283**. REST base `https://discord.com/api/v10`.
- Discord limits used: message 2000 characters, thread name 1–100, 5 buttons per row, 5 rows, `custom_id` ≤ 100,
  interaction answer within 3 s, typing sign about 10 s.
- `Limits::of(Telegram)` = `{ long_output: 3500, typing_every_ms: 4000, name_max: 128 }`;
  `Limits::of(Discord)` = `{ long_output: 1900, typing_every_ms: 8000, name_max: 100 }`.
- Architecture rules (AGENTS.md): sans-IO deciding parts, typed ids, `thiserror` errors, tests in sibling files, new
  files ≤ 800 lines, existing files grow ≤ +50 net over the branch (`scripts/check-file-size.sh master`); split before.
- Gate per task: `scripts/gate.sh`; screenshots only at the end (Task 6).
- No work-project names or real ids in fixtures, tests or docs (Discord fixtures scrubbed: ids like `1111…`).

## Review Focus

1. A tap answered after 3 s shows "This interaction failed" on the phone: the adapter answers every tap and command
   inside `poll`, before the core sees it, whatever the send queue is doing (Task 4 test
   `taps_and_commands_are_answered_before_they_are_returned`).
2. Agent output containing `@everyone`, `<@123>` or `<@&456>` pings nobody: every request body that carries content
   has `allowed_mentions.parse == []` (Task 4 test `no_body_lets_a_mention_ping`).
3. A thread Discord auto-archived after a week of quiet: a post into it unarchives it and posts, instead of failing as
   "thread closed" (Task 4 test `a_post_into_an_idle_archived_thread_reopens_it`).
4. A question with more than five options: buttons split into rows of at most 5, at most 5 rows; a 26th option is
   left out with "(more options at the Mac)" in the text (Task 4 test `buttons_fit_discords_rows`).
5. A sleep that ends in a fresh session: the catch-up never returns a message the Gateway already delivered, nor one
   older than the last seen (Task 4 test `catch_up_skips_what_was_seen`).

---

### Task 1: The core speaks threads, not topics

**Files:**
- Modify: `crates/fuxx-remote/src/{ids,out,incoming,pairing,push,remote,typing,replies,cards,lib}.rs` and their
  `*_tests.rs`, `crates/fuxx-remote/src/telegram/{bot,wire}.rs`, `crates/fuxx/src/flying_fuxx/*.rs`
- Create: `crates/fuxx-remote/src/chat.rs`, `crates/fuxx-remote/src/chat_tests.rs`

**Interfaces:**
- Produces (renames, same meaning): `TopicId(i32)` → `ThreadId(i64)`; `MessageId(i32)` → `MessageId(i64)`;
  `Place::General` → `Place::Main`, `Place::Topic` → `Place::Thread`; `Out::{MakeTopic, RenameTopic, CloseTopic,
  ReopenTopic}` → `Out::{MakeThread, RenameThread, CloseThread, ReopenThread}` (field `topic` → `thread`);
  `Out::Typing { thread }`; `Incoming.topic` → `Incoming.thread`; `Incoming.chat_is_forum` → `Incoming.threads_on`;
  `TopicState` → `ThreadState`; `RemoteError::{TopicClosed, TopicGone, TopicsOff}` → `{ThreadClosed, ThreadGone,
  ThreadsOff}`; `topic_name` → `thread_name`; `Remote::{topic_made, topic_failed, open_topics}` → `{thread_made,
  thread_failed, open_threads}`; `Done::TopicMade` → `Done::ThreadMade`.
- Produces (new, `chat.rs`): `pub enum ChatKind { Telegram, Discord }` (`#[default] Telegram`, serde lowercase,
  `fn label(self) -> &'static str` = "Telegram" / "Discord"); `pub struct Limits { pub long_output: usize, pub
  typing_every_ms: u64, pub name_max: usize }` with `pub fn of(kind: ChatKind) -> Limits` (values in Global
  Constraints); `Pairing` gains `pub app: ChatKind` (`#[serde(default)]`); `Remote::new(pairing: Pairing, run: u16)`
  reads `Limits::of(pairing.app)`. `LONG_OUTPUT` and `TYPING_EVERY_MS` go (replaced by the limits; the app's typing
  tick stays 1 s).
- Produces: `pub struct Sent { pub message: MessageId, pub file: bool, pub to: Place }` (Discord edits need the
  message's channel).

- [ ] **Step 1: Write the failing tests** in `chat_tests.rs`, `push_tests.rs`, `typing_tests.rs`, `remote_tests.rs`:
  - `limits_per_app`: `Limits::of(ChatKind::Discord).long_output == 1900`, `.typing_every_ms == 8000`, `.name_max ==
    100`; Telegram `3500 / 4000 / 128`.
  - `a_discord_answer_over_1900_goes_as_a_file`: a `Remote` paired with `app: Discord`, a 1901-character final output
    → one `Out::Post` with `file == Some(("output.md", _))`; 1900 → no file.
  - `discord_typing_every_8s`: typing at 0 ms → a sign; at 7999 → none; at 8000 → a sign.
  - `thread_names_fit_the_app`: a 200-character title → the `MakeThread` name is ≤ 100 chars on Discord, ≤ 128 on
    Telegram, ending in `· {agent}` as today.
  - `a_pairing_saved_before_m11bi_reads_as_telegram`: `serde_json::from_str::<Pairing>(r#"{"chat":-100,"user":7}"#)`
    → `app == ChatKind::Telegram`.
  - `thread_ids_hold_snowflakes`: `ThreadId(1_234_567_890_123_456_789)` round-trips through serde.
- [ ] **Step 2: Run** `cargo test -p fuxx-remote` — Expected: the new tests fail to compile (no `chat` module).
- [ ] **Step 3: Rename and widen** across `fuxx-remote` and `crates/fuxx/src/flying_fuxx/` (Telegram's `wire.rs` casts
  its `i32` topic and message ids into the `i64` ones); add `chat.rs`; make `push`, `typing` and `thread_name` read
  `self.limits`. `files.rs`'s saved topics (`TopicsFile`, numbers) still load (an `i32` reads as `i64`).
- [ ] **Step 4: Run** `cargo test -p fuxx-remote && cargo test -p fuxx --bin fuxx -- flying_fuxx` — Expected: all
  pass, the old ones unchanged in what they assert.
- [ ] **Step 5: Gate and commit.** `scripts/gate.sh` → all PASS. `git commit -m "refactor(remote): the core speaks
  threads, 64-bit ids and per-app limits (M11bi Task 1)"` (files by name).

### Task 2: One adapter shape for both apps

**Files:**
- Modify: `crates/fuxx-remote/src/{chat,token,keychain,error,lib}.rs`, `crates/fuxx-remote/src/telegram/{mod,bot,curl}.rs`,
  `crates/fuxx/src/flying_fuxx/{mod,host,link,pairing,page}.rs`
- Create: `crates/fuxx-remote/src/curl.rs` (+ `curl_tests.rs`, the shared runner moved out of `telegram/curl.rs`),
  `crates/fuxx-remote/src/error_words.rs` (+ tests)

**Interfaces:**
- Produces, in `chat.rs`:
  ```rust
  pub trait ChatApp: Send + Sync {
      fn kind(&self) -> ChatKind;
      fn me(&self) -> Result<(u64, String), RemoteError>;          // the bot's id and name
      fn set_pairing(&self, pairing: Option<Pairing>) -> Result<(), RemoteError>; // Telegram: Ok(())
      fn check_place(&self, chat: ChatId) -> Result<(), RemoteError>;    // was Bot::check_group
      fn place_name(&self, chat: ChatId) -> Result<String, RemoteError>; // was Bot::group_name
      fn leave(&self, chat: ChatId) -> Result<(), RemoteError>;
      fn set_commands(&self, chat: ChatId) -> Result<(), RemoteError>;
      fn clear_commands(&self, chat: ChatId) -> Result<(), RemoteError>;
      fn drop_waiting(&self) -> Result<(), RemoteError>;
      fn poll(&self, cursor: i64, paired: Option<ChatId>) -> Result<Polled, RemoteError>;
      fn run(&self, chat: ChatId, out: &Out, sent_of: &dyn Fn(CardId) -> Option<Sent>) -> Result<Done, RemoteError>;
  }
  ```
  `Polled` and `Done` move from `telegram/bot.rs` to `chat.rs` (same fields). `impl<A> ChatApp for telegram::Bot<A>`.
- Produces: `crate::curl::run(config: &str) -> Result<Curled, RemoteError>` with `pub struct Curled { pub status: u16,
  pub body: String, pub date: Option<u64> }` (the `Date` header, for the clock); `telegram::CurlApi` calls it.
- Produces: `Token::parse(kind: ChatKind, raw: &str) -> Result<Token, RemoteError>`, `Token::kind(&self) -> ChatKind`,
  `Token::bot_id(&self) -> u64` (Discord: the first segment, base64url, as decimal digits). A Discord token: three
  non-empty `.`-separated segments of `[A-Za-z0-9_-]`, 50+ characters in all.
- Produces: `keychain::{save(&Token), load(ChatKind) -> Option<Token>, forget(ChatKind)}`; account `"telegram"` or
  `"discord"`, service `fuxx.flying-fuxx` unchanged.
- Produces: `RemoteError::words(&self, kind: ChatKind) -> String` — Telegram: today's `Display` text; Discord: its own
  (no "@BotFather", "group", "Topics"). New variants: `NotTextChannel`, `OtherServers(Vec<String>)`,
  `MissingPermission(String)`, `IntentsOff`, `ChannelGone`; `link::fatal` stops remote on `IntentsOff`,
  `ChannelGone` and `MissingPermission` in the paired place, as it does on `Kicked` (test
  `discords_stopping_errors_are_fatal` in `flying_fuxx/tests.rs`).
- The app: `Flying.bot: Option<Arc<dyn ChatApp>>`; `host::new_bot(token: Token, cx) -> Arc<dyn ChatApp>` picks the
  adapter by `token.kind()` (Discord's comes in Task 4: until then a Discord token is refused with
  `RemoteError::Api { code: 0, about: "Discord comes in M11bi Task 4".into() }`, behind no UI).

- [ ] **Step 1: Write the failing tests:**
  - `token_tests.rs`: `discord_tokens` — `Token::parse(Discord, " MTEx.GaBcDe.abcdefghijklmnopqrstuvwxyz0123456789ABCD ")`
    is `Ok` with `kind() == Discord` and `bot_id() == 111`; a Telegram token parsed as Discord → `BadToken`, and the
    other way round; `format!("{token:?}")` never contains the secret.
  - `keychain_tests.rs`: `each_app_has_its_account` — the find/forget args for Discord name account `discord`.
  - `error_words_tests.rs`: `discord_words_name_no_telegram_thing` — for every variant, `words(Discord)` contains none
    of `@BotFather`, `Telegram`, `Topics`, `group`; `words(Telegram) == to_string()`.
  - `curl_tests.rs`: the moved tests still pass; `the_date_header_is_read`.
- [ ] **Step 2: Run** `cargo test -p fuxx-remote` — Expected: FAIL (no `ChatKind` arg on `Token::parse`, no `words`).
- [ ] **Step 3: Implement** the trait, the move of `Polled`/`Done`/curl, `Token`/`keychain`/`words`; the app's host,
  link, pairing and page use `Arc<dyn ChatApp>` and `e.words(kind)` wherever an error is shown.
- [ ] **Step 4: Run** `cargo test -p fuxx-remote && cargo test -p fuxx --bin fuxx -- flying_fuxx` — Expected: PASS.
- [ ] **Step 5: Gate and commit** — `scripts/gate.sh` → all PASS; `git commit -m "refactor(remote): one ChatApp shape,
  tokens and Keychain per app, errors in each app's words (M11bi Task 2)"`.

### Task 3: The Discord Gateway

**Files:**
- Modify: `Cargo.toml` (workspace deps), `crates/fuxx-remote/Cargo.toml`, `crates/fuxx-remote/src/lib.rs`,
  `docs/03-Tech-Stack/30 - Tech Stack.md` (the two crates, why)
- Create: `crates/fuxx-remote/src/discord/{mod,gateway,socket,wire}.rs` and `gateway_tests.rs`, `socket_tests.rs`,
  `wire_tests.rs`; fixtures `crates/fuxx-remote/tests/fixtures/discord/*.json` (scrubbed)

**Interfaces:**
- Produces (`gateway.rs`, sans-IO):
  ```rust
  pub(crate) struct Gateway { /* session id, resume url, seq, heartbeat interval/due, acked */ }
  pub(crate) enum GwDo { Send(String), Event(GwEvent), Reconnect { resume: bool }, Stop(RemoteError) }
  pub(crate) enum GwEvent { Ready { fresh: bool, user: u64, guilds: Vec<u64> }, Resumed, Dispatch { name: String, data: serde_json::Value } }
  impl Gateway {
      pub(crate) fn new(token: Token, jitter: f64) -> Gateway;      // jitter in [0, 1): the first heartbeat's share
      pub(crate) fn url(&self) -> String;                           // the resume URL when resuming, else the default
      pub(crate) fn opened(&mut self, now_ms: u64) -> Vec<GwDo>;     // a socket just opened
      pub(crate) fn frame(&mut self, text: &str, now_ms: u64) -> Vec<GwDo>;
      pub(crate) fn tick(&mut self, now_ms: u64) -> Vec<GwDo>;       // heartbeat due; a missed ack
      pub(crate) fn closed(&mut self, code: Option<u16>) -> Vec<GwDo>;
  }
  ```
  Rules: Hello (op 10) → wait `interval × jitter`, then heartbeat (op 1, `d` = last seq) every interval; Identify
  (op 2, intents 33283, `properties {os: "macos", browser: "fuxx", device: "fuxx"}`) on a fresh session, Resume (op 6)
  when a session id and seq are kept; a heartbeat due while the last is unacked → `Reconnect { resume: true }`; op 1
  from Discord → heartbeat now; op 7 → `Reconnect { resume: true }`; op 9 → `Reconnect { resume: d }`; close 4004 →
  `Stop(TokenRevoked)`, 4014 → `Stop(IntentsOff)`, 4010–4013 → `Stop(Api{…})`, 4007/4009 → `Reconnect { resume:
  false }`, others and `None` → `Reconnect { resume: true }`. `READY` → `Ready { fresh: true, … }`, `RESUMED` →
  `Resumed`. `Debug` shows no token.
- Produces (`socket.rs`): `pub(crate) struct Socket`; `pub(crate) fn open(url: &str, wait: Duration) -> Result<Socket,
  RemoteError>` (tungstenite `connect`, then a read timeout of `wait` on the TCP stream); `fn read(&mut self) ->
  Result<Option<Frame>, RemoteError>` (`None` on the timeout); `fn send(&mut self, text: &str) -> Result<(),
  RemoteError>`; `pub(crate) enum Frame { Text(String), Closed(Option<u16>) }`. A connect failure is `Offline`.
- Produces (`wire.rs`): serde shapes for the gateway payload (`op`, `d`, `s`, `t`) and the dispatches Task 4 reads
  (`MESSAGE_CREATE`, `MESSAGE_UPDATE`, `INTERACTION_CREATE`, `GUILD_CREATE`, `GUILD_DELETE`, `GUILD_MEMBER_ADD`,
  `CHANNEL_DELETE`, `THREAD_CREATE`), only the fields used; `fn snowflake_secs(id: u64) -> u64` (Discord epoch
  `1_420_070_400_000` ms).

- [ ] **Step 1: Write the failing tests** (`gateway_tests.rs`): `hello_then_identify_then_heartbeats` (interval 41250,
  jitter 0.5 → first heartbeat at 20625 ms, then every 41250, `d` = last seq), `identify_carries_the_intents` (33283),
  `a_missed_ack_reconnects_and_resumes`, `reconnect_and_invalid_session`, `close_codes` (each row above),
  `resume_uses_the_resume_url_and_seq`, `debug_hides_the_token`; (`wire_tests.rs`) each fixture parses,
  `snowflake_secs(175928847299117063) == 1462015105`; (`socket_tests.rs`) against a `tungstenite` server on
  `127.0.0.1:0` in a thread (plain `ws://`): open, send, read a text, read times out as `None`, a close frame's code.
- [ ] **Step 2: Run** `cargo test -p fuxx-remote discord::` — Expected: FAIL (no module).
- [ ] **Step 3: Implement** after adding the two crates to `[workspace.dependencies]` with the exact versions and
  features above (check Context7/crates.io again before writing; no other new crate).
- [ ] **Step 4: Run** `cargo test -p fuxx-remote discord::` — Expected: PASS.
- [ ] **Step 5: Gate and commit** — `scripts/gate.sh` (deny, machete included) → all PASS; `git commit -m
  "feat(remote): the Discord Gateway, sans-IO, on tungstenite (M11bi Task 3)"`.

### Task 4: The Discord bot

**Files:**
- Create: `crates/fuxx-remote/src/discord/{bot,rest,read,catch_up}.rs` and `bot_tests.rs`, `rest_tests.rs`,
  `read_tests.rs`, `catch_up_tests.rs`
- Modify: `crates/fuxx-remote/src/discord/mod.rs`, `lib.rs`, `crates/fuxx/src/flying_fuxx/host.rs` (`new_bot` makes a
  `DiscordBot` for a Discord token)

**Interfaces:**
- Consumes: Task 2's `ChatApp`, `curl::run`, `Token`, `words`; Task 3's `Gateway`, `Socket`, wire shapes.
- Produces (`rest.rs`): `pub trait Rest: Send + Sync { fn call(&self, method: &str, path: &str, body:
  Option<&serde_json::Value>, file: Option<(&str, &Path)>) -> Result<(u16, String), RemoteError>; fn server_time(&self)
  -> Option<u64>; }` and `pub struct CurlRest` (its curl config: `url`, `request`, `header = "Authorization: Bot …"`,
  `header = "Content-Type: application/json"`, `data`, or the multipart `payload_json` + `files[0]` from fuxx's scratch
  folder). Status mapping: 401 → `TokenRevoked`; 403 with code 50013 → `MissingPermission`; 404 with 10003 → the
  thread's `ThreadGone` (the paired channel's: `ChannelGone`); 429 → `TooFast { wait: retry_after }`; 5xx or no
  answer → `Offline`; 400 with 50083 (archived thread) → handled in `bot.rs`.
- Produces (`bot.rs`): `pub struct DiscordBot<R: Rest>`; `DiscordBot::new(rest: R, token: Token, scratch: PathBuf)`;
  `impl<R: Rest> ChatApp for DiscordBot<R>`:
  - `run`: `MakeThread` → `POST /channels/{chat}/threads {name, type: 11, auto_archive_duration: 10080}` then `PUT
    /channels/{thread}/thread-members/{user}` (you, so your phone is told); `RenameThread` → `PATCH {name}`;
    `CloseThread` → `PATCH {archived: true, locked: true}`; `ReopenThread` → `PATCH {archived: false, locked: false}`
    then the member `PUT` again; `Post` → `POST /channels/{place}/messages` (content = the text as written, markdown and
    all, never Telegram's HTML; `components` from the buttons:
    `custom_id = tap_data(card, choice)`, link buttons as style 5, rows ≤ 5 × 5), with the file as an attachment;
    `EditCard` → `PATCH /channels/{sent.to}/messages/{sent.message}`; `Ack { text: Some }` → an ephemeral follow-up
    `POST /webhooks/{app}/{token} {content, flags: 64}`, `None` → nothing; `Typing` → `POST /channels/{thread}/typing`;
    `Leave { chat }` → `DELETE /users/@me/guilds/{chat}`. A post into a thread answering 50083 → `ReopenThread`'s
    calls, then the post once more.
  - `check_place`: the channel is type 0 (else `NotTextChannel`); its server has 2 members (`GET
    /guilds/{g}?with_counts=true`, else `NotAlone`); the bot is in no other server (`GET /users/@me/guilds`, else
    `OtherServers(names)`); the bot has View Channel, Send Messages, Send Messages in Threads, Create Public Threads,
    Manage Threads, Read Message History and Attach Files in the channel (else `MissingPermission(the first missing)`).
  - `set_commands` → `PUT /applications/{app}/guilds/{g}/commands` with `MENU` (each `type: 1`; `model` and `mode`
    with one optional string option `name`); `clear_commands` → the same with `[]`. `drop_waiting` → `Ok(())`.
  - `poll(cursor, paired)`: keeps a `Socket` and a `Gateway` in a `Mutex`; opens when none; reads frames up to 25 s
    (ticking the gateway between reads); turns dispatches into `Incoming` (`read.rs`); answers each interaction at once
    — a button tap `POST /interactions/{id}/{token}/callback {type: 6}`, a command `{type: 4, data: {content:
    "`/status`", allowed_mentions: {parse: []}}}` — before returning; after a fresh `Ready` that isn't the first since
    start, adds the catch-up (`catch_up.rs`). `Polled.next` = the newest message id seen; `Polled.clock_offset` from
    `Rest::server_time` (the REST replies' `Date`), so the 10-minute rule runs on Discord's clock. A paired server deleted
    (`GUILD_DELETE` without `unavailable`) → `Err(Kicked)`; the paired channel deleted → `Err(ChannelGone)`.
- Produces (`read.rs`, pure): `pub(crate) fn incoming_of(name: &str, data: &serde_json::Value, at: &Seen) ->
  Option<Read>` with `Read { incoming: Incoming, answer: Option<Answer> }` and `Seen { paired_channel, paired_guild,
  bot_user, ready_guilds, threads }`: a message by a bot → none; in the paired channel → `thread: None`, in a thread
  whose parent is it → `thread: Some`; content → `Text`, none with attachments or stickers → `NotText`; an update →
  `Edited`; a component interaction → `Tap { tap: "{id}:{token}", card, choice }`; a command → `Text("/{name} {arg}")`;
  `GUILD_MEMBER_ADD` in the paired server (not the bot) → `Joined`; `GUILD_CREATE` of a server not in `ready_guilds` →
  `AddedElsewhere` with `chat = ChatId(guild)`. `date` = `snowflake_secs(id)`; `threads_on = true`.
- Produces (`catch_up.rs`, pure + `Rest`): `pub(crate) fn catch_up(rest: &impl Rest, places: &[i64], after: u64, at:
  &Seen) -> Result<Vec<Incoming>, RemoteError>` — `GET /channels/{p}/messages?after={after}&limit=100` per place,
  oldest first, through `incoming_of`, nothing at or below `after`.

- [ ] **Step 1: Write the failing tests** with a recording fake `Rest` (`bot_tests.rs`, `read_tests.rs`,
  `rest_tests.rs`, `catch_up_tests.rs`):
  - one per `Out` above: the method, path and body sent; `make_thread_adds_you_to_it`; `reopen_adds_you_again`.
  - `no_body_lets_a_mention_ping` (Review Focus 2): a post, an edit, a follow-up and a command reply of
    `"@everyone <@123> <@&456>"` — each body's `allowed_mentions.parse` is `[]`.
  - `a_post_into_an_idle_archived_thread_reopens_it` (Review Focus 3): the fake answers 400/50083 once → an unarchive
    `PATCH`, then the post again, `Ok(Posted)`.
  - `buttons_fit_discords_rows` (Review Focus 4): 7 tap buttons in one row → rows of 5 and 2; 26 options → 25 buttons
    and the text ends "(more options at the Mac)".
  - `check_place_refusals`: a voice channel → `NotTextChannel`; 3 members → `NotAlone`; another server →
    `OtherServers(["Gaming"])`; no Manage Threads → `MissingPermission("Manage Threads")`.
  - `read_tests.rs`: each mapping rule above from the Task 3 fixtures; a bot's own message → none; a message in a
    thread of another channel → none; a `GUILD_CREATE` listed in `READY` → none.
  - `taps_and_commands_are_answered_before_they_are_returned` (Review Focus 1): `poll` over a scripted socket of one
    tap and one command → the fake saw both callbacks before `poll` returned the two `Incoming`.
  - `catch_up_skips_what_was_seen` (Review Focus 5): messages 10, 11, 12 with `after = 11` → only 12; a bot's → none.
  - `rest_tests.rs`: the curl config holds the token only in the `Authorization` header line; each status mapping.
- [ ] **Step 2: Run** `cargo test -p fuxx-remote discord::` — Expected: FAIL (no `DiscordBot`).
- [ ] **Step 3: Implement** `rest.rs`, `read.rs`, `catch_up.rs`, `bot.rs`; `poll` gets its socket through a small
  `trait Wire { fn open(&self, url: &str) -> Result<Box<dyn Conn>, RemoteError> }` so the test scripts it and the app
  uses `socket::open`; `host::new_bot` builds `DiscordBot<CurlRest>` for a Discord token.
- [ ] **Step 4: Run** `cargo test -p fuxx-remote && cargo test -p fuxx --bin fuxx -- flying_fuxx` — Expected: PASS.
- [ ] **Step 5: Gate and commit** — `scripts/gate.sh` → all PASS; `git commit -m "feat(remote): the Discord bot —
  threads, posts, buttons, commands, catch-up (M11bi Task 4)"`.

### Task 5: Settings → Remote picks the app

**Files:**
- Modify: `crates/fuxx/src/flying_fuxx/{mod,host,page,pairing,files,guide,tests}.rs`
- Create: `crates/fuxx/src/flying_fuxx/page_app.rs` (the choice, so `page.rs` stays within +50),
  `crates/fuxx/src/ui_shots/remote_discord.rs` (scenes; registered in `ui_shots/registry.rs` ORDER and `mod.rs`)

**Interfaces:**
- Consumes: Tasks 2 and 4 (`ChatKind`, `ChatApp`, `Token::parse(kind, …)`, `keychain::load(kind)`, `words(kind)`).
- Produces: `files::{save_app(dir, ChatKind), load_app(dir) -> ChatKind}` (`app.json`, default Telegram);
  `host::choose_app(kind: ChatKind, cx: &mut App)` — while paired, it opens the Unpair question first ("Unpair from
  {group} to use {app}?"), else it saves the choice and loads that app's kept token; `PairingState` gains the app
  (`fn app(&self) -> ChatKind`); `guide::GUIDE_DISCORD` (the Discord steps below); the pair hint and every line on the
  page name the chosen app.
- Discord guide (exact steps): 1. In the Discord Developer Portal, make a new application, open Bot, copy its token,
  turn Public Bot off, and turn on Message Content Intent and Server Members Intent. 2. In Discord, make a new server
  with only you in it, and a text channel for fuxx. 3. In the Portal's OAuth2 URL generator, pick `bot` and
  `applications.commands`, the permissions View Channel, Send Messages, Send Messages in Threads, Create Public
  Threads, Manage Threads, Read Message History and Attach Files, open the link and add the bot to that server.
  4. Here in fuxx, choose Discord, then Paste token. 5. Choose Pair; fuxx shows a code like FLY-1234. 6. Send that
  code in the channel. 7. Set the server's notifications to All messages, so each thread tells your phone.

- [ ] **Step 1: Write the failing tests** (`flying_fuxx/tests.rs`): `the_app_choice_is_kept` (save/load, default
  Telegram); `choosing_the_other_app_while_paired_asks_first` (the state shows the question, nothing unpaired yet);
  `discord_refusals_read_in_discord_words` (`refused` of `OtherServers(["Gaming"])` names "Gaming" and no "group").
- [ ] **Step 2: Run** `cargo test -p fuxx --bin fuxx -- flying_fuxx` — Expected: FAIL.
- [ ] **Step 3: Implement** the choice row (a two-segment switch "Telegram | Discord" above the bot row, as the
  Agents panel's switch looks), the per-app guide, pairing and words; scenes `remote-discord-unpaired`,
  `-pairing`, `-paired`, `-stopped`, each asserting its state before it shoots, both themes; the Telegram page's
  existing `preferences-remote-*` shots unchanged except the new switch row.
- [ ] **Step 4: Run** the tests and `scripts/ui-shots.sh remote-discord --png` — Expected: PASS, 8 shots; look at them.
- [ ] **Step 5: Gate and commit** — `scripts/gate.sh` → all PASS; `git commit -m "feat(remote): Settings → Remote
  picks Telegram or Discord, with Discord's guide (M11bi Task 5)"`.

### Task 6: Review, screenshots, your check, docs

- [ ] **Step 1:** `scripts/ui-shots.sh` (the full run) → all pass.
- [ ] **Step 2:** One whole-branch review on the most capable model (executing-plans' review package, this plan's
  Review Focus verbatim, the ledger's rulings); one fix pass, each fix with a test that fails first; the full
  screenshot run again.
- [ ] **Step 3:** Your check on the real Mac and phone (spec "Testing"): pair a private server, a tab remote, a
  message, an answer, an Allow tap, a plan, `/status` and the other commands, rename, land, close, quit; a second
  account joining stops it; Telegram still works after switching back.
- [ ] **Step 4:** Docs: note 108 (what was built, review, your check), [[40 - Roadmap]] M11bi ✅, Features, Scope,
  Progress Log; commit; merge to master on your word, push and release only on your word.
