# Flying fuxx: typing sign and formatted answers — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (this repo's milestone mode: built in
> the session, `scripts/gate.sh` per task). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A remote tab's topic shows "typing…" while its agent works, and Telegram shows the agent's markdown formatted.

**Architecture:** The sans-IO core (`crates/fuxx-remote`) gains `Out::Typing` and a `typing(now)` tick; every `Out`
text becomes markdown, fuxx's own values escaped with `plain`. The Telegram adapter renders markdown to Telegram's HTML
subset with `fuxx-text`'s reader and falls back to plain text once if Telegram refuses it. The app ticks the core once a
second and the link never retries a typing call.

**Tech Stack:** Rust; `frankenstein` 0.54.0 types (`SendChatActionParams`, `ChatAction::Typing`, `ParseMode::Html`);
`fuxx-text` `markdown::parse` (workspace crate); GPUI timer in the app.

**Spec:** `docs/superpowers/specs/2026-12-15-flying-fuxx-typing-and-formatting-design.md`

## Global Constraints

- Typing refresh: every **4 s** per working tab; app tick **1 s**; only tabs `on`, with a topic, status `Working`, no
  `ask`.
- A typing call is never retried and never delays a post; any error is logged (`eprintln!("[fuxx] flying fuxx: …")`)
  and dropped.
- Telegram limits stay `TEXT_MAX = 4096`, `CAPTION_MAX = 1024`, counted on the visible text (after formatting).
- HTML: escape `&` `<` `>` (and `"` inside `href`); tags only `b i code pre a blockquote`.
- Refused formatting = `RemoteError::Api { code: 400, about }` with `about` containing `can't parse entities`
  (lowercase match): send the same message once as plain text.
- Button labels, tap answers (`Out::Ack`) and topic names are never formatted.
- Crate rules: `fuxx-remote` stays GPUI-free; tests in sibling `_tests.rs` files; files ≤ 800 lines.

## Review Focus

1. Agent text with `<`, `>` or `&` (`Vec<String>`, `a && b`) → shown as written, never refused by Telegram. (Task 3)
2. An answer ending inside an unclosed ``` fence → valid HTML, the rest shown as code. (Task 3)
3. A tab title or task like `my_file_name` or `*.rs` in fuxx's own lines → shown literally. (Task 4)
4. A tab that goes Working → a permission question (Waiting) → no more typing while it waits. (Task 1)
5. Text over the limit with a code block across the cut → valid HTML, ends with `…`. (Task 3)

---

### Task 1: The typing sign, core to Telegram

**Files:**
- Create: `crates/fuxx-remote/src/typing.rs`, `crates/fuxx-remote/src/typing_tests.rs`
- Modify: `crates/fuxx-remote/src/out.rs` (new variant), `crates/fuxx-remote/src/push.rs` (`observe` records working;
  `PushState` gains the typing memory), `crates/fuxx-remote/src/telegram/bot.rs` (`Out::Typing` → `sendChatAction`),
  `crates/fuxx-remote/src/telegram/bot_tests.rs`, `crates/fuxx-remote/src/lib.rs`

**Interfaces:**
- Produces: `Out::Typing { topic: TopicId }`; `Remote::typing(&mut self, now_ms: u64) -> Vec<Out>`;
  `pub const TYPING_EVERY_MS: u64 = 4_000`.

- [ ] **Step 1: Failing tests** in `typing_tests.rs` (fixture `flying()`, `view()`, `TAB`, `TOPIC`):
  - `working_tab_gets_a_typing_sign`: observe `view()` with `status: Status::Working`, `ask: None`;
    `r.typing(0) == vec![Out::Typing { topic: TOPIC }]`.
  - `not_again_within_four_seconds`: after `typing(0)`, `typing(3_999)` is empty, `typing(4_000)` gives one sign.
  - `waiting_done_or_idle_tab_gets_none`: status `Waiting`, `Done`, `Idle` → empty; `Working` with `ask: Some(..)` →
    empty.
  - `stops_when_the_tab_waits`: Working → `typing(0)` one sign → observe a `Permission` ask → `typing(5_000)` empty.
  - `off_or_topicless_tab_gets_none`: after `tab_off(TAB)` → empty; a tab turned on whose topic isn't made yet → empty.
- In `bot_tests.rs`: `typing_is_a_chat_action_in_the_topic`: `run(CHAT, &Out::Typing { topic: TopicId(7) }, …)` calls
  `sendChatAction` with `message_thread_id == 7`, `action == "typing"`, returns `Done::Nothing`.
- [ ] **Step 2:** `cargo test -p fuxx-remote typing` → fails (no variant / no method).
- [ ] **Step 3: Implement.** `Seen` gains `working: bool` (set in `observe` as `status == Working && ask.is_none()`)
  and `PushState` gains `typed: BTreeMap<TabId, u64>` (last sign's `now_ms`); `typing` walks `tabs` that are `on` with
  a `topic` and `working`, emitting when `now_ms - last ≥ TYPING_EVERY_MS` or never sent. `tab_off`/`tab_closed`
  forget the tab's entry. Bot: `SendChatActionParams::builder().chat_id(c).message_thread_id(topic.0)
  .action(ChatAction::Typing)`. Every exhaustive `match` on `Out` (the app's link included) handles the new variant.
- [ ] **Step 4:** `cargo test -p fuxx-remote` → pass; `cargo build -p fuxx` compiles.
- [ ] **Step 5:** `scripts/gate.sh`; commit `feat(remote): a typing sign in a working tab's topic`.

