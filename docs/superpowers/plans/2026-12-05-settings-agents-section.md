# Agent settings in the Agents section — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Settings' three agent rows (Agents, Prompt suggestions, Agent box sweep) leave General → Interface for a new
"Agent tabs" group at the top of the Agents section.

**Architecture:** One data change in `Section::groups()` (`src/preferences.rs`); the page, the keyboard order and the
⌘K list all read from it. Plus the Agents lede, the tests that pin the order, the affected scenes, and the docs.

**Tech Stack:** Rust, GPUI; ui-shots scenes.

**Spec:** `docs/superpowers/specs/2026-12-05-settings-agents-section-design.md`

## Global Constraints

- Only these three rows move: `Control::Agents`, `Switch(OnOff::AgentSuggestions)`, `Switch(OnOff::AgentSweep)`.
- The new group: title **"Agent tabs"**, rows in this order: Agents, Prompt suggestions, Agent box sweep; it comes
  before the Accounts group.
- The Agents lede, exactly: "How agent tabs work, and your logins for each agent. fuxx keeps no passwords or keys."
- Settings-file keys unchanged (`agent-sweep`, `agent-suggestions`, the Agents choice's key); no row or note renamed.
- Built on master (chore under M11aw); existing `.rs` files grow ≤ +50 net lines; stage files by name; no push without
  the user's word.

## Review Focus

1. Saved values carry over: the switches' settings-file keys are unchanged (Task 1 test asserts `agent-sweep`,
   `agent-suggestions`).
2. ⌘K "Prompt suggestions" / "Agent box sweep" / "Agents" opens Settings on Agents, not General (Task 1 palette test
   asserts their section).
3. The keyboard walks Agents' page top to bottom: the three rows, then the accounts (Task 1 `controls()` test).
4. The General page still has a switch on in its scene (the `preferences` scene's "no switch is on" check; Task 2).
5. The Agents page with its account list still lays out, the new group above it (the accounts scenes; Task 2).

---

### Task 1: Move the rows

**Files:**
- Modify: `src/preferences.rs` (`Section::lede`, `Section::groups`, and the tests module:
  `palette_settings` test ~2301–2309, the page test ~2480–2500, `sections_list_every_control_once` ~2679, ~2732)

**Interfaces:**
- Produces: `Section::Agents.controls() == [Agents, Switch(AgentSuggestions), Switch(AgentSweep), AgentAccounts]`;
  `Section::General.controls() == [Switch(Animations), Switch(ConfirmClose), Switch(StatusBar), TipsCard,
  Switch(CheckUpdates)]`.

- [ ] **Step 1: Update the tests first**
  - `sections_list_every_control_once`: General's and Agents' `controls()` as in Interfaces.
  - The page test: General's Interface rows lose the three; add `page(Section::Agents)` = (the new lede,
    [("Agent tabs", [("Agents", "How new agent tabs talk to their agent."), ("Prompt suggestions", "Claude guesses
    your next message; Tab takes it."), ("Agent box sweep", "A light runs once round the agent box when you open its
    tab.")]), ("Accounts", [whatever `AgentAccounts` shows today])]).
  - The palette test: `all[0..=4]` = "Animations", "Ask before closing a tab", "Status Bar", "Tips card",
    (Check updates' name); `all[5..=8]` = "Agents", "Prompt suggestions", "Agent box sweep", "Agent accounts";
    those four have `section == Section::Agents`; `all[24]` unchanged; `OnOff::AgentSweep.key() == "agent-sweep"`,
    `OnOff::AgentSuggestions.key() == "agent-suggestions"`.
- [ ] **Step 2: Run** `cargo test --bin fuxx preferences` — Expected: the three tests FAIL on the old order.
- [ ] **Step 3: Implement** the move in `Section::groups()` and the new lede in `Section::lede()`.
- [ ] **Step 4: Run** `cargo test --bin fuxx preferences` — Expected: PASS; then the gate (app tests, both clippy runs,
  `cargo fmt --check`, `scripts/check-file-size.sh`).
- [ ] **Step 5: Commit** `src/preferences.rs` — "Settings: the agent rows move to Agents".

### Task 2: Scenes, review, docs

**Files:**
- Modify (only if a scene asserts the old place): `src/ui_shots/overlays.rs`, `src/ui_shots/accounts.rs`,
  `src/ui_shots/palette.rs`
- Docs: `docs/04-Development/97 - Milestone 11aw - Accounts.md`, `docs/06-Progress-Log/60 - Progress Log.md`,
  `docs/01-Overview/11 - Features.md` (line 76's "Settings → General → **Agents**" → "Settings → Agents → **Agents**",
  plus a line under G)

- [ ] **Step 1: Run** `scripts/ui-shots.sh --changed <the plan's base>` plus `preferences`, `palette-settings` and the
  accounts scenes with `--png` — Expected: all pass; look at General's and Agents' pages and the ⌘K settings list.
- [ ] **Step 2:** the whole-branch review (most capable model), one fix pass, the affected scenes again.
- [ ] **Step 3: Docs:** note 97 "Chore after M11aw: agent settings" (what moved, item 18 to check: Settings → Agents
  shows Agent tabs above Accounts and General no longer lists them; ⌘K "Prompt suggestions" opens Agents); a Progress
  Log entry and the Latest line; the Features edits. Commit; grep the outgoing diff for private names and emails;
  delete PNGs, `target/ui-shots/failed` and the plan's workspace.
