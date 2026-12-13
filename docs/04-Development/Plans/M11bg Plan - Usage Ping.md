# M11bg — Usage Ping Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** a bundled fuxx counts itself once per machine: a random ID, the UTC days it was open ≥ 5 s, and one ping a
day to your own Cloudflare Worker + D1 — on by default, told once, with a Settings switch and "Show what's sent".

**Architecture:** a GPUI-free crate `fuxx-ping` holds everything that decides (the ID, the day list, the body, the
reply), sans-IO. The app's `usage_ping` feature does the I/O (state file, `/dev/urandom`, curl) on the updater's
timing, and adds the setting, the notice and the Show sheet. The Worker lives in `fuxx-landing/workers/usage-ping/`
with pure validation and a thin D1 layer. Five tasks; the last deploys (on your word), checks end to end and writes the
docs.

**Tech Stack:** Rust 2024 (workspace crates, `serde`, `serde_json`, `thiserror`; `proptest`, `insta` for tests), GPUI
(pinned rev, untouched), `/usr/bin/curl`; Cloudflare Workers + D1, TypeScript, vitest (fuxx-landing).

**Spec:** `docs/superpowers/specs/2026-12-10-usage-ping-design.md`.

**Refreshed 2026-12-14 against master after Arch 2a–2c** (your "start m11bg"): every name the plan uses still exists
(`updater::{FIRST_CHECK, EVERY, start_schedule, curl_answer}`, `native_notify::is_bundled`, `switch_from_entries`,
`tips_card_button`, `with_help_window`, `OnOff`, `Control`, `Workspace::welcome`, `update_release::current`). What
changed: `civil_date` is already in `fuxx_base::dates` (Arch 2c), so Task 1 no longer moves it; `macos_version` is
still in `main.rs` but already capped (Task 2 still moves it to `fuxx-base`, its second user); and Arch 2c added four
rules every new line keeps (below: one clock, one home, one process runner, the gate script).

## Global Constraints

- The ping carries exactly four fields: `id`, `app`, `macos`, `days`. Nothing else, ever (anti-goal).
- `id`: 16 random bytes from `/dev/urandom`, written as 32 lowercase hex characters; never derived from hardware; never
  changes, also not when the switch goes off and on.
- A day counts when fuxx was open ≥ **5 s** in that **UTC** day; days are `YYYY-MM-DD`; at most **30** wait; only days
  in `[today − 29, today]` are kept or sent.
- Timing: the first ping `updater::FIRST_CHECK` (10 s) after launch, then every `updater::EVERY` (24 h); days are
  recorded at 5 s and then hourly. **Bundled fuxx only** (`native_notify::is_bundled()`): never `cargo run`, tests,
  ui-shots, the daemon or the `fuxx` command.
- **No ping before the notice has been shown**, and none while `usage-ping = off`.
- Failures are silent (one `eprintln!` log line), never retried before the next tick, never block the UI thread.
- Endpoint: `https://telemetry.fuxx.fitzfitz.site/ping`, `POST`, JSON body on curl's stdin (`--data-binary @-`),
  `--max-time 20`. Reply `200 {"saved":["YYYY-MM-DD",…]}`; only the days in `saved` are cleared.
- State file: `~/Library/Application Support/fuxx/usage-ping.json`, written atomically (temp file + rename). If it
  can't be written, nothing is sent (a lost file would mint a new ID and count the machine twice).
- Setting `usage-ping = on|off`, default on (no line written when on). Turning it off deletes the waiting days at once.
- Worker: stores no IP address or user agent (never reads `CF-Connecting-IP` or `User-Agent`); answers OK only after
  the D1 write.
- No new Rust crates beyond the workspace's `serde`, `serde_json`, `thiserror`, `proptest`, `insta`. No `tokio`.
- `fuxx-ping` follows the architecture rules: `[lints] workspace = true`, one door (`lib.rs`), `thiserror` errors,
  newtypes for ids, sibling `tests.rs`, `//!` headers, files ≤ 400 lines (hard cap 800).
- Existing app files grow by at most 50 lines each (`scripts/check-file-size.sh`); new logic goes in new files.
- Per-task gate: **`scripts/gate.sh`** (tests, both clippy runs with `-D warnings`, fmt, file size, deny, the scenes'
  source tests, then a prune).