### Task 2: The app ticks it; the link never retries it

**Files:**
- Modify: `crates/fuxx/src/flying_fuxx/host.rs` (a 1 s tick while paired), `crates/fuxx/src/flying_fuxx/link.rs`
  (`run_one`, `coalesce`), `crates/fuxx/src/flying_fuxx/tests.rs`

**Interfaces:**
- Consumes: `Remote::typing(now_ms)`, `Out::Typing`.
- Produces: `link::coalesce` also drops an `Out::Typing { topic }` when the same batch holds an `Out::Post` to
  `Place::Topic(topic)`; `link::retries(out: &Out) -> bool` (false for `Typing`).

- [ ] **Step 1: Failing tests** in `flying_fuxx/tests.rs`:
  - `typing_dropped_when_its_topic_has_a_post_in_the_batch`: `coalesce([Typing{7}, Post to Topic(7)])` keeps only the
    post; `coalesce([Typing{7}, Post to Topic(8)])` keeps both.
  - `typing_is_never_retried`: `!retries(&Out::Typing { topic: TopicId(7) })`, `retries(&post("x"))`.
- [ ] **Step 2:** `cargo test -p fuxx flying_fuxx` → fails.
- [ ] **Step 3: Implement.** `run_one` returns `None` on the first error of a non-retried `Out` (logged), before
  `retry_wait`. The tick: started where `remote` is set (pairing success, launch), a `cx.spawn` loop with
  `cx.background_executor().timer(Duration::from_secs(1))` that calls `with_remote(cx, |r, _| (r.typing(now_ms), ()))`
  and ends when `link_gen` changes or `remote` is `None`. `now_ms` from an `Instant` taken when the tick started.
- [ ] **Step 4:** `cargo test -p fuxx flying_fuxx` → pass.
- [ ] **Step 5:** `scripts/gate.sh`; commit `feat(flying): tick the typing sign; never retry it`.

### Task 3: Markdown to Telegram HTML, with a plain fallback

