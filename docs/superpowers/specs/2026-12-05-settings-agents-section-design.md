# Agent settings move to the Agents section — design

**Date:** 2026-12-05 · **Kind:** chore under M11aw (note 97 "Chores after M11aw"), built on master. · **Size:** a
small change (short design). · **Status:** approved 2026-12-05 ("approved, write the plan").

## Intent

Your words: "on settings, I want you better categorize things we have agents tab now, move settings related to agents
to tab agents.. general or preference might have the setting". Since M11aw Settings has an **Agents** section, but it
holds only the accounts; three agent settings still sit in **General → Interface**.

## What was found (2026-12-05)

`src/preferences.rs` `Section::groups()`: General → Interface has Animations, **Agent box sweep**, **Prompt
suggestions**, **Agents** ("How new agent tabs talk to their agent."), Confirm close, Status bar, Tips card; Agents
has one group, Accounts. The ⌘K palette and the section's keyboard order come from `groups()`, so they follow it.

## Approaches

- **A — move the three rows into a new "Agent tabs" group at the top of Agents** (picked).
- B — put Agent box sweep under Appearance: splits the agent settings again.
- C — a new "Agent tabs" section: a page for three rows.

## The design

```
General
  Interface   Animations · Confirm close · Status bar · Tips card
  Updates     Check for updates

Agents
  Agent tabs  Agents · Prompt suggestions · Agent box sweep
  Accounts    (unchanged)
```

- Only those three rows move. Confirm close (terminals too) stays in General; the banner sound stays in Sound.
- Agent tabs comes above Accounts, so the short group isn't pushed below the account list.
- The Agents lede: "How agent tabs work, and your logins for each agent. fuxx keeps no passwords or keys."
- Settings-file keys don't change (saved values carry over); ⌘K finds the three under Agents.

## Non-goals

No new settings, no renamed rows or notes, no other section changes.

## Left to the builder

Test updates, and the scenes to rerun (the Settings pages for General and Agents, and the ⌘K settings list).
