# Compaction notice, Codex and opencode usage, the usage icon — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Native Claude or Codex tab says when its agent compacts (one line that changes in place); Codex's
View Usage shows its windows from the start; opencode's shows its last 7 days' cost, tokens and sessions; an agent with
nothing to show has no usage icon.

**Architecture:** The two clients (`crates/fuxx-acp`, `crates/fuxx-codex`, both GPUI-free) turn the agents' reports
into one new event, `AcpEvent::Compaction`; the app's translator passes it on as `Event::Compaction`, and the
conversation keeps it as a notice row whose words change (a small new module holds the words and the rule). Codex's
limits come from a new action the tab writes when it opens View Usage (and the client sends once the thread opens).
opencode's usage is a probe like Claude's, its code in opencode's own provider file; a `Provider::has_usage` decides
the icon.

**Tech Stack:** Rust, GPUI (pinned), serde_json, insta (existing snapshots), the ui-shots scenes.

**Spec:** `docs/superpowers/specs/2026-12-05-compaction-and-usage-design.md`

## Global Constraints

- A chore under M11aw, built on master; recorded in note 97 "Chores after M11aw"; Progress Log entry; Features line.
- Exact words (spec): **"Compacting conversation…"** · **"Conversation compacted · earlier details are kept only as a
  summary"** · **"Couldn't compact: ‹reason›"** (no reason: **"Couldn't compact"**) · **"Compaction stopped"**.
- opencode's panel: one group **"Last 7 days"** from `opencode stats --days 7`: **"Cost: $0.00"**, **"Tokens: 178.8K
  in · 1.5K out"**, **"Sessions: 9"** (values as read).