**Files:**
- Create: `crates/fuxx-remote/src/telegram/html.rs`, `crates/fuxx-remote/src/telegram/html_tests.rs`
- Modify: `crates/fuxx-remote/Cargo.toml` (`fuxx-text = { workspace = true }`), `telegram/mod.rs`,
  `telegram/bot.rs` (`send_text`, `edit`, `send_file` with `parse_mode(ParseMode::Html)`; fallback),
  `telegram/bot_tests.rs` (line 176's `parse_mode` assertion becomes `"HTML"`)

**Interfaces:**
- Produces: `pub(crate) fn html(md: &str, max: usize) -> String`; `pub(crate) fn plain_text(md: &str, max: usize) ->
  String` (same blocks, no tags, no escapes); `pub(crate) fn refused_formatting(e: &RemoteError) -> bool`.

- [ ] **Step 1: Failing tests** in `html_tests.rs` (`insta` snapshots where the output is long):
  - `bold_italic_code_link`: `html("**a** *b* `c` [d](https://e.f)", 4096) ==
    "<b>a</b> <i>b</i> <code>c</code> <a href=\"https://e.f\">d</a>"`.
  - `lists_and_headings`: `"# T\n- x\n1. y"` → `"<b>T</b>\n• x\n1. y"`.
  - `fenced_code_with_language`: ```` ```rust\nlet a = 1;\n``` ```` → `<pre><code class="language-rust">let a =
    1;</code></pre>`; an unterminated fence → closed `</code></pre>`.
  - `angle_brackets_and_ampersands_escaped`: `"Vec<String> && x"` → `"Vec&lt;String&gt; &amp;&amp; x"`; also inside
    code and `href`.
  - `quote_table_rule`: quote → `<blockquote>…</blockquote>`; a table → one `<pre>` block of aligned columns; rule →
    `———`.
  - `fits_without_breaking_tags`: a 5 000-character answer with a code block across 4 096 → visible length ≤ 4 096,
    ends with `…`, every opened tag closed (count `<pre>`==`</pre>`, `<code`==`</code>`, `<b>`==`</b>`).
  - `plain_text_has_no_markup`: `plain_text("**a** `b`", 4096) == "a b"`.
  - `refused_formatting_is_the_400`: `Api { code: 400, about: "Bad Request: can't parse entities: …" }` → true;
    other 400s and `TooFast` → false.
- In `bot_tests.rs`: `formatting_refused_sends_plain_once`: the fake answers the first `sendMessage` with that 400 and
  the second with `MESSAGE`; two calls, the second without `parse_mode` and with `plain_text`'s text.
- [ ] **Step 2:** `cargo test -p fuxx-remote html` → fails.
- [ ] **Step 3: Implement.** Render `fuxx_text::markdown::parse(md)` block by block, counting visible characters;
  stop before the block that would pass `max - 1`, and if the first block alone passes it, cut its visible text and
  close its tags; append `…` when anything was cut. Blocks joined with `\n\n`, list items with `\n`. Replaces `fit`
  for text and captions (`fit` goes if nothing else uses it).
- [ ] **Step 4:** `cargo test -p fuxx-remote` → pass.
- [ ] **Step 5:** `scripts/gate.sh` (deny bans, machete); commit `feat(remote): answers formatted on Telegram`.

### Task 4: fuxx's own words shown as written

**Files:**
- Create: `crates/fuxx-remote/src/md.rs`, `crates/fuxx-remote/src/md_tests.rs`
- Modify: `cards.rs` (`Permission: {what}`, its `detail`, `Plan ready: {title}`, `→ {text}`), `push.rs` (the turn
  error, `told`), `questions.rs` (`→ {shown}`), `replies.rs` (`{title}: {current}`, `“{word}”`, `Permission: {what}`,
  `Plan ready: {title}`, task lines, lanes, step), `lib.rs` (`pub use md::plain`), `crates/fuxx/src/flying_fuxx/host.rs`
  (`post` text from errors)

**Interfaces:**
- Consumes: Task 3's `html`, `plain_text`.
- Produces: `pub fn plain(text: &str) -> String` (every ASCII punctuation that markdown reads gets a `\`; a line that
  would start a block — `#`, `-`, `+`, `>`, `1.`, ``` — is escaped at its start).

- [ ] **Step 1: Failing tests** in `md_tests.rs`: `plain_round_trips` (proptest: for any string `s` without control
  characters, `plain_text(&plain(&s), 4096) == s` and `html(&plain(&s), 4096)` has no tags);
  `snake_case_and_globs_literal`: `html(&plain("my_file_name *.rs"), 4096) == "my_file_name *.rs"`.
  In `replies_tests.rs` / `cards_tests.rs`: a tab titled `a_b_c` and a permission `rm *.tmp` show literally after
  `html`.
- [ ] **Step 2:** `cargo test -p fuxx-remote` → the new tests fail.
- [ ] **Step 3: Implement** `plain` and wrap each value fuxx puts into its own lines (list above); the agent's final
  output, question parts and plan preview stay as written. Existing snapshots that change are reviewed, not blindly
  accepted.
- [ ] **Step 4:** `cargo test -p fuxx-remote && cargo test -p fuxx flying_fuxx` → pass.
- [ ] **Step 5:** `scripts/gate.sh`; commit `feat(remote): fuxx's own lines escaped, the agent's words formatted`.

### Task 5: Docs, the review, your check

**Files:**
- Modify: `docs/04-Development/107 - Milestone 11bh - Flying fuxx.md` ("Chores (2026-12-15)"),
  `docs/04-Development/Plans/M11bh Plan - Flying fuxx.md:40` ("Plain text only" → "Formatted (Telegram HTML), since
  the 2026-12-15 chore"), `docs/04-Development/40 - Roadmap.md` (M11bi line: the typing sign; markdown as written),
  `docs/superpowers/specs/2026-12-10-flying-fuxx-design.md` (Discord: the same), `docs/06-Progress-Log/60 - Progress Log.md`

- [ ] **Step 1:** Full `scripts/gate.sh`; no app UI changed, so no screenshot scenes.
- [ ] **Step 2:** One whole-change review on the most capable model; one fix round, test first.
- [ ] **Step 3:** Docs above; commit `docs: Flying fuxx typing sign and formatting (note 107, Progress Log)`.
- [ ] **Step 4:** Your check on the phone (a dev build): "typing…" while a tab works and gone when it answers or asks;
  an answer with bold, a list, code and a link shows formatted.
