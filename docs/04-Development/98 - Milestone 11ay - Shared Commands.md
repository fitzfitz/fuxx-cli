---
tags: [milestone, agents]
---

# 98 - Milestone 11ay - Shared Commands

**Status:** 🟨 **built 2026-12-07**, merged to master — Tasks 0–5, the scenes, the full UI screenshots, a whole-branch
review and its fix wave (1 Critical, 6 Important fixed; 2 checked live). **Released in v0.14.0** (2026-12-07).
Waiting for your on-screen check (below).

Your words: "seems like [Orca] has the same slash command on each agent providers like oc, claude, agy, gemini, codex"
→ "same behavior across all agents, like orca's shared layer" → "yes, add /clear same as /new … what about skills or
`@ mention`?" → "one milestone on all of them" → "yes, go with B" → "agree, no escape key needed" → "approve, start
M11ay".

- Design: `docs/superpowers/specs/2026-12-07-shared-commands-design.md`
- Plan: [[M11ay Plan - Shared Commands]]

## What it is

The same `/` commands doing the same thing in every agent tab, run by fuxx itself: `/model`, `/effort`, `/usage`,
`/plan`, `/mode`, `/new`, `/clear` (= `/new`), `/compact` — each shown only where the agent can do it, in a **fuxx**
section above the agent's own Commands, Skills and Agents. A shared command typed with arguments goes to the agent as
typed. Skills for every agent that has them (Codex's from `skills/list`), and `@` files sent as real file references
where the agent takes one.

## Checklist

- [x] Task 0 — facts from the real agents (2026-12-07)
- [x] Task 1 — the shared layer and the fuxx section (`/model`, `/effort`, `/usage`, `/plan`, `/mode`)
- [x] Task 2 — `/new`, `/clear`, `/compact` in every agent; Claude's compaction line
- [x] Task 3 — skills for every agent; Codex's own commands
- [x] Task 4 — `@` files as file references
- [x] Task 5 — scenes, the full screenshots, the whole-branch review and its fix wave, docs

## Task 0 — what the real runs showed (2026-12-07)

**ACP (Context7, the protocol's own docs):** every agent takes `text` and `resource_link` blocks in a prompt (the
baseline; `image`, `audio` and embedded `resource` need the agent's prompt capabilities). A client may call
`session/new` again on the same connection — `/new` needs no restart for Native agents.

**Codex 0.174.0 (`codex app-server`, live runs in a throwaway git folder):**
- `thread/compact/start {threadId}` → `{}`, then `turn/started`, an `item/started`/`item/completed` of type
  `contextCompaction`, `turn/completed` — the compaction line fuxx already reads. Fixture `codex-compact.jsonl`.
- `skills/list {cwds}` → `data[].skills[] {name, description, path, scope, enabled}`. Fixture `codex-skills.jsonl`.
- A `{type:"skill", name, path}` input works: Codex loaded the skill and quoted its first heading.
- A `{type:"mention", name, path}` input for a **file does not give Codex the file**: asked not to use tools, it said
  "NOT VISIBLE". So Codex keeps getting files as their paths in the text (it reads them itself).
- `thread/goal/set {threadId, objective}` → `{goal {objective, status:"active", …}}` and a `thread/goal/updated`
  notification; `thread/goal/get` answers the same.
- `review/start {threadId, target:{type:"uncommittedChanges"}}` → `enteredReviewMode`, a turn (it runs `git` itself),
  `exitedReviewMode {review}` and an `agentMessage` with the findings. Fixture `codex-review.jsonl`. (Started right after
  a compaction in the same thread it ended at once as `interrupted`; in a fresh thread it ran.)

**Claude Code 2.1.337 (stream-json, recorded with `/compact` then `/clear`):** `/compact` gives `system` `status`
`"status":"compacting"` (running), then `system` `status` `"status":null,"compact_result":"success"` (done), then
`system` `compact_boundary` with `compact_metadata {trigger:"manual", pre_tokens, post_tokens, …}`, a replayed
`<local-command-stdout>Compacted …` user line and a `result`. Only `success` was seen. `/clear` gives
`conversation_reset` (fuxx already reads it as `Event::Cleared`). Fixture `claude-compact.jsonl`.

**agy, opencode, Gemini (the recorded M11ax fixtures and `agy -p /help`):**
- agy (terminal agentic) `/help`: agents, changelog, config, credits, effort, help, hooks, model, permissions, plugin,
  skills, usage — **no compact**, and no skills listed as such.
- Native agents' `available_commands_update`: Claude Native lists `compact`, `effort`, `model`, `usage` and its
  skills; agy Native lists `compact` and its skills; opencode and Gemini list their skills/commands. **None marks which
  rows are skills** (no `_meta`), so for them skills stay in Commands as today.
- Plan mode ids: Claude (both sides) `plan`, agy (both) `plan`, Gemini `plan`, Codex `plan`; opencode's modes come as
  a config option (its agents). Every agent with a Plan mode calls it `plan`.

**Changes to the plan from these facts** (rulings in the ledger): no `Provider::plan_mode` — `/plan` is offered when
the tab's mode list has `plan`; Codex sends `@` files as text only (no mention input); agy terminal agentic has no
`/compact`; Native agents' skills aren't split out (none says which are skills); Codex's own `/review` and `/goal` are
in.

## What was built (2026-12-07)

- **The shared layer** (`src/shared_commands/`): the eight commands, which ones a tab offers (`offered`: the tab's
  models, efforts, modes, usage, and whether the agent starts fresh or compacts), a bare line only (`/compact keep the
  API notes` goes to the agent as typed), the agent's own command of the same name hidden (never a skill or an agent).
  The `/` menu shows a **fuxx** section first, then the agent's Commands, Skills and Agents. A subagent lane offers
  `/model`, `/effort` and `/usage` only.
- **`/new` and `/clear`:** Claude, Codex and every Native agent start a fresh conversation in the same process (Claude
  gets `/clear`; Codex a new thread; Native agents `session/new`) and keep the model, effort, mode and options in force;
  agy terminal agentic restarts without its resume, after the running turn. Messages typed while a fresh start waits
  are held and go to the fresh conversation.
- **`/compact`:** Codex's own request (`thread/compact/start`); Claude's `/compact` with its compaction line (running,
  done or failed); an agent that lists its own `compact` gets it as text; agy terminal agentic has none.
- **Skills:** Codex's from `skills/list` (sent as skill inputs, `$name`), plus Codex's own `/review` (uncommitted
  changes) and `/goal` (set, or show when bare). An `@` pick of a skill inserts the agent's skill form.
- **`@` files:** a file picked from the `@` list goes as a file reference (`resource_link`) after the text to Native
  agents; Codex keeps getting the path in the text (it reads the file itself; a mention input didn't give it the file).
- **Review fixes:** `/goal` no longer leaves the tab Working; Codex and Gemini keep the chosen model after `/new`;
  Codex skills stay skills after a settings change; `/new` while booting no longer reloads the old chat; messages after
  a waiting `/new` keep their bubbles and reach the fresh conversation.
- Tests: app 3281, crates 133. Scenes: `src/ui_shots/shared_commands.rs` (9); 434 of 435 pass — `agent-tab-wide`
  fails on master too.

## On-screen check (yours)

1. In each agent tab (Claude, Claude Native, Codex, agy, agy Native, opencode, Gemini), type `/`: a **fuxx** section
   comes first, with only the commands that agent can do, then its own Commands, Skills, Agents.
2. `/model`, `/effort`, `/usage`, `/plan`, `/mode` open the same pickers they do from the chips, in every agent.
3. `/new` and `/clear` in each agent: the chat empties, the next message starts a fresh conversation, the model chip
   keeps your choice (try Codex and Gemini after changing the model).
4. `/new` while a turn runs (Claude, agy): it waits for the turn; a message typed after it lands in the fresh one.
5. `/compact` in Claude and Codex: the compaction line shows, then done.
6. Codex: the Skills section lists your skills; picking one and sending runs it. `/review` reviews uncommitted
   changes; `/goal fix the tests` sets a goal, bare `/goal` shows it — the tab returns to Done.
7. `@` a file in Codex and opencode, ask "what's in it?" without tools: opencode sees it; Codex reads it.

## Chore after M11ay: the review's minors (2026-12-07)

Your words: "fix 1, 2 and 6 as a chore" → "fix all as a chore then push". The 11 minors the whole-branch review left:

1. **Paused, ended or failed tabs:** `/new` and `/clear` on a paused tab (classic view open) start a fresh conversation
   in the tab; the classic view keeps the old one. `/compact` there says the conversation is in the classic view.
   `/compact` on an ended or failed tab starts the agent again on its conversation first, as a message does.
2. **`@` files:** a pick counts only as the whole path (`crates/x/src/main.rs` or `src/main.rs.bak` don't send
   `src/main.rs`); a path picked twice is kept once.
3. **Answers at once:** what an action is answered with (a Codex mode change taking) shows right after it is written,
   not with the agent's next line.
4. **`/new` and a newer choice:** a mode or option chosen while the fresh session opens wins over the kept one.
5. **A held `/new`:** the tab's queue knows a fuxx command from a message — a lane message, a paused tab's put-back
   text and a scripted `/clear` line stay messages; a held command is dropped when its tab pauses or fails to start.
6. **Codex skill rows** read as they're inserted (`$tidy`).
7. **A skill named like a fuxx command** (a Claude skill `plan`): picking it alone sends it to the agent.
8. **Subagents on `/new`** (Native agents): the old conversation's subagents still running are stopped.
9. **Codex after a failed start:** `/new` and `/compact` say why, as a message does; the tab stops waiting.
10. **Claude's echo of `/compact` and `/clear`:** fuxx writes them under its own id and ignores their echo, so no
    held message counts as read early (unchecked against a live recording; handled either way).
11. **File links:** tests for accents, `%`, `#`, `?` and non-Latin names.

Your calls to check: (1) a paused tab's `/new` starts fresh beside the classic view rather than asking for the
conversation back; a held `/new` is dropped when its tab pauses. App 3291 tests, crates 137; the scenes pass but
`agent-tab-wide` (fails on master too).

**On-screen check:** 8. a paused tab (Open in classic view), `/new` → a fresh chat; `/compact` (Codex) → the notice.
9. Codex `/` list shows skills as `$name`. 10. A Claude skill named `plan`, picked from `/` → runs as the skill.

## Chore after M11ay: the agent box cut off (2026-12-07)

Your report: "the chat box pushed to bottom". In a wide agent tab, with long typing (lines of your own and a long run
with no spaces), the box's bottom edge and Send went off the bottom of the window.

**Why:** the box sits in a column as wide as the chat column (at most `COLUMN_MAX`), centred under the conversation.
To size the box's height, the layout measured the typing at the pane's full width (taffy sizes a flex column's child
at its `w_full` width, ignoring its `max_w`), then drew it in the narrower column. The text wrapped into one more row
than was measured, so the box was laid out a row short and pushed out of the tab. Rows hit the same thing on
2026-11-24 (the notice overlap) and were fixed by centring their column in a flex row (`centred`).

**Fix:** the box's column is centred with the same `centred` helper, so the typing is measured at the width it's
drawn at. A scene, `agent-box-tall` (one wide pane, status bar off, your kind of typing), checks the box and its
bottom margin fit in the pane; it failed before the fix (the box ended 16 pt too low). App 3291 tests; the scenes
reading the changed files pass but `agent-tab-wide` (fails on master too).

**On-screen check:** 11. A wide agent tab, type a few lines and a long run with no spaces → the box grows and its
bottom edge and Send stay in the window.

## Related

- [[40 - Roadmap]] · [[12 - Scope]] · [[96 - Milestone 11ax - More Agents]] · [[83 - Milestone 11ak - Agent Box]]