- Since Arch 2c (note 50, rule 13; `source_scan` fails the gate otherwise): "today" comes from `fuxx_base::clock`
  (`now_unix`; the screenshot scenes freeze it), the home folder from `fuxx_base::paths::home`, every process through
  `fuxx_base::proc` (curl's stdin through `run_capped_outcome`'s input). `fuxx-ping` takes `version.workspace = true`. Task 4 (fuxx-landing): `pnpm test`, `pnpm typecheck` with Node 26 (fnm
  `~/.local/share/fnm/node-versions/v26.8.1`). No screenshot scenes per task.
- Branch `m11bg-usage-ping` off master (fuxx-cli); fuxx-landing works on `main` (its own repo, its own gmail commit
  email already set repo-local). Stage files by name, never `git add -A`. No "ACP" in user-facing text. Example names
  in tests/fixtures come from fuxx-cli itself or are made up.
- Calls made for this plan (beyond the spec): **one notice sheet for new and existing users alike**, shown on the main
  window the first time no Welcome card is open (one code path instead of a welcome-card line plus an after-update
  sheet); `macos_version` moves from `main.rs`
  to `fuxx-base` (second user); the Worker lives in `fuxx-landing/workers/usage-ping/` with its own
  `wrangler.jsonc`.

## Review Focus

1. **A captive-portal Wi-Fi answers 200 with an HTML page** — the days must stay waiting, not be cleared. Task 1 test
   `a_200_that_is_not_our_reply_clears_nothing`.
2. **The Mac's clock is wrong (days in the future, or jumped back)** — waiting days outside `[today − 29, today]` are
   dropped, never sent; the Worker refuses future days and keeps the rest. Task 1 test
   `days_outside_the_window_are_dropped`; Task 4 test `a_future_day_is_refused_and_the_rest_saved`.
3. **The switch goes off while a ping is in flight** — the reply must not bring days back, and the next tick sends
   nothing. Task 1 test `an_ack_after_forgetting_keeps_nothing`; Task 2 test `off_at_send_time_sends_nothing`.
4. **The state file can't be written (no home, unwritable folder)** — no ping, so no fresh ID per launch. Task 2 test
   `an_unwritable_state_sends_nothing`.
5. **Two fuxx processes on one machine** (the app and `fuxx daemon`, or two app instances) — one ID for the machine;
   only the app schedules. Task 2 test `loading_twice_keeps_one_id` and the bundled-app-only guard in `start`.

---

### Task 1: `fuxx-ping` — the ID, the days, the body, the reply

**Files:**
- Create: `crates/fuxx-ping/Cargo.toml`, `crates/fuxx-ping/src/lib.rs` (door), `src/id.rs`, `src/day.rs`,
  `src/state.rs`, `src/wire.rs`, `src/error.rs`, `src/tests.rs`
- Modify: root `Cargo.toml` (`fuxx-ping = { path = "crates/fuxx-ping" }` in `[workspace.dependencies]`)

**Interfaces:**
- Produces (all re-exported from `fuxx_ping`):
  - `struct MachineId([u8; 16])`: `from_bytes([u8; 16]) -> Self`, `Display` (32 lowercase hex), `FromStr` (`Err = PingError::BadId`)
  - `struct UtcDay(i64)` (days since 1970-01-01): `from_unix_secs(i64) -> Self`, `Display` (`YYYY-MM-DD`), `FromStr` (`Err = PingError::BadDay`), `Ord`
  - `struct PingState { id: MachineId, days: Vec<UtcDay>, notice_shown: bool }`:
    `new(id) -> Self`; `record(&mut self, today: UtcDay)`; `prune(&mut self, today: UtcDay)`;
    `due(&self, switch_on: bool) -> bool`; `body(&self, app: &str, macos: &str) -> PingBody`;
    `acknowledge(&mut self, saved: &[UtcDay])`; `forget_days(&mut self)`;
    `to_json(&self) -> String`; `from_json(&str) -> Result<PingState, PingError>`
  - `struct PingBody { id: String, app: String, macos: String, days: Vec<String> }`: `to_json(&self) -> String`
  - `fn read_reply(curl_succeeded: bool, stdout: &str) -> Result<Vec<UtcDay>, PingError>`
  - `const KEEP_DAYS: usize = 30`
  - `enum PingError { BadId, BadDay(String), BadState(String), Offline, Server(u16), BadReply }` (`thiserror`)
  - Uses `fuxx_base::dates::civil_date(day: i64) -> (i64, u32, u32)` (already there since Arch 2c)

