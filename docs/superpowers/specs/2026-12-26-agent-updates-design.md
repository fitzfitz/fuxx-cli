# M11bk: agent updates and new models — design

**Date:** 2026-12-26 · **Milestone:** M11bk, before Arch 3d (note 116) · **Status:** written and builder-checked (seven gaps,
all settled below), approved 2026-12-26. Task 0's answers are in the plan (`M11bk Plan - Agent Updates`).

## Intent

Your words (2026-12-26): "gw mau buat trigger update acpnya claude/agy/codex/opencode di setting - agent kita, trus kalo
bisa auto update bisa ga? dan ketika udah di update mau banner tampilan kalo ada model baru"; then "boleh, sebelum Arch
3d, auto-update nyala dari awal".

Why: an agent's program must be new enough to offer a new model, and today you find out and update by hand in a terminal.
On your Mac (2026-12-26) Codex was at 0.174.0 with 0.180.0 out, and nothing in fuxx said so.

## Goals

- Settings → Agents shows each installed agent's version, whether a newer one is out, and an Update button.
- fuxx updates them by itself, on from the start, with a switch to turn it off.
- When an agent offers a model it didn't before, a banner says so, with Use it.

**Anti-goals:** an update that breaks an agent at work; a banner for something that isn't a new model; fuxx installing an
agent you don't have.

**Not in it:** the `claude` program itself (it updates itself; only its adapter is ours to update), Gemini (you named
four; it can join later with one answer in its provider file), agents you added yourself, choosing an older version
yourself, macOS notifications, changing the default model for you.

## What was found (2026-12-26)

| Agent | Program | Its version | Newest known from | Updated by |
|---|---|---|---|---|
| Claude | `claude-agent-acp` | `--version` | npm `@agentclientprotocol/claude-agent-acp` | `npm install -g` |
| Codex | `codex` | `--version` | npm `@openai/codex` | npm, or `codex update` when it isn't npm's |
| OpenCode | `opencode` | `--version` | npm `opencode-ai` | npm, or `opencode upgrade <version>` when it isn't npm's |
| agy | `agy` | `--version` | nothing found: `agy update` lists no "only check" option | itself, in the background; `agy update` |

- **agy already updates itself**: its log here has about 200 background updates started, and its program was replaced at 04:29
  today. So fuxx can't promise agy never changes under a working tab, and needn't update it by itself.
- Here the first three are npm packages inside Homebrew's folder (`<prefix>/lib/node_modules/…`), and two `npm`s are on the
  PATH: a bare `npm install -g` could put a second copy elsewhere.
- fuxx reads each agent's messages as recorded from known versions (Codex's are marked experimental), so a new version
  can stop working with fuxx.

- A tab's model list comes from its agent's process at start (`Event::Catalog`, kept by `agent_catalog`), per agent and
  folder, in memory only. Nothing remembers what was there before.
- Claude's list names aliases: `opus` stays `opus` while its name goes from "Opus 5" to "Opus 5.5". Codex, OpenCode and agy
  give a new id. So what makes a model new is the provider's answer.
- OpenCode lists 86 models here, grouped by who serves them (`opencode/…`). Logging in to another service adds many at
  once; those aren't new models.
- M11ba can already end a quiet tab's process and start it again on your next message (`AgentTab::sleep_now`), and refuses
  while anything runs.

## Approaches

- **A — update each where it is installed: npm for npm's, else the agent's own updater; npm's registry to know the newest
  (picked).** It respects how you installed each one. Trade-off: several commands to check.
- B — fuxx keeps its own copies of the agents. One way for all, but two copies of each program, and logins and versions
  that differ from your terminal's.
- C — only open a terminal with the command. Simplest, but it can't run by itself, which you asked for.