- Never "ACP" in anything a person reads. Provider-specific code stays in provider files (`src/providers/<agent>.rs`,
  `src/providers/acp/native_agents.rs`, the crates' profiles).
- Existing `.rs` files grow ≤ +50 net lines; new files ≤ 800 (`scripts/check-file-size.sh`); tests in sibling files
  for new modules.
- Per-task gate: `cargo test --bin fuxx`, `cargo test -p fuxx-acp -p fuxx-codex`, both `cargo clippy` runs (no new
  warnings), `cargo fmt --check`, `scripts/check-file-size.sh`. Stage files by name; no Co-Authored-By.

## Review Focus

1. A compaction that never gets its end (the agent dies, Codex's turn is interrupted mid-compaction): the line must
   not pulse forever; at the turn's end it reads "Compaction stopped". (Task 2 test.)
2. The same end reported twice (Claude's adapter says it can duplicate): one line, unchanged. (Task 2 test.)
3. An end with no start (a reopened conversation's replay): one done line, no stray "Compacting…". (Task 2 test.)
4. Codex not logged in, or its limits read fails: nothing breaks, no event; the panel keeps today's words. (Task 3
   test.)
5. opencode missing or its stats look different: the reader errs and the panel says "Couldn't read usage" (today's
   failed reading), never a half-filled or wrong row. (Task 4 test.)

---

### Task 1: The clients report compaction

**Files:**
- Modify: `crates/fuxx-acp/src/wire/updates.rs` (a `CompactionUpdate` kind), `crates/fuxx-acp/src/session/updates.rs`
  (main session only; lanes ignore it), `crates/fuxx-acp/src/event/mod.rs` (the event and its state)
- Modify: `crates/fuxx-codex/src/session/items.rs` (`contextCompaction` items, live and in `replay`)
- Test: `crates/fuxx-acp/tests/updates.rs`, `crates/fuxx-codex/tests/client.rs`

**Interfaces:**
- Produces: `AcpEvent::Compaction { id: String, state: CompactionState }` and
  `pub enum CompactionState { Running, Done, Failed(String), Stopped }` (exported from `fuxx_acp` beside `AcpEvent`).
- Wire: `{"sessionUpdate":"compaction_update","compactionId":"c1","status":"in_progress"|"completed"|"failed"|
  "cancelled","error"?:"…"}` → Running / Done / Failed(error or "") / Stopped; another status → nothing.
  `compaction_summary_chunk` stays `Other` (not shown). Codex: `item/started` with `item.type == "contextCompaction"`
  → Running (id = `item.id`); `item/completed` → Done; in `replay`, a `contextCompaction` item → Done.

- [ ] **Step 1: Write the failing tests**

```rust
// crates/fuxx-acp/tests/updates.rs
#[test]
fn compaction_updates_become_compaction_events() {
    // in_progress, completed, failed with an error, cancelled, an unknown status, a summary chunk
    // → Running, Done, Failed("context too long"), Stopped, nothing, nothing (ids kept: "c1".."c4")
}
#[test]
fn a_subagents_compaction_is_not_the_tabs() { /* a compaction_update naming a lane's session → no event */ }

// crates/fuxx-codex/tests/client.rs
#[test]
fn context_compaction_items_report_compaction() {
    // item/started {type: contextCompaction, id: "k1"} → Compaction { id: "k1", state: Running };
    // item/completed of it → Done
}
#[test]
fn a_resumed_threads_compaction_is_replayed_done() { /* thread/resume's turns hold a contextCompaction item → Done */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fuxx-acp --test updates compaction; cargo test -p fuxx-codex --test client compaction`
Expected: FAIL (no `AcpEvent::Compaction`).

- [ ] **Step 3: Implement** the wire kind (fields `compaction_id`, `status`, `error: Option<String>`), its arm in
  `on_update` (and none in `on_lane_update`), the event, and Codex's three places.

- [ ] **Step 4: Run them to see them pass**, then the crates' whole suites.

Run: `cargo test -p fuxx-acp -p fuxx-codex`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/fuxx-acp/src/wire/updates.rs crates/fuxx-acp/src/session/updates.rs crates/fuxx-acp/src/event/mod.rs \
  crates/fuxx-acp/tests/updates.rs crates/fuxx-codex/src/session/items.rs crates/fuxx-codex/tests/client.rs
git commit -m "Compaction Task 1: Claude's and Codex's clients report compaction"
```

### Task 2: The compaction line in the chat

**Files:**
- Create: `src/agent_compaction.rs` (the words and `outcome`), `src/agent_compaction/tests.rs`
- Modify: `src/providers/mod.rs` (`Event::Compaction`, `Compaction`), `src/providers/acp/adapter.rs` (convert),
  `src/agent_conversation.rs` (apply; end at turn's end), `src/agent_rows.rs` (the pulse), `src/main.rs` (`mod`)

**Interfaces:**
- Consumes: Task 1's `AcpEvent::Compaction { id, state }`, `CompactionState`.
- Produces: `Event::Compaction { id: String, state: Compaction }`,
  `pub enum Compaction { Running, Done, Failed(String), Stopped }` in `crate::providers`;
  in `crate::agent_compaction`: `pub const COMPACTING: &str`, `pub const COMPACTED: &str`, `pub const STOPPED: &str`,
  `pub fn outcome(state: &Compaction) -> Option<String>` (None for Running; Failed("") → "Couldn't compact").
- The conversation: Running (not already running that id, not finished) → `Item::Notice(COMPACTING)`; an end for the
  running id → that notice says `outcome` in place (`replace_notice`); an end with nothing running → its notice is
  added; any report for a finished id → nothing; `Event::TurnDone` while one runs → it says `STOPPED`. The row
  of a notice that says `COMPACTING` pulses like the Thinking row (`agent_chat::thinking_opacity`).

- [ ] **Step 1: Write the failing tests** (`src/agent_compaction/tests.rs`, through `AgentConversation::apply`)

```rust
#[test] fn the_words() {
    assert_eq!(COMPACTING, "Compacting conversation\u{2026}");
    assert_eq!(outcome(&Compaction::Done).as_deref(),
        Some("Conversation compacted \u{b7} earlier details are kept only as a summary"));
    assert_eq!(outcome(&Compaction::Failed("too long".into())).as_deref(), Some("Couldn't compact: too long"));
    assert_eq!(outcome(&Compaction::Failed(String::new())).as_deref(), Some("Couldn't compact"));
    assert_eq!(outcome(&Compaction::Stopped).as_deref(), Some("Compaction stopped"));
    assert_eq!(outcome(&Compaction::Running), None);
}
#[test] fn one_line_changes_in_place() { /* Running then Done → exactly one Notice, saying COMPACTED */ }
#[test] fn a_second_end_changes_nothing() { /* Running, Done, Failed("x") → one Notice, COMPACTED (Focus 2) */ }
#[test] fn an_end_without_a_start_adds_its_line() { /* Done alone → one Notice COMPACTED, no COMPACTING (Focus 3) */ }
#[test] fn the_turns_end_stops_a_running_compaction() { /* Running then TurnDone → STOPPED (Focus 1) */ }
#[test] fn the_translator_passes_it_on() { /* AcpEvent::Compaction{"c1", Done} → Event::Compaction{"c1", Done}; in a
    replay it lands in the past, as other events do */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --bin fuxx agent_compaction`
Expected: FAIL (no module).

- [ ] **Step 3: Implement** as the Interfaces say; the conversation's part stays a few lines (its state: the id
  running, if any, and the finished ids).

- [ ] **Step 4: Run them to see them pass**, then the gate.

Run: `cargo test --bin fuxx`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/agent_compaction.rs src/agent_compaction/tests.rs src/providers/mod.rs src/providers/acp/adapter.rs \
  src/agent_conversation.rs src/agent_rows.rs src/main.rs
git commit -m "Compaction Task 2: one line that says the agent is compacting, then how it went"
```

### Task 3: Codex's limits, asked for

**Files:**
- Modify: `crates/fuxx-acp/src/event/mod.rs` (`AcpAction::ReadLimits`), `crates/fuxx-acp/src/session/` (the ACP client
  ignores it), `crates/fuxx-codex/src/session/mod.rs` (`Pending::Limits`; asked once the thread opens and on the
  action), `src/providers/mod.rs` (`Action::ReadLimits`), `src/providers/acp/actions.rs`, `src/providers/claude.rs`,
  `src/providers/agy.rs` (they write nothing for it), `src/agent_box_menus.rs` (`open_usage` writes it)
- Modify: `src/ui_shots/native_agents.rs` (`codex_ids`: the recording's ids after the new request)
- Test: `crates/fuxx-codex/tests/client.rs`, `src/providers/acp/tests/mod.rs`

**Interfaces:**
- Produces: `AcpAction::ReadLimits`, `Action::ReadLimits`. Codex: request `account/rateLimits/read` (params `{}`) in
  `opened` (after `thread/start` / `thread/resume` answers) and on `ReadLimits` once opened; its answer →
  `menus::rate_windows(&result)` as `AcpEvent::RateLimit`s (the answer has the same `rateLimits` key); an error answer
  → nothing. The request ids after it move by one (turn/start becomes 6): update `codex_ids` and any test that
  numbers them.

- [ ] **Step 1: Write the failing tests**

```rust
// crates/fuxx-codex/tests/client.rs
#[test]
fn the_limits_are_asked_once_the_thread_opens() {
    // after thread/start's answer: a line with method "account/rateLimits/read"; its answer
    // {"rateLimits":{"primary":{"usedPercent":0,"windowDurationMins":1440,"resetsAt":1796515181},
    //  "secondary":{"usedPercent":0,"windowDurationMins":10080,"resetsAt":1797033581}}}
    // → two AcpEvent::RateLimit, as account/rateLimits/updated gives today
}
#[test]
fn read_limits_asks_again() { /* act(ReadLimits) after opening → one account/rateLimits/read line */ }
#[test]
fn a_failed_limits_read_says_nothing() { /* an error answer → no events (Focus 4) */ }

// src/providers/acp/tests/mod.rs
#[test]
fn read_limits_reaches_codex_only() {
    // codex's translator encodes Action::ReadLimits to a line; claude+acp's, opencode's encode nothing
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fuxx-codex --test client limits; cargo test --bin fuxx read_limits`
Expected: FAIL.

- [ ] **Step 3: Implement**; `open_usage` writes `Action::ReadLimits` before its probe check (a tab with no process
  writes nothing, as `write` already does).

- [ ] **Step 4: Run them to see them pass**, then the gate and the `codex-turn` scene.

Run: `cargo test -p fuxx-codex && cargo test --bin fuxx && scripts/ui-shots.sh codex-turn`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add <the files above, by name>
git commit -m "Compaction Task 3: Codex's usage windows are asked for, not waited for"
```

### Task 4: opencode's usage and the usage icon

**Files:**
- Create: `src/providers/opencode.rs` (`usage_probe`, `read_usage`), `src/providers/fixtures/opencode-stats.txt`
  (the 7-day output recorded 2026-12-05)
- Modify: `src/providers/acp/provider.rs` (`Look::Own` gains `usage: OwnUsage`; `usage_probe`, `read_usage`,
  `has_usage` follow it), `src/providers/acp/native_agents.rs` (Codex `Asked`, opencode `Probe`, Gemini `None`),
  `src/providers/acp/added.rs` (`None`), `src/providers/mod.rs` (`fn has_usage(&self) -> bool`, default
  `self.usage_probe().is_some()`; `mod opencode`), `src/agent_box.rs` (no gauge without `has_usage`)
- Test: `src/providers/opencode.rs`'s sibling `src/providers/opencode/tests.rs`, `src/providers/acp/tests/mod.rs`

**Interfaces:**
- Produces: `pub(super) enum OwnUsage { None, Asked, Probe { probe: fn() -> Probe, read: fn(&str) ->
  Result<Vec<UsageGroup>, String> } }`; `crate::providers::opencode::{usage_probe() -> Probe, read_usage(&str) ->
  Result<Vec<UsageGroup>, String>}`; `Provider::has_usage`.
- opencode's probe: argv `["opencode", "stats", "--days", "7"]`, no stdin, no `until`, no env. Its reader: the boxed
  table's rows (`│Label   value │`), labels `Sessions`, `Total Cost`, `Input`, `Output`; one `UsageGroup { name:
  "Last 7 days", about: None, limits }` with `UsageLimit::Text` rows `Cost: ‹v›`, `Tokens: ‹in› in · ‹out› out`,
  `Sessions: ‹n›`, each only when read; none read → `Err("Couldn't read opencode's stats")`.

- [ ] **Step 1: Write the failing tests**

```rust
// src/providers/opencode/tests.rs
#[test]
fn the_seven_days_from_its_stats() {
    let groups = read_usage(include_str!("../fixtures/opencode-stats.txt")).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Last 7 days");
    assert_eq!(groups[0].limits, vec![
        UsageLimit::Text("Cost: $0.00".into()),
        UsageLimit::Text("Tokens: 178.8K in \u{b7} 1.5K out".into()),
        UsageLimit::Text("Sessions: 9".into()),
    ]);
}
#[test]
fn other_output_is_an_error() {
    for out in ["", "Error: not found", "│Nothing  here │"] { assert!(read_usage(out).is_err(), "{out:?}"); }
}

// src/providers/acp/tests/mod.rs
#[test]
fn which_agents_have_usage() {
    // claude+acp, agy+acp, codex, opencode: has_usage; gemini and an added agent: not.
    // opencode's usage_probe argv == ["opencode","stats","--days","7"]; codex's usage_probe is None.
}
```

  Replace the existing line `assert!(by_name("opencode").unwrap().usage_probe().is_none());`
  (`src/providers/acp/tests/mod.rs:874`) with the new expectation.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test --bin fuxx opencode; cargo test --bin fuxx which_agents_have_usage`
Expected: FAIL.

- [ ] **Step 3: Implement**; the gauge (`agent_box.rs`, `"usage-button"`) is left out when the tab's provider has no
  usage (its limit-warning badge with it).

- [ ] **Step 4: Run them to see them pass**, then the gate.

Run: `cargo test --bin fuxx`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/providers/opencode.rs src/providers/opencode/tests.rs src/providers/fixtures/opencode-stats.txt \
  src/providers/acp/provider.rs src/providers/acp/native_agents.rs src/providers/acp/added.rs src/providers/mod.rs \
  src/agent_box.rs src/providers/acp/tests/mod.rs
git commit -m "Compaction Task 4: opencode's last 7 days in View Usage; no usage icon with nothing to show"
```

### Task 5: Scenes, review, docs

**Files:**
- Modify: `src/ui_shots/native_agents.rs` (new scenes), `src/ui_shots/agent_box.rs` (usage panels) — or a new sibling
  scenes file if either would pass +50
- Modify: `docs/04-Development/97 - Milestone 11aw - Accounts.md`, `docs/06-Progress-Log/60 - Progress Log.md`,
  `docs/01-Overview/11 - Features.md`

- [ ] **Step 1: Scenes** (both themes): `native-compacting` (a Claude Native tab fed `compaction_update`
  `in_progress`: the line says "Compacting conversation…"), `native-compacted` (then `completed`: the done line, one
  row), `codex-usage` (a Codex tab's View Usage after the limits answer: two windows), `opencode-usage` (the panel from
  the fixture: "Last 7 days", three rows), `gemini-no-usage` (a Gemini tab's box has no `usage-button`).
  Run: `scripts/ui-shots.sh --changed <base>` and the five new scenes; Expected: all pass; look at the PNGs.
- [ ] **Step 2: The whole-branch review** (most capable model), one fix pass (each fix RED→GREEN), the scenes again.
- [ ] **Step 3: Docs:** note 97 "Chore after M11aw: compaction and usage" (what was built, rulings, on-screen check
  items continuing after 13: a long Claude Native conversation compacts and the line shows then settles; Codex's View
  Usage shows windows before the first message; opencode's shows its 7 days; a Gemini tab has no usage icon), a
  Progress Log entry, a Features line under G.
- [ ] **Step 4: Commit** `Compaction: scenes and docs`; grep the outgoing diff for private names and emails; delete
  the PNGs, `target/ui-shots/failed`, and the plan's workspace at the end.