- [ ] **Step 1: Write the failing tests** in `crates/fuxx-ping/src/tests.rs`:
  - `machine_id_round_trips` (proptest over `[u8; 16]`: `id.to_string().len() == 32`, parses back equal); `"XYZ"` and
    a 31-char string fail with `BadId`.
  - `utc_day_round_trips` (proptest over `0..200_000i64`); `UtcDay::from_unix_secs(1_765_324_800).to_string() ==
    "2025-12-10"`; `UtcDay::from_unix_secs(1_765_324_799).to_string() == "2025-12-09"`; `"2026-02-30"` fails.
  - `recording_a_day_twice_keeps_one`; `at_most_30_days_wait` (record 40 consecutive days → 30, newest kept).
  - `days_outside_the_window_are_dropped`: days `today+1` and `today−30` recorded, then `prune(today)` → neither left.
  - `due_needs_the_switch_the_notice_and_a_day`: `due(true)` only when `notice_shown` and `days` non-empty.
  - `the_body_has_exactly_four_fields`: `insta::assert_snapshot!(state.body("0.14.4", "26.5").to_json())` with id
    bytes `[0x7f; 16]` and days `2026-12-08`, `2026-12-10` →
    `{"id":"7f7f…7f","app":"0.14.4","macos":"26.5","days":["2026-12-08","2026-12-10"]}`.
  - `acknowledge_clears_only_saved_days`: days A, B; ack `[A]` → `[B]`; a day C recorded after the body was built and
    not in `saved` stays.
  - `an_ack_after_forgetting_keeps_nothing`: `forget_days()` then `acknowledge(&[A])` → `days` empty, `id` unchanged.
  - `state_round_trips_through_json`; `from_json("{")` is `BadState`.
  - `read_reply`: `(true, "{\"saved\":[\"2026-12-10\"]}\n200")` → `Ok([2026-12-10])`;
    `a_200_that_is_not_our_reply_clears_nothing`: `(true, "<html>…</html>\n200")` → `Err(BadReply)`;
    `(false, "\n000")` → `Err(Offline)`; `(false, "x\n503")` → `Err(Server(503))`.

- [ ] **Step 2: Run them to see them fail**
  Run: `cargo test -p fuxx-ping` — Expected: does not compile (crate empty).

- [ ] **Step 3: Implement** the interfaces above. `UtcDay`'s `Display` uses `fuxx_base::dates::civil_date`; its
  `FromStr` checks the date round-trips (so `2026-02-30` fails). `record` inserts sorted and unique, then keeps the
  newest `KEEP_DAYS`. `prune` keeps `today − 29 ..= today`. Wire types are `serde` structs in `wire.rs`; the state file
  is `{"version":1,"id":"…","days":[…],"notice_shown":bool}`. `read_reply` splits the last line as the status code (as
  `updater::curl_answer` does), requires 2xx **and** a body that parses as `{"saved":[…]}`.

- [ ] **Step 4: Run the tests** — `cargo test -p fuxx-ping -p fuxx-base`, then `cargo test --workspace`. Expected: PASS.

- [ ] **Step 5: Gate and commit**
  Run the per-task gate. `git add` the new crate's files, `Cargo.toml`, `Cargo.lock`, the `insta` snapshot;
  `git commit -m "M11bg Task 1: fuxx-ping — id, UTC days, body, reply"`.

---

### Task 2: the app side — state file, recording, sending

**Files:**
- Create: `crates/fuxx/src/usage_ping/mod.rs` (door), `usage_ping/host.rs` (state file, urandom, curl),
  `usage_ping/schedule.rs` (timers), `usage_ping/tests.rs`
- Create: `crates/fuxx-base/src/os.rs` (+ `os_tests.rs`); Modify: `crates/fuxx-base/src/lib.rs`,
  `crates/fuxx/src/main.rs` (use `fuxx_base::os::macos_version`, delete its copy; `mod usage_ping;`; call
  `usage_ping::start(cx)` next to `updater::start_schedule(cx)`)
- Modify: `crates/fuxx/Cargo.toml` (`fuxx-ping = { workspace = true }`)

**Interfaces:**
- Consumes: Task 1's `fuxx_ping::*`; `updater::{FIRST_CHECK, EVERY}`; `native_notify::is_bundled()`;
  `fuxx_base::proc::run_capped_outcome(command, input, cap)`.