For the banner: **in the agent's tab, above the box (picked)**, where Use it acts; not a macOS notification (gone before
you act) nor the sidebar (it isn't about a workspace).

## The design

### Settings → Agents → Updates (a new group, after Agent tabs)

```
Updates
  Update agents automatically                                    [on]
  When none of an agent's tabs is working.
  Claude (Native)  0.119.2       Up to date
  Codex      0.174.0 → 0.180.0                                   [Update]
  OpenCode   1.19.6              Up to date
  agy        1.6.4               Updates itself                  [Update now]
                                                                 [Check now]
```

- Only installed agents have a row. Claude's is its adapter, which only Native tabs use; `claude` updates itself.
- **Who owns a program** is read from where its link leads: `<prefix>/lib/node_modules/<package>` is npm's, wherever the
  prefix is (Homebrew's folder too), and is updated with exactly that prefix and version; a Homebrew formula or cask,
  pnpm, or a folder you can't write to shows the newer version and "Update it the way you installed it", with no
  button; anything else uses the agent's own updater.
- A row's words: Checking…, Up to date, `old → new`, Waiting for N tabs to finish, Updating…, Updated to X, or
  "Couldn't update" with the program's own last line, or
  "0.180.0 didn't work with fuxx; back on 0.174.0".
- Settings line: `agent-updates = off` (written only when off, as `check-updates`).

### When fuxx checks and updates

- Checks: 30 s after launch, then daily (the bundled app only, as fuxx's own check), when the page opens (at most once in
  10 minutes) and on Check now. With the switch off it still checks, so the page can say so; it installs nothing.
- **By itself, fuxx updates Claude's adapter, Codex and OpenCode, never agy** (it does so itself); agy's button runs its
  updater now.
- **Never to a new major version** (the first number): the row says it is out and leaves it to you, in a terminal.
- **The order: hold, sleep, update, check, release.** One update at a time.
  1. *Hold:* from here a message you send in that agent's tabs, in any window, waits, and says "Updating Codex…".
  2. *Sleep:* its quiet tabs are put to sleep (M11ba), each telling whether it slept. If one can't (a turn, something it
     started still running, just started), nothing is updated: the hold is let go, the row says "Waiting for N tabs to
     finish", and fuxx looks again each minute. The button waits the same way.
  3. *Update,* 5 minutes at most, then it is ended.
  4. *Check:* `--version` read again says whether it changed, not the updater's exit code; then the program is started
     once and must answer fuxx's first message. If it doesn't, the version before is put back (npm's and OpenCode's can;
     for others the row says it couldn't) and that version isn't tried again by itself.
  5. *Release:* waiting messages go, on the new version, in the same conversations.
- Tabs that don't run the program don't count: Claude's Terminal Agentic tabs run `claude`, so they neither hold up nor
  wait for the adapter.
- **Agents in terminal tabs don't count** (accepted): Codex and OpenCode run as one program already in memory, which keeps
  going when its file is replaced, as when you update from another terminal. Claude's adapter never runs in one.
- A failed automatic update is tried again the next day, not in a loop. The row keeps saying why, over checks and restarts,
  until a newer version is out or it works.
- (Built, after the review) An update that waited never goes back to an older version than you installed meanwhile. One
  stopped half way is put back without blaming the version. If fuxx quits during an update, its next start checks what was
  left and puts the version before back if it doesn't work.
- What stays possible: a new version that starts fine but changes a message fuxx reads. The row's version and the log line
  of each update say which one it was.

### New models

- `seen` keeps the keys of every model ever listed, per agent, way of talking to it (Native or Terminal Agentic: agy's two
  lists differ) and account. A list with keys not in it is news. Each provider gives a model's key: its id, or for
  Claude its name, with "Default (recommended)" left out.
- Quiet, only recorded: the first list for that agent, way and account; models served by a service not seen before
  (OpenCode's part before `/`); the provider's stand-in list.
- **A tab shows the banner only when its own list has the model**, so Use it always works there, whatever its account,
  folder or version.
- It looks at every list that arrives, so a model the service adds without an update is caught too. Lists read by a
  separate short process (agy's Terminal Agentic) are read again when the program's version changes, and daily.
- After an update, Codex is asked for its models once without opening a conversation (it answers before one is opened);
  the others' banner comes when a tab of theirs next starts, unless Task 0 shows they can be asked the same way.

```
┌──────────────────────────────────────────────────────────┐
│ Codex has a new model: GPT-6 Codex          [Use it]  [×] │
└──────────────────────────────────────────────────────────┘
```

(The name is made up.) Several: "OpenCode has 3 new models", with [See models], which opens the model menu.

- Above the box. Use it picks the model in that tab, as the menu does. Use it, See models or ×
  clears it in all tabs. It stays across a restart until then. The model menu marks news with "New" until cleared
  (built: the menu See models opens keeps its marks until it closes). A model you cleared isn't announced again when
  another account or way of talking to the agent lists it later.

### Where it lives

- `fuxx-agent`: `Provider::updates()` (program, npm package, updater command) and `Provider::model_key()`, in each
  provider's file; `updates/` (versions, who owns the program, the command; pure) and `model_news` (pure).
- The app: `agent_updates/` (the global, schedule, waiting, running) and the group's view under the Agents page. The
  chrome and the agent tab ask it; neither names an agent.
- Kept in `agent-updates.json` in fuxx's folder: seen keys, news and what you cleared, the last check,
  versions that didn't work, automatic updates that failed and why, and an update under way. A file that can't be read
  counts as a first run: it records, and announces nothing.
- What leaves the Mac: npm's registry is asked for the package's newest version, with nothing about you in the request.

## Task 0 (before code)

On your Mac's real agents, with copies in a temporary npm prefix so your own stay as they are: does each updater finish
with no terminal attached; what `agy update` says when nothing is new; whether asking for models without a message
leaves a conversation on disk; and whether OpenCode also updates itself while fuxx runs it. Any "no" changes that row as written above, not the rest.

## Tests

Pure: versions (0.9 < 0.10, previews ignored), who owns a program, news (first run, alias renamed, new service, another
account, several, cleared), the order (a tab that won't sleep, a message sent meanwhile, a version that
doesn't answer). The updater run is tested with stand-in programs that succeed, fail, hang and lie
about their exit code. Scenes: the group in each state, both banners, the "New" mark, "Updating…". On the real Mac: one
real Codex update.

## Calls (mine, correct any)

Task-sized details the builder may settle: exact spacing and icons. Mine: the Claude row is the adapter, not `claude`; one
update at a time; the button also waits for busy tabs; no new major by itself; the old version put back when the new one
doesn't answer; agy left to its own updater; agents in terminals don't hold an update up; Gemini left out.
