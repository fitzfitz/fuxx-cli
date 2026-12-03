# M11av chore — One Agents toggle (Terminal Agentic | ACP) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans (the session builds it; a chore: built on
> master, written up in note 95 "Chores after M11av", only the changed ui-shots scenes run). Steps use `- [ ]`.

**Goal:** Replace the two per-agent switches ("Claude over ACP", "Antigravity over ACP") with **one** Preferences
choice, **Agents: Terminal Agentic | ACP**, that decides how every new agent tab talks to its agent.

**Your words (2026-12-04):** "for the setting toggle, just make 1 toggle to switch from ACP to "Terminal Agentic"
which terminal agentic is the claude/agy we already built right now" → "yes, go in that order".

**Design (short; AI's calls marked):**
- **Setting:** `agent-protocol = terminal | acp`, default `terminal` (Terminal Agentic: today's stream-json Claude and
  agy). Applies to **new** agent tabs; a tab keeps its protocol (its provider id, `claude` / `claude+acp`, as now).
- **UI (AI's call):** General → Interface, a row "Agents" with a two-option segmented control like "Open links in":
  **Terminal Agentic** | **ACP**, note "How new agent tabs talk to their agent." It replaces the two switches.
- **What ACP means per agent:** Claude and agy get their `+acp` twin. Agents with no Terminal Agentic version (Codex,
  opencode, Gemini — M11ax) are ACP-only; M11ax's design decides what their presets do on Terminal Agentic.
- **Old lines:** `agent-protocol.claude` / `agent-protocol.agy` (never released; your test settings only) are read for
  nothing and warn once: "agent-protocol.<agent> is replaced by agent-protocol = acp | terminal".
- **Vocabulary (AI's call):** users see "Terminal Agentic" / `terminal`; the code keeps `Protocol::Stream`. The
  scripting API's `protocol` field says `"terminal"` or `"acp"` (v0.13.17 said `"stream"`; note it in the release).
- **Not in it:** any change to what an ACP tab does; Codex/opencode/Gemini (M11ax).

## Global constraints
- Gate: `cargo test --bin fuxx`, `cargo test -p fuxx-acp`, both clippy runs (`--all-targets`, `--features ui-shots`),
  `cargo fmt --all --check`, `scripts/check-file-size.sh`. Existing files grow ≤ 50 lines (note 50 rule 11).
- Reuse `choice_from_entries` (appearance.rs) and the `open_links_switch` shape (preferences.rs, ~line 1781). The second
  segmented choice is the cue to extract one `choice_switch` helper both use (rule: extract on the 2nd repeat).

## Task 1 (the whole chore)

**Files:** `src/providers/protocol.rs`, `src/appearance.rs` (field `agent_acp` ~line 57, parse ~524, build ~587),
`src/prefs.rs` (`agent_protocol_values`), `src/preferences.rs` (`OnOff::ClaudeAcp/AgyAcp` at ~165, 333, 376, 457,
484, 506, 527 and the tests at ~2583, ~2645), `src/workspace_agent.rs` (`new_agent_kind` ~808), `src/workspace_api.rs`
(`agent_list_entry`), `src/ui_shots/harness.rs` (`agent_acp: Vec::new()`), `src/providers/acp/tests/minors.rs` and
`tests/mod.rs` (protocol tests), `src/palette_items.rs` (inventory count), note 95, Progress Log.

**Interfaces:**
- `providers::protocol`: `Protocol` gains `pub const ALL: [Protocol; 2] = [Stream, Acp]`, `pub fn label(self)`
  ("Terminal Agentic" / "ACP"), `pub fn value(self)` ("terminal" / "acp"); `as_str` is replaced by `value`;
  `Protocol::parse` accepts `terminal`, `acp` and, quietly, `stream`. `acp_agents` is removed;
  `pub fn old_per_agent_lines(entries: &[Entry]) -> Vec<String>` gives one warning per old line.
- `Appearance.agent_acp: Vec<String>` → `Appearance.agent_protocol: Protocol` (`choice_from_entries`, key
  `agent-protocol`, default `Stream`; warnings chained as today plus `old_per_agent_lines`).
- `prefs::agent_protocol_values(p: Protocol) -> Vec<String>`: nothing for `Stream`, `["acp"]` for `Acp`.
- `preferences`: `OnOff::ClaudeAcp` / `OnOff::AgyAcp` removed; `Control::Agents` (label "Agents", note "How new agent
  tabs talk to their agent.", keywords `["agent-protocol", "acp", "terminal agentic", "protocol"]`) drawn by
  `agents_switch` over `Protocol::ALL`.
- `new_agent_kind`: `Acp` and `providers::acp::by_name(provider).is_some()` → `tab_provider(provider, Acp)`; else the
  plain name.
- API: `"protocol": split(e.provider).1.value()`.

- [x] **Step 1: Failing tests** — `protocol_choice_reads_terminal_acp_and_old_stream` (`parse("terminal") ==
  Some(Stream)`, `"ACP"` → `Acp`, `"stream"` → `Stream`; labels; values), `agents_setting_defaults_to_terminal_and_old_lines_warn`
  (no line → `Stream`; `agent-protocol = acp` → `Acp`; `agent-protocol.claude = acp` → `Stream` + the exact warning),
  `agent_protocol_values_write_nothing_for_terminal`, the API test's `"protocol": "terminal"` / `"acp"`, and the
  preferences inventory tests (`Section::General.controls()` has `Agents` where the two switches were; palette count
  30 → 29; `all[3].name == "Agents"`, `all[4].name == "Ask before closing a tab"`, `all[23].name == "Keep history and
  data"`). Remove the tests of `acp_agents`.
- [x] **Step 2:** `cargo test --bin fuxx` — FAIL (missing items).
- [x] **Step 3:** implement as the interfaces say; delete what's replaced (no dead paths).
- [x] **Step 4:** gate — PASS; `scripts/ui-shots.sh preferences` — PASS (the General page shows the choice).
- [x] **Step 5:** note 95 "Chores after M11av": a bullet with your words, the setting, on-screen items (Preferences →
  General shows Agents: Terminal Agentic | ACP; ACP makes new Claude and agy tabs ACP; Terminal Agentic makes them
  stream-json; an old per-agent line warns); Progress Log entry; commit
  `M11av chore: one Agents toggle — Terminal Agentic | ACP`.