- Produces:
  - `usage_ping::start(cx: &mut App)` — no-op unless bundled
  - `usage_ping::preview(app: &str, macos: &str) -> Option<String>` — the next body's JSON, from `PingState::body`
  - `usage_ping::forget_days()` — loads, `forget_days`, saves
  - `usage_ping::mark_notice_shown()`; `usage_ping::notice_due() -> bool` (state loads and `!notice_shown`)
  - `pub(crate) const PING_URL: &str = "https://telemetry.fuxx.fitzfitz.site/ping"`
  - `host::state_path(home: &Path) -> PathBuf`; `host::load_or_create(dir: &Path) -> Result<PingState, PingError>`;
    `host::save(dir: &Path, state: &PingState) -> Result<(), PingError>`; `host::send(body_json: &str) -> Result<Vec<UtcDay>, PingError>`
  - `schedule::tick_record(dir: &Path, today: UtcDay)`;
    `schedule::tick_send(dir: &Path, switch_on: bool, today: UtcDay, send: impl FnOnce(&str) -> Result<Vec<UtcDay>, PingError>) -> Sent`
    with `enum Sent { Nothing, Forgot, Saved(usize), Failed }`
  - `fuxx_base::os::macos_version() -> Option<String>` (moved as is: `sw_vers` through `proc::run_plain`, 5 s cap)
  - `host::state_dir() -> Option<PathBuf>`: `paths::home()` joined `Library/Application Support/fuxx` (none: no ping)

- [ ] **Step 1: Write the failing tests** in `usage_ping/tests.rs` (scratch dirs via `fuxx_base::test_temp::dir`):
  - `loading_twice_keeps_one_id`: `load_or_create(dir)` twice → same `id`; the file exists after the first.
  - `a_corrupt_file_is_replaced_once`: write `"{"`; `load_or_create` → new state saved; a second load → same id.
  - `an_unwritable_state_sends_nothing`: `dir` is a file path (not a folder) → `load_or_create` is `Err`, and
    `tick_send(dir, true, today, sender)` returns `Sent::Nothing` without calling `sender`.
  - `off_at_send_time_sends_nothing`: state with days and `notice_shown`, `switch_on = false` → sender not called,
    `Sent::Forgot`, days cleared.
  - `a_saved_reply_clears_those_days`: sender returns `Ok([day])` → `Sent::Saved(1)`, that day gone from the file,
    others kept.
  - `a_failed_send_keeps_the_days`: sender returns `Err(Offline)` → `Sent::Failed`, file unchanged.
  - `no_ping_before_the_notice`: `notice_shown = false` → sender not called, days kept.
  - `os_tests.rs`: `macos_version` is `Some` and every dot-separated part parses as a number on the build machine.

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx usage_ping` — Expected: does not compile.

- [ ] **Step 3: Implement.**
  - `host::load_or_create`: read `state_path`; missing or `BadState` → `PingState::new(MachineId::from_bytes(16 bytes
    from /dev/urandom))`, saved before returning. `save`: create the folder, write `usage-ping.json.tmp`, rename.
  - `host::send`: `/usr/bin/curl -sS --max-time 20 -X POST -H "Content-Type: application/json" --data-binary @- -w
    "\n%{http_code}" PING_URL`, body on stdin, through `run_capped_outcome` (25 s cap), then `fuxx_ping::read_reply`.
  - "today" is `UtcDay::from_unix_secs(fuxx_base::clock::now_unix() as i64)`, read once per tick.
  - `tick_record`: load, `record(today)`, `prune(today)`, save. `tick_send` as tested: load (error → `Nothing`) → if
    `!switch_on` { `forget_days`, save, `Forgot` } → `prune` → if `!due` → `Nothing` → body (`app` =
    `update_release::current()`, `macos` = `macos_version()` or `"unknown"`) → `send` → on `Ok(saved)` reload,
    `acknowledge(&saved)`, save. One `eprintln!("[fuxx] usage ping: …")` line per outcome.
  - `start`: bundled only; background timers: record at 5 s then every hour; send at `FIRST_CHECK` then every
    `EVERY`, reading `Appearance::usage_ping` (Task 3) on the main thread each time; all file and network work on the
    background executor.

- [ ] **Step 4: Run the tests** — `cargo test -p fuxx usage_ping`, `cargo test --workspace` — Expected: PASS.

- [ ] **Step 5: Gate and commit** — per-task gate;
  `git commit -m "M11bg Task 2: usage_ping — state file, daily ping on the updater's timing (macos_version to fuxx-base)"`.

---

### Task 3: the switch, the notice and "Show what's sent"

**Files:**
- Create: `crates/fuxx/src/usage_ping/notice.rs` (the notice sheet and the Show sheet), `usage_ping/prefs_row.rs`
  (the "Show what's sent" button element)
- Modify: `crates/fuxx/src/appearance.rs` (`pub usage_ping: bool`, `usage_ping_from_entries` via
  `switch_from_entries(entries, "usage-ping", true)`), `crates/fuxx/src/prefs.rs` (`usage_ping_values(on)`: none when
  on, `["off"]` when off), `crates/fuxx/src/preferences.rs` (`OnOff::UsagePing`, `Control::UsagePingShow`, a General
  group), `crates/fuxx/src/ui_shots/harness.rs` (`usage_ping: true`), `crates/fuxx/src/usage_ping/schedule.rs`
  (read the switch; show the notice), their sibling tests files

**Interfaces:**
- Consumes: Task 2's `preview`, `forget_days`, `notice_due`, `mark_notice_shown`; `crate::with_help_window`;
  `Workspace::welcome`.
- Produces: `Appearance::usage_ping: bool`; `prefs::usage_ping_values(on: bool) -> Vec<String>`;
  `notice::NOTICE_TITLE`, `notice::NOTICE_TEXT`, `notice::show_notice(cx: &mut App)`,
  `notice::show_what_is_sent(cx: &mut App)`.

Copy, exact:
- General group title `"Usage ping"`; switch label `"Send a daily usage ping"`; note `"One anonymous ping a day so
  fuxx knows how many people use it."`; button label `"Show what's sent"`, note `"The exact data of the next ping."`
