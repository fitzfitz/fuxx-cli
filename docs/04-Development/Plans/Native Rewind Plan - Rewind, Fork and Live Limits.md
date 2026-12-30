# Rewind, Fork and live limits in Native tabs: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (AGENTS.md, "How a milestone is built"). Steps use checkbox (`- [ ]`)
> syntax for tracking.

**Goal:** a Claude tab in Native gets the Rewind and Fork that Terminal Agentic has, and its usage limits (the Fable week too) move while it works.

**Architecture:** both are one protocol request, `session/fork` with a cursor, sent when a branch's process opens. The client (`fuxx-acp`) says where
each of your messages can be cut; the translator turns that into the message's id; the tab's existing Rewind and Fork flow does the rest. Limits come
from the `quota/status_update` notification: the shape is read in `wire/`, the names are Claude's profile's.

**Tech Stack:** Rust 2024, no new crate from outside (`fuxx-acp` takes `fuxx-base` for its RFC 3339 reader).

**Spec:** this file ("Decisions") and your words, 2026-12-30: "kerjain 2 point ini dari master langsung di worktree". A chore, written up in note 126.

**Branch:** `native-rewind-fork`, off master `b9555365`.

## Checked first (2026-12-30: `claude-agent-acp` 0.120.1, `agy acp` 1.6.6, real sessions in a scratch folder)

| Question | Answer |
|---|---|
| Can Claude's fork end before one of your messages? | Yes: `session/fork` with `cursorId: "before:<message>"`. The agent then knows only what came before. |
| From a new process, without loading the session first? | Yes. |
| At a turn that was stopped half way? | Yes. |
| Who gets a cursor? | Every message but the first, and but one that starts with `/`. Live: early in its turn. In a replay: beside the message. |
| Do the old cursors work on the fork? | **No** (-32602): the fork's messages have new ids. They still work on the conversation they came from, which is kept. |
| Files? | Not undone: the adapter has no request for it. |
| agy? | Its fork **ignores the position** and copies the whole chat, and it announces no cursors. So agy keeps Edit. |
| Limits | Pushed unasked during a turn, when they change. The first push can lack the Fable week; a later one has it. agy: unknown method. |

## Decisions

- **A message's id says which conversation it is in**: `<session>/<cursor>`, and `<session>/` for the first message. After a rewind the messages kept
  in the chat still name the conversation they came from, so a second rewind forks from that one.
- **The first message** has nothing before it: rewinding it opens a fresh session (`Branch::at` None), as in Terminal Agentic.
- **A branch that doesn't open never becomes a fresh conversation**, nor the whole old one: refused, failed to start, or its process replaced first (the
  review widened this from "refused"). A rewind puts the old chat back; a fork's tab says why and tries the same branch again on your next send.
- **Limits are laid over the last reading by name**, one by one: a push without the Fable week leaves the known one.
- Not in it: agy, Codex, opencode, Gemini; undoing files; a cursor for a `/` command.

## Global Constraints

- No "ACP" in user-facing words. Claude's quirks (`before:`, the pool names) only in `profiles/claude.rs` or `agents.rs`.
- Limit names exactly: `Current session` · `Current week (all models)` · `Current week (⟨model⟩)`.
- Words: `Couldn't rewind: ⟨why⟩` (exists) · `Couldn't fork: ⟨why⟩` (exists). Tip: `Rewind the chat to here (files stay as they are)` (exists).
- New files ≤ 800 lines with a `//!` header; existing files grow ≤ 50 lines; tests in sibling files. `scripts/gate.sh` PASS per task.
- Commits as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name. No merge, push or release without your word.

## Review Focus

1. Rewind twice in a row, the second to an older message: it forks from the conversation that message came from. (Task 3)
2. Two messages sent quickly: the cursor names the one whose turn runs, not the newest. (Task 1)
3. A branch refused with a message already waiting: the message is back in the box, not lost and not an error row. (Task 3)
4. A turn that ends with no words: its end cursor must not name the message (the rewind would keep it). (Task 1)
5. A pushed limit without a percent or a reset: no made-up number. (Task 4)

---

### Task 1: The client opens a branch and says where messages can be cut