- Notice sheet: title `"fuxx sends an anonymous daily ping"`; text `"So we know how many people use fuxx. It sends a
  random ID made on this Mac, the fuxx version, the macOS version, and the days fuxx was open. Nothing about your
  files, commands, agents or you. Turn it off in Settings › General › Usage ping."`; buttons `["OK", "Settings…"]`
  (Settings… opens Preferences on General).
- Show sheet: title `"The next usage ping"`; detail = `preview(…)` JSON, or `"Nothing waiting to send."` when there are
  no days, or `"The usage ping is off."` when off.

- [ ] **Step 1: Write the failing tests**
  - `appearance_tests.rs`: `usage_ping_is_on_by_default`; `usage-ping = off` → `false`; a bad value warns.
  - `prefs_tests.rs`: `usage_ping_values(true) == []`, `usage_ping_values(false) == ["off"]`.
  - the `preferences` tests file: `OnOff::UsagePing.key() == "usage-ping"`; the General section lists
    `Switch(OnOff::UsagePing)` then `UsagePingShow` under `"Usage ping"`.
  - `usage_ping/tests.rs`: `the_notice_names_every_field` (the text contains "random ID", "fuxx version", "macOS
    version", "days"); `show_reads_the_same_body_as_send` (`preview` equals `PingState::body(..).to_json()` for the
    same state); `turning_off_forgets_days_at_once` (`forget_days()` → file has no days, same id).

- [ ] **Step 2: Run them to see them fail** — `cargo test -p fuxx usage_ping appearance prefs preferences`.

- [ ] **Step 3: Implement.** The switch writes through the existing `OnOff` path; on toggling it off, call
  `usage_ping::forget_days()` on the background executor. The Show button is built in `prefs_row.rs` like
  `tips_card_button` and opens `show_what_is_sent`. The notice: the send tick, when `notice_due()`, calls
  `show_notice` through `with_help_window` only if that window's `welcome` is `None` (else it tries again next tick),
  then `mark_notice_shown()`; the ping waits for the next tick. Keep `preferences.rs` growth ≤ 50 lines.

- [ ] **Step 4: Run the tests** — `cargo test --workspace` — Expected: PASS.

- [ ] **Step 5: Gate and commit** —
  `git commit -m "M11bg Task 3: usage-ping switch, one-time notice, Show what's sent"`.

---

### Task 4: the Worker and the site entry (fuxx-landing)

**Files (in `../fuxx-landing`, the sibling repo):**
- Create: `workers/usage-ping/wrangler.jsonc`, `workers/usage-ping/migrations/0001_init.sql`,
  `workers/usage-ping/src/validate.ts`, `workers/usage-ping/src/index.ts`, `tests/usage-ping.test.ts`
- Modify: `src/content/inventory.ts` (group J: `{ id: 'j-usage-ping', group: 'J', text: 'Counts installs with one
  anonymous daily ping you can see and turn off.' }`), `src/content/faq.ts` (a "Does fuxx collect data?" entry, its
  `rests: ['j-usage-ping']`, listing the four fields and how to turn it off)

**Interfaces:**
- Produces: `validate(body: unknown, nowMs: number): { ok: true; ping: Ping; days: string[]; refused: string[] } | { ok: false; reason: string }`
  where `Ping = { id: string; app: string; macos: string }`; `handle(request: Request, db: Db, nowMs: number): Promise<Response>`
  with `Db = { save(ping: Ping, days: string[], nowIso: string): Promise<void> }` (D1-backed in `index.ts`, faked in tests).

Rules: `id` matches `^[0-9a-f]{32}$`; `app` and `macos` match `^[0-9A-Za-z.+-]{1,32}$`; `days` is an array of at most
30 strings `YYYY-MM-DD` that are real dates; a day after today (UTC) or before today − 29 goes to `refused`, not
`days`; any other field → `{ ok: false }`. `POST /ping` only (else 405); bad body 400; OK →
`200 {"saved":[…days]}` after `db.save`. Schema:
`machines(id TEXT PRIMARY KEY, first_seen TEXT, last_seen TEXT, app TEXT, macos TEXT)`,
`days(id TEXT, day TEXT, PRIMARY KEY (id, day))`; `save` = one `DB.batch` of an upsert on `machines` and
`INSERT OR IGNORE` per day. `wrangler.jsonc`: name `fuxx-usage-ping`, `main: "src/index.ts"`, the landing's
compatibility date, route `{ "pattern": "telemetry.fuxx.fitzfitz.site", "custom_domain": true }`,
`d1_databases: [{ binding: "DB", database_name: "fuxx-usage", database_id: "<filled at deploy>", migrations_dir: "migrations" }]`.

- [ ] **Step 1: Write the failing tests** in `tests/usage-ping.test.ts`: a valid body saves and answers
  `{"saved":[…]}`; `a_future_day_is_refused_and_the_rest_saved`; an extra field (`"ip"`) → 400 and nothing saved; a
  bad id → 400; `GET` → 405; 31 days → 400; a fake `save` that rejects → 500 and nothing claimed saved; a request with
  `CF-Connecting-IP` and `User-Agent` set → the fake `save` receives only `id`, `app`, `macos` and the days. The
  existing inventory/FAQ coverage tests pass with the new entries.
- [ ] **Step 2: Run** `pnpm test` (Node 26) — Expected: the new file fails (no module).
- [ ] **Step 3: Implement** `validate.ts`, `index.ts` (`export default { fetch(req, env) { return handle(req, d1Db(env.DB), Date.now()) } }`), the migration, the config, the site entries.
- [ ] **Step 4: Run** `pnpm test` and `pnpm typecheck` — Expected: PASS.
- [ ] **Step 5: Commit** in fuxx-landing (by name):
  `git commit -m "Usage ping Worker (D1, no IPs) + the site's telemetry entry"`. Don't push or deploy yet (Task 5).

---

### Task 5: deploy, check end to end, review, docs

- [ ] **Step 1: Ask the user before anything goes live.** Then, in fuxx-landing: `wrangler d1 create fuxx-usage` (put
  the printed id in `workers/usage-ping/wrangler.jsonc`), `wrangler d1 migrations apply fuxx-usage --remote -c
  workers/usage-ping/wrangler.jsonc`, `wrangler deploy -c workers/usage-ping/wrangler.jsonc`.
- [ ] **Step 2: Check the Worker live:** `curl -sS -X POST https://telemetry.fuxx.fitzfitz.site/ping -H
  'Content-Type: application/json' --data-binary '{"id":"00000000000000000000000000000000","app":"0.0.0","macos":"0","days":["<today>"]}'`
  → `{"saved":["<today>"]}`; then `wrangler d1 execute fuxx-usage --remote --command "SELECT * FROM machines"` shows
  that row and no IP column; delete the test rows.
- [ ] **Step 3: Check the app end to end:** `scripts/bundle-mac.sh --app-only`, open the built `fuxx.app`; the notice
  appears once (user confirms on screen); after the first send tick, D1 has this Mac's id and today; Settings ›
  General › Usage ping › Show what's sent shows the same id; turning it off empties the file's days. Delete this Mac's
  test rows.
- [ ] **Step 4:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model; one fix wave;
  the full screenshot run again. `cargo machete`.
- [ ] **Step 5: Docs:** note `105 - Milestone 11bg - Usage Ping.md` (status, checklist, on-screen check list), Roadmap
  status, Plan Tracker's next action (M11bj), a Progress Log entry, this plan's boxes. Merge to master; push and
  `pnpm ship` the site only on the user's word.