**Files:** create `crates/fuxx-acp/src/session/branching.rs`, `crates/fuxx-acp/tests/branching.rs`; modify `session/{client,lifecycle,updates}.rs`,
`wire/{types,updates}.rs`, `event/mod.rs`, `profiles/{mod,claude}.rs`, `lib.rs`, and each `OpenOptions` / `AcpAction::Send` in tests.

**Produces:**
- `OpenOptions::branch: Option<BranchAt>`; `pub struct BranchAt { pub session: SessionId, pub cursor: Option<String> }` (none: before the first message)
- `AcpAction::Send { tag: Option<String>, .. }`: the app's own name for the message.
- `AcpEvent::PastUser { text: String, id: Option<String> }`
- `AcpEvent::Cut { message: String, session: SessionId, cursor: Option<String> }`: a fork at `cursor` drops `message` (a tag, or a replayed
  message's id) and all after it; None: it is the first.
- `AcpEvent::BranchRefused(String)`
- `AcpProfile::cuts_prompt(&self, cursor: &str) -> bool`, default false; Claude: starts with `before:`.

- [x] Tests: `initialize` declares `session.cursors`; a branch sends `session/fork` with `cursorId` and the load's params; its answer starts the new
  session and sends held settings and messages; a refusal (and an agent without `fork`) gives `BranchRefused` alone, never `session/new`; the first
  prompt is cut at None as it goes out; a later one at its `before:` cursor, by the tag of the turn that runs; an `after:` cursor names nothing; a
  replay's cursor names the message of its anchor, before or after its chunk; after `/new` the next message is the first again.
- [x] See them fail, implement, see them pass, gate, commit.

### Task 2: The translator and the provider

**Files:** create `crates/fuxx-agent/src/providers/acp/branching.rs`, `acp/tests/branching.rs`; modify `acp/{adapter,actions,provider,agents,mod}.rs`,
`providers/{mod,event}.rs`, `claude/history.rs`, `agent_conversation/{mod,apply}.rs`.

**Produces:**
- `Event::MessageNamed { message: String, id: String }`: your message sent as `message` is `id` in the agent's record, and read.
- `Event::BranchRefused(String)`
- `BranchPoint::from: Option<String>`: the conversation the message is in, when not the one resumed.
- `AcpProvider::branches(self, Branching) -> Self`; Claude: `rewind: true, fork: true, files: false`.

- [x] Tests: `Start::branch` with `at` opens `session/fork`, without it `session/new`; a send carries its id and comes back named; a resume's history has
  ids only where a cut is known (never the wire's bare id); `branch_point` reads `s/before:x` and `s/`, and refuses anything else; agy, Codex,
  opencode and Gemini still can't branch.
- [x] See them fail, implement, see them pass, gate, commit.

### Task 3: The tab

**Files:** modify `crates/fuxx/src/agent_tab/{rewind,mod}.rs`, `ui_shots/agent_rewind.rs`.

- [x] Scene checks `agent-rewind-native` (State): hover shows Rewind and Fork; rewinding the second message starts a branch from its conversation at its
  cursor with no file sheet and its attachments back; a second rewind forks from the first conversation; a refused branch brings the chat, the
  conversation and the waiting message back; a refused fork keeps its branch for the next send.
- [x] See them fail, implement, see them pass, gate, commit.

### Task 4: Live limits

**Files:** create `crates/fuxx-acp/src/wire/quota.rs`, `crates/fuxx-acp/tests/quota.rs`; modify `session/client.rs`, `profiles/{mod,claude}.rs`,
`acp/tests/limits.rs`.

**Produces:** `AcpProfile::limit_name(&self, pool: &str, label: &str, meter: &str) -> Option<String>`, default None.

- [x] Tests: the recorded push gives the three limits by name, percent, reset and state; extra usage and unknown meters give nothing; a meter without a
  percent gives a limit without one; the names equal the usage reading's (`read_usage`).
- [x] See them fail, implement, see them pass, gate, commit.

### Task 5: The real agent, the docs, the review

- [x] A run of the crates against the real `claude-agent-acp`: rewind, rewind again, undo, fork, first message, limits. Scratch sessions deleted.
- [x] The affected scenes; one whole-branch review on the most capable model; one fix wave; gate and scenes again.
- [x] Scope, Roadmap, Features, README, note 95's gaps, note 126, Progress Log.
